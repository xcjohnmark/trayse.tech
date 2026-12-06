//! Account types (spec §21.3) and the enums they store.
//!
//! Layout rules **[Proposed]**, the same as the Resolution program:
//! - Every field is fixed-size: no `Vec` or `String` on-chain. "None" is the
//!   default key (`Pubkey::default()`) or a reserved value, never `Option`,
//!   because Borsh writes `Option` with a variable length.
//! - Stored enums are unit-only (one byte), so every field sits at a fixed
//!   offset and readers without Anchor can parse accounts directly.
//! - Every account starts with `layout_version` and `bump`.
//! - USDC amounts and share counts are `u64` in base units (6 decimals); one
//!   whole share pays one whole USDC (spec §16.11).
//!
//! Sizes below include the 8-byte Anchor discriminator. They are asserted in
//! `tests/account_sizes.rs` and documented in `docs/protocol/accounts.md`.
//!
//! Token accounts (per-market vault) are SPL Token accounts, not listed here.
//! There is no creator bond vault account: R12 is not decided (see
//! `CREATOR_BOND_VAULT_SEED`).

use anchor_lang::prelude::*;

use crate::constants::*;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// Creator status (spec §21.3). Set by the creator-admin key only.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum CreatorStatus {
    Active,
    Revoked,
}

/// Channel status (spec §21.3). No instruction closes a channel yet; the
/// variant exists so the layout does not change if one is added.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ChannelStatus {
    Active,
    Closed,
}

/// Channel membership status (spec §21.3).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum MemberStatus {
    Approved,
    Removed,
}

/// Market-level approval status (spec §21.3).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum AccessStatus {
    Approved,
    Revoked,
}

/// Market visibility (spec §10). Fixed at creation, so fixed before funding
/// (spec §10.5, Proposed).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum Visibility {
    Public,
    Private,
}

/// On-chain market phase (spec §16.2, §21.3). Closed, Outcome posted and
/// Disputed are derived from the clock and the Resolution record, never
/// stored. Draft and In review are backend states.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum MarketPhase {
    /// Registered and created; no funding yet. Nobody can trade.
    Unfunded,
    /// Funded; trading until the cut-off.
    Open,
    /// Resolution record Final with an outcome; winners redeem.
    SettledResolved,
    /// Resolution record Final as void (includes expiry); holders claim refunds.
    SettledVoided,
    /// Creator cancelled with no shares outstanding.
    Cancelled,
}

/// Which half of a resolved market's fees `claim_fees` pays (spec §16.7).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum FeeShare {
    /// The market creator's share; paid to a token account the creator owns.
    Creator,
    /// The application's share; paid to `AppConfig::fee_destination`.
    App,
}

// ---------------------------------------------------------------------------
// Accounts
// ---------------------------------------------------------------------------

/// Application configuration (spec §21.3). Seeds: `[APP_CONFIG_SEED]`.
/// Size: 232 bytes. Written by `initialize` (upgrade authority), `set_config`
/// and `set_pause` (admin).
#[account]
#[derive(InitSpace, Debug)]
pub struct AppConfig {
    pub layout_version: u8,
    pub bump: u8,
    /// Bump of the integrator-authority PDA (`[INTEGRATOR_AUTHORITY_SEED]`).
    pub integrator_authority_bump: u8,
    /// Application admin (multisig, spec §21.7): configuration and pause.
    pub admin: Pubkey,
    /// Online key in the application backend: `grant_creator` and
    /// `revoke_creator` only. Cannot move funds (spec §24.2).
    pub creator_admin: Pubkey,
    /// Collateral mint (USDC, classic SPL Token, D28). Fixed at `initialize`.
    pub collateral_mint: Pubkey,
    /// The Resolution program's address. Fixed at `initialize` to the ID
    /// compiled in through `declare_program!`; recorded for readers.
    pub resolution_program: Pubkey,
    /// This application's `Integrator` account (PDA of the Resolution
    /// program, seeds `["integrator", integrator-authority PDA]`).
    pub integrator: Pubkey,
    /// Token account of `collateral_mint` that receives the application's
    /// fee share.
    pub fee_destination: Pubkey,
    /// Trading fee on the USDC side of each trade, basis points (O2: not set).
    pub fee_rate_bps: u16,
    /// Creator's share of resolved-market fees, basis points of the fees;
    /// the application receives the rest (spec §16.7: not set).
    pub creator_fee_share_bps: u16,
    /// Minimum `fund_market` amount, base units (spec §16.3: not set).
    pub min_funding: u64,
    /// Minimum `buy` amount, base units (spec §16.11: not set).
    pub min_trade: u64,
    /// **[Proposed]** price band for new markets, ppm; default
    /// `[DEFAULT_PRICE_MIN_PPM, DEFAULT_PRICE_MAX_PPM]`.
    pub price_min_ppm: u32,
    pub price_max_ppm: u32,
    /// Pause for new activity: blocks `create_market`, `fund_market` and
    /// `buy` only. Never read by `sell`, `redeem` or `claim_refund` (P9).
    pub paused: bool,
}

/// Creator status for one wallet (spec §21.3, §8.4).
/// Seeds: `[CREATOR_SEED, wallet]`. Size: 83 bytes.
/// Created or reactivated by `grant_creator`; counters advance in
/// `create_channel` and `create_market`.
#[account]
#[derive(InitSpace, Debug)]
pub struct Creator {
    pub layout_version: u8,
    pub bump: u8,
    pub wallet: Pubkey,
    pub status: CreatorStatus,
    /// Creator bond held, base units. Always 0: bonds are R12, not decided.
    pub bond_amount: u64,
    /// Next market number; the `Market` PDA uses it, then it increments.
    pub market_count: u64,
    /// Next channel number; the `Channel` PDA uses it, then it increments.
    pub channel_count: u64,
    pub granted_at: i64,
    /// 0 while active.
    pub revoked_at: i64,
}

/// A creator's private channel (spec §10.3, §10.4).
/// Seeds: `[CHANNEL_SEED, creator wallet, channel_number (u64 LE)]`.
/// Size: 71 bytes.
#[account]
#[derive(InitSpace, Debug)]
pub struct Channel {
    pub layout_version: u8,
    pub bump: u8,
    /// Owner: the creator wallet.
    pub creator: Pubkey,
    pub channel_number: u64,
    pub status: ChannelStatus,
    /// Wallets currently approved.
    pub member_count: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

/// One wallet's channel membership (spec §21.3).
/// Seeds: `[CHANNEL_MEMBER_SEED, channel, wallet]`. Size: 83 bytes.
/// Rent paid by the channel owner (spec §24.1).
#[account]
#[derive(InitSpace, Debug)]
pub struct ChannelMember {
    pub layout_version: u8,
    pub bump: u8,
    pub channel: Pubkey,
    pub wallet: Pubkey,
    pub status: MemberStatus,
    pub updated_at: i64,
}

/// One wallet's approval for one private market (spec §21.3).
/// Seeds: `[MARKET_ACCESS_SEED, market, wallet]`. Size: 83 bytes.
/// Rent paid by the market creator (spec §24.1).
#[account]
#[derive(InitSpace, Debug)]
pub struct MarketAccess {
    pub layout_version: u8,
    pub bump: u8,
    pub market: Pubkey,
    pub wallet: Pubkey,
    pub status: AccessStatus,
    pub updated_at: i64,
}

/// One market (spec §21.3, §16).
/// Seeds: `[MARKET_SEED, creator wallet, market_number (u64 LE)]`.
/// Size: 364 bytes.
///
/// The `Market` PDA is also the authority of the market's vault, so only
/// this program can sign for the vault (spec §24.2).
///
/// **Void settlement snapshot.** `trayse_lmsr::void_refund(cost_basis, pool,
/// total_cost_basis)` needs the exact pool and total cost basis, not a
/// rounded factor. So `settle_market` fixes `refund_pool = reserve +
/// accrued_fees` and `void_total_cost_basis = total_cost_basis` at
/// settlement, and every `claim_refund` uses those two numbers.
/// `refund_factor_ppm` is display-only (`refund_factor_ppm()` of the crate).
/// Because each refund rounds down, Σ refunds ≤ `refund_pool` in any claim
/// order.
///
/// **Cost-basis invariant (from `crates/trayse-lmsr/src/refund.rs`).**
/// `total_cost_basis` equals Σ of every position's `cost_basis` entries at all
/// times. A buy adds exactly what it adds to the position; a sale subtracts
/// exactly the `removed` value that `basis_after_sale` returns. If the total
/// drifted below the sum, `void_refund` could take factor 1 and over-refund.
///
/// **[Proposed]** The fee rate, fee split and price band are copied from
/// `AppConfig` at creation, so a later `set_config` never changes a live
/// market's terms.
#[account]
#[derive(InitSpace, Debug)]
pub struct Market {
    pub layout_version: u8,
    pub bump: u8,
    /// Bump of the vault PDA; 0 until `fund_market` creates the vault.
    pub vault_bump: u8,

    // Identity and binding, fixed at creation.
    pub creator: Pubkey,
    pub market_number: u64,
    pub visibility: Visibility,
    /// The market's channel, or the default key for none. Only private
    /// markets may name one (spec §10.5).
    pub channel: Pubkey,
    /// The Resolution record (Resolution program PDA
    /// `["resolution", integrator, this market]`).
    pub resolution: Pubkey,
    /// Salted SHA-256 commitment to the question text (spec §24.1);
    /// `crates/trayse-commit`. Non-zero.
    pub question_commitment: [u8; HASH_LEN],
    /// Commitment to custom rule text; zero unless the market is a
    /// custom-rule market (spec §12.7, R21: not decided).
    pub rule_commitment: [u8; HASH_LEN],
    /// Copied from the Resolution record.
    pub outcome_count: u8,
    /// Copied from the Resolution record.
    pub trading_cutoff: i64,

    // Snapshot of the application terms at creation [Proposed].
    pub fee_rate_bps: u16,
    pub creator_fee_share_bps: u16,
    pub price_min_ppm: u32,
    pub price_max_ppm: u32,

    // AMM state.
    pub phase: MarketPhase,
    /// LMSR liquidity parameter, base units; 0 until funded.
    pub b: u64,
    /// Shares outstanding per outcome; entries at and above `outcome_count`
    /// stay 0.
    pub q: [u64; OUTCOME_SLOTS],
    /// Trading reserve `R` (spec §16.8); always `ceil(C_up(q))` after a trade.
    pub reserve: u64,
    /// Fees held until the market is final; never counted toward solvency.
    pub accrued_fees: u64,
    /// Σ of all positions' cost bases (see the invariant above).
    pub total_cost_basis: u64,
    /// The creator's funding `F`, base units.
    pub funding: u64,

    // Settlement.
    /// Winning outcome for SettledResolved; `NO_OUTCOME` otherwise.
    pub winning_outcome: u8,
    /// The Resolution record's void reason for SettledVoided; 0 otherwise.
    pub void_reason: u16,
    /// SettledVoided: `reserve + accrued_fees` at settlement.
    pub refund_pool: u64,
    /// SettledVoided: `total_cost_basis` at settlement.
    pub void_total_cost_basis: u64,
    /// SettledVoided: `min(1, pool / total)` in ppm, rounded down. Display only.
    pub refund_factor_ppm: u32,
    /// Creator's leftover computed by `settle_market` (`R − q_w` when
    /// resolved; `pool − total cost basis`, floored at 0, when voided).
    pub creator_leftover: u64,
    pub creator_withdrawn: bool,
    pub creator_fees_claimed: bool,
    pub app_fees_claimed: bool,

    // Times.
    pub created_at: i64,
    pub funded_at: i64,
    pub settled_at: i64,
}

/// One wallet's position in one market (spec §16.10, §21.3). Not a token.
/// Seeds: `[POSITION_SEED, market, wallet]`. Size: 227 bytes.
/// Created by the trader's first `buy` (trader pays rent).
#[account]
#[derive(InitSpace, Debug)]
pub struct Position {
    pub layout_version: u8,
    pub bump: u8,
    pub market: Pubkey,
    pub owner: Pubkey,
    /// Shares held per outcome.
    pub shares: [u64; OUTCOME_SLOTS],
    /// Cost basis per outcome, fees included, average-cost method (§16.9).
    pub cost_basis: [u64; OUTCOME_SLOTS],
    /// Realised result: sale proceeds, payouts and refunds received minus the
    /// cost basis they released. Informational.
    pub realised_result: i64,
    /// Set by `redeem` or `claim_refund`; each pays once.
    pub claimed: bool,
    pub created_at: i64,
    pub updated_at: i64,
}
