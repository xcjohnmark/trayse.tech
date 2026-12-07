//! INV-2. Market rules cannot change once the market is funded.
//!
//! §27: no instruction modifies a registration's template, version,
//! parameter commitment, declared creator, outcome count or timing, or a
//! market's visibility, channel, resolution address or liquidity parameter,
//! after funding.
//!
//! The accept case snapshots those fields ([`record_binding`],
//! [`market_binding`]) right after `fund_market` and compares them after
//! every later instruction of both programs, whether it succeeds or is
//! rejected. The public path (Phase 2.3) and the private, channel, dispute
//! and governance instructions (Phase 4.3) are two tests; together they
//! cover every instruction in both IDLs, which a third test checks.

use std::collections::BTreeSet;

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::error::InstructionError;
use solana_signer::Signer;
use solana_transaction_error::TransactionError;
use trayse_invariants::flows::{
    market_binding, record_binding, Env, MarketRef, MarketSpec, OkOrPanic, WEEK,
};
use trayse_invariants::harness::{TxAssert, TxResult, USDC};
use trayse_invariants::ix::{m, mkt_ix, r, res_ix};
use trayse_invariants::pyth::{PriceUpdate, RECEIVER_ID};
use trayse_invariants::{fixtures, harness, idl, pda};
use trayse_markets as mkt;
use trayse_resolution as res;

/// Snapshot of every binding field of one market and its registration.
struct Binding {
    mr: MarketRef,
    record: Vec<u8>,
    market: Vec<u8>,
}

impl Binding {
    fn take(e: &Env, mr: &MarketRef) -> Self {
        let r = record_binding(&e.h.record(&mr.record));
        let m = market_binding(&e.h.market(mr));
        Binding {
            mr: mr.clone(),
            record: format!("{r:?}").into_bytes(),
            market: format!("{m:?}").into_bytes(),
        }
    }

    /// Byte-identical binding fields after `ix_name`.
    fn check(&self, e: &Env, ix_name: &str, covered: &mut BTreeSet<String>) {
        let now = Binding::take(e, &self.mr);
        assert_eq!(
            now.record, self.record,
            "{ix_name} changed a registration binding field"
        );
        assert_eq!(
            now.market, self.market,
            "{ix_name} changed a market binding field"
        );
        covered.insert(ix_name.to_string());
    }
}

/// Every instruction name in both IDLs, prefixed `res.` / `mkt.`.
fn all_instructions() -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for ix in idl::instruction_fields(idl::RESOLUTION_IDL).into_keys() {
        s.insert(format!("res.{ix}"));
    }
    for ix in idl::instruction_fields(idl::MARKETS_IDL).into_keys() {
        s.insert(format!("mkt.{ix}"));
    }
    s
}

/// Instructions covered by the public-path test (Phase 2.3).
const PUBLIC_PATH: &[&str] = &[
    "res.initialize",
    "res.set_config",
    "res.add_resolver",
    "res.remove_resolver",
    "res.register_template",
    "res.register_integrator",
    "res.register_resolution",
    "res.post_outcome",
    "res.resolve_with_pyth",
    "res.finalize",
    "res.expire",
    "mkt.initialize",
    "mkt.set_config",
    "mkt.set_pause",
    "mkt.register_integrator",
    "mkt.grant_creator",
    "mkt.revoke_creator",
    "mkt.create_market",
    "mkt.fund_market",
    "mkt.cancel_market",
    "mkt.buy",
    "mkt.sell",
    "mkt.settle_market",
    "mkt.redeem",
    "mkt.claim_refund",
    "mkt.withdraw_liquidity",
    "mkt.claim_fees",
];

/// Ignores the result: the invariant here is the snapshot, checked after
/// every attempt whether it succeeds or fails.
fn attempt(_r: TxResult) {}

// ---------------------------------------------------------------- Accept

/// Accept, public path: every instruction a public price market meets,
/// from funding to the last fee claim, plus governance, admin and
/// registration instructions aimed at it, leave the binding fields
/// byte-identical.
#[test]
#[ignore = "phase 2.3"]
fn accept_public_path_instructions_leave_binding_fields_identical() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let snap = Binding::take(&e, &mr);
    let mut cov = BTreeSet::new();
    let anyone = e.anyone.insecure_clone();
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    cov.insert("mkt.create_market".into());
    cov.insert("mkt.fund_market".into());

    // Governance, admin and roles.
    attempt(e.h.init_protocol());
    snap.check(&e, "res.initialize", &mut cov);
    attempt(e.h.init_app());
    snap.check(&e, "mkt.initialize", &mut cov);
    let gov = e.h.governance.insecure_clone();
    let ix = res_ix(
        r::set_config(gov.pubkey(), e.h.treasury),
        res::instruction::SetConfig {
            _params: fixtures::protocol_params(&e.h),
        },
    );
    e.h.send(&[ix], &[&gov]).expect_ok("governance set_config");
    snap.check(&e, "res.set_config", &mut cov);
    let admin = e.h.admin.insecure_clone();
    let ix = mkt_ix(
        m::set_config(admin.pubkey(), e.h.fee_destination),
        mkt::instruction::SetConfig {
            _params: mkt::ConfigParams {
                fee_rate_bps: 300,
                ..fixtures::app_params(&e.h)
            },
        },
    );
    e.h.send(&[ix], &[&admin]).expect_ok("admin set_config");
    snap.check(&e, "mkt.set_config", &mut cov);
    e.h.set_pause(true).expect_ok("pause");
    e.h.set_pause(false).expect_ok("unpause");
    snap.check(&e, "mkt.set_pause", &mut cov);
    let other = e.h.funded();
    e.h.add_resolver(&other.pubkey()).expect_ok("add resolver");
    snap.check(&e, "res.add_resolver", &mut cov);
    e.h.remove_resolver(&other.pubkey())
        .expect_ok("remove resolver");
    snap.check(&e, "res.remove_resolver", &mut cov);
    e.h.register_template(&fixtures::crypto_gte().with_version(7))
        .expect_ok("register template v7");
    snap.check(&e, "res.register_template", &mut cov);
    attempt(e.h.register_app_integrator());
    snap.check(&e, "mkt.register_integrator", &mut cov);
    e.h.grant_creator(&other.pubkey()).expect_ok("grant");
    snap.check(&e, "mkt.grant_creator", &mut cov);
    e.h.revoke_creator(&creator.pubkey())
        .expect_ok("revoke the market's creator");
    snap.check(&e, "mkt.revoke_creator", &mut cov);

    // A direct integrator registers its own record, under the same market
    // reference bytes: a different record.
    let integ = e.h.funded();
    e.h.register_integrator(&integ)
        .expect_ok("register integrator");
    snap.check(&e, "res.register_integrator", &mut cov);
    let (_, mut rec) = e.record_spec(&fixtures::crypto_gte(), creator.pubkey(), cutoff, 2);
    rec.integrator_authority = integ.pubkey();
    rec.integrator = pda::integrator(&integ.pubkey());
    rec.market_ref = mr.market.to_bytes();
    rec.record = pda::resolution(&rec.integrator, &rec.market_ref);
    e.h.register_resolution(&integ, &rec, false)
        .expect_ok("another integrator's record");
    snap.check(&e, "res.register_resolution", &mut cov);

    // Trading, and cancelling with shares outstanding.
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 50 * USDC, 0).expect_ok("buy");
    snap.check(&e, "mkt.buy", &mut cov);
    let shares = e.h.position(&mr, &t.pubkey()).unwrap().shares[0];
    e.h.sell(&t, &ta, &mr, 0, shares / 2, 0).expect_ok("sell");
    snap.check(&e, "mkt.sell", &mut cov);
    attempt(e.h.cancel_market(&creator, &cta, &mr, true));
    snap.check(&e, "mkt.cancel_market", &mut cov);
    attempt(e.h.claim_refund(&t, &ta, &mr));
    snap.check(&e, "mkt.claim_refund", &mut cov);

    // Resolution: a resolver tries post_outcome (on-chain verified
    // template), then the Pyth path, finalize, expire attempt.
    e.h.set_time(mr.earliest_resolution + 60);
    let resolver = e.resolver.insecure_clone();
    attempt(e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(1)));
    snap.check(&e, "res.post_outcome", &mut cov);
    let record = e.h.record(&mr.record);
    let update = PriceUpdate::first_at_or_after(
        record.price.feed_id,
        record.price.strike_price + 1,
        record.price.strike_expo,
        record.earliest_resolution,
    );
    let pu = e.h.write_price_update(&update, RECEIVER_ID);
    attempt(e.h.resolve_with_pyth(&anyone, &mr.record, &mr.template.address(), &pu));
    snap.check(&e, "res.resolve_with_pyth", &mut cov);
    e.h.warp(mr.template.dispute_window + 1);
    attempt(e.h.finalize(&anyone, &mr.record));
    snap.check(&e, "res.finalize", &mut cov);
    attempt(e.h.expire(&anyone, &mr.record));
    snap.check(&e, "res.expire", &mut cov);

    // Settlement and claims.
    attempt(e.h.settle_market(&anyone, &mr));
    snap.check(&e, "mkt.settle_market", &mut cov);
    attempt(e.h.redeem(&t, &ta, &mr));
    snap.check(&e, "mkt.redeem", &mut cov);
    attempt(e.h.withdraw_liquidity(&creator, &cta, &mr));
    snap.check(&e, "mkt.withdraw_liquidity", &mut cov);
    attempt(e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta));
    let dest = e.h.fee_destination;
    attempt(e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest));
    snap.check(&e, "mkt.claim_fees", &mut cov);

    let want: BTreeSet<String> = PUBLIC_PATH.iter().map(|s| s.to_string()).collect();
    assert_eq!(cov, want);
}

/// Accept, the rest: channels, approvals, a private market, disputes,
/// template status, cancellations of another record, and bond settlement.
#[test]
#[ignore = "phase 4.3"]
fn accept_private_dispute_and_governance_instructions_leave_binding_fields_identical() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let anyone = e.anyone.insecure_clone();
    let mut cov: BTreeSet<String> = PUBLIC_PATH.iter().map(|s| s.to_string()).collect();

    let channel = e.h.create_channel(&creator).ok_or_panic("create channel");
    let member = e.h.funded();
    e.h.approve_member(&creator, &channel, &member.pubkey())
        .expect_ok("approve member");
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(
        &MarketSpec::crypto_private(cutoff, Some(channel)),
        100 * USDC,
    );
    let snap = Binding::take(&e, &mr);
    cov.insert("mkt.create_channel".into());
    cov.insert("mkt.approve_member".into());

    let leaver = e.h.funded();
    e.h.approve_member(&creator, &channel, &leaver.pubkey())
        .expect_ok("approve second member");
    snap.check(&e, "mkt.approve_member", &mut cov);
    e.h.leave_channel(&leaver, &channel)
        .expect_ok("leave channel");
    snap.check(&e, "mkt.leave_channel", &mut cov);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.approve_trader(&creator, &mr, &t.pubkey())
        .expect_ok("approve trader");
    snap.check(&e, "mkt.approve_trader", &mut cov);
    e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0)
        .expect_ok("approved trader buys");
    let mta = e.h.token_account(&member.pubkey(), 1_000 * USDC);
    e.h.buy(&member, &mta, &mr, 1, 20 * USDC, 0)
        .expect_ok("member buys");
    e.h.revoke_trader(&creator, &mr, &t.pubkey())
        .expect_ok("revoke trader");
    snap.check(&e, "mkt.revoke_trader", &mut cov);
    e.h.remove_member(&creator, &channel, &member.pubkey())
        .expect_ok("remove member");
    snap.check(&e, "mkt.remove_member", &mut cov);

    // Template status and a cancellable record of another market.
    let t2 = fixtures::crypto_gte().with_version(8);
    e.h.register_template(&t2).expect_ok("register v8");
    e.h.set_template_status(&t2, res::TemplateStatus::Deprecated)
        .expect_ok("deprecate v8");
    snap.check(&e, "res.set_template_status", &mut cov);
    let other =
        e.h.create_market(&creator, &MarketSpec::crypto_public(cutoff + 5))
            .ok_or_panic("other market");
    e.h.cancel_market(&creator, &cta, &other, false)
        .expect_ok("cancel the other market");
    snap.check(&e, "res.cancel_resolution", &mut cov);

    // Resolve, dispute, review, rule, settle bond.
    e.h.set_time(mr.earliest_resolution + 60);
    let record = e.h.record(&mr.record);
    let update = PriceUpdate::first_at_or_after(
        record.price.feed_id,
        record.price.strike_price,
        record.price.strike_expo,
        record.earliest_resolution,
    );
    let pu = e.h.write_price_update(&update, RECEIVER_ID);
    e.h.resolve_with_pyth(&anyone, &mr.record, &mr.template.address(), &pu)
        .expect_ok("pyth");
    let disputer = e.h.funded();
    let bond = fixtures::protocol_params(&e.h).dispute_bond_amount;
    let dta = e.h.token_account(&disputer.pubkey(), bond);
    e.h.dispute(&disputer, &mr.record, &dta, 1)
        .expect_ok("dispute");
    snap.check(&e, "res.dispute", &mut cov);
    attempt(e.h.open_review(&mr.record));
    snap.check(&e, "res.open_review", &mut cov);
    e.h.rule_dispute(&mr.record, &mr.template.address(), res::RulingArg::Confirm)
        .expect_ok("rule");
    snap.check(&e, "res.rule_dispute", &mut cov);
    e.h.settle_bond(&anyone, &mr.record, &disputer.pubkey(), &dta)
        .expect_ok("settle bond");
    snap.check(&e, "res.settle_bond", &mut cov);
    e.h.settle_market(&anyone, &mr).expect_ok("settle");
    snap.check(&e, "mkt.settle_market", &mut cov);

    assert_eq!(
        cov,
        all_instructions(),
        "every instruction of both programs is covered"
    );
}

/// The two accept tests together name every instruction of both IDLs
/// (passes today: a check of the test lists against the interface).
#[test]
fn accept_tests_cover_every_instruction_of_both_programs() {
    let mut named: BTreeSet<String> = PUBLIC_PATH.iter().map(|s| s.to_string()).collect();
    for extra in [
        "mkt.create_channel",
        "mkt.approve_member",
        "mkt.leave_channel",
        "mkt.approve_trader",
        "mkt.revoke_trader",
        "mkt.remove_member",
        "res.set_template_status",
        "res.cancel_resolution",
        "res.dispute",
        "res.open_review",
        "res.rule_dispute",
        "res.settle_bond",
    ] {
        named.insert(extra.into());
    }
    assert_eq!(named, all_instructions());
}

// ---------------------------------------------------------------- Negative

/// Negative: a second `register_resolution` for the same integrator and
/// market reference is rejected (the record's address is taken: the
/// System Program refuses to create it again inside Anchor's `init`).
#[test]
#[ignore = "phase 2.1"]
fn negative_second_register_resolution_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let (integ, rec) = e.record_spec(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff, 2);
    e.register_record(&integ, &rec)
        .ok_or_panic("first registration");
    let before = e.h.data(&rec.record);
    // Same reference, different binding values: still rejected.
    let mut changed = rec.clone();
    changed.trading_cutoff += 60;
    changed.earliest_resolution += 60;
    changed.resolve_deadline += 60;
    changed.declared_creator = Pubkey::new_unique();
    for again in [&rec, &changed] {
        assert_already_in_use(e.h.register_resolution(&integ, again, false));
    }
    assert_eq!(e.h.data(&rec.record), before);
}

/// The same, on a seeded record: Anchor's `init` runs before the handler,
/// so this passes today.
#[test]
fn negative_second_register_resolution_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let cutoff = e.h.now() + WEEK;
    let (integ, rec) = e.record_spec(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff, 2);
    e.h.seed_integrator(&integ.pubkey());
    let now = e.h.now();
    e.h.seed_resolution(&fixtures::registered_record(
        rec.integrator,
        rec.market_ref,
        &rec.template,
        rec.declared_creator,
        2,
        cutoff,
        rec.price,
        now,
        false,
    ));
    let before = e.h.data(&rec.record);
    assert_already_in_use(e.h.register_resolution(&integ, &rec, false));
    assert_eq!(e.h.data(&rec.record), before);
}

/// The System Program's `AccountAlreadyInUse` (custom error 0) from the
/// `init` CPI, at instruction 0.
fn assert_already_in_use(r: TxResult) {
    match r {
        Ok(_) => panic!("second registration succeeded"),
        Err(f) => {
            assert_eq!(
                *f.error(),
                TransactionError::InstructionError(0, InstructionError::Custom(0)),
                "logs:\n{}",
                f.logs()
            );
            assert!(f.logs().contains("already in use"), "logs:\n{}", f.logs());
        }
    }
}

/// Negative: no instruction exists that accepts new values for these
/// fields. From the IDLs: the registration's binding fields are arguments
/// only of `register_resolution` (which creates the record) and
/// `create_market` (which creates the market and, by CPI, the record);
/// `register_template` uses a template id and version to create a
/// template, and `post_outcome` takes them only to compare (INV-10).
/// Visibility is an argument only of `create_market`; channel, resolution
/// address and liquidity are no instruction's argument (accounts and
/// `fund_market`'s one-time derivation).
#[test]
fn negative_no_instruction_accepts_new_binding_values() {
    let reg_fields = [
        "template",
        "template_id",
        "template_version",
        "parameter_commitment",
        "declared_creator",
        "outcome_count",
        "trading_cutoff",
        "earliest_resolution",
        "resolve_deadline",
        "market_ref",
    ];
    let res_ix: BTreeSet<String> = idl::instructions_accepting(idl::RESOLUTION_IDL, &reg_fields);
    let want: BTreeSet<String> = ["register_resolution", "register_template", "post_outcome"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(res_ix, want);
    let mkt_reg: BTreeSet<String> = idl::instructions_accepting(idl::MARKETS_IDL, &reg_fields);
    assert_eq!(mkt_reg, BTreeSet::from(["create_market".to_string()]));

    let market_fields = ["visibility", "channel", "resolution", "b", "liquidity"];
    assert_eq!(
        idl::instructions_accepting(idl::MARKETS_IDL, &market_fields),
        BTreeSet::from(["create_market".to_string()])
    );
    assert!(idl::instructions_accepting(idl::RESOLUTION_IDL, &market_fields).is_empty());
}

// ---------------------------------------------------------------- Adversarial

/// The `create_market` instruction for the creator's next market, but with
/// `resolution` set to another market's registration.
fn create_pointing_at(
    e: &Env,
    first: &MarketRef,
) -> anchor_lang::solana_program::instruction::Instruction {
    let spec = MarketSpec::crypto_public(e.h.now() + WEEK);
    let (n, _) = e.h.creator_counts(&e.creator.pubkey());
    let accounts = mkt::accounts::CreateMarket {
        resolution: first.record,
        ..m::create_market(e.creator.pubkey(), n, None, spec.template.address(), None)
    };
    mkt_ix(
        accounts,
        mkt::instruction::CreateMarket {
            _args: spec.create_args(9),
        },
    )
}

/// Adversarial: a creator attempts to create a second market pointing at
/// the first market's registration: rejected, because the registration's
/// address derives from the new market.
#[test]
#[ignore = "phase 2.3"]
fn adversarial_second_market_pointing_at_first_registration_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let first = e.open_market_or_panic(&MarketSpec::crypto_public(e.h.now() + WEEK), 100 * USDC);
    let before = e.h.data(&first.record);
    let ix = create_pointing_at(&e, &first);
    let creator = e.creator.insecure_clone();
    e.h.send(&[ix], &[&creator]).expect_anchor(
        Anchor::ConstraintSeeds,
        "second market on first registration",
    );
    assert_eq!(e.h.data(&first.record), before);
}

#[test]
fn adversarial_second_market_pointing_at_first_registration_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let creator_key = e.creator.pubkey();
    let first = e.seed_market(
        &creator_key,
        &MarketSpec::crypto_public(e.h.now() + WEEK),
        Some(100 * USDC),
    );
    let before = e.h.data(&first.record);
    let ix = create_pointing_at(&e, &first);
    let creator = e.creator.insecure_clone();
    e.h.send(&[ix], &[&creator]).expect_anchor(
        Anchor::ConstraintSeeds,
        "second market on first registration",
    );
    assert_eq!(e.h.data(&first.record), before);
    let (n, _) = e.h.creator_counts(&creator_key);
    assert!(
        !e.h.exists(&pda::market(&creator_key, n)),
        "no second market"
    );
}
