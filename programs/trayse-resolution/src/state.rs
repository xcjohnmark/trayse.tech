//! Account types (spec §21.1) and the enums they store.
//!
//! Layout rules **[Proposed]**:
//! - Every field is fixed-size: no `Vec` or `String` on-chain. Text is
//!   ASCII, zero-padded on the right.
//! - Stored enums are unit-only (one byte), so every field sits at a fixed
//!   offset and integrators that do not use Anchor can read accounts
//!   directly (spec §23.5).
//! - Every account starts with `layout_version` and `bump`.
//! - Hashes are 32-byte SHA-256 digests computed off-chain
//!   (`crates/trayse-commit`); the program stores them and never recomputes
//!   them.
//!
//! Sizes below include the 8-byte Anchor discriminator. They are asserted
//! in `tests/account_sizes.rs` and documented in `docs/protocol/accounts.md`.
//!
//! There is no `Source` account: it is part of R34 (spec §12.10), which is
//! not approved.

use anchor_lang::prelude::*;

use crate::constants::*;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// Resolver set membership (spec §21.1).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ResolverStatus {
    Active,
    Removed,
}

/// On-chain template status. Draft and In review are off-chain stages
/// (spec §12.5, R24); Retired is derived off-chain once every market on the
/// version is final.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum TemplateStatus {
    Active,
    Deprecated,
}

/// How a template's outcomes are produced (spec §13.2).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ResolverMode {
    /// The program checks a signed data update itself (`resolve_with_pyth`).
    OnChainVerified,
    /// The resolver service posts; disagreement escalates to a human.
    AutomaticWithEscalation,
    /// A human reviewer decides; the resolver key posts.
    Manual,
}

/// Whether `register_resolution` needs a registrar approval (spec §11.3, R22).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum RegistrationMode {
    /// The registrar must approve each registration.
    Approval,
    /// Parameters are fully checked on-chain; no approval needed.
    Permissionless,
}

/// Resolution tier shown to traders (spec §12.10). R34 is not approved;
/// stored so the field exists if it is, and informational until then.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum Tier {
    /// 0. On-chain verifiable.
    OnChainVerifiable,
    /// 1. Official machine-readable source.
    OfficialSource,
    /// 2. Documentary evidence.
    DocumentaryEvidence,
    /// 3. Named independent judge.
    NamedJudge,
}

/// The comparison an on-chain-verified price template applies (spec §12.4).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum PriceRule {
    /// Not a price template.
    None,
    /// Outcome 0 (Yes) if price >= strike, else outcome 1 (No).
    AtOrAbove,
    /// Outcome 0 (Yes) if price < strike, else outcome 1 (No).
    Below,
}

/// Integrator identity status. No instruction suspends an integrator yet.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum IntegratorStatus {
    Active,
    Suspended,
}

/// Resolution record state (spec §11.2). Expiry is not a stored state:
/// `expire` moves the record straight to `Final` as a void with a reserved
/// reason code (spec §21.2), so integrators settle on `Final` alone.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ResolutionState {
    Registered,
    OutcomePosted,
    Disputed,
    Final,
    Cancelled,
}

/// The arbiter's ruling on a disputed record (spec §13.5).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum RulingKind {
    None,
    Confirm,
    Correct,
    Void,
}

/// Dispute record state. A bond is returned or forfeited after the record
/// is final, by `settle_bond`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum DisputeState {
    Open,
    BondReturned,
    BondForfeited,
}

// ---------------------------------------------------------------------------
// Embedded structs
// ---------------------------------------------------------------------------

/// Parameters the program needs in clear to verify an outcome itself
/// (on-chain-verified templates only). All zero for other templates.
/// Total 44 bytes.
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, Default, InitSpace,
)]
pub struct PriceParams {
    /// Pyth price feed identifier; must be on the template's allowlist.
    pub feed_id: [u8; FEED_ID_LEN],
    /// Strike in the feed's own fixed-point units (`price * 10^expo`).
    pub strike_price: i64,
    /// The feed exponent the strike is expressed in.
    pub strike_expo: i32,
}

// ---------------------------------------------------------------------------
// Accounts
// ---------------------------------------------------------------------------

/// Protocol configuration. Seeds: `[CONFIG_SEED]`. Size: 196 bytes.
/// Written by `initialize` (upgrade authority) and `set_config` (governance).
#[account]
#[derive(InitSpace, Debug)]
pub struct ProtocolConfig {
    pub layout_version: u8,
    pub bump: u8,
    pub bond_vault_bump: u8,
    /// Protocol governance (multisig): config, templates, resolver set.
    pub governance: Pubkey,
    /// Registrar: online key that approves registrations (co-signer).
    pub registrar: Pubkey,
    /// Arbiter (multisig): dispute rulings and reviews.
    pub arbiter: Pubkey,
    /// Collateral mint for dispute bonds (USDC, D28). Fixed at `initialize`.
    pub bond_mint: Pubkey,
    /// Token account (of `bond_mint`) that receives forfeited bonds.
    pub treasury: Pubkey,
    /// Dispute window used when a template sets none, in seconds.
    pub default_dispute_window: i64,
    /// Maximum time the arbiter has to rule, in seconds (R20).
    pub max_ruling_period: i64,
    /// Bond for one dispute, in `bond_mint` base units (O4: not set).
    pub dispute_bond_amount: u64,
    /// R23: open self-registration when true; governance co-signs when false.
    pub integrator_registration_open: bool,
}

/// One key in the resolver set. Seeds: `[RESOLVER_SEED, authority]`.
/// Size: 59 bytes. Written by governance only.
#[account]
#[derive(InitSpace, Debug)]
pub struct Resolver {
    pub layout_version: u8,
    pub bump: u8,
    /// The resolver's signing key.
    pub authority: Pubkey,
    pub status: ResolverStatus,
    pub added_at: i64,
    /// 0 while active.
    pub removed_at: i64,
}

/// One immutable template version.
/// Seeds: `[TEMPLATE_SEED, template_id[..32], template_id[32..], template_version (u16 LE)]`.
/// Size: 573 bytes. Created by governance; only `status` changes later.
#[account]
#[derive(InitSpace, Debug)]
pub struct Template {
    pub layout_version: u8,
    pub bump: u8,
    pub template_id: [u8; TEMPLATE_ID_LEN],
    /// Starts at 1.
    pub template_version: u16,
    pub category: [u8; CATEGORY_LEN],
    pub market_type: [u8; MARKET_TYPE_LEN],
    /// Outcome count bounds; equal for a fixed outcome set.
    pub min_outcomes: u8,
    pub max_outcomes: u8,
    /// SHA-256 of the RFC 8785 canonical specification.
    pub spec_hash: [u8; HASH_LEN],
    /// Content-addressed specification location.
    pub spec_uri: [u8; SPEC_URI_LEN],
    pub resolver_mode: ResolverMode,
    pub registration_mode: RegistrationMode,
    pub tier: Tier,
    pub status: TemplateStatus,
    /// Dispute window in seconds, copied at registration.
    pub dispute_window: i64,
    /// Number of template void reasons; valid codes are `1..=void_reason_count`.
    pub void_reason_count: u8,
    pub price_rule: PriceRule,
    /// Number of used entries in `feed_allowlist`.
    pub feed_count: u8,
    /// Price feeds a permissionless registration may name (spec §12.10).
    pub feed_allowlist: [[u8; FEED_ID_LEN]; MAX_TEMPLATE_FEEDS],
    pub registered_at: i64,
    pub status_changed_at: i64,
}

/// An integrating application. Seeds: `[INTEGRATOR_SEED, authority]`.
/// Size: 51 bytes. Written by `register_integrator`.
#[account]
#[derive(InitSpace, Debug)]
pub struct Integrator {
    pub layout_version: u8,
    pub bump: u8,
    /// Signs registrations and cancellations. For the Markets program this
    /// is a PDA of that program.
    pub authority: Pubkey,
    pub status: IntegratorStatus,
    pub registered_at: i64,
}

/// One market's resolution record (spec §11.2, §21.1).
/// Seeds: `[RESOLUTION_SEED, integrator, market_ref]`. Size: 441 bytes.
///
/// Immutable after registration except for the state and result fields.
#[account]
#[derive(InitSpace, Debug)]
pub struct Resolution {
    pub layout_version: u8,
    pub bump: u8,

    // Binding, fixed at registration.
    /// The `Integrator` account (PDA), not its authority.
    pub integrator: Pubkey,
    pub market_ref: [u8; MARKET_REF_LEN],
    /// The `Template` account the record is bound to.
    pub template: Pubkey,
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    /// Salted commitment to the market parameters (`trayse-commit`).
    pub parameter_commitment: [u8; HASH_LEN],
    /// May never post or determine this record's outcome (D10).
    pub declared_creator: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    /// Restricted disclosure of evidence (spec §13.4).
    pub restricted: bool,
    /// Clear parameters for on-chain-verified templates; zero otherwise.
    pub price: PriceParams,
    pub registered_at: i64,

    // Lifecycle.
    pub state: ResolutionState,

    // What the resolver (or `resolve_with_pyth`) posted.
    pub posted_outcome: u8,
    pub posted_void: bool,
    pub posted_void_reason: u16,
    pub evidence_hash: [u8; HASH_LEN],
    /// Posting resolver; default key for `resolve_with_pyth`.
    pub posted_by: Pubkey,
    pub posted_at: i64,
    pub dispute_deadline: i64,

    // Dispute case.
    pub disputed_at: i64,
    /// Number of bonded `Dispute` accounts attached to the case.
    pub dispute_count: u32,
    /// True when the arbiter opened a review without a bond.
    pub arbiter_review: bool,
    pub ruling: RulingKind,
    /// Hash of the arbiter's written reasons.
    pub ruling_reasons_hash: [u8; HASH_LEN],

    // Final result: what integrators settle on when `state == Final`.
    pub outcome: u8,
    pub void: bool,
    pub void_reason: u16,
    pub final_at: i64,
}

/// One bonded dispute. Seeds: `[DISPUTE_SEED, resolution, disputer]`.
/// Size: 131 bytes. Created by `dispute`; `state` changes in `settle_bond`.
#[account]
#[derive(InitSpace, Debug)]
pub struct Dispute {
    pub layout_version: u8,
    pub bump: u8,
    pub resolution: Pubkey,
    pub disputer: Pubkey,
    /// Bond paid, copied from config at filing time.
    pub bond_amount: u64,
    pub evidence_hash: [u8; HASH_LEN],
    pub filed_at: i64,
    pub state: DisputeState,
    pub settled_at: i64,
}
