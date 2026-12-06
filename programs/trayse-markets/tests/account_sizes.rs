//! Account sizes are part of the interface: `docs/protocol/accounts.md`
//! documents them and clients budget rent from them. This test fails if a
//! layout change is not reflected there.

use anchor_lang::prelude::borsh;
use anchor_lang::prelude::Pubkey;
use anchor_lang::Space;
use trayse_markets::constants::*;
use trayse_markets::state::*;
use trayse_markets::trayse_resolution;

const DISCRIMINATOR: usize = 8;

#[test]
fn account_sizes_match_documentation() {
    assert_eq!(DISCRIMINATOR + AppConfig::INIT_SPACE, 232);
    assert_eq!(DISCRIMINATOR + Creator::INIT_SPACE, 83);
    assert_eq!(DISCRIMINATOR + Channel::INIT_SPACE, 71);
    assert_eq!(DISCRIMINATOR + ChannelMember::INIT_SPACE, 83);
    assert_eq!(DISCRIMINATOR + MarketAccess::INIT_SPACE, 83);
    assert_eq!(DISCRIMINATOR + Market::INIT_SPACE, 364);
    assert_eq!(DISCRIMINATOR + Position::INIT_SPACE, 227);
}

#[test]
fn stored_enums_are_one_byte() {
    // Unit-only enums keep every account field at a fixed offset.
    assert_eq!(MarketPhase::INIT_SPACE, 1);
    assert_eq!(borsh::to_vec(&MarketPhase::Cancelled).unwrap().len(), 1);
    assert_eq!(Visibility::INIT_SPACE, 1);
    assert_eq!(CreatorStatus::INIT_SPACE, 1);
    assert_eq!(ChannelStatus::INIT_SPACE, 1);
    assert_eq!(MemberStatus::INIT_SPACE, 1);
    assert_eq!(AccessStatus::INIT_SPACE, 1);
    assert_eq!(FeeShare::INIT_SPACE, 1);
}

// Compile-time: the outcome bounds are consistent.
const _: () = assert!(MIN_OUTCOMES >= 2 && MIN_OUTCOMES <= MAX_OUTCOMES);

#[test]
fn outcome_arrays_hold_max_outcomes() {
    assert_eq!(OUTCOME_SLOTS, MAX_OUTCOMES as usize);
}

#[test]
fn default_price_band_is_valid_for_every_outcome_count() {
    // Mirrors trayse_lmsr::PriceBounds::validate for n = 2..=8.
    let (min, max) = (DEFAULT_PRICE_MIN_PPM as u64, DEFAULT_PRICE_MAX_PPM as u64);
    assert_eq!((min, max), (10_000, 990_000));
    for n in MIN_OUTCOMES as u64..=MAX_OUTCOMES as u64 {
        assert!(min >= 1 && min < max && max < PPM as u64);
        assert!(min * n <= PPM as u64 && max * n >= PPM as u64);
    }
}

#[test]
fn resolution_seeds_from_the_idl_match_the_resolution_program() {
    // `declare_program!` constants come from idls/trayse_resolution.json.
    assert_eq!(trayse_resolution::constants::RESOLUTION_SEED, b"resolution");
    assert_eq!(trayse_resolution::constants::INTEGRATOR_SEED, b"integrator");
    assert_eq!(trayse_resolution::constants::CONFIG_SEED, b"config");
    assert_eq!(
        trayse_resolution::ID.to_string(),
        "8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC"
    );
}

#[test]
fn pdas_derive_with_documented_seeds() {
    let program = trayse_markets::ID;
    let creator = Pubkey::new_from_array([1; 32]);
    let wallet = Pubkey::new_from_array([2; 32]);
    let number = u64::MAX.to_le_bytes();

    let (market, _) =
        Pubkey::find_program_address(&[MARKET_SEED, creator.as_ref(), &number], &program);
    let (channel, _) =
        Pubkey::find_program_address(&[CHANNEL_SEED, creator.as_ref(), &number], &program);
    // Same creator and number, different seed prefix: different accounts.
    assert_ne!(market, channel);

    let (access, _) = Pubkey::find_program_address(
        &[MARKET_ACCESS_SEED, market.as_ref(), wallet.as_ref()],
        &program,
    );
    let (position, _) =
        Pubkey::find_program_address(&[POSITION_SEED, market.as_ref(), wallet.as_ref()], &program);
    let (member, _) = Pubkey::find_program_address(
        &[CHANNEL_MEMBER_SEED, channel.as_ref(), wallet.as_ref()],
        &program,
    );
    let (vault, _) = Pubkey::find_program_address(&[VAULT_SEED, market.as_ref()], &program);
    let all = [market, channel, access, position, member, vault];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }

    // The Resolution record a market registers lives under the Resolution
    // program: ["resolution", integrator, market].
    let (authority, _) = Pubkey::find_program_address(&[INTEGRATOR_AUTHORITY_SEED], &program);
    let (integrator, _) = Pubkey::find_program_address(
        &[
            trayse_resolution::constants::INTEGRATOR_SEED,
            authority.as_ref(),
        ],
        &trayse_resolution::ID,
    );
    let (record, _) = Pubkey::find_program_address(
        &[
            trayse_resolution::constants::RESOLUTION_SEED,
            integrator.as_ref(),
            market.as_ref(),
        ],
        &trayse_resolution::ID,
    );
    assert_ne!(record, market);
}

#[test]
fn market_fields_sit_at_documented_offsets() {
    // Offsets in docs/protocol/accounts.md include the 8-byte discriminator;
    // borsh output here does not, hence `- 8`.
    let market = Market {
        layout_version: LAYOUT_VERSION,
        bump: 254,
        vault_bump: 253,
        creator: Pubkey::new_from_array([1; 32]),
        market_number: 7,
        visibility: Visibility::Private,
        channel: Pubkey::new_from_array([2; 32]),
        resolution: Pubkey::new_from_array([3; 32]),
        question_commitment: [4; HASH_LEN],
        rule_commitment: [0; HASH_LEN],
        outcome_count: 3,
        trading_cutoff: 100,
        fee_rate_bps: 200,
        creator_fee_share_bps: 5_000,
        price_min_ppm: DEFAULT_PRICE_MIN_PPM,
        price_max_ppm: DEFAULT_PRICE_MAX_PPM,
        phase: MarketPhase::SettledVoided,
        b: 1,
        q: [5; OUTCOME_SLOTS],
        reserve: 6,
        accrued_fees: 7,
        total_cost_basis: 8,
        funding: 9,
        winning_outcome: NO_OUTCOME,
        void_reason: 0xBEEF,
        refund_pool: 10,
        void_total_cost_basis: 11,
        refund_factor_ppm: 12,
        creator_leftover: 13,
        creator_withdrawn: false,
        creator_fees_claimed: false,
        app_fees_claimed: false,
        created_at: 1,
        funded_at: 2,
        settled_at: 3,
    };
    let bytes = borsh::to_vec(&market).unwrap();
    assert_eq!(bytes.len() + 8, 364);
    assert_eq!(bytes[11 - 8..43 - 8], [1u8; 32]); // creator
    assert_eq!(bytes[51 - 8], Visibility::Private as u8); // visibility
    assert_eq!(bytes[84 - 8..116 - 8], [3u8; 32]); // resolution
    assert_eq!(bytes[180 - 8], 3); // outcome_count
    assert_eq!(bytes[201 - 8], MarketPhase::SettledVoided as u8); // phase
    assert_eq!(bytes[210 - 8..218 - 8], 5u64.to_le_bytes()); // q[0]
    assert_eq!(bytes[306 - 8], NO_OUTCOME); // winning_outcome
    assert_eq!(bytes[307 - 8..309 - 8], 0xBEEFu16.to_le_bytes()); // void_reason
    assert_eq!(bytes[309 - 8..317 - 8], 10u64.to_le_bytes()); // refund_pool
    assert_eq!(bytes[317 - 8..325 - 8], 11u64.to_le_bytes()); // void_total_cost_basis
}
