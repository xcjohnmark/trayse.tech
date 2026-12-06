//! Seeds, fixed field lengths and protocol limits.
//!
//! Clients derive every program-derived address from these constants, so
//! they are public and must not change once the program is deployed.
//! Layout and limits are **[Proposed]** (product-detail.md §21 leaves them
//! to engineering); see `docs/protocol/accounts.md`.

use anchor_lang::prelude::*;

// ---------------------------------------------------------------------------
// PDA seeds (spec §21.1). Every seed component is at most 32 bytes.
// ---------------------------------------------------------------------------

/// `ProtocolConfig`: `[CONFIG_SEED]`.
#[constant]
pub const CONFIG_SEED: &[u8] = b"config";

/// `Resolver`: `[RESOLVER_SEED, resolver_authority]`.
#[constant]
pub const RESOLVER_SEED: &[u8] = b"resolver";

/// `Template`: `[TEMPLATE_SEED, template_id[..32], template_id[32..], template_version (u16 LE)]`.
///
/// The 48-byte identifier is split because a single seed is limited to
/// 32 bytes.
#[constant]
pub const TEMPLATE_SEED: &[u8] = b"template";

/// `Integrator`: `[INTEGRATOR_SEED, integrator_authority]`.
#[constant]
pub const INTEGRATOR_SEED: &[u8] = b"integrator";

/// `Resolution`: `[RESOLUTION_SEED, integrator (Integrator PDA), market_ref]`.
#[constant]
pub const RESOLUTION_SEED: &[u8] = b"resolution";

/// `Dispute`: `[DISPUTE_SEED, resolution, disputer]`.
#[constant]
pub const DISPUTE_SEED: &[u8] = b"dispute";

/// Bond vault (SPL token account, authority = `ProtocolConfig` PDA): `[BOND_VAULT_SEED]`.
#[constant]
pub const BOND_VAULT_SEED: &[u8] = b"bond_vault";

// ---------------------------------------------------------------------------
// Fixed field lengths. Text fields are ASCII, zero-padded on the right.
// (`usize` constants cannot be exported to the IDL; the IDL carries them
// as the array lengths of the fields that use them.)
// ---------------------------------------------------------------------------

/// Template identifier, e.g. `football.match_result.ft` (24 bytes). Max 48.
pub const TEMPLATE_ID_LEN: usize = 48;

/// Where the template identifier is split across two seeds.
pub const TEMPLATE_ID_SEED_SPLIT: usize = 32;

// Each half of the identifier must fit in one seed (max 32 bytes).
const _: () = assert!(TEMPLATE_ID_SEED_SPLIT <= 32);
const _: () = assert!(TEMPLATE_ID_LEN - TEMPLATE_ID_SEED_SPLIT <= 32);

/// Template category, e.g. `sports/football`. Max 32.
pub const CATEGORY_LEN: usize = 32;

/// Template market type, e.g. `price_threshold_at_time`. Max 32.
pub const MARKET_TYPE_LEN: usize = 32;

/// Content-addressed location of the template specification
/// (for example an `ipfs://` or `https://` URI). Max 128.
pub const SPEC_URI_LEN: usize = 128;

/// Market reference chosen by the integrator (the Markets program uses its
/// `Market` account address).
pub const MARKET_REF_LEN: usize = 32;

/// SHA-256 digest length (spec hash, parameter commitment, evidence hashes).
pub const HASH_LEN: usize = 32;

/// Pyth price feed identifier length.
pub const FEED_ID_LEN: usize = 32;

// ---------------------------------------------------------------------------
// Limits.
// ---------------------------------------------------------------------------

/// Minimum outcomes per market.
#[constant]
pub const MIN_OUTCOMES: u8 = 2;

/// Maximum outcomes per market (spec §21.8 starting assumption).
#[constant]
pub const MAX_OUTCOMES: u8 = 8;

/// Maximum feeds on one template's on-chain allowlist (spec §12.4, §12.10).
/// Bounded by the size of a `register_template` transaction.
pub const MAX_TEMPLATE_FEEDS: usize = 8;

// ---------------------------------------------------------------------------
// Void reason codes. 0 means "no void". Codes `1..=template.void_reason_count`
// are the template's own reasons, in the order its specification lists
// them. Codes from 0xFF00 are reserved for the protocol.
// ---------------------------------------------------------------------------

/// No void.
#[constant]
pub const VOID_REASON_NONE: u16 = 0;

/// First code reserved for the protocol; template codes must be below it.
#[constant]
pub const VOID_REASON_PROTOCOL_MIN: u16 = 0xFF00;

/// `expire`: no outcome was posted by the resolve deadline.
#[constant]
pub const VOID_REASON_EXPIRED: u16 = 0xFF01;

/// `expire`: the arbiter did not rule within the maximum ruling period (R20).
#[constant]
pub const VOID_REASON_RULING_TIMEOUT: u16 = 0xFF02;

/// `rule_dispute`: the arbiter voided for a case the template does not map
/// (spec §12.10 completeness rule).
#[constant]
pub const VOID_REASON_ARBITER: u16 = 0xFF03;

// ---------------------------------------------------------------------------
// Account layout version, written to every account at creation.
// ---------------------------------------------------------------------------

/// Current layout version of every account type.
#[constant]
pub const LAYOUT_VERSION: u8 = 1;
