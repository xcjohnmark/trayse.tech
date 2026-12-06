//! Events, one per state change. Emitted with `emit_cpi!` (self-CPI), so
//! they land in the transaction's inner instructions and cannot be dropped
//! by log truncation. Phase 1.5 declares them; handlers emit them from
//! Phase 2.
//!
//! `register_integrator` has no Markets event: it changes no Markets state,
//! and the Resolution program emits its own `IntegratorRegistered`.

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::state::*;

#[event]
pub struct AppInitialized {
    pub config: Pubkey,
    pub admin: Pubkey,
    pub creator_admin: Pubkey,
    pub collateral_mint: Pubkey,
    pub resolution_program: Pubkey,
    pub integrator: Pubkey,
    pub fee_destination: Pubkey,
    pub fee_rate_bps: u16,
    pub creator_fee_share_bps: u16,
    pub min_funding: u64,
    pub min_trade: u64,
    pub price_min_ppm: u32,
    pub price_max_ppm: u32,
}

#[event]
pub struct AppConfigUpdated {
    pub config: Pubkey,
    pub admin: Pubkey,
    pub creator_admin: Pubkey,
    pub fee_destination: Pubkey,
    pub fee_rate_bps: u16,
    pub creator_fee_share_bps: u16,
    pub min_funding: u64,
    pub min_trade: u64,
    pub price_min_ppm: u32,
    pub price_max_ppm: u32,
}

#[event]
pub struct PauseSet {
    pub config: Pubkey,
    pub paused: bool,
    pub set_at: i64,
}

#[event]
pub struct CreatorGranted {
    pub creator: Pubkey,
    pub wallet: Pubkey,
    pub granted_at: i64,
}

#[event]
pub struct CreatorRevoked {
    pub creator: Pubkey,
    pub wallet: Pubkey,
    pub revoked_at: i64,
}

#[event]
pub struct ChannelCreated {
    pub channel: Pubkey,
    pub creator: Pubkey,
    pub channel_number: u64,
    pub created_at: i64,
}

#[event]
pub struct MemberApproved {
    pub channel: Pubkey,
    pub member: Pubkey,
    pub wallet: Pubkey,
    pub member_count: u32,
    pub approved_at: i64,
}

#[event]
pub struct MemberRemoved {
    pub channel: Pubkey,
    pub member: Pubkey,
    pub wallet: Pubkey,
    /// True for `leave_channel`, false for `remove_member`.
    pub left: bool,
    pub member_count: u32,
    pub removed_at: i64,
}

#[event]
pub struct MarketCreated {
    pub market: Pubkey,
    pub creator: Pubkey,
    pub market_number: u64,
    pub visibility: Visibility,
    /// Default key when the market has no channel.
    pub channel: Pubkey,
    pub resolution: Pubkey,
    pub question_commitment: [u8; HASH_LEN],
    pub rule_commitment: [u8; HASH_LEN],
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub fee_rate_bps: u16,
    pub creator_fee_share_bps: u16,
    pub price_min_ppm: u32,
    pub price_max_ppm: u32,
    pub created_at: i64,
}

#[event]
pub struct MarketFunded {
    pub market: Pubkey,
    pub vault: Pubkey,
    pub funding: u64,
    pub b: u64,
    pub reserve: u64,
    pub funded_at: i64,
}

#[event]
pub struct TraderApproved {
    pub market: Pubkey,
    pub access: Pubkey,
    pub wallet: Pubkey,
    pub approved_at: i64,
}

#[event]
pub struct TraderRevoked {
    pub market: Pubkey,
    pub access: Pubkey,
    pub wallet: Pubkey,
    pub revoked_at: i64,
}

#[event]
pub struct MarketCancelled {
    pub market: Pubkey,
    pub resolution: Pubkey,
    /// Funding returned to the creator (0 for an unfunded market).
    pub returned: u64,
    pub cancelled_at: i64,
}

#[event]
pub struct Bought {
    pub market: Pubkey,
    pub position: Pubkey,
    pub trader: Pubkey,
    pub outcome: u8,
    /// USDC paid, fee included.
    pub amount: u64,
    pub fee: u64,
    pub shares: u64,
    /// Shares outstanding per outcome after the trade.
    pub q: [u64; OUTCOME_SLOTS],
    pub reserve: u64,
    pub traded_at: i64,
}

#[event]
pub struct Sold {
    pub market: Pubkey,
    pub position: Pubkey,
    pub trader: Pubkey,
    pub outcome: u8,
    pub shares: u64,
    /// Net USDC paid out, after the fee.
    pub proceeds: u64,
    pub fee: u64,
    /// Cost basis released from the position (and the market total).
    pub basis_removed: u64,
    pub q: [u64; OUTCOME_SLOTS],
    pub reserve: u64,
    pub traded_at: i64,
}

#[event]
pub struct MarketSettled {
    pub market: Pubkey,
    pub resolution: Pubkey,
    /// `SettledResolved` or `SettledVoided`.
    pub phase: MarketPhase,
    pub winning_outcome: u8,
    pub void_reason: u16,
    pub refund_pool: u64,
    pub void_total_cost_basis: u64,
    pub refund_factor_ppm: u32,
    pub creator_leftover: u64,
    pub settled_at: i64,
}

#[event]
pub struct Redeemed {
    pub market: Pubkey,
    pub position: Pubkey,
    pub owner: Pubkey,
    pub shares: u64,
    pub amount: u64,
    pub redeemed_at: i64,
}

#[event]
pub struct RefundClaimed {
    pub market: Pubkey,
    pub position: Pubkey,
    pub owner: Pubkey,
    pub cost_basis: u64,
    pub amount: u64,
    pub claimed_at: i64,
}

#[event]
pub struct LiquidityWithdrawn {
    pub market: Pubkey,
    pub creator: Pubkey,
    pub amount: u64,
    pub withdrawn_at: i64,
}

#[event]
pub struct FeesClaimed {
    pub market: Pubkey,
    pub share: FeeShare,
    pub destination: Pubkey,
    pub amount: u64,
    pub claimed_at: i64,
}
