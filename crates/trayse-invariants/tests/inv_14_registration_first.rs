//! INV-14. A market cannot exist without a registration, and rules are
//! approved before trading.
//!
//! §27: every Market account references a Resolution record created in the
//! same instruction. `buy` is impossible before funding, and funding is
//! impossible before the registration exists.
//!
//! **Registrar approval in the current interface** is a co-signature: the
//! registrar key signs the `register_resolution` (or `create_market`)
//! transaction, so the approval covers exactly that payload and lives as
//! long as the transaction's blockhash (`docs/protocol/accounts.md`).
//! U7 was decided for the co-signature on 8 Dec 2026 (the founder kept it
//! over an Ed25519 approval message checked by instruction introspection),
//! so the "expired", "mismatched", "wrong signer" and "replay" approval
//! tests below are the Phase 3.2.2 checks.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use solana_transaction_error::TransactionError;
use trayse_invariants::flows::{Env, MarketRef, MarketSpec, OkOrPanic, RecordRef, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix, r, res_ix};
use trayse_invariants::sim::Rng;
use trayse_invariants::{fixtures, harness, pda};
use trayse_markets as mkt;
use trayse_resolution::{self as res, ResolutionError as R};

// ---------------------------------------------------------------- Accept

/// The record of `mr` exists, is owned by the Resolution program, names
/// the market, and (while the market is Open and before resolution) is in
/// state Registered.
fn assert_registered(e: &Env, mr: &MarketRef) {
    assert_eq!(
        e.h.owner(&mr.record),
        Some(res::ID),
        "record owned by the Resolution program"
    );
    let m = e.h.market(mr);
    assert_eq!(m.resolution, mr.record);
    let r = e.h.record(&mr.record);
    assert_eq!(r.market_ref, mr.market.to_bytes());
    assert_eq!(r.integrator, pda::app_integrator());
    assert_eq!(r.state, res::ResolutionState::Registered);
}

/// Accept: `create_market` creates the Registered record in the same
/// instruction (one transaction, one instruction).
#[test]
fn accept_create_market_creates_registered_record_in_same_instruction() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let spec = MarketSpec::crypto_public(e.h.now() + WEEK);
    let (ix, mr) = e.h.create_market_ix(&creator.pubkey(), &spec, 1);
    assert!(!e.h.exists(&mr.record));
    e.h.send(&[ix], &[&creator]).expect_ok("create_market");
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::Unfunded);
    assert_registered(&e, &mr);
}

/// Accept: no sequence of instructions yields an Open market whose record
/// is absent or not Registered. A seeded random sequence of `create_market`,
/// `fund_market` (including twice), `cancel_market`, `buy` and `sell` on
/// several markets; after every step, every Open market is checked.
#[test]
fn accept_random_sequences_never_yield_open_market_without_registered_record() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let (t, ta) = e.trader(1_000_000 * USDC);
    let mut rng = Rng::new(0x1414);
    let mut markets: Vec<MarketRef> = Vec::new();
    for step in 0..120 {
        match rng.range(0, 4) {
            0 => {
                let spec = MarketSpec::crypto_public(e.h.now() + WEEK + step);
                let mr = e.h.create_market(&creator, &spec).ok_or_panic("create");
                markets.push(mr);
            }
            1 if !markets.is_empty() => {
                let mr = markets[rng.range(0, markets.len() as u64 - 1) as usize].clone();
                let _ =
                    e.h.fund_market(&creator, &cta, &mr, 10 * USDC + rng.range(0, 100 * USDC));
            }
            2 if !markets.is_empty() => {
                let mr = markets[rng.range(0, markets.len() as u64 - 1) as usize].clone();
                let funded = e.h.exists(&mr.vault);
                let _ = e.h.cancel_market(&creator, &cta, &mr, funded);
            }
            _ if !markets.is_empty() => {
                let mr = markets[rng.range(0, markets.len() as u64 - 1) as usize].clone();
                if rng.chance(1, 2) {
                    let _ = e.h.buy(
                        &t,
                        &ta,
                        &mr,
                        rng.range(0, 1) as u8,
                        rng.range(10_000, 50 * USDC),
                        0,
                    );
                } else if let Some(p) = e.h.position(&mr, &t.pubkey()) {
                    if p.shares[0] > 0 {
                        let _ = e.h.sell(&t, &ta, &mr, 0, rng.range(1, p.shares[0]), 0);
                    }
                }
            }
            _ => {}
        }
        for mr in &markets {
            assert_eq!(
                e.h.owner(&mr.record),
                Some(res::ID),
                "step {step}: every market has its record"
            );
            if e.h.market(mr).phase == mkt::MarketPhase::Open {
                assert_registered(&e, mr);
            }
        }
    }
    assert!(markets
        .iter()
        .any(|mr| e.h.market(mr).phase == mkt::MarketPhase::Open));
}

// ---------------------------------------------------------------- Statement

/// `buy` is impossible before funding. An unfunded market has no vault
/// (`fund_market` creates it), so `buy` fails while loading its accounts:
/// `AccountNotInitialized` on `vault`, before the `phase == Open`
/// constraint is reached. Passes today on a seeded unfunded market.
#[test]
fn statement_buy_before_funding_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let creator = e.creator.pubkey();
    let mr = e.seed_market(&creator, &MarketSpec::crypto_public(e.h.now() + WEEK), None);
    let (t, ta) = e.trader(100 * USDC);
    assert_no_vault_buy(e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0));
    assert!(e.h.position(&mr, &t.pubkey()).is_none());
}

#[test]
fn statement_buy_before_funding_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let mr =
        e.h.create_market(&creator, &MarketSpec::crypto_public(e.h.now() + WEEK))
            .ok_or_panic("create");
    let (t, ta) = e.trader(100 * USDC);
    assert_no_vault_buy(e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0));
}

fn assert_no_vault_buy(r: trayse_invariants::TxResult) {
    if let Err(f) = &r {
        assert!(
            f.logs().contains("caused by account: vault"),
            "logs:
{}",
            f.logs()
        );
    }
    r.expect_anchor(Anchor::AccountNotInitialized, "buy on an unfunded market");
}

/// Funding is impossible before the registration exists: with no
/// `create_market`, there is no Market to fund. Passes today.
#[test]
fn statement_funding_before_registration_rejected() {
    let mut e = Env::seeded(harness!());
    let creator = e.creator.insecure_clone();
    let (n, _) = e.h.creator_counts(&creator.pubkey());
    let market = pda::market(&creator.pubkey(), n);
    let mint = e.h.mint;
    let cta = e.creator_ta;
    let ix = mkt_ix(
        m::fund_market(creator.pubkey(), market, mint, cta),
        mkt::instruction::FundMarket { _amount: 10 * USDC },
    );
    e.h.send(&[ix], &[&creator]).expect_anchor(
        Anchor::AccountNotInitialized,
        "fund a market that does not exist",
    );
    assert!(!e.h.exists(&pda::vault(&market)));
}

// ---------------------------------------------------------------- Negative (registrar approval)

/// An approval-template record (football) by a direct integrator.
fn approval_record(e: &mut Env) -> (solana_keypair::Keypair, RecordRef) {
    let cutoff = e.h.now() + WEEK;
    e.record_spec(
        &fixtures::football_result(),
        Pubkey::new_unique(),
        cutoff,
        3,
    )
}

fn register_ix(
    rec: &RecordRef,
    authority: &Pubkey,
    registrar: Option<Pubkey>,
) -> anchor_lang::solana_program::instruction::Instruction {
    res_ix(
        r::register_resolution(
            *authority,
            *authority,
            rec.template.address(),
            registrar,
            &rec.market_ref,
        ),
        res::instruction::RegisterResolution { _args: rec.args() },
    )
}

/// The wrong key co-signing as registrar is rejected by the account
/// constraint (`address = config.registrar`). Passes today.
#[test]
fn negative_wrong_registrar_signer_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let (integ, rec) = approval_record(&mut e);
    e.h.seed_integrator(&integ.pubkey());
    let impostor = e.h.funded();
    let ix = register_ix(&rec, &integ.pubkey(), Some(impostor.pubkey()));
    e.h.send(&[ix], &[&integ, &impostor])
        .expect_res(R::InvalidRegistrar, "impostor registrar");
    assert!(!e.h.exists(&rec.record));
}

/// Negative: registration with an expired approval is rejected. With
/// co-signature approvals, an approval is the registrar's signature on one
/// transaction; once its blockhash has expired the runtime refuses it, and
/// the same registration without the registrar is refused by the program.
///
/// Green since Phase 2.1, which implements the co-signature requirement in
/// `register_resolution` (originally tagged 3.2; if 3.2 replaces
/// co-signatures with Ed25519 approval messages, this test is rewritten,
/// `docs/testing/invariants.md` gap 9).
#[test]
fn negative_expired_approval_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (integ, rec) = approval_record(&mut e);
    e.h.register_integrator(&integ).expect_ok("integrator");
    let registrar = e.h.registrar.insecure_clone();
    let ix = register_ix(&rec, &integ.pubkey(), Some(registrar.pubkey()));
    let signed = e.h.build_tx(&[ix], &[&integ, &registrar]);
    e.h.svm.expire_blockhash();
    e.h.warp(120);
    e.h.send_tx(signed).expect_tx_error(
        TransactionError::BlockhashNotFound,
        "approval past its lifetime",
    );
    let ix = register_ix(&rec, &integ.pubkey(), None);
    e.h.send(&[ix], &[&integ]).expect_res(
        R::RegistrarApprovalRequired,
        "registration with no live approval",
    );
    assert!(!e.h.exists(&rec.record));
}

/// Negative: registration with a mismatched approval is rejected. The
/// registrar's signature covers the payload it approved; the same
/// signature on a changed payload fails signature verification, and the
/// changed payload alone is refused by the program.
///
/// Green since Phase 2.1 (see `negative_expired_approval_rejected`).
#[test]
fn negative_mismatched_approval_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (integ, rec) = approval_record(&mut e);
    e.h.register_integrator(&integ).expect_ok("integrator");
    let registrar = e.h.registrar.insecure_clone();
    let approved = register_ix(&rec, &integ.pubkey(), Some(registrar.pubkey()));
    let mut tx = e.h.build_tx(&[approved], &[&integ, &registrar]);
    let mut changed = rec.clone();
    changed.declared_creator = Pubkey::new_unique();
    let changed_ix = register_ix(&changed, &integ.pubkey(), Some(registrar.pubkey()));
    tx.message.instructions[0].data = changed_ix.data.clone();
    e.h.send_tx(tx).expect_tx_error(
        TransactionError::SignatureFailure,
        "approval reused for another payload",
    );
    let ix = register_ix(&changed, &integ.pubkey(), None);
    e.h.send(&[ix], &[&integ]).expect_res(
        R::RegistrarApprovalRequired,
        "changed payload without approval",
    );
    assert!(!e.h.exists(&rec.record));
}

/// Negative: registration on a deprecated template is rejected.
#[test]
fn negative_registration_on_deprecated_template_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let t = fixtures::crypto_gte();
    e.h.set_template_status(&t, res::TemplateStatus::Deprecated)
        .expect_ok("deprecate");
    let cutoff = e.h.now() + WEEK;
    let (integ, rec) = e.record_spec(&t, Pubkey::new_unique(), cutoff, 2);
    e.h.register_integrator(&integ).expect_ok("integrator");
    e.h.register_resolution(&integ, &rec, false)
        .expect_res(R::TemplateNotActive, "deprecated template");
    assert!(!e.h.exists(&rec.record));
}

/// Negative (Phase 3.2.2): an approval cannot be replayed. The registrar's
/// signature covers one market reference: the identical transaction is
/// refused once processed, the same signature retargeted at another market
/// fails signature verification, and the other market without an approval
/// is refused by the program.
#[test]
fn negative_approval_replay_for_another_market_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let (integ, rec) = approval_record(&mut e);
    e.h.register_integrator(&integ).expect_ok("integrator");
    let registrar = e.h.registrar.insecure_clone();
    let ix = register_ix(&rec, &integ.pubkey(), Some(registrar.pubkey()));
    let tx = e.h.build_tx(&[ix], &[&integ, &registrar]);
    e.h.send_tx(tx.clone()).expect_ok("approved registration");
    assert!(e.h.exists(&rec.record));
    assert!(
        e.h.send_tx(tx.clone()).is_err(),
        "identical transaction replayed"
    );

    let mut other = rec.clone();
    other.market_ref = [0xAB; 32];
    other.record = pda::resolution(&rec.integrator, &other.market_ref);
    let other_ix = register_ix(&other, &integ.pubkey(), Some(registrar.pubkey()));
    let mut replay = tx;
    for k in replay.message.account_keys.iter_mut() {
        if *k == rec.record {
            *k = other.record;
        }
    }
    replay.message.instructions[0].data = other_ix.data.clone();
    e.h.send_tx(replay).expect_tx_error(
        TransactionError::SignatureFailure,
        "approval replayed for another market",
    );
    let ix = register_ix(&other, &integ.pubkey(), None);
    e.h.send(&[ix], &[&integ]).expect_res(
        R::RegistrarApprovalRequired,
        "other market without approval",
    );
    assert!(!e.h.exists(&other.record));
}

/// Negative (Phase 3.2.2): after governance rotates the registrar through
/// `set_config`, the old key's co-signature is refused and the new key's
/// is accepted.
#[test]
fn negative_rotated_out_registrar_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let old = e.h.registrar.insecure_clone();
    let new = e.h.funded();
    let gov = e.h.governance.insecure_clone();
    let ix = res_ix(
        r::set_config(gov.pubkey(), e.h.treasury),
        res::instruction::SetConfig {
            _params: res::ConfigParams {
                registrar: new.pubkey(),
                ..fixtures::protocol_params(&e.h)
            },
        },
    );
    e.h.send(&[ix], &[&gov]).expect_ok("rotate the registrar");

    let (integ, rec) = approval_record(&mut e);
    e.h.register_integrator(&integ).expect_ok("integrator");
    let ix = register_ix(&rec, &integ.pubkey(), Some(old.pubkey()));
    e.h.send(&[ix], &[&integ, &old])
        .expect_res(R::InvalidRegistrar, "rotated-out registrar");
    assert!(!e.h.exists(&rec.record));
    let ix = register_ix(&rec, &integ.pubkey(), Some(new.pubkey()));
    e.h.send(&[ix], &[&integ, &new])
        .expect_ok("new registrar co-signs");
    assert!(e.h.exists(&rec.record));
}
