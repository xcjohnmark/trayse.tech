//! Seeds, fixed lengths and limits of the Markets program.
//!
//! Clients derive every program-derived address from these constants, so
//! they are public and must not change once the program is deployed.
//! Layout and limits are **[Proposed]** (product-detail.md §21 leaves them
//! to engineering); see `docs/protocol/accounts.md`, "Markets program".

use anchor_lang::prelude::*;

// ---------------------------------------------------------------------------
// PDA seeds (spec §21.3). Every seed component is at most 32 bytes.
// ---------------------------------------------------------------------------

/// `AppConfig`: `[APP_CONFIG_SEED]`.
#[constant]
pub const APP_CONFIG_SEED: &[u8] = b"app_config";

/// `Creator`: `[CREATOR_SEED, wallet]`.
#[constant]
pub const CREATOR_SEED: &[u8] = b"creator";

/// `Channel`: `[CHANNEL_SEED, creator wallet, channel_number (u64 LE)]`.
#[constant]
pub const CHANNEL_SEED: &[u8] = b"channel";

/// `ChannelMember`: `[CHANNEL_MEMBER_SEED, channel, wallet]`.
#[constant]
pub const CHANNEL_MEMBER_SEED: &[u8] = b"channel_member";

/// `Market`: `[MARKET_SEED, creator wallet, market_number (u64 LE)]`.
#[constant]
pub const MARKET_SEED: &[u8] = b"market";

/// `MarketAccess`: `[MARKET_ACCESS_SEED, market, wallet]`.
#[constant]
pub const MARKET_ACCESS_SEED: &[u8] = b"market_access";

/// `Position`: `[POSITION_SEED, market, wallet]`.
#[constant]
pub const POSITION_SEED: &[u8] = b"position";

/// Per-market USDC vault (SPL token account, authority = the `Market` PDA):
/// `[VAULT_SEED, market]`.
#[constant]
pub const VAULT_SEED: &[u8] = b"vault";

/// Creator bond vault: `[CREATOR_BOND_VAULT_SEED]`.
///
/// **Reserved, not created.** Creator bonds are R12 (spec §8.4, §31.2), not
/// decided; the phase plan's default is "bond off". No instruction creates
/// or uses this account until R12 is decided.
#[constant]
pub const CREATOR_BOND_VAULT_SEED: &[u8] = b"creator_bond_vault";

/// The Markets program's identity in the Resolution program: a data-less PDA
/// that signs `register_integrator`, `register_resolution` and
/// `cancel_resolution` by CPI. Seeds: `[INTEGRATOR_AUTHORITY_SEED]`.
#[constant]
pub const INTEGRATOR_AUTHORITY_SEED: &[u8] = b"integrator_authority";

// ---------------------------------------------------------------------------
// Limits.
// ---------------------------------------------------------------------------

/// Minimum outcomes per market (spec §16.1, R4).
#[constant]
pub const MIN_OUTCOMES: u8 = 2;

/// Maximum outcomes per market (spec §21.8 starting assumption, R4). Equal
/// to `trayse_lmsr::MAX_OUTCOMES` and the Resolution program's limit.
#[constant]
pub const MAX_OUTCOMES: u8 = 8;

/// `MAX_OUTCOMES` as an array length. (`usize` constants cannot be exported
/// to the IDL; the IDL carries it as the length of the arrays that use it.)
pub const OUTCOME_SLOTS: usize = MAX_OUTCOMES as usize;

/// Basis points in one whole (fee rate and fee split).
#[constant]
pub const BPS_DENOMINATOR: u16 = 10_000;

/// Parts per million in one whole (prices, price band, refund factor).
#[constant]
pub const PPM: u32 = 1_000_000;

/// **[Proposed]** default lowest allowed post-trade price, ppm (1%). Equal to
/// `trayse_lmsr::PriceBounds::DEFAULT.min_ppm`. The spec has not set the
/// bound (§16.4 Limitations).
#[constant]
pub const DEFAULT_PRICE_MIN_PPM: u32 = 10_000;

/// **[Proposed]** default highest allowed post-trade price, ppm (99%). Equal
/// to `trayse_lmsr::PriceBounds::DEFAULT.max_ppm`.
#[constant]
pub const DEFAULT_PRICE_MAX_PPM: u32 = 990_000;

/// `Market::winning_outcome` before a resolved settlement.
#[constant]
pub const NO_OUTCOME: u8 = u8::MAX;

/// SHA-256 digest length (question and rule commitments).
pub const HASH_LEN: usize = 32;

/// The Resolution program's template identifier length. Mirrored because it
/// is not an IDL constant there; if the two differ, the `register_resolution`
/// CPI wiring in `instructions/markets.rs` fails to compile.
pub const TEMPLATE_ID_LEN: usize = 48;

/// The Resolution program's Pyth feed identifier length (mirrored likewise).
pub const FEED_ID_LEN: usize = 32;

// ---------------------------------------------------------------------------
// Account layout version, written to every account at creation.
// ---------------------------------------------------------------------------

/// Current layout version of every account type.
#[constant]
pub const LAYOUT_VERSION: u8 = 1;
