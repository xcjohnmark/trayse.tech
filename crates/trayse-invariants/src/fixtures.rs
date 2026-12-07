//! Fixture values: the real templates, configuration, and `seed_*` helpers
//! that write accounts exactly as the handler contracts in the program
//! sources say the handlers will (`layout_version = 1`, stored bumps, ...).
//!
//! Seeded fixtures let account-constraint checks run today, while every
//! handler is a stub. They are also how adversarial tests build states no
//! valid instruction sequence can reach (look-alike accounts, overflowing
//! share counts).

use anchor_lang::prelude::Pubkey;
use anchor_lang::Space;
use serde_json::Value;
use trayse_markets as mkt;
use trayse_resolution as res;

use crate::harness::{Harness, TOKEN_PROGRAM_ID, USDC};
use crate::pda;

// ===========================================================================
// Templates (from `templates/`)
// ===========================================================================

const HASHES_JSON: &str = include_str!("../../../templates/hashes.json");
const CRYPTO_GTE_JSON: &str = include_str!("../../../templates/crypto.price_at_time.gte/1.json");
const CRYPTO_LT_JSON: &str = include_str!("../../../templates/crypto.price_at_time.lt/1.json");
const FOOTBALL_RESULT_JSON: &str =
    include_str!("../../../templates/football.match_result.ft/1.json");

/// Everything `register_template` needs, plus the timing rule the tests use
/// to build consistent registrations.
#[derive(Clone, Debug)]
pub struct TemplateFixture {
    /// The `id@version` key in `templates/hashes.json` (or a test-only name).
    pub name: String,
    pub id: [u8; res::TEMPLATE_ID_LEN],
    pub version: u16,
    pub category: [u8; 32],
    pub market_type: [u8; 32],
    pub min_outcomes: u8,
    pub max_outcomes: u8,
    pub spec_hash: [u8; 32],
    pub spec_uri: [u8; 128],
    pub resolver_mode: res::ResolverMode,
    pub registration_mode: res::RegistrationMode,
    pub tier: res::Tier,
    pub dispute_window: i64,
    pub void_reason_count: u8,
    pub price_rule: res::PriceRule,
    pub feeds: Vec<[u8; 32]>,
    /// Seconds from the trading cut-off to the earliest resolution time.
    pub earliest_after_cutoff: i64,
    /// Seconds from the trading cut-off to the resolve deadline.
    pub deadline_after_cutoff: i64,
}

impl TemplateFixture {
    /// The Template PDA of this version.
    pub fn address(&self) -> Pubkey {
        pda::template(&self.id, self.version)
    }

    /// `register_template` arguments.
    pub fn args(&self) -> res::RegisterTemplateArgs {
        res::RegisterTemplateArgs {
            template_id: self.id,
            template_version: self.version,
            category: self.category,
            market_type: self.market_type,
            min_outcomes: self.min_outcomes,
            max_outcomes: self.max_outcomes,
            spec_hash: self.spec_hash,
            spec_uri: self.spec_uri,
            resolver_mode: self.resolver_mode,
            registration_mode: self.registration_mode,
            tier: self.tier,
            dispute_window: self.dispute_window,
            void_reason_count: self.void_reason_count,
            price_rule: self.price_rule,
            feed_allowlist: self.feeds.clone(),
        }
    }

    /// The `Template` account `register_template` should write.
    pub fn account(&self, status: res::TemplateStatus, registered_at: i64) -> res::Template {
        let mut feed_allowlist = [[0u8; 32]; res::MAX_TEMPLATE_FEEDS];
        for (slot, feed) in feed_allowlist.iter_mut().zip(&self.feeds) {
            *slot = *feed;
        }
        res::Template {
            layout_version: res::LAYOUT_VERSION,
            bump: pda::template_bump(&self.id, self.version),
            template_id: self.id,
            template_version: self.version,
            category: self.category,
            market_type: self.market_type,
            min_outcomes: self.min_outcomes,
            max_outcomes: self.max_outcomes,
            spec_hash: self.spec_hash,
            spec_uri: self.spec_uri,
            resolver_mode: self.resolver_mode,
            registration_mode: self.registration_mode,
            tier: self.tier,
            status,
            dispute_window: self.dispute_window,
            void_reason_count: self.void_reason_count,
            price_rule: self.price_rule,
            feed_count: self.feeds.len() as u8,
            feed_allowlist,
            registered_at,
            status_changed_at: if status == res::TemplateStatus::Active {
                0
            } else {
                registered_at
            },
        }
    }

    /// The same template under another version number (a different,
    /// independently registered version; the content is reused only as a
    /// fixture).
    pub fn with_version(&self, version: u16) -> Self {
        let mut t = self.clone();
        t.version = version;
        t.name = format!("{}@{} (test copy)", ascii(&self.id), version);
        t
    }
}

/// Zero-padded ASCII field.
pub fn padded<const N: usize>(s: &str) -> [u8; N] {
    assert!(s.is_ascii() && s.len() <= N, "field too long: {s}");
    let mut out = [0u8; N];
    out[..s.len()].copy_from_slice(s.as_bytes());
    out
}

/// The text of a zero-padded ASCII field.
pub fn ascii(field: &[u8]) -> String {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
}

pub fn hex32(s: &str) -> [u8; 32] {
    assert_eq!(s.len(), 64, "expected 32-byte hex: {s}");
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex");
    }
    out
}

fn spec_hash(key: &str) -> [u8; 32] {
    let v: Value = serde_json::from_str(HASHES_JSON).expect("templates/hashes.json");
    let h = v["templates"][key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} not in templates/hashes.json"));
    hex32(h)
}

/// Builds a fixture from a template specification file. Fields come from
/// the specification itself; the spec hash from `templates/hashes.json`.
fn from_spec(
    json: &str,
    earliest_after_cutoff: i64,
    deadline_after_cutoff: i64,
) -> TemplateFixture {
    let v: Value = serde_json::from_str(json).expect("template json");
    let id = v["template_id"].as_str().unwrap();
    let version = v["version"].as_u64().unwrap() as u16;
    let name = format!("{id}@{version}");
    let outcomes = v["outcomes"].as_array().unwrap().len() as u8;
    let behaviour = &v["resolver_behaviour"];
    let resolver_mode = match behaviour["mode"].as_str().unwrap() {
        "on_chain_verified" => res::ResolverMode::OnChainVerified,
        "automatic_with_escalation" => res::ResolverMode::AutomaticWithEscalation,
        "manual" => res::ResolverMode::Manual,
        other => panic!("unknown resolver mode {other}"),
    };
    let registration_mode = match behaviour["registration"].as_str().unwrap() {
        "permissionless" => res::RegistrationMode::Permissionless,
        "registrar_approval" => res::RegistrationMode::Approval,
        other => panic!("unknown registration mode {other}"),
    };
    let tier = match v["tier"].as_u64().unwrap() {
        0 => res::Tier::OnChainVerifiable,
        1 => res::Tier::OfficialSource,
        2 => res::Tier::DocumentaryEvidence,
        _ => res::Tier::NamedJudge,
    };
    let price_rule = match v["resolution_criteria"]["evaluation"]["comparison"].as_str() {
        Some("gte") => res::PriceRule::AtOrAbove,
        Some("lt") => res::PriceRule::Below,
        _ => res::PriceRule::None,
    };
    let feeds = v["data_sources"]["primary"]["feed_allowlist"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|f| hex32(f["feed_id"].as_str().unwrap()))
                .collect()
        })
        .unwrap_or_default();
    let void_reason_count = v["invalidation"]["reasons"].as_array().unwrap().len() as u8;
    let dispute_window = v["disputes"]["window_hours"].as_i64().unwrap() * 3600;
    TemplateFixture {
        spec_hash: spec_hash(&name),
        spec_uri: padded(&format!("templates/{id}/{version}.json")),
        name,
        id: padded(id),
        version,
        category: padded(v["category"].as_str().unwrap()),
        market_type: padded(v["market_type"].as_str().unwrap()),
        min_outcomes: outcomes,
        max_outcomes: outcomes,
        resolver_mode,
        registration_mode,
        tier,
        dispute_window,
        void_reason_count,
        price_rule,
        feeds,
        earliest_after_cutoff,
        deadline_after_cutoff,
    }
}

/// `crypto.price_at_time.gte@1`: tier 0, on-chain verified (Pyth),
/// permissionless, 2 outcomes, 3 allowlisted feeds, 2 void reasons.
/// Timing (its `timing` block): cut-off = earliest resolution = expiry;
/// deadline = expiry + 24 h.
pub fn crypto_gte() -> TemplateFixture {
    from_spec(CRYPTO_GTE_JSON, 0, 24 * 3600)
}

/// A second version of `crypto.price_at_time.gte`, registered by every
/// environment so INV-10 can name "another version of the same template".
/// **Test-only:** the repository has only version 1; this copy reuses its
/// content under version 2.
pub fn crypto_gte_v2() -> TemplateFixture {
    crypto_gte().with_version(2)
}

/// `crypto.price_at_time.lt@1`.
pub fn crypto_lt() -> TemplateFixture {
    from_spec(CRYPTO_LT_JSON, 0, 24 * 3600)
}

/// `football.match_result.ft@1`: tier 1, automatic with escalation,
/// registrar approval, 3 outcomes, 7 void reasons. Timing: cut-off =
/// kick-off; earliest = kick-off + 110 min; deadline = kick-off + 7 days.
pub fn football_result() -> TemplateFixture {
    from_spec(FOOTBALL_RESULT_JSON, 110 * 60, 7 * 24 * 3600)
}

/// **Test-only** template `test.multi_outcome@1` (not one of the real
/// templates): manual, registrar approval, 2 to 8 outcomes, 2 void reasons.
/// It exists because the real templates have 2 or 3 outcomes and INV-1
/// tests the maximum outcome count (8).
pub fn test_multi_outcome() -> TemplateFixture {
    TemplateFixture {
        name: "test.multi_outcome@1".into(),
        id: padded("test.multi_outcome"),
        version: 1,
        category: padded("test/multi"),
        market_type: padded("categorical"),
        min_outcomes: res::MIN_OUTCOMES,
        max_outcomes: res::MAX_OUTCOMES,
        spec_hash: trayse_commit::sha256(b"trayse invariant suite: test.multi_outcome@1"),
        spec_uri: padded("test://test.multi_outcome/1"),
        resolver_mode: res::ResolverMode::Manual,
        registration_mode: res::RegistrationMode::Approval,
        tier: res::Tier::DocumentaryEvidence,
        dispute_window: 24 * 3600,
        void_reason_count: 2,
        price_rule: res::PriceRule::None,
        feeds: vec![],
        earliest_after_cutoff: 3600,
        deadline_after_cutoff: 7 * 24 * 3600,
    }
}

/// The BTC/USD feed of the crypto templates' allowlist.
pub fn btc_feed() -> [u8; 32] {
    crypto_gte().feeds[0]
}

/// A feed id that is on no allowlist.
pub fn unlisted_feed() -> [u8; 32] {
    trayse_commit::sha256(b"not an allowlisted pyth feed")
}

// ===========================================================================
// Configuration
// ===========================================================================

/// Resolution program configuration (values are test placeholders; O4 and
/// R20 are not set by the spec).
pub fn protocol_params(h: &Harness) -> res::ConfigParams {
    use solana_signer::Signer;
    res::ConfigParams {
        governance: h.governance.pubkey(),
        registrar: h.registrar.pubkey(),
        arbiter: h.arbiter.pubkey(),
        default_dispute_window: 24 * 3600,
        max_ruling_period: 7 * 24 * 3600,
        dispute_bond_amount: 50 * USDC,
        integrator_registration_open: true,
    }
}

/// Markets configuration (test placeholders; O2, O3 and the price band are
/// not set by the spec). Fee 1%, creator share 50%, minimum funding 10 USDC,
/// minimum trade 0.01 USDC, band 1%..99%.
pub fn app_params(h: &Harness) -> mkt::ConfigParams {
    use solana_signer::Signer;
    mkt::ConfigParams {
        admin: h.admin.pubkey(),
        creator_admin: h.creator_admin.pubkey(),
        fee_rate_bps: 100,
        creator_fee_share_bps: 5_000,
        min_funding: 10 * USDC,
        min_trade: 10_000,
        price_min_ppm: mkt::DEFAULT_PRICE_MIN_PPM,
        price_max_ppm: mkt::DEFAULT_PRICE_MAX_PPM,
    }
}

// ===========================================================================
// Seeding: Resolution program accounts
// ===========================================================================

/// Space of an Anchor account type.
pub fn space<T: Space>() -> usize {
    8 + T::INIT_SPACE
}

impl Harness {
    /// `ProtocolConfig` and the bond vault as `initialize` writes them.
    pub fn seed_protocol_config(&mut self, params: &res::ConfigParams) {
        let config = res::ProtocolConfig {
            layout_version: res::LAYOUT_VERSION,
            bump: pda::bump(&[res::CONFIG_SEED], &res::ID),
            bond_vault_bump: pda::bump(&[res::BOND_VAULT_SEED], &res::ID),
            governance: params.governance,
            registrar: params.registrar,
            arbiter: params.arbiter,
            bond_mint: self.mint,
            treasury: self.treasury,
            default_dispute_window: params.default_dispute_window,
            max_ruling_period: params.max_ruling_period,
            dispute_bond_amount: params.dispute_bond_amount,
            integrator_registration_open: params.integrator_registration_open,
        };
        self.seed_account(
            pda::res_config(),
            res::ID,
            &config,
            space::<res::ProtocolConfig>(),
        );
        let mint = self.mint;
        let config_pda = pda::res_config();
        self.write_token_account(pda::bond_vault(), mint, &config_pda, 0);
    }

    pub fn seed_resolver(&mut self, authority: &Pubkey, status: res::ResolverStatus) {
        let now = self.now();
        let r = res::Resolver {
            layout_version: res::LAYOUT_VERSION,
            bump: pda::bump(&[res::RESOLVER_SEED, authority.as_ref()], &res::ID),
            authority: *authority,
            status,
            added_at: now,
            removed_at: if status == res::ResolverStatus::Removed {
                now
            } else {
                0
            },
        };
        self.seed_account(
            pda::resolver(authority),
            res::ID,
            &r,
            space::<res::Resolver>(),
        );
    }

    pub fn seed_template(&mut self, t: &TemplateFixture, status: res::TemplateStatus) {
        let now = self.now();
        let account = t.account(status, now);
        self.seed_account(t.address(), res::ID, &account, space::<res::Template>());
    }

    pub fn seed_integrator(&mut self, authority: &Pubkey) {
        let i = res::Integrator {
            layout_version: res::LAYOUT_VERSION,
            bump: pda::bump(&[res::INTEGRATOR_SEED, authority.as_ref()], &res::ID),
            authority: *authority,
            status: res::IntegratorStatus::Active,
            registered_at: self.now(),
        };
        self.seed_account(
            pda::integrator(authority),
            res::ID,
            &i,
            space::<res::Integrator>(),
        );
    }

    /// A `Dispute` as `dispute` writes it (state Open).
    pub fn seed_dispute(
        &mut self,
        resolution: &Pubkey,
        disputer: &Pubkey,
        bond_amount: u64,
    ) -> Pubkey {
        let address = pda::dispute(resolution, disputer);
        let d = res::Dispute {
            layout_version: res::LAYOUT_VERSION,
            bump: pda::bump(
                &[res::DISPUTE_SEED, resolution.as_ref(), disputer.as_ref()],
                &res::ID,
            ),
            resolution: *resolution,
            disputer: *disputer,
            bond_amount,
            evidence_hash: trayse_commit::sha256(b"dispute evidence"),
            filed_at: self.now(),
            state: res::DisputeState::Open,
            settled_at: 0,
        };
        self.seed_account(address, res::ID, &d, space::<res::Dispute>());
        address
    }

    /// Writes a Resolution record at its PDA.
    pub fn seed_resolution(&mut self, record: &res::Resolution) {
        let address = pda::resolution(&record.integrator, &record.market_ref);
        self.seed_account(address, res::ID, record, space::<res::Resolution>());
    }
}

/// A Resolution record in state Registered, as `register_resolution` writes
/// it.
#[allow(clippy::too_many_arguments)]
pub fn registered_record(
    integrator: Pubkey,
    market_ref: [u8; 32],
    template: &TemplateFixture,
    declared_creator: Pubkey,
    outcome_count: u8,
    trading_cutoff: i64,
    price: res::PriceParams,
    registered_at: i64,
    restricted: bool,
) -> res::Resolution {
    res::Resolution {
        layout_version: res::LAYOUT_VERSION,
        bump: pda::bump(
            &[res::RESOLUTION_SEED, integrator.as_ref(), &market_ref],
            &res::ID,
        ),
        integrator,
        market_ref,
        template: template.address(),
        template_id: template.id,
        template_version: template.version,
        parameter_commitment: trayse_commit::sha256(&market_ref),
        declared_creator,
        outcome_count,
        trading_cutoff,
        earliest_resolution: trading_cutoff + template.earliest_after_cutoff,
        resolve_deadline: trading_cutoff + template.deadline_after_cutoff,
        restricted,
        price,
        registered_at,
        state: res::ResolutionState::Registered,
        posted_outcome: 0,
        posted_void: false,
        posted_void_reason: 0,
        evidence_hash: [0; 32],
        posted_by: Pubkey::default(),
        posted_at: 0,
        dispute_deadline: 0,
        disputed_at: 0,
        dispute_count: 0,
        arbiter_review: false,
        ruling: res::RulingKind::None,
        ruling_reasons_hash: [0; 32],
        outcome: 0,
        void: false,
        void_reason: 0,
        final_at: 0,
    }
}

// ===========================================================================
// Seeding: Markets program accounts
// ===========================================================================

impl Harness {
    /// `AppConfig` as `initialize` writes it.
    pub fn seed_app_config(&mut self, params: &mkt::ConfigParams, paused: bool) {
        let config = mkt::AppConfig {
            layout_version: mkt::LAYOUT_VERSION,
            bump: pda::bump(&[mkt::APP_CONFIG_SEED], &mkt::ID),
            integrator_authority_bump: pda::bump(&[mkt::INTEGRATOR_AUTHORITY_SEED], &mkt::ID),
            admin: params.admin,
            creator_admin: params.creator_admin,
            collateral_mint: self.mint,
            resolution_program: res::ID,
            integrator: pda::app_integrator(),
            fee_destination: self.fee_destination,
            fee_rate_bps: params.fee_rate_bps,
            creator_fee_share_bps: params.creator_fee_share_bps,
            min_funding: params.min_funding,
            min_trade: params.min_trade,
            price_min_ppm: params.price_min_ppm,
            price_max_ppm: params.price_max_ppm,
            paused,
        };
        self.seed_account(
            pda::app_config(),
            mkt::ID,
            &config,
            space::<mkt::AppConfig>(),
        );
    }

    pub fn seed_creator(
        &mut self,
        wallet: &Pubkey,
        status: mkt::CreatorStatus,
        market_count: u64,
        channel_count: u64,
    ) {
        let now = self.now();
        let c = mkt::Creator {
            layout_version: mkt::LAYOUT_VERSION,
            bump: pda::bump(&[mkt::CREATOR_SEED, wallet.as_ref()], &mkt::ID),
            wallet: *wallet,
            status,
            bond_amount: 0,
            market_count,
            channel_count,
            granted_at: now,
            revoked_at: if status == mkt::CreatorStatus::Revoked {
                now
            } else {
                0
            },
        };
        self.seed_account(pda::creator(wallet), mkt::ID, &c, space::<mkt::Creator>());
    }

    pub fn seed_channel(&mut self, creator: &Pubkey, number: u64, member_count: u32) -> Pubkey {
        let address = pda::channel(creator, number);
        let now = self.now();
        let c = mkt::Channel {
            layout_version: mkt::LAYOUT_VERSION,
            bump: pda::bump(
                &[mkt::CHANNEL_SEED, creator.as_ref(), &number.to_le_bytes()],
                &mkt::ID,
            ),
            creator: *creator,
            channel_number: number,
            status: mkt::ChannelStatus::Active,
            member_count,
            created_at: now,
            updated_at: now,
        };
        self.seed_account(address, mkt::ID, &c, space::<mkt::Channel>());
        address
    }

    pub fn seed_member(
        &mut self,
        channel: &Pubkey,
        wallet: &Pubkey,
        status: mkt::MemberStatus,
    ) -> Pubkey {
        let address = pda::channel_member(channel, wallet);
        let m = mkt::ChannelMember {
            layout_version: mkt::LAYOUT_VERSION,
            bump: pda::bump(
                &[mkt::CHANNEL_MEMBER_SEED, channel.as_ref(), wallet.as_ref()],
                &mkt::ID,
            ),
            channel: *channel,
            wallet: *wallet,
            status,
            updated_at: self.now(),
        };
        self.seed_account(address, mkt::ID, &m, space::<mkt::ChannelMember>());
        address
    }

    pub fn seed_access(
        &mut self,
        market: &Pubkey,
        wallet: &Pubkey,
        status: mkt::AccessStatus,
    ) -> Pubkey {
        let address = pda::market_access(market, wallet);
        let a = mkt::MarketAccess {
            layout_version: mkt::LAYOUT_VERSION,
            bump: pda::bump(
                &[mkt::MARKET_ACCESS_SEED, market.as_ref(), wallet.as_ref()],
                &mkt::ID,
            ),
            market: *market,
            wallet: *wallet,
            status,
            updated_at: self.now(),
        };
        self.seed_account(address, mkt::ID, &a, space::<mkt::MarketAccess>());
        address
    }

    /// Writes a Market at its PDA.
    pub fn seed_market(&mut self, m: &mkt::Market) -> Pubkey {
        let address = pda::market(&m.creator, m.market_number);
        self.seed_account(address, mkt::ID, m, space::<mkt::Market>());
        address
    }

    /// Writes the market's vault (authority: the Market PDA) holding `amount`.
    pub fn seed_vault(&mut self, market: &Pubkey, amount: u64) -> Pubkey {
        let vault = pda::vault(market);
        let mint = self.mint;
        self.write_token_account(vault, mint, market, amount);
        vault
    }

    pub fn seed_position(&mut self, p: &mkt::Position) -> Pubkey {
        let address = pda::position(&p.market, &p.owner);
        self.seed_account(address, mkt::ID, p, space::<mkt::Position>());
        address
    }
}

/// A Market as `create_market` writes it (phase Unfunded), using the
/// configuration snapshot of [`app_params`].
#[allow(clippy::too_many_arguments)]
pub fn unfunded_market(
    params: &mkt::ConfigParams,
    creator: Pubkey,
    market_number: u64,
    visibility: mkt::Visibility,
    channel: Pubkey,
    outcome_count: u8,
    trading_cutoff: i64,
    created_at: i64,
) -> mkt::Market {
    let market = pda::market(&creator, market_number);
    mkt::Market {
        layout_version: mkt::LAYOUT_VERSION,
        bump: pda::bump(
            &[
                mkt::MARKET_SEED,
                creator.as_ref(),
                &market_number.to_le_bytes(),
            ],
            &mkt::ID,
        ),
        vault_bump: 0,
        creator,
        market_number,
        visibility,
        channel,
        resolution: pda::market_resolution(&market),
        question_commitment: trayse_commit::question_text_commitment("seeded market", &[7; 32]),
        rule_commitment: [0; 32],
        outcome_count,
        trading_cutoff,
        fee_rate_bps: params.fee_rate_bps,
        creator_fee_share_bps: params.creator_fee_share_bps,
        price_min_ppm: params.price_min_ppm,
        price_max_ppm: params.price_max_ppm,
        phase: mkt::MarketPhase::Unfunded,
        b: 0,
        q: [0; mkt::OUTCOME_SLOTS],
        reserve: 0,
        accrued_fees: 0,
        total_cost_basis: 0,
        funding: 0,
        winning_outcome: mkt::NO_OUTCOME,
        void_reason: 0,
        refund_pool: 0,
        void_total_cost_basis: 0,
        refund_factor_ppm: 0,
        creator_leftover: 0,
        creator_withdrawn: false,
        creator_fees_claimed: false,
        app_fees_claimed: false,
        created_at,
        funded_at: 0,
        settled_at: 0,
    }
}

/// Applies `fund_market`'s documented effect to an unfunded market:
/// `b = liquidity_for_funding(F, n)`, `reserve = reserve(0, b)`, phase Open.
pub fn funded(mut m: mkt::Market, funding: u64, funded_at: i64) -> mkt::Market {
    let n = m.outcome_count as usize;
    let b = trayse_lmsr::liquidity_for_funding(funding, n).expect("funding");
    m.vault_bump = pda::bump(
        &[
            mkt::VAULT_SEED,
            pda::market(&m.creator, m.market_number).as_ref(),
        ],
        &mkt::ID,
    );
    m.b = b;
    m.reserve = trayse_lmsr::reserve(&m.q[..n], b).expect("reserve");
    m.funding = funding;
    m.phase = mkt::MarketPhase::Open;
    m.funded_at = funded_at;
    m
}

/// An empty position, as the first `buy` creates it.
pub fn empty_position(market: Pubkey, owner: Pubkey, now: i64) -> mkt::Position {
    mkt::Position {
        layout_version: mkt::LAYOUT_VERSION,
        bump: pda::bump(
            &[mkt::POSITION_SEED, market.as_ref(), owner.as_ref()],
            &mkt::ID,
        ),
        market,
        owner,
        shares: [0; mkt::OUTCOME_SLOTS],
        cost_basis: [0; mkt::OUTCOME_SLOTS],
        realised_result: 0,
        claimed: false,
        created_at: now,
        updated_at: now,
    }
}

/// Token program id, re-exported for tests.
pub const TOKEN_PROGRAM: Pubkey = TOKEN_PROGRAM_ID;
