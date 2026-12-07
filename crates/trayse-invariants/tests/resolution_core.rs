//! Phase 2.1: Resolution program core behaviour that the invariant files
//! do not already cover. Configuration and template validation, the
//! resolver set, integrator registration while closed (R23),
//! `register_resolution` checks, `cancel_resolution`, the time boundaries
//! of `post_outcome`, `finalize` and `expire`, the events each handler
//! emits, and the compute units of `register_resolution` and
//! `post_outcome`.
//!
//! The **[Proposed]** boundaries tested here are listed in
//! `docs/protocol/accounts.md` (Phase 2.1 implementation notes).

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use anchor_lang::{AccountSerialize, AnchorDeserialize, Discriminator};
use litesvm::types::TransactionMetadata;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::fixtures::{self, TemplateFixture};
use trayse_invariants::flows::{btc_price_params, Env, OkOrPanic, RecordRef, WEEK};
use trayse_invariants::harness::{TxAssert, GENESIS_UNIX};
use trayse_invariants::ix::{r, res_ix};
use trayse_invariants::{harness, pda, Harness, TxResult};
use trayse_resolution::{self as res, ResolutionError as R};

// ===========================================================================
// Helpers
// ===========================================================================

/// The event `E` emitted with `emit_cpi!` by the transaction (self-CPI
/// whose data is the event tag, the event discriminator, then Borsh).
fn event<E: AnchorDeserialize + Discriminator>(meta: &TransactionMetadata) -> E {
    let tag = anchor_lang::event::EVENT_IX_TAG_LE;
    for inner in meta.inner_instructions.iter().flatten() {
        let data = &inner.instruction.data;
        if data.starts_with(tag) && data[tag.len()..].starts_with(E::DISCRIMINATOR) {
            let mut body = &data[tag.len() + E::DISCRIMINATOR.len()..];
            return E::deserialize(&mut body).expect("event decodes");
        }
    }
    panic!("event not emitted; logs:\n{}", meta.logs.join("\n"));
}

/// The serialised account (discriminator + Borsh), to compare with the
/// bytes a handler wrote.
fn bytes<T: AccountSerialize>(account: &T) -> Vec<u8> {
    let mut out = Vec::new();
    account.try_serialize(&mut out).expect("serialise");
    out
}

/// The System Program's `AccountAlreadyInUse` (custom 0) from an `init`.
fn assert_already_in_use(r: TxResult, what: &str) {
    match r {
        Ok(_) => panic!("{what}: succeeded"),
        Err(f) => {
            assert_eq!(f.custom(), Some((0, 0)), "{what}: {:?}", f.error());
            assert!(f.logs().contains("already in use"), "{what}:\n{}", f.logs());
        }
    }
}

fn init_with(h: &mut Harness, params: res::ConfigParams) -> TxResult {
    let ua = h.upgrade_authority.insecure_clone();
    let ix = res_ix(
        r::initialize(ua.pubkey(), h.mint, h.treasury),
        res::instruction::Initialize { _params: params },
    );
    h.send(&[ix], &[&ua])
}

fn set_config(e: &mut Env, params: res::ConfigParams, treasury: Pubkey) -> TxResult {
    let gov = e.h.governance.insecure_clone();
    let ix = res_ix(
        r::set_config(gov.pubkey(), treasury),
        res::instruction::SetConfig { _params: params },
    );
    e.h.send(&[ix], &[&gov])
}

fn register_template_args(e: &mut Env, args: res::RegisterTemplateArgs) -> TxResult {
    let gov = e.h.governance.insecure_clone();
    let address = pda::template(&args.template_id, args.template_version);
    let ix = res_ix(
        r::register_template(gov.pubkey(), gov.pubkey(), address),
        res::instruction::RegisterTemplate { _args: args },
    );
    e.h.send(&[ix], &[&gov])
}

/// `register_resolution` with explicit arguments (the template account is
/// derived from them), optionally co-signed by the registrar.
fn register_args(
    e: &mut Env,
    integrator: &Keypair,
    args: res::RegisterResolutionArgs,
    registrar: bool,
) -> TxResult {
    let reg = e.h.registrar.insecure_clone();
    let template = pda::template(&args.template_id, args.template_version);
    let ix = res_ix(
        r::register_resolution(
            integrator.pubkey(),
            integrator.pubkey(),
            template,
            registrar.then(|| reg.pubkey()),
            &args.market_ref,
        ),
        res::instruction::RegisterResolution { _args: args },
    );
    if registrar {
        e.h.send(&[ix], &[integrator, &reg])
    } else {
        e.h.send(&[ix], &[integrator])
    }
}

/// A registered integrator and an unregistered record spec on `template`.
fn spec(e: &mut Env, template: &TemplateFixture, n: u8) -> (Keypair, RecordRef) {
    let cutoff = e.h.now() + WEEK;
    let (kp, rec) = e.record_spec(template, Pubkey::new_unique(), cutoff, n);
    e.h.register_integrator(&kp)
        .expect_ok("register integrator");
    (kp, rec)
}

// ===========================================================================
// initialize, set_config
// ===========================================================================

/// `initialize` stores every parameter, the bumps, the bond mint and the
/// treasury, and emits `ProtocolInitialized`; a second call is refused by
/// `init`.
#[test]
fn initialize_stores_configuration_once() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let p = fixtures::protocol_params(&e.h);
    // The same bytes `Harness::seed_protocol_config` writes for seeded tests.
    let expected = res::ProtocolConfig {
        layout_version: res::LAYOUT_VERSION,
        bump: pda::bump(&[res::CONFIG_SEED], &res::ID),
        bond_vault_bump: pda::bump(&[res::BOND_VAULT_SEED], &res::ID),
        governance: p.governance,
        registrar: p.registrar,
        arbiter: p.arbiter,
        bond_mint: e.h.mint,
        treasury: e.h.treasury,
        default_dispute_window: p.default_dispute_window,
        max_ruling_period: p.max_ruling_period,
        dispute_bond_amount: p.dispute_bond_amount,
        integrator_registration_open: p.integrator_registration_open,
    };
    assert_eq!(e.h.data(&pda::res_config()), bytes(&expected));
    let vault = e.h.svm.get_account(&pda::bond_vault()).expect("bond vault");
    assert_eq!(vault.owner, trayse_invariants::harness::TOKEN_PROGRAM_ID);
    assert_eq!(e.h.balance(&pda::bond_vault()), 0);
    assert_already_in_use(init_with(&mut e.h, p), "second initialize");
}

#[test]
fn initialize_emits_event() {
    let mut h = harness!();
    let meta = h.init_protocol().expect_ok("initialize");
    let ev: res::ProtocolInitialized = event(&meta);
    let p = fixtures::protocol_params(&h);
    assert_eq!(ev.config, pda::res_config());
    assert_eq!(
        (ev.governance, ev.registrar, ev.arbiter),
        (p.governance, p.registrar, p.arbiter)
    );
    assert_eq!((ev.bond_mint, ev.treasury), (h.mint, h.treasury));
    assert_eq!(ev.dispute_bond_amount, p.dispute_bond_amount);
}

/// Invalid parameters: default (unsignable) authorities and non-positive
/// durations or bond.
fn invalid_params(h: &Harness) -> Vec<(&'static str, res::ConfigParams)> {
    let p = fixtures::protocol_params(h);
    vec![
        (
            "default governance",
            res::ConfigParams {
                governance: Pubkey::default(),
                ..p.clone()
            },
        ),
        (
            "default registrar",
            res::ConfigParams {
                registrar: Pubkey::default(),
                ..p.clone()
            },
        ),
        (
            "default arbiter",
            res::ConfigParams {
                arbiter: Pubkey::default(),
                ..p.clone()
            },
        ),
        (
            "zero dispute window",
            res::ConfigParams {
                default_dispute_window: 0,
                ..p.clone()
            },
        ),
        (
            "negative dispute window",
            res::ConfigParams {
                default_dispute_window: -1,
                ..p.clone()
            },
        ),
        (
            "zero ruling period",
            res::ConfigParams {
                max_ruling_period: 0,
                ..p.clone()
            },
        ),
        (
            "zero bond",
            res::ConfigParams {
                dispute_bond_amount: 0,
                ..p
            },
        ),
    ]
}

#[test]
fn initialize_rejects_invalid_parameters() {
    let mut h = harness!();
    for (what, params) in invalid_params(&h) {
        init_with(&mut h, params).expect_res(R::InvalidConfig, what);
        assert!(!h.exists(&pda::res_config()), "{what}: config created");
    }
    let p = fixtures::protocol_params(&h);
    init_with(&mut h, p).expect_ok("valid parameters");
}

/// The rule `set_config` enforces (the treasury is not the bond vault)
/// also holds at `initialize`, without a handler check: Anchor reads the
/// treasury account before the vault exists, so naming the vault's address
/// fails as an uninitialised account.
#[test]
fn initialize_rejects_bond_vault_as_treasury() {
    let mut h = harness!();
    let ua = h.upgrade_authority.insecure_clone();
    let ix = res_ix(
        r::initialize(ua.pubkey(), h.mint, pda::bond_vault()),
        res::instruction::Initialize {
            _params: fixtures::protocol_params(&h),
        },
    );
    h.send(&[ix], &[&ua]).expect_anchor(
        Anchor::AccountNotInitialized,
        "initialize with treasury = bond vault",
    );
    assert!(!h.exists(&pda::res_config()), "config created");
}

/// `set_config` replaces every mutable field (the bond mint stays), emits
/// `ConfigUpdated`, and a rotated governance key takes effect at once.
#[test]
fn set_config_updates_and_rotates_governance() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let new_gov = e.h.funded();
    let new_treasury = e.h.token_account(&new_gov.pubkey(), 0);
    let params = res::ConfigParams {
        governance: new_gov.pubkey(),
        registrar: Pubkey::new_unique(),
        arbiter: Pubkey::new_unique(),
        default_dispute_window: 48 * 3600,
        max_ruling_period: 3 * 24 * 3600,
        dispute_bond_amount: 7,
        integrator_registration_open: false,
    };
    let meta = set_config(&mut e, params.clone(), new_treasury).expect_ok("set_config");
    let c: res::ProtocolConfig = e.h.get(&pda::res_config());
    assert_eq!(c.governance, params.governance);
    assert_eq!(c.registrar, params.registrar);
    assert_eq!(c.arbiter, params.arbiter);
    assert_eq!(c.default_dispute_window, params.default_dispute_window);
    assert_eq!(c.max_ruling_period, params.max_ruling_period);
    assert_eq!(c.dispute_bond_amount, params.dispute_bond_amount);
    assert!(!c.integrator_registration_open);
    assert_eq!(c.treasury, new_treasury);
    assert_eq!(c.bond_mint, e.h.mint, "bond mint never changes");
    let ev: res::ConfigUpdated = event(&meta);
    assert_eq!(
        (ev.governance, ev.treasury),
        (new_gov.pubkey(), new_treasury)
    );

    // The old governance key is now rejected.
    let (old, t) = (fixtures::protocol_params(&e.h), e.h.treasury);
    set_config(&mut e, old, t).expect_res(R::NotGovernance, "old governance after rotation");
    // The new one is accepted.
    let ix = res_ix(
        r::set_config(new_gov.pubkey(), new_treasury),
        res::instruction::SetConfig {
            _params: params.clone(),
        },
    );
    e.h.send(&[ix], &[&new_gov]).expect_ok("new governance");
}

#[test]
fn set_config_rejects_invalid_parameters_and_bond_vault_treasury() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let before = e.h.data(&pda::res_config());
    for (what, params) in invalid_params(&e.h) {
        let t = e.h.treasury;
        set_config(&mut e, params, t).expect_res(R::InvalidConfig, what);
    }
    // The bond vault holds the bond mint, so it passes the mint constraint,
    // but forfeited bonds would never leave it.
    let p = fixtures::protocol_params(&e.h);
    set_config(&mut e, p, pda::bond_vault())
        .expect_res(R::InvalidTreasury, "treasury = bond vault");
    assert_eq!(e.h.data(&pda::res_config()), before);
}

// ===========================================================================
// Resolver set
// ===========================================================================

/// `add_resolver` writes the record and event; the default key is refused;
/// removing twice is refused; a removed key cannot be re-added.
#[test]
fn resolver_set_add_remove_rules() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let key = e.h.funded().pubkey();
    let meta = e.h.add_resolver(&key).expect_ok("add");
    let ev: res::ResolverAdded = event(&meta);
    assert_eq!((ev.resolver, ev.authority), (pda::resolver(&key), key));
    let rec: res::Resolver = e.h.get(&pda::resolver(&key));
    assert_eq!(rec.status, res::ResolverStatus::Active);
    assert_eq!((rec.added_at, rec.removed_at), (e.h.now(), 0));

    e.h.add_resolver(&Pubkey::default())
        .expect_res(R::InvalidConfig, "default key");
    assert_already_in_use(e.h.add_resolver(&key), "add twice");

    e.h.warp(10);
    let meta = e.h.remove_resolver(&key).expect_ok("remove");
    let ev: res::ResolverRemoved = event(&meta);
    assert_eq!(ev.removed_at, e.h.now());
    let rec: res::Resolver = e.h.get(&pda::resolver(&key));
    assert_eq!(rec.status, res::ResolverStatus::Removed);
    assert_eq!(rec.removed_at, e.h.now());

    e.h.remove_resolver(&key)
        .expect_res(R::ResolverNotActive, "remove twice");
    assert_already_in_use(e.h.add_resolver(&key), "re-add a removed key");
}

// ===========================================================================
// register_template
// ===========================================================================

/// Every environment template, registered for real, is byte-identical to
/// the seeded fixture the other tests use.
#[test]
fn register_template_writes_the_fixture_bytes() {
    let e = Env::real_protocol_or_panic(harness!());
    for t in trayse_invariants::flows::all_templates() {
        let expected = bytes(&t.account(res::TemplateStatus::Active, GENESIS_UNIX));
        assert_eq!(e.h.data(&t.address()), expected, "{}", t.name);
    }
}

#[test]
fn register_template_emits_event_and_copies_default_window() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let t = fixtures::football_result().with_version(50);
    let mut args = t.args();
    args.dispute_window = 0;
    let meta = register_template_args(&mut e, args).expect_ok("window 0");
    let ev: res::TemplateRegistered = event(&meta);
    assert_eq!(ev.template, t.address());
    assert_eq!((ev.template_id, ev.template_version), (t.id, 50));
    let acc: res::Template = e.h.get(&t.address());
    assert_eq!(
        acc.dispute_window,
        fixtures::protocol_params(&e.h).default_dispute_window,
        "0 copies the configuration default"
    );
    assert_already_in_use(
        register_template_args(&mut e, t.args()),
        "same version twice",
    );
}

/// Each invalid argument set fails with its error and creates nothing.
#[test]
fn register_template_rejects_invalid_arguments() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let crypto = fixtures::crypto_gte().with_version(60);
    let football = fixtures::football_result().with_version(60);
    let c = crypto.args();
    let f = football.args();
    let feed = |n: u8| [n; 32];

    let mut cases: Vec<(&str, res::RegisterTemplateArgs, R)> = Vec::new();
    let mut a = f.clone();
    a.template_id = [0; 48];
    cases.push(("empty id", a, R::InvalidTemplateId));
    let mut a = f.clone();
    a.template_id[40] = b'x'; // text after the zero padding
    cases.push(("id not zero-padded", a, R::InvalidTemplateId));
    let mut a = f.clone();
    a.template_id = fixtures::padded("bad id");
    cases.push(("id with a space", a, R::InvalidTemplateId));
    let mut a = f.clone();
    a.template_version = 0;
    cases.push(("version 0", a, R::InvalidTemplateVersion));
    let mut a = f.clone();
    a.category = [0; 32];
    cases.push(("empty category", a, R::InvalidTemplateField));
    let mut a = f.clone();
    a.market_type = [0xff; 32];
    cases.push(("non-ASCII market type", a, R::InvalidTemplateField));
    let mut a = f.clone();
    a.spec_uri = [0; 128];
    cases.push(("empty spec uri", a, R::InvalidTemplateField));
    let mut a = f.clone();
    a.spec_hash = [0; 32];
    cases.push(("zero spec hash", a, R::ZeroHash));
    for (min, max) in [(1, 3), (3, 2), (2, res::MAX_OUTCOMES + 1), (0, 0)] {
        let mut a = f.clone();
        a.min_outcomes = min;
        a.max_outcomes = max;
        cases.push(("outcome bounds", a, R::InvalidOutcomeBounds));
    }
    let mut a = f.clone();
    a.dispute_window = -1;
    cases.push(("negative dispute window", a, R::InvalidTemplateField));
    // Allowlist.
    let mut a = c.clone();
    a.feed_allowlist = (1..=9).map(feed).collect();
    cases.push(("9 feeds", a, R::TooManyFeeds));
    let mut a = c.clone();
    a.feed_allowlist = vec![feed(1), [0; 32]];
    cases.push(("zero feed", a, R::ZeroHash));
    let mut a = c.clone();
    a.feed_allowlist = vec![feed(1), feed(2), feed(1)];
    cases.push(("duplicate feed", a, R::InvalidTemplateField));
    // Mode consistency [Proposed].
    let mut a = c.clone();
    a.price_rule = res::PriceRule::None;
    cases.push((
        "on-chain verified without a price rule",
        a,
        R::InvalidTemplateField,
    ));
    let mut a = f.clone();
    a.price_rule = res::PriceRule::AtOrAbove;
    cases.push((
        "price rule on a resolver template",
        a,
        R::InvalidTemplateField,
    ));
    let mut a = c.clone();
    a.feed_allowlist = vec![];
    cases.push(("price template without feeds", a, R::InvalidTemplateField));
    let mut a = c.clone();
    a.max_outcomes = 3;
    cases.push(("price template with 3 outcomes", a, R::InvalidOutcomeBounds));
    let mut a = f.clone();
    a.feed_allowlist = vec![feed(1)];
    cases.push(("feeds on a resolver template", a, R::InvalidTemplateField));
    let mut a = f.clone();
    a.registration_mode = res::RegistrationMode::Permissionless;
    cases.push((
        "permissionless resolver template",
        a,
        R::InvalidTemplateField,
    ));

    for (what, args, err) in cases {
        let address = pda::template(&args.template_id, args.template_version);
        register_template_args(&mut e, args).expect_res(err, what);
        assert!(!e.h.exists(&address), "{what}: template created");
    }
    // The unchanged arguments are valid; 8 feeds is the maximum.
    let mut a = c;
    a.feed_allowlist = (1..=8).map(feed).collect();
    register_template_args(&mut e, a).expect_ok("8 feeds");
    register_template_args(&mut e, f).expect_ok("football copy");
}

// ===========================================================================
// register_integrator (R23)
// ===========================================================================

#[test]
fn register_integrator_open_and_closed() {
    let mut e = Env::real_protocol_or_panic(harness!());
    // Open: the authority alone; the record and event are written.
    let a = e.h.funded();
    let meta = e.h.register_integrator(&a).expect_ok("open registration");
    let ev: res::IntegratorRegistered = event(&meta);
    assert_eq!(
        (ev.integrator, ev.authority),
        (pda::integrator(&a.pubkey()), a.pubkey())
    );
    let i: res::Integrator = e.h.get(&pda::integrator(&a.pubkey()));
    assert_eq!(i.status, res::IntegratorStatus::Active);
    assert_eq!(i.authority, a.pubkey());
    assert_already_in_use(e.h.register_integrator(&a), "twice");

    // Closed.
    let mut p = fixtures::protocol_params(&e.h);
    p.integrator_registration_open = false;
    let t = e.h.treasury;
    set_config(&mut e, p, t).expect_ok("close registration");
    let b = e.h.funded();
    e.h.register_integrator(&b)
        .expect_res(R::IntegratorRegistrationClosed, "closed, no governance");
    let impostor = e.h.funded();
    let ix = res_ix(
        r::register_integrator(b.pubkey(), b.pubkey(), Some(impostor.pubkey())),
        res::instruction::RegisterIntegrator {},
    );
    e.h.send(&[ix], &[&b, &impostor])
        .expect_res(R::NotGovernance, "closed, impostor governance");
    assert!(!e.h.exists(&pda::integrator(&b.pubkey())));
    let gov = e.h.governance.insecure_clone();
    let ix = res_ix(
        r::register_integrator(b.pubkey(), b.pubkey(), Some(gov.pubkey())),
        res::instruction::RegisterIntegrator {},
    );
    e.h.send(&[ix], &[&b, &gov])
        .expect_ok("closed, governance co-signs");
}

// ===========================================================================
// register_resolution
// ===========================================================================

/// A real permissionless registration writes exactly the record the seeded
/// fixtures use (so seeded tests describe real records), and its event.
#[test]
fn register_resolution_writes_the_fixture_record() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (kp, rec) = spec(&mut e, &fixtures::crypto_gte(), 2);
    let meta =
        e.h.register_resolution(&kp, &rec, false)
            .expect_ok("register");
    println!(
        "compute units: register_resolution (permissionless, crypto) = {}",
        meta.compute_units_consumed
    );
    let expected = fixtures::registered_record(
        rec.integrator,
        rec.market_ref,
        &rec.template,
        rec.declared_creator,
        2,
        rec.trading_cutoff,
        rec.price,
        e.h.now(),
        false,
    );
    assert_eq!(e.h.data(&rec.record), bytes(&expected));
    let ev: res::ResolutionRegistered = event(&meta);
    assert_eq!(ev.resolution, rec.record);
    assert_eq!(ev.declared_creator, rec.declared_creator);
    assert_eq!(ev.resolve_deadline, rec.resolve_deadline);
    assert!(!ev.approved_by_registrar);
}

/// An approval template with the registrar's co-signature; also a
/// permissionless template co-signed anyway (accepted, and recorded in the
/// event).
#[test]
fn register_resolution_with_registrar() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (kp, rec) = spec(&mut e, &fixtures::football_result(), 3);
    let meta =
        e.h.register_resolution(&kp, &rec, true)
            .expect_ok("football");
    println!(
        "compute units: register_resolution (registrar co-signed, football) = {}",
        meta.compute_units_consumed
    );
    let ev: res::ResolutionRegistered = event(&meta);
    assert!(ev.approved_by_registrar);
    assert_eq!(e.h.record(&rec.record).outcome_count, 3);

    let (kp, rec) = spec(&mut e, &fixtures::crypto_gte(), 2);
    let meta =
        e.h.register_resolution(&kp, &rec, true)
            .expect_ok("crypto co-signed");
    let ev: res::ResolutionRegistered = event(&meta);
    assert!(ev.approved_by_registrar);
}

/// Each invalid registration fails with its error and creates no record.
#[test]
fn register_resolution_rejects_invalid_arguments() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (kp, crypto) = spec(&mut e, &fixtures::crypto_gte(), 2);
    let c = crypto.args();
    let now = e.h.now();
    let mut cases: Vec<(&str, res::RegisterResolutionArgs, bool, R)> = Vec::new();

    for n in [0, 1, 3, res::MAX_OUTCOMES] {
        let mut a = c.clone();
        a.outcome_count = n;
        cases.push(("outcome count", a, false, R::InvalidOutcomeCount));
    }
    // Timing: now < cut-off <= earliest < deadline.
    for (what, cutoff, earliest, deadline) in [
        ("cut-off now", now, now, now + 10),
        ("cut-off in the past", now - 1, now + 5, now + 10),
        ("earliest before cut-off", now + 10, now + 9, now + 20),
        ("deadline = earliest", now + 10, now + 10, now + 10),
        ("deadline before earliest", now + 10, now + 20, now + 15),
    ] {
        let mut a = c.clone();
        a.trading_cutoff = cutoff;
        a.earliest_resolution = earliest;
        a.resolve_deadline = deadline;
        cases.push((what, a, false, R::InvalidTiming));
    }
    let mut a = c.clone();
    a.parameter_commitment = [0; 32];
    cases.push(("zero commitment", a, false, R::ZeroHash));
    let mut a = c.clone();
    a.declared_creator = Pubkey::default();
    cases.push(("default creator", a, false, R::InvalidDeclaredCreator));
    let mut a = c.clone();
    a.price.feed_id = fixtures::unlisted_feed();
    cases.push(("unlisted feed", a, false, R::FeedNotAllowlisted));
    let mut a = c.clone();
    a.price.feed_id = [0; 32];
    cases.push(("zero feed", a, false, R::FeedNotAllowlisted));

    // Football (approval template): price params must be zero; the
    // registrar must co-sign.
    let football = fixtures::football_result();
    let mut f = c.clone();
    f.market_ref = [0x77; 32];
    f.template_id = football.id;
    f.template_version = football.version;
    f.outcome_count = 3;
    f.price = btc_price_params();
    cases.push((
        "price params on football",
        f.clone(),
        true,
        R::UnexpectedPriceParams,
    ));
    f.price = res::PriceParams {
        strike_expo: -1,
        ..Default::default()
    };
    cases.push((
        "any non-zero price field",
        f.clone(),
        true,
        R::UnexpectedPriceParams,
    ));
    f.price = res::PriceParams::default();
    cases.push((
        "football without registrar",
        f.clone(),
        false,
        R::RegistrarApprovalRequired,
    ));

    for (what, args, registrar, err) in cases {
        let record = pda::resolution(&crypto.integrator, &args.market_ref);
        assert!(!e.h.exists(&record));
        register_args(&mut e, &kp, args, registrar).expect_res(err, what);
        assert!(!e.h.exists(&record), "{what}: record created");
    }

    // Boundaries that are accepted: cut-off one second ahead, earliest =
    // cut-off. The deadline of this on-chain-verified (tier 0) record must be
    // at least 24 h after earliest (Phase 2.2, `resolve_with_pyth.rs`); other
    // templates only need it one second after earliest.
    let mut a = c;
    a.trading_cutoff = now + 1;
    a.earliest_resolution = now + 1;
    a.resolve_deadline = now + 1 + res::pyth::PYTH_MIN_RESOLVE_PERIOD_SECS;
    register_args(&mut e, &kp, a, false).expect_ok("tightest valid timing");
    register_args(&mut e, &kp, f, true).expect_ok("football with registrar");
}

/// A template that is no longer Active refuses new registrations
/// (deprecated by writing its status; `set_template_status` is Phase 3.2).
#[test]
fn register_resolution_rejects_inactive_template_seeded_status() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let t = fixtures::crypto_gte();
    e.h.seed_template(&t, res::TemplateStatus::Deprecated);
    let (kp, rec) = spec(&mut e, &t, 2);
    e.h.register_resolution(&kp, &rec, false)
        .expect_res(R::TemplateNotActive, "deprecated template");
    assert!(!e.h.exists(&rec.record));
}

/// A suspended integrator cannot register (account constraint).
#[test]
fn register_resolution_rejects_suspended_integrator() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (kp, rec) = spec(&mut e, &fixtures::crypto_gte(), 2);
    let mut i: res::Integrator = e.h.get(&rec.integrator);
    i.status = res::IntegratorStatus::Suspended;
    e.h.seed_account(
        rec.integrator,
        res::ID,
        &i,
        fixtures::space::<res::Integrator>(),
    );
    e.h.register_resolution(&kp, &rec, false)
        .expect_res(R::IntegratorNotActive, "suspended integrator");
}

// ===========================================================================
// cancel_resolution
// ===========================================================================

/// Registered and before the cut-off → Cancelled; at the cut-off refused;
/// twice refused; another integrator cannot cancel; a cancelled record
/// cannot be posted, finalised or expired.
#[test]
fn cancel_resolution_rules() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (kp, rec) = spec(&mut e, &fixtures::crypto_gte(), 2);
    e.h.register_resolution(&kp, &rec, false)
        .expect_ok("register");

    // Another registered integrator: its PDA does not match the record's.
    let other = e.h.funded();
    e.h.register_integrator(&other)
        .expect_ok("other integrator");
    e.h.cancel_resolution(&other, &rec.record)
        .expect_anchor(Anchor::ConstraintSeeds, "another integrator cancels");

    let (kp2, rec2) = spec(&mut e, &fixtures::crypto_gte(), 2);
    e.h.register_resolution(&kp2, &rec2, false)
        .expect_ok("register 2");

    // One second before the cut-off: accepted.
    e.h.set_time(rec.trading_cutoff - 1);
    let meta = e.h.cancel_resolution(&kp, &rec.record).expect_ok("cancel");
    let ev: res::ResolutionCancelled = event(&meta);
    assert_eq!((ev.resolution, ev.integrator), (rec.record, rec.integrator));
    let before = e.h.data(&rec.record);
    assert_eq!(
        e.h.record(&rec.record).state,
        res::ResolutionState::Cancelled
    );
    e.h.cancel_resolution(&kp, &rec.record)
        .expect_res(R::InvalidState, "cancel twice");

    // At the cut-off: refused.
    e.h.set_time(rec2.trading_cutoff);
    e.h.cancel_resolution(&kp2, &rec2.record)
        .expect_res(R::TradingCutoffPassed, "cancel at the cut-off");
    assert_eq!(
        e.h.record(&rec2.record).state,
        res::ResolutionState::Registered
    );

    let anyone = e.anyone.insecure_clone();
    e.h.set_time(rec.resolve_deadline + 1);
    e.h.expire(&anyone, &rec.record)
        .expect_res(R::InvalidState, "expire a cancelled record");
    e.h.finalize(&anyone, &rec.record)
        .expect_res(R::InvalidState, "finalize a cancelled record");
    assert_eq!(e.h.data(&rec.record), before);
}

// ===========================================================================
// post_outcome
// ===========================================================================

/// The full posted result, the dispute deadline from the template's
/// window, and the event; compute units recorded.
#[test]
fn post_outcome_stores_result_and_emits_event() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution + 5);
    let resolver = e.resolver.insecure_clone();
    let args = rec.void(3);
    let meta =
        e.h.post_outcome(
            &resolver,
            &rec.record,
            &rec.template.address(),
            args.clone(),
        )
        .expect_ok("post a void");
    println!(
        "compute units: post_outcome (football void) = {}",
        meta.compute_units_consumed
    );
    let now = e.h.now();
    let r = e.h.record(&rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert!(r.posted_void);
    assert_eq!(r.posted_void_reason, 3);
    assert_eq!(r.posted_outcome, 0);
    assert_eq!(r.evidence_hash, args.evidence_hash);
    assert_eq!(r.posted_by, resolver.pubkey());
    assert_eq!(r.posted_at, now);
    assert_eq!(r.dispute_deadline, now + rec.template.dispute_window);
    // The final result is untouched until finalize.
    assert!(!r.void);
    assert_eq!((r.void_reason, r.final_at), (0, 0));
    let ev: res::OutcomePosted = event(&meta);
    assert_eq!(ev.resolution, rec.record);
    assert_eq!(ev.posted_by, resolver.pubkey());
    assert!(ev.void);
    assert_eq!(ev.void_reason, 3);
    assert_eq!(ev.dispute_deadline, r.dispute_deadline);

    let rec2 = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec2.earliest_resolution);
    let meta =
        e.h.post_outcome(
            &resolver,
            &rec2.record,
            &rec2.template.address(),
            rec2.outcome(1),
        )
        .expect_ok("post an outcome");
    println!(
        "compute units: post_outcome (football outcome) = {}",
        meta.compute_units_consumed
    );
}

/// [Proposed] Posting is allowed up to and including the resolve deadline.
#[test]
fn post_outcome_deadline_boundary() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let resolver = e.resolver.insecure_clone();
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.resolve_deadline + 1);
    let before = e.h.data(&rec.record);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_res(R::ResolveDeadlinePassed, "one second after the deadline");
    assert_eq!(e.h.data(&rec.record), before);
    e.h.set_time(rec.resolve_deadline);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_ok("at the deadline");
}

/// [Proposed] A resolver cannot post an outcome on an on-chain-verified
/// (tier 0) template; such a record resolves through `resolve_with_pyth`.
/// *Phase 2.2.3:* a **void** with a template reason is allowed, but only
/// after the price window closes (tested in `resolve_with_pyth.rs`); at the
/// expiry it is too early.
#[test]
fn post_outcome_rejected_on_on_chain_verified_template() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.real_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_res(
        R::OnChainVerifiedTemplate,
        "resolver posts an outcome on tier 0",
    );
    e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), rec.void(1))
        .expect_res(
            R::TooEarlyToResolve,
            "resolver voids tier 0 inside the price window",
        );
    assert_eq!(e.h.data(&rec.record), before);
}

// ===========================================================================
// finalize, expire
// ===========================================================================

/// [Proposed] `finalize` only strictly after the dispute deadline; it
/// copies the posted result, emits `Finalized`, and runs once.
#[test]
fn finalize_boundary_and_result() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    let anyone = e.anyone.insecure_clone();
    e.h.set_time(rec.earliest_resolution);
    e.h.finalize(&anyone, &rec.record)
        .expect_res(R::InvalidState, "finalize a Registered record");
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(2),
    )
    .expect_ok("post");
    let deadline = e.h.record(&rec.record).dispute_deadline;
    for t in [e.h.now(), deadline] {
        e.h.set_time(t);
        e.h.finalize(&anyone, &rec.record)
            .expect_res(R::DisputeWindowOpen, &format!("finalize at {t}"));
    }
    e.h.set_time(deadline + 1);
    let meta = e.h.finalize(&anyone, &rec.record).expect_ok("finalize");
    let r = e.h.record(&rec.record);
    assert_eq!(r.state, res::ResolutionState::Final);
    assert_eq!((r.outcome, r.void, r.void_reason), (2, false, 0));
    assert_eq!(r.final_at, deadline + 1);
    let ev: res::Finalized = event(&meta);
    assert_eq!((ev.outcome, ev.void, ev.final_at), (2, false, deadline + 1));

    let after = e.h.data(&rec.record);
    e.h.warp(10);
    e.h.finalize(&anyone, &rec.record)
        .expect_res(R::InvalidState, "finalize twice");
    e.h.expire(&anyone, &rec.record)
        .expect_res(R::InvalidState, "expire a Final record");
    assert_eq!(e.h.data(&rec.record), after);
}

/// A posted void becomes a final void with the template's reason.
#[test]
fn finalize_posted_void() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), rec.void(5))
        .expect_ok("post void");
    let deadline = e.h.record(&rec.record).dispute_deadline;
    e.h.set_time(deadline + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.finalize(&anyone, &rec.record).expect_ok("finalize");
    let r = e.h.record(&rec.record);
    assert_eq!(
        (r.state, r.void, r.void_reason),
        (res::ResolutionState::Final, true, 5)
    );
}

/// [Proposed] `expire` only strictly after the resolve deadline; it emits
/// `Expired`; an OutcomePosted record cannot be expired.
#[test]
fn expire_boundary_and_states() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.real_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    let anyone = e.anyone.insecure_clone();
    e.h.set_time(rec.resolve_deadline);
    e.h.expire(&anyone, &rec.record)
        .expect_res(R::ResolveDeadlineNotPassed, "expire at the deadline");
    e.h.set_time(rec.resolve_deadline + 1);
    let meta = e.h.expire(&anyone, &rec.record).expect_ok("expire");
    let ev: res::Expired = event(&meta);
    assert_eq!(ev.void_reason, res::VOID_REASON_EXPIRED);
    assert_eq!(ev.final_at, rec.resolve_deadline + 1);
    let r = e.h.record(&rec.record);
    assert_eq!(
        (r.state, r.void, r.outcome),
        (res::ResolutionState::Final, true, 0)
    );
    assert!(!r.posted_void, "nothing was posted");

    // OutcomePosted past the resolve deadline: finalize, not expire.
    let posted = e.football_record(Pubkey::new_unique());
    e.h.set_time(posted.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(
        &resolver,
        &posted.record,
        &posted.template.address(),
        posted.outcome(0),
    )
    .expect_ok("post");
    e.h.set_time(posted.resolve_deadline + 1);
    e.h.expire(&anyone, &posted.record)
        .expect_res(R::InvalidState, "expire an OutcomePosted record");
    e.h.finalize(&anyone, &posted.record)
        .ok_or_panic("finalize instead");
}
