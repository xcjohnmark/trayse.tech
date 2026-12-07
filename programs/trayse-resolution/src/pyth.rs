//! Reading a Pyth `PriceUpdateV2` account and comparing prices exactly
//! (spec §12.4, §14.2; Phase 2.2).
//!
//! The account is parsed by hand rather than through
//! `pyth-solana-receiver-sdk` (**[Proposed]**, docs/protocol/accounts.md):
//! the program reads seven fixed-offset fields, and the SDK would add a
//! dependency tree that is not build-tested against the pinned toolchain.
//! The layout was checked against Pyth's source on 7 Dec 2026:
//!
//! * `pyth_solana_receiver_sdk/src/price_update.rs`: `#[account] struct
//!   PriceUpdateV2 { write_authority: Pubkey, verification_level:
//!   VerificationLevel, price_message: PriceFeedMessage, posted_slot: u64 }`,
//!   `VerificationLevel` = Borsh enum `Partial { num_signatures: u8 }` (0) |
//!   `Full` (1).
//! * `pythnet_sdk/src/messages.rs`: `PriceFeedMessage { feed_id: [u8; 32],
//!   price: i64, conf: u64, exponent: i32, publish_time: i64,
//!   prev_publish_time: i64, ema_price: i64, ema_conf: u64 }`.
//!
//! Only `Full` updates are accepted, so the message always starts at byte 41.

use core::cmp::Ordering;

use anchor_lang::prelude::*;

/// Pyth Solana Receiver ("Pyth Core"), upgraded in place on 26 Aug 2026.
pub const PYTH_RECEIVER_ID: Pubkey = pubkey!("rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ");

/// "Pyth Core Compatible" receiver: same interface, deployed by Pyth before
/// the upgrade. Pyth's contract-address page says both work. **[Proposed]**
/// Both are accepted as owners of a `PriceUpdateV2`.
pub const PYTH_RECEIVER_COMPATIBLE_ID: Pubkey =
    pubkey!("rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp");

/// Anchor discriminator of `PriceUpdateV2`: `sha256("account:PriceUpdateV2")[..8]`.
pub const PRICE_UPDATE_V2_DISCRIMINATOR: [u8; 8] = [34, 241, 35, 99, 157, 126, 244, 205];

/// Seconds after the expiry in which the settling update must be published
/// (`collection_and_verification.price_window_seconds` of the
/// `crypto.price_at_time.*@1` specifications; Pyth's historical endpoint
/// searches at most five minutes past the requested time).
pub const PYTH_PRICE_WINDOW_SECS: i64 = 300;

/// Minimum time between the expiry (`earliest_resolution`) and the resolve
/// deadline of an on-chain-verified record: the price templates'
/// `resolution_deadline` of `expiry_utc + 24 hours`. **[Proposed]**
pub const PYTH_MIN_RESOLVE_PERIOD_SECS: i64 = 24 * 60 * 60;

/// Domain tag of the on-chain evidence hash of a Pyth-settled record
/// (equal to `trayse_commit::PYTH_PRICE_EVIDENCE_TAG`).
pub const PYTH_EVIDENCE_TAG: &[u8] = b"trayse.evidence.pyth_price_message.v1";

/// Offsets in the account data (after the 8-byte discriminator,
/// `write_authority` 32 bytes, then the verification level).
const LEVEL_OFFSET: usize = 8 + 32;
const FULL_MESSAGE_OFFSET: usize = LEVEL_OFFSET + 1;
/// Borsh size of `PriceFeedMessage`.
pub const PRICE_MESSAGE_LEN: usize = 32 + 8 + 8 + 4 + 8 + 8 + 8 + 8;
const VERIFICATION_FULL: u8 = 1;

/// The fields of a fully verified update that settlement uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifiedPrice {
    pub feed_id: [u8; 32],
    pub price: i64,
    pub conf: u64,
    pub exponent: i32,
    pub publish_time: i64,
    pub prev_publish_time: i64,
    /// The raw Borsh `PriceFeedMessage` (84 bytes), hashed as evidence.
    pub message: [u8; PRICE_MESSAGE_LEN],
}

/// Why an account is not a usable update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Not owned by a Pyth receiver program.
    WrongOwner,
    /// Too short, or not a `PriceUpdateV2`.
    NotPriceUpdate,
    /// Partially verified (or an unknown level).
    NotFullyVerified,
}

/// Parses a `PriceUpdateV2` owned by a Pyth receiver and fully verified.
pub fn parse_full_update(
    owner: &Pubkey,
    data: &[u8],
) -> core::result::Result<VerifiedPrice, ParseError> {
    if *owner != PYTH_RECEIVER_ID && *owner != PYTH_RECEIVER_COMPATIBLE_ID {
        return Err(ParseError::WrongOwner);
    }
    if data.len() <= LEVEL_OFFSET || data[..8] != PRICE_UPDATE_V2_DISCRIMINATOR {
        return Err(ParseError::NotPriceUpdate);
    }
    if data[LEVEL_OFFSET] != VERIFICATION_FULL {
        return Err(ParseError::NotFullyVerified);
    }
    let m = data
        .get(FULL_MESSAGE_OFFSET..FULL_MESSAGE_OFFSET + PRICE_MESSAGE_LEN)
        .ok_or(ParseError::NotPriceUpdate)?;
    let mut message = [0u8; PRICE_MESSAGE_LEN];
    message.copy_from_slice(m);
    let mut feed_id = [0u8; 32];
    feed_id.copy_from_slice(&m[0..32]);
    Ok(VerifiedPrice {
        feed_id,
        price: i64::from_le_bytes(arr8(&m[32..40])),
        conf: u64::from_le_bytes(arr8(&m[40..48])),
        exponent: i32::from_le_bytes([m[48], m[49], m[50], m[51]]),
        publish_time: i64::from_le_bytes(arr8(&m[52..60])),
        prev_publish_time: i64::from_le_bytes(arr8(&m[60..68])),
        message,
    })
}

fn arr8(s: &[u8]) -> [u8; 8] {
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    a
}

/// Compares `a × 10^ea` with `b × 10^eb` exactly, for any exponents.
pub fn cmp_scaled(a: i64, ea: i32, b: i64, eb: i32) -> Ordering {
    // Signs decide unless both are non-zero with the same sign.
    let (sa, sb) = (a.signum(), b.signum());
    if sa != sb || sa == 0 {
        return sa.cmp(&sb);
    }
    // Same non-zero sign: compare magnitudes, reversing for negatives.
    let mag = cmp_scaled_magnitude(a.unsigned_abs(), ea, b.unsigned_abs(), eb);
    if sa > 0 {
        mag
    } else {
        mag.reverse()
    }
}

/// Compares `a × 10^ea` with `b × 10^eb` for `a, b > 0`.
fn cmp_scaled_magnitude(a: u64, ea: i32, b: u64, eb: i32) -> Ordering {
    // Scale the side with the larger exponent up by 10^d. A u64 is below
    // 10^20, so for d >= 20 that side is larger (it is at least 10^20).
    let d = i64::from(ea) - i64::from(eb);
    match d.cmp(&0) {
        Ordering::Equal => a.cmp(&b),
        Ordering::Greater => scaled_vs(a, d as u32, b),
        Ordering::Less => scaled_vs(b, d.unsigned_abs() as u32, a).reverse(),
    }
}

/// Compares `x × 10^d` (x > 0, d > 0) with `y`.
fn scaled_vs(x: u64, d: u32, y: u64) -> Ordering {
    if d >= 20 {
        return Ordering::Greater;
    }
    // x < 2^64 and 10^19 < 2^64, so the product fits in u128.
    let lhs = u128::from(x) * 10u128.pow(d);
    lhs.cmp(&u128::from(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(level: &[u8], price: i64, expo: i32) -> Vec<u8> {
        let mut d = PRICE_UPDATE_V2_DISCRIMINATOR.to_vec();
        d.extend_from_slice(&[7u8; 32]);
        d.extend_from_slice(level);
        d.extend_from_slice(&[9u8; 32]);
        d.extend_from_slice(&price.to_le_bytes());
        d.extend_from_slice(&55u64.to_le_bytes());
        d.extend_from_slice(&expo.to_le_bytes());
        d.extend_from_slice(&1_000i64.to_le_bytes());
        d.extend_from_slice(&999i64.to_le_bytes());
        d.extend_from_slice(&0i64.to_le_bytes());
        d.extend_from_slice(&0u64.to_le_bytes());
        d.extend_from_slice(&1u64.to_le_bytes());
        d.resize(134, 0);
        d
    }

    #[test]
    fn discriminator_is_anchors() {
        let h = solana_sha256_hasher::hash(b"account:PriceUpdateV2");
        assert_eq!(h.to_bytes()[..8], PRICE_UPDATE_V2_DISCRIMINATOR);
    }

    #[test]
    fn parses_a_full_update() {
        let p = parse_full_update(&PYTH_RECEIVER_ID, &update(&[1], -42, -8)).unwrap();
        assert_eq!(p.feed_id, [9u8; 32]);
        assert_eq!((p.price, p.conf, p.exponent), (-42, 55, -8));
        assert_eq!((p.publish_time, p.prev_publish_time), (1_000, 999));
        assert_eq!(p.message[..32], [9u8; 32]);
        assert!(parse_full_update(&PYTH_RECEIVER_COMPATIBLE_ID, &update(&[1], 1, 0)).is_ok());
    }

    #[test]
    fn rejects_bad_accounts() {
        let good = update(&[1], 1, 0);
        assert_eq!(
            parse_full_update(&Pubkey::new_unique(), &good),
            Err(ParseError::WrongOwner)
        );
        assert_eq!(
            parse_full_update(&PYTH_RECEIVER_ID, &update(&[0, 5], 1, 0)),
            Err(ParseError::NotFullyVerified)
        );
        assert_eq!(
            parse_full_update(&PYTH_RECEIVER_ID, &update(&[2], 1, 0)),
            Err(ParseError::NotFullyVerified)
        );
        let mut wrong = good.clone();
        wrong[0] ^= 1;
        assert_eq!(
            parse_full_update(&PYTH_RECEIVER_ID, &wrong),
            Err(ParseError::NotPriceUpdate)
        );
        for len in [0, 8, 40, 41, 100, 124] {
            assert_eq!(
                parse_full_update(&PYTH_RECEIVER_ID, &good[..len]),
                Err(ParseError::NotPriceUpdate),
                "length {len}"
            );
        }
        assert!(parse_full_update(&PYTH_RECEIVER_ID, &good[..125]).is_ok());
    }

    #[test]
    fn exact_comparison() {
        use Ordering::*;
        // Same exponent.
        assert_eq!(cmp_scaled(5, -8, 5, -8), Equal);
        assert_eq!(cmp_scaled(4, -8, 5, -8), Less);
        // 100000.00000000 (expo -8) vs 100000 (expo 0).
        assert_eq!(cmp_scaled(10_000_000_000_000, -8, 100_000, 0), Equal);
        assert_eq!(cmp_scaled(9_999_999_999_999, -8, 100_000, 0), Less);
        assert_eq!(cmp_scaled(10_000_000_000_001, -8, 100_000, 0), Greater);
        assert_eq!(cmp_scaled(100_000, 0, 10_000_000_000_001, -8), Less);
        // Signs and zero.
        assert_eq!(cmp_scaled(0, -8, 0, 5), Equal);
        assert_eq!(cmp_scaled(-1, 30, 0, 0), Less);
        assert_eq!(cmp_scaled(1, -30, 0, 0), Greater);
        assert_eq!(cmp_scaled(-1, -8, 1, -30), Less);
        // Negatives reverse.
        assert_eq!(cmp_scaled(-2, 0, -1, 0), Less);
        assert_eq!(cmp_scaled(-10, 0, -1, 1), Equal);
        assert_eq!(cmp_scaled(-11, 0, -1, 1), Less);
        // Extremes: no overflow, exact at the boundary of the 10^19 scale.
        assert_eq!(cmp_scaled(1, 19, i64::MAX, 0), Greater);
        assert_eq!(cmp_scaled(i64::MAX, 0, 1, 19), Less);
        assert_eq!(cmp_scaled(i64::MAX, 19, i64::MAX, 0), Greater);
        assert_eq!(cmp_scaled(1, i32::MAX, i64::MAX, i32::MIN), Greater);
        assert_eq!(cmp_scaled(i64::MIN, 0, i64::MIN, 0), Equal);
        assert_eq!(cmp_scaled(i64::MIN, 0, -1, 19), Greater);
        assert_eq!(cmp_scaled(i64::MIN, 1, i64::MIN, 0), Less);
    }

    /// Against a big-number reference over many exponent pairs.
    #[test]
    fn comparison_matches_reference() {
        fn reference(a: i64, ea: i32, b: i64, eb: i32) -> Ordering {
            // a·10^(ea-m) vs b·10^(eb-m) with m = min exponent; both scale
            // factors are small here, so i128 holds them.
            let m = ea.min(eb);
            let x = i128::from(a) * 10i128.pow((ea - m) as u32);
            let y = i128::from(b) * 10i128.pow((eb - m) as u32);
            x.cmp(&y)
        }
        let values = [
            i64::MIN,
            -123_456_789,
            -1_000,
            -1,
            0,
            1,
            7,
            1_000,
            100_000,
            4_738_726_540_686,
            i64::MAX,
        ];
        for &a in &values {
            for &b in &values {
                for ea in -10i32..=8 {
                    for eb in -10i32..=8 {
                        if (ea - eb).abs() > 18 {
                            continue;
                        }
                        assert_eq!(
                            cmp_scaled(a, ea, b, eb),
                            reference(a, ea, b, eb),
                            "{a}e{ea} vs {b}e{eb}"
                        );
                    }
                }
            }
        }
    }
}
