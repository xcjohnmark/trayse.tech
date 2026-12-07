//! Events, one per state change. Emitted with `emit_cpi!` (self-CPI), so
//! they land in the transaction's inner instructions and cannot be dropped
//! by log truncation. Phase 1.4 declares them; handlers emit them from
//! Phase 2.

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::state::*;

#[event]
pub struct ProtocolInitialized {
    pub config: Pubkey,
    pub governance: Pubkey,
    pub registrar: Pubkey,
    pub arbiter: Pubkey,
    pub bond_mint: Pubkey,
    pub treasury: Pubkey,
    pub default_dispute_window: i64,
    pub max_ruling_period: i64,
    pub dispute_bond_amount: u64,
    pub integrator_registration_open: bool,
}

#[event]
pub struct ConfigUpdated {
    pub config: Pubkey,
    pub governance: Pubkey,
    pub registrar: Pubkey,
    pub arbiter: Pubkey,
    pub treasury: Pubkey,
    pub default_dispute_window: i64,
    pub max_ruling_period: i64,
    pub dispute_bond_amount: u64,
    pub integrator_registration_open: bool,
}

#[event]
pub struct ResolverAdded {
    pub resolver: Pubkey,
    pub authority: Pubkey,
    pub added_at: i64,
}

#[event]
pub struct ResolverRemoved {
    pub resolver: Pubkey,
    pub authority: Pubkey,
    pub removed_at: i64,
}

#[event]
pub struct TemplateRegistered {
    pub template: Pubkey,
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    pub spec_hash: [u8; HASH_LEN],
    pub resolver_mode: ResolverMode,
    pub registration_mode: RegistrationMode,
    pub tier: Tier,
    pub registered_at: i64,
}

#[event]
pub struct TemplateStatusChanged {
    pub template: Pubkey,
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    pub status: TemplateStatus,
    pub changed_at: i64,
}

#[event]
pub struct IntegratorRegistered {
    pub integrator: Pubkey,
    pub authority: Pubkey,
    pub registered_at: i64,
}

#[event]
pub struct ResolutionRegistered {
    pub resolution: Pubkey,
    pub integrator: Pubkey,
    pub market_ref: [u8; MARKET_REF_LEN],
    pub template: Pubkey,
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    pub parameter_commitment: [u8; HASH_LEN],
    pub declared_creator: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub restricted: bool,
    /// True when the registrar co-signed.
    pub approved_by_registrar: bool,
}

#[event]
pub struct ResolutionCancelled {
    pub resolution: Pubkey,
    pub integrator: Pubkey,
    pub cancelled_at: i64,
}

#[event]
pub struct OutcomePosted {
    pub resolution: Pubkey,
    /// Resolver key; default key when posted by `resolve_with_pyth`.
    pub posted_by: Pubkey,
    pub outcome: u8,
    pub void: bool,
    pub void_reason: u16,
    pub evidence_hash: [u8; HASH_LEN],
    pub posted_at: i64,
    pub dispute_deadline: i64,
}

/// Emitted with `OutcomePosted` by `resolve_with_pyth`: the update the
/// outcome was derived from. The record's evidence hash commits to
/// `sha256(PYTH_EVIDENCE_TAG || price message)` of the same update.
#[event]
pub struct PriceSettled {
    pub resolution: Pubkey,
    /// The `PriceUpdateV2` account submitted.
    pub price_update: Pubkey,
    pub feed_id: [u8; FEED_ID_LEN],
    pub price: i64,
    pub conf: u64,
    pub exponent: i32,
    pub publish_time: i64,
    pub prev_publish_time: i64,
    /// The record's strike, in its own exponent.
    pub strike_price: i64,
    pub strike_expo: i32,
    pub outcome: u8,
    /// The reason of the resolver's void this update overturned; 0 if the
    /// record was still Registered.
    pub overturned_void_reason: u16,
}

#[event]
pub struct Disputed {
    pub resolution: Pubkey,
    pub dispute: Pubkey,
    pub disputer: Pubkey,
    pub bond_amount: u64,
    pub evidence_hash: [u8; HASH_LEN],
    pub dispute_count: u32,
    pub filed_at: i64,
}

#[event]
pub struct ReviewOpened {
    pub resolution: Pubkey,
    pub arbiter: Pubkey,
    pub opened_at: i64,
}

#[event]
pub struct Ruled {
    pub resolution: Pubkey,
    pub arbiter: Pubkey,
    pub ruling: RulingKind,
    pub outcome: u8,
    pub void: bool,
    pub void_reason: u16,
    pub reasons_hash: [u8; HASH_LEN],
    pub ruled_at: i64,
}

#[event]
pub struct Finalized {
    pub resolution: Pubkey,
    pub outcome: u8,
    pub void: bool,
    pub void_reason: u16,
    pub final_at: i64,
}

#[event]
pub struct Expired {
    pub resolution: Pubkey,
    /// `VOID_REASON_EXPIRED` or `VOID_REASON_RULING_TIMEOUT`.
    pub void_reason: u16,
    pub final_at: i64,
}

#[event]
pub struct BondSettled {
    pub resolution: Pubkey,
    pub dispute: Pubkey,
    pub disputer: Pubkey,
    pub amount: u64,
    /// `BondReturned` or `BondForfeited`.
    pub state: DisputeState,
    pub settled_at: i64,
}
