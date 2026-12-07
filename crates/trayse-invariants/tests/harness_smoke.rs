//! Checks of the harness itself (not invariants): programs load, the
//! ProgramData fixture satisfies both `initialize` constraints, seeded
//! accounts decode, and the stub handlers are reached.

use anchor_lang::error::ErrorCode as Anchor;
use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketSpec, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix, r, res_ix};
use trayse_invariants::{harness, pda};
use trayse_markets::MarketsError;
use trayse_resolution::ResolutionError;

#[test]
fn programs_load_with_upgrade_authority_fixture() {
    let h = harness!();
    for program in [trayse_resolution::ID, trayse_markets::ID] {
        assert!(h.svm.get_account(&program).unwrap().executable);
        let data = h.data(&pda::programdata(&program));
        assert_eq!(data[12], 1, "upgrade authority is set");
        assert_eq!(&data[13..45], h.upgrade_authority.pubkey().as_ref());
    }
}

/// With the upgrade authority signing, every `initialize` account
/// constraint passes and the handler runs: the Resolution program (Phase
/// 2.1) creates its configuration; the Markets stub returns
/// `NotImplemented`. This is what proves the ProgramData fixture is right.
///
/// The outsider goes first: once the configuration exists, a second
/// `initialize` fails earlier, in Anchor's `init` (account already in use).
#[test]
fn initialize_reaches_the_handler_only_for_the_upgrade_authority() {
    let mut h = harness!();
    let outsider = h.funded();
    let params = trayse_invariants::fixtures::protocol_params(&h);
    let ix = res_ix(
        r::initialize(outsider.pubkey(), h.mint, h.treasury),
        trayse_resolution::instruction::Initialize { _params: params },
    );
    h.send(&[ix], &[&outsider]).expect_res(
        ResolutionError::NotUpgradeAuthority,
        "resolution initialize by outsider",
    );

    let params = trayse_invariants::fixtures::app_params(&h);
    let ix = mkt_ix(
        m::initialize(outsider.pubkey(), h.mint, h.fee_destination),
        trayse_markets::instruction::Initialize { _params: params },
    );
    h.send(&[ix], &[&outsider]).expect_mkt(
        MarketsError::NotUpgradeAuthority,
        "markets initialize by outsider",
    );
    assert!(!h.exists(&pda::res_config()), "outsider created nothing");

    h.init_protocol()
        .expect_ok("resolution initialize by upgrade authority");
    let config: trayse_resolution::ProtocolConfig = h.get(&pda::res_config());
    assert_eq!(config.governance, h.governance.pubkey());
    h.init_app().expect_mkt(
        MarketsError::NotImplemented,
        "markets initialize by upgrade authority",
    );
}

#[test]
fn seeded_environment_decodes_and_reaches_handlers() {
    let mut e = Env::seeded(harness!());
    let config: trayse_resolution::ProtocolConfig = e.h.get(&pda::res_config());
    assert_eq!(config.governance, e.h.governance.pubkey());
    let t = trayse_invariants::fixtures::crypto_gte();
    let template: trayse_resolution::Template = e.h.get(&t.address());
    assert_eq!(template.feed_count, 3);
    assert_eq!(
        template.registration_mode,
        trayse_resolution::RegistrationMode::Permissionless
    );

    let cutoff = e.h.now() + WEEK;
    let mr = e.seed_market(
        &e.creator.pubkey(),
        &MarketSpec::crypto_public(cutoff),
        Some(100 * USDC),
    );
    let market = e.h.market(&mr);
    assert_eq!(market.phase, trayse_markets::MarketPhase::Open);
    assert_eq!(e.h.balance(&mr.vault), 100 * USDC);
    let record = e.h.record(&mr.record);
    assert_eq!(record.declared_creator, e.creator.pubkey());

    // A seeded open market passes every `buy` constraint: the stub runs.
    let (trader, ta) = e.trader(1_000 * USDC);
    e.h.buy(&trader, &ta, &mr, 0, 10 * USDC, 0)
        .expect_mkt(MarketsError::NotImplemented, "buy on a seeded market");
    // An unknown resolver PDA fails deserialisation.
    let stranger = e.h.funded();
    e.h.post_outcome(&stranger, &mr.record, &t.address(), mr.outcome(0))
        .expect_anchor(
            Anchor::AccountNotInitialized,
            "post_outcome by a non-resolver",
        );
}

/// The harness refuses a transaction whose blockhash has expired, and one
/// whose signed message was changed after signing (INV-14's approval
/// tests rely on both).
#[test]
fn expired_blockhash_and_tampered_message_are_refused() {
    use solana_transaction_error::TransactionError;
    let mut h = harness!();
    let payer = h.funded();
    let ix = res_ix(
        r::finalize(solana_keypair::Keypair::new().pubkey()),
        trayse_resolution::instruction::Finalize {},
    );
    let tx = h.build_tx(std::slice::from_ref(&ix), &[&payer]);
    h.svm.expire_blockhash();
    h.send_tx(tx)
        .expect_tx_error(TransactionError::BlockhashNotFound, "expired blockhash");

    let mut tx = h.build_tx(&[ix], &[&payer]);
    tx.message.instructions[0].data[0] ^= 1;
    h.send_tx(tx)
        .expect_tx_error(TransactionError::SignatureFailure, "tampered message");
}

/// Two transactions sent without moving the clock land in the same slot
/// (INV-12's race model).
#[test]
fn consecutive_transactions_share_a_slot_until_the_clock_moves() {
    let mut h = harness!();
    let a = h.funded();
    let slot = h.slot();
    let ix = res_ix(
        r::finalize(solana_keypair::Keypair::new().pubkey()),
        trayse_resolution::instruction::Finalize {},
    );
    let _ = h.send(std::slice::from_ref(&ix), &[&a]);
    let _ = h.send(&[ix], &[&a]);
    assert_eq!(h.slot(), slot);
    h.warp(1);
    assert_eq!(h.slot(), slot + 1);
}
