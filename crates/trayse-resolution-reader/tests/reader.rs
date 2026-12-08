//! The reader against records the Resolution program's own type writes:
//! layout parity, then every check `read_final` makes.

use anchor_lang::prelude::*;
use trayse_resolution::state as program;
use trayse_resolution_reader::{
    integrator_address, read_final, resolution_address, FinalResult, ReaderError, Resolution,
    ResolutionState, RulingKind, ID,
};

const MARKET_REF: [u8; 32] = [7; 32];

fn integrator() -> Pubkey {
    integrator_address(&Pubkey::new_from_array([3; 32]))
}

/// A record written by the program's own type, every field distinct.
fn program_record(state: program::ResolutionState, void: bool) -> (Pubkey, Vec<u8>) {
    let integrator = integrator();
    let (key, bump) = resolution_address(&integrator, &MARKET_REF);
    let record = program::Resolution {
        layout_version: 1,
        bump,
        integrator,
        market_ref: MARKET_REF,
        template: Pubkey::new_from_array([9; 32]),
        template_id: [b'f'; 48],
        template_version: 513,
        parameter_commitment: [0xC0; 32],
        declared_creator: Pubkey::new_from_array([4; 32]),
        outcome_count: 3,
        trading_cutoff: 1_765_310_400,
        earliest_resolution: 1_765_317_600,
        resolve_deadline: 1_765_922_400,
        restricted: true,
        price: program::PriceParams {
            feed_id: [0xEE; 32],
            strike_price: -4_715_800_000_000,
            strike_expo: -8,
        },
        registered_at: 1_765_200_000,
        state,
        posted_outcome: 2,
        posted_void: void,
        posted_void_reason: 5,
        evidence_hash: [0xAB; 32],
        posted_by: Pubkey::new_from_array([5; 32]),
        posted_at: 1_765_318_000,
        dispute_deadline: 1_765_404_400,
        disputed_at: 0,
        dispute_count: 70_000,
        arbiter_review: true,
        ruling: program::RulingKind::Correct,
        ruling_reasons_hash: [0xCD; 32],
        outcome: 1,
        void,
        void_reason: if void { 4 } else { 0 },
        final_at: 1_765_404_500,
    };
    let mut data = Vec::new();
    anchor_lang::AccountSerialize::try_serialize(&record, &mut data).unwrap();
    // The program allocates exactly the declared space.
    assert_eq!(
        data.len(),
        8 + <program::Resolution as anchor_lang::Space>::INIT_SPACE
    );
    (key, data)
}

fn code(e: anchor_lang::error::Error) -> u32 {
    match e {
        anchor_lang::error::Error::AnchorError(a) => a.error_code_number,
        other => panic!("not an Anchor error: {other:?}"),
    }
}

fn expect(r: Result<FinalResult>, want: ReaderError) {
    assert_eq!(code(r.unwrap_err()), u32::from(want));
}

fn read(key: &Pubkey, owner: &Pubkey, data: &mut [u8], integrator: &Pubkey) -> Result<FinalResult> {
    let mut lamports = 1_000_000u64;
    let info = AccountInfo::new(key, false, false, &mut lamports, data, owner, false);
    read_final(&info, integrator, &MARKET_REF)
}

#[test]
fn identity_matches_the_program() {
    assert_eq!(ID, trayse_resolution::ID);
    assert_eq!(
        Resolution::DISCRIMINATOR,
        program::Resolution::DISCRIMINATOR
    );
    assert_eq!(
        trayse_resolution_reader::RESOLUTION_SEED,
        trayse_resolution::constants::RESOLUTION_SEED
    );
    assert_eq!(
        trayse_resolution_reader::INTEGRATOR_SEED,
        trayse_resolution::constants::INTEGRATOR_SEED
    );
}

#[test]
fn every_field_reads_as_the_program_wrote_it() {
    let (_, data) = program_record(program::ResolutionState::Final, false);
    let r = Resolution::try_deserialize(&mut &data[..]).unwrap();
    // Round trip: the reader writes back the very same bytes.
    let mut again = Vec::new();
    r.try_serialize(&mut again).unwrap();
    assert_eq!(again, data);
    assert_eq!(r.template_version, 513);
    assert_eq!(r.price.strike_price, -4_715_800_000_000);
    assert_eq!(r.price.strike_expo, -8);
    assert_eq!(r.dispute_count, 70_000);
    assert_eq!(r.ruling, RulingKind::Correct);
    assert_eq!(r.state, ResolutionState::Final);
    assert_eq!(r.evidence_hash, [0xAB; 32]);
    assert_eq!((r.outcome, r.void, r.final_at), (1, false, 1_765_404_500));
}

#[test]
fn every_state_and_ruling_decodes() {
    use program::ResolutionState as P;
    for (p, want) in [
        (P::Registered, ResolutionState::Registered),
        (P::OutcomePosted, ResolutionState::OutcomePosted),
        (P::Disputed, ResolutionState::Disputed),
        (P::Final, ResolutionState::Final),
        (P::Cancelled, ResolutionState::Cancelled),
    ] {
        let (_, data) = program_record(p, false);
        assert_eq!(
            Resolution::try_deserialize(&mut &data[..]).unwrap().state,
            want
        );
    }
}

#[test]
fn final_outcome_is_read() {
    let (key, mut data) = program_record(program::ResolutionState::Final, false);
    let r = read(&key, &ID, &mut data, &integrator()).unwrap();
    assert_eq!(r, FinalResult::Outcome(1));
    assert_eq!(
        (r.outcome(), r.is_void(), r.void_reason()),
        (Some(1), false, None)
    );
}

#[test]
fn final_void_is_read() {
    let (key, mut data) = program_record(program::ResolutionState::Final, true);
    let r = read(&key, &ID, &mut data, &integrator()).unwrap();
    assert_eq!(r, FinalResult::Void { reason: 4 });
    assert_eq!(
        (r.outcome(), r.is_void(), r.void_reason()),
        (None, true, Some(4))
    );
}

#[test]
fn not_final_is_refused_in_every_other_state() {
    use program::ResolutionState as P;
    for s in [P::Registered, P::OutcomePosted, P::Disputed, P::Cancelled] {
        let (key, mut data) = program_record(s, false);
        expect(
            read(&key, &ID, &mut data, &integrator()),
            ReaderError::NotFinal,
        );
    }
}

#[test]
fn another_owner_is_refused() {
    // Same bytes, a copy owned by an attacker's program.
    let (key, mut data) = program_record(program::ResolutionState::Final, false);
    let fake_owner = Pubkey::new_from_array([0xFF; 32]);
    expect(
        read(&key, &fake_owner, &mut data, &integrator()),
        ReaderError::WrongOwner,
    );
}

#[test]
fn a_record_at_another_address_is_refused() {
    // A genuine final record, but for another market, passed in place of ours.
    let (_, mut data) = program_record(program::ResolutionState::Final, false);
    let elsewhere = Pubkey::new_from_array([0x11; 32]);
    expect(
        read(&elsewhere, &ID, &mut data, &integrator()),
        ReaderError::WrongAddress,
    );
}

#[test]
fn another_integrators_record_is_refused() {
    let (key, mut data) = program_record(program::ResolutionState::Final, false);
    let other = integrator_address(&Pubkey::new_from_array([8; 32]));
    expect(
        read(&key, &ID, &mut data, &other),
        ReaderError::WrongBinding,
    );
}

#[test]
fn another_account_type_is_refused() {
    let (key, mut data) = program_record(program::ResolutionState::Final, false);
    data[..8].copy_from_slice(program::Integrator::DISCRIMINATOR);
    expect(
        read(&key, &ID, &mut data, &integrator()),
        ReaderError::NotAResolution,
    );
    let mut short = vec![0u8; 4];
    expect(
        read(&key, &ID, &mut short, &integrator()),
        ReaderError::NotAResolution,
    );
}

#[test]
fn an_unknown_layout_is_refused() {
    let (key, mut data) = program_record(program::ResolutionState::Final, false);
    data[8] = 2; // layout_version
    expect(
        read(&key, &ID, &mut data, &integrator()),
        ReaderError::UnsupportedLayout,
    );
}

#[test]
fn error_codes_are_outside_anchors_default_range() {
    assert_eq!(u32::from(ReaderError::WrongOwner), 7100);
    assert_eq!(u32::from(ReaderError::NotFinal), 7105);
}
