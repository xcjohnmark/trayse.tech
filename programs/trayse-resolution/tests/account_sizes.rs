//! Account sizes are part of the interface: `docs/protocol/accounts.md`
//! documents them and clients budget rent from them. This test fails if a
//! layout change is not reflected there.

use anchor_lang::prelude::borsh;
use anchor_lang::prelude::Pubkey;
use anchor_lang::Space;
use trayse_resolution::constants::*;
use trayse_resolution::state::*;

const DISCRIMINATOR: usize = 8;

#[test]
fn account_sizes_match_documentation() {
    assert_eq!(DISCRIMINATOR + ProtocolConfig::INIT_SPACE, 196);
    assert_eq!(DISCRIMINATOR + Resolver::INIT_SPACE, 59);
    assert_eq!(DISCRIMINATOR + Template::INIT_SPACE, 573);
    assert_eq!(DISCRIMINATOR + Integrator::INIT_SPACE, 51);
    assert_eq!(DISCRIMINATOR + Resolution::INIT_SPACE, 441);
    assert_eq!(DISCRIMINATOR + Dispute::INIT_SPACE, 131);
}

#[test]
fn stored_enums_are_one_byte() {
    // Unit-only enums keep every account field at a fixed offset.
    assert_eq!(ResolutionState::INIT_SPACE, 1);
    assert_eq!(borsh::to_vec(&ResolutionState::Cancelled).unwrap().len(), 1);
    assert_eq!(RulingKind::INIT_SPACE, 1);
    assert_eq!(TemplateStatus::INIT_SPACE, 1);
    assert_eq!(DisputeState::INIT_SPACE, 1);
}

#[test]
fn template_id_splits_into_valid_seeds() {
    // Seed lengths are checked at compile time in constants.rs; this derives
    // a real address from a full-length identifier.
    let id = [7u8; TEMPLATE_ID_LEN];
    let version = 1u16.to_le_bytes();
    let (pda, _) = Pubkey::find_program_address(
        &[
            TEMPLATE_SEED,
            &id[..TEMPLATE_ID_SEED_SPLIT],
            &id[TEMPLATE_ID_SEED_SPLIT..],
            &version,
        ],
        &::trayse_resolution::ID,
    );
    assert_ne!(pda, Pubkey::default());
}

#[test]
fn reserved_void_reasons_are_above_template_range() {
    for code in [
        VOID_REASON_EXPIRED,
        VOID_REASON_RULING_TIMEOUT,
        VOID_REASON_ARBITER,
    ] {
        assert!(code >= VOID_REASON_PROTOCOL_MIN);
    }
    assert_eq!(VOID_REASON_NONE, 0);
}

#[test]
fn resolution_settlement_fields_sit_at_documented_offsets() {
    // Offsets in docs/protocol/accounts.md include the 8-byte discriminator;
    // borsh output here does not, hence `- 8`.
    let record = Resolution {
        layout_version: LAYOUT_VERSION,
        bump: 255,
        integrator: Pubkey::new_from_array([1; 32]),
        market_ref: [2; MARKET_REF_LEN],
        template: Pubkey::new_from_array([3; 32]),
        template_id: [4; TEMPLATE_ID_LEN],
        template_version: 1,
        parameter_commitment: [5; HASH_LEN],
        declared_creator: Pubkey::new_from_array([6; 32]),
        outcome_count: 2,
        trading_cutoff: 10,
        earliest_resolution: 20,
        resolve_deadline: 30,
        restricted: false,
        price: PriceParams::default(),
        registered_at: 1,
        state: ResolutionState::Final,
        posted_outcome: 1,
        posted_void: false,
        posted_void_reason: 0,
        evidence_hash: [7; HASH_LEN],
        posted_by: Pubkey::new_from_array([8; 32]),
        posted_at: 25,
        dispute_deadline: 26,
        disputed_at: 0,
        dispute_count: 0,
        arbiter_review: false,
        ruling: RulingKind::None,
        ruling_reasons_hash: [0; HASH_LEN],
        outcome: 1,
        void: true,
        void_reason: 0xBEEF,
        final_at: 0x0102_0304_0506_0708,
    };
    let bytes = borsh::to_vec(&record).unwrap();
    assert_eq!(bytes.len() + 8, 441);
    assert_eq!(bytes[10 - 8..42 - 8], [1u8; 32]); // integrator
    assert_eq!(bytes[188 - 8..220 - 8], [6u8; 32]); // declared_creator
    assert_eq!(bytes[298 - 8], ResolutionState::Final as u8); // state
    assert_eq!(bytes[429 - 8], 1); // outcome
    assert_eq!(bytes[430 - 8], 1); // void
    assert_eq!(bytes[431 - 8..433 - 8], 0xBEEFu16.to_le_bytes()); // void_reason
    assert_eq!(
        bytes[433 - 8..441 - 8],
        0x0102_0304_0506_0708i64.to_le_bytes()
    ); // final_at
}
