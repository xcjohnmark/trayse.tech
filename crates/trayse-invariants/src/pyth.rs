//! A mock Pyth `PriceUpdateV2` account, written byte for byte.
//!
//! The Pyth SDK is not a dependency (Phase 1.4 left the choice between the
//! SDK and a hand-written layout to Phase 2.2); this module writes the bytes
//! itself. Layout verified on 7 Dec 2026 against Pyth's official source:
//!
//! * `pyth-crosschain/target_chains/solana/pyth_solana_receiver_sdk/src/price_update.rs`
//!   (`main` branch): `#[account] pub struct PriceUpdateV2 { write_authority:
//!   Pubkey, verification_level: VerificationLevel, price_message:
//!   PriceFeedMessage, posted_slot: u64 }`, with `VerificationLevel` a
//!   derived-Borsh enum `Partial { num_signatures: u8 }` (variant 0) and
//!   `Full` (variant 1), and `LEN = 8 + 32 + 2 + 32 + 8 + 8 + 4 + 8 + 8 + 8 +
//!   8 + 8` (134). `Full` serialises as one byte, so a fully verified update
//!   uses 133 bytes of the 134-byte account.
//! * `pyth-crosschain/pythnet/pythnet_sdk/src/messages.rs`: `PriceFeedMessage
//!   { feed_id: [u8; 32], price: i64, conf: u64, exponent: i32, publish_time:
//!   i64, prev_publish_time: i64, ema_price: i64, ema_conf: u64 }` (Borsh, in
//!   that order).
//! * `pyth-crosschain/target_chains/solana/pyth_solana_receiver_sdk/src/lib.rs`:
//!   receiver program id `rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ`
//!   (`declare_id!` without the `pro-compatible` feature; with it the id is
//!   `rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp`, see [`RECEIVER_PRO_COMPATIBLE`]).
//!   Phase 2.2 must confirm which receiver the deployed program accepts.
//! * The discriminator is Anchor's account discriminator,
//!   `sha256("account:PriceUpdateV2")[..8]`.

use anchor_lang::prelude::Pubkey;

use crate::harness::Harness;

/// Pyth Solana Receiver program (owner of `PriceUpdateV2` accounts).
pub const RECEIVER_ID: Pubkey = anchor_lang::pubkey!("rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ");

/// Receiver id of the SDK built with its `pro-compatible` feature.
pub const RECEIVER_PRO_COMPATIBLE: Pubkey =
    anchor_lang::pubkey!("rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp");

/// `PriceUpdateV2::LEN`.
pub const PRICE_UPDATE_V2_LEN: usize = 8 + 32 + 2 + 32 + 8 + 8 + 4 + 8 + 8 + 8 + 8 + 8;

/// Anchor discriminator of `PriceUpdateV2`.
pub fn discriminator() -> [u8; 8] {
    let h = trayse_commit::sha256(b"account:PriceUpdateV2");
    h[..8].try_into().unwrap()
}

/// Verification level of an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verification {
    Partial { num_signatures: u8 },
    Full,
}

/// One price update.
#[derive(Clone, Copy, Debug)]
pub struct PriceUpdate {
    pub write_authority: Pubkey,
    pub verification: Verification,
    pub feed_id: [u8; 32],
    pub price: i64,
    pub conf: u64,
    pub exponent: i32,
    pub publish_time: i64,
    pub prev_publish_time: i64,
    pub ema_price: i64,
    pub ema_conf: u64,
    pub posted_slot: u64,
}

impl PriceUpdate {
    /// A fully verified update of `feed_id` at `price × 10^exponent`, the
    /// first one at or after `expiry`: `prev_publish_time < expiry <=
    /// publish_time` (§14.2; the template's `first_update` definition).
    pub fn first_at_or_after(feed_id: [u8; 32], price: i64, exponent: i32, expiry: i64) -> Self {
        PriceUpdate {
            write_authority: Pubkey::new_from_array([0x11; 32]),
            verification: Verification::Full,
            feed_id,
            price,
            conf: 1_000,
            exponent,
            publish_time: expiry,
            prev_publish_time: expiry - 1,
            ema_price: price,
            ema_conf: 1_000,
            posted_slot: 1,
        }
    }

    /// Borsh bytes of the account (discriminator included), padded to
    /// [`PRICE_UPDATE_V2_LEN`].
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut d = Vec::with_capacity(PRICE_UPDATE_V2_LEN);
        d.extend_from_slice(&discriminator());
        d.extend_from_slice(self.write_authority.as_ref());
        match self.verification {
            Verification::Partial { num_signatures } => {
                d.push(0);
                d.push(num_signatures);
            }
            Verification::Full => d.push(1),
        }
        d.extend_from_slice(&self.feed_id);
        d.extend_from_slice(&self.price.to_le_bytes());
        d.extend_from_slice(&self.conf.to_le_bytes());
        d.extend_from_slice(&self.exponent.to_le_bytes());
        d.extend_from_slice(&self.publish_time.to_le_bytes());
        d.extend_from_slice(&self.prev_publish_time.to_le_bytes());
        d.extend_from_slice(&self.ema_price.to_le_bytes());
        d.extend_from_slice(&self.ema_conf.to_le_bytes());
        d.extend_from_slice(&self.posted_slot.to_le_bytes());
        assert!(d.len() <= PRICE_UPDATE_V2_LEN);
        d.resize(PRICE_UPDATE_V2_LEN, 0);
        d
    }
}

impl Harness {
    /// Writes a `PriceUpdateV2` at a new address owned by `owner` (normally
    /// [`RECEIVER_ID`]; anything else for a substituted account).
    pub fn write_price_update(&mut self, update: &PriceUpdate, owner: Pubkey) -> Pubkey {
        let address = Pubkey::new_unique();
        self.set_raw(address, owner, update.to_bytes());
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_sdk() {
        assert_eq!(PRICE_UPDATE_V2_LEN, 134);
        let u = PriceUpdate::first_at_or_after([9; 32], 123, -8, 1_000);
        let b = u.to_bytes();
        assert_eq!(b.len(), 134);
        assert_eq!(b[..8], discriminator());
        assert_eq!(b[40], 1, "Full is variant 1");
        assert_eq!(b[41..73], [9; 32], "feed id follows the 1-byte Full level");
        assert_eq!(b[73..81], 123i64.to_le_bytes());
        let p = PriceUpdate {
            verification: Verification::Partial { num_signatures: 3 },
            ..u
        };
        let b = p.to_bytes();
        assert_eq!(
            b[40..42],
            [0, 3],
            "Partial is variant 0 with num_signatures"
        );
        assert_eq!(b[42..74], [9; 32]);
    }
}
