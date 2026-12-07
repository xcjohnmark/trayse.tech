//! INV-9. Resolver permissions cannot withdraw funds or alter markets.
//!
//! §27: a resolver key can only execute `post_outcome`.
//!
//! The "every other instruction" sweep is [`matrix::run_rejections`]: each
//! instruction of both programs is built with the resolver key in every
//! signer and authority slot (and the resolver's own token account wherever
//! a destination can be chosen), must fail with the exact error listed in
//! `src/matrix.rs`, and must leave every vault, the bond vault, the treasury,
//! the fee destination and the resolver's account unchanged. Instructions
//! open to anyone by design (`dispute`, `finalize`, `expire`,
//! `resolve_with_pyth`, `settle_market`, `register_integrator` while
//! registration is open, `buy` in a public market) are not privileges; the
//! real-flow variant checks that a resolver calling them gains nothing a
//! wallet without the role would not.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use trayse_invariants::flows::Env;
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::matrix::{assert_cannot_initialize, run_rejections, MatrixWorld};
use trayse_markets::MarketsError as M;
use trayse_resolution::{self as res, ResolutionError as R};

const RESOLVER_OWN: &[&str] = &["res.post_outcome"];

// ---------------------------------------------------------------- Accept

/// Accept: with a resolver key, every other instruction in both programs
/// is rejected with its exact error and moves no funds. Seeded world:
/// every target (open, unfunded and private markets, a channel, an open
/// bonded dispute) exists, so each rejection is decided by an account
/// constraint: passes today.
#[test]
fn accept_resolver_key_rejected_by_every_other_instruction_seeded() {
    let mut e = Env::seeded(harness!());
    let w = MatrixWorld::seeded(&mut e);
    let resolver = e.resolver.insecure_clone();
    let tried = run_rejections(&mut e, &w, &resolver, RESOLVER_OWN);
    assert!(tried.len() >= 30, "matrix too small: {tried:?}");
}

/// The resolver key is not an upgrade authority of either program.
#[test]
fn accept_resolver_key_cannot_initialize_either_program() {
    let mut h = harness!();
    let resolver = h.funded();
    assert_cannot_initialize(&mut h, &resolver);
}

/// Accept, real accounts: the same sweep on markets made by
/// `create_market` and `fund_market`; then the permissionless instructions
/// called by the resolver have no privileged effect: `settle_market` on a
/// record that is not Final is rejected, and a public `buy` charges the
/// resolver like any wallet.
#[test]
fn accept_resolver_key_rejected_by_every_other_instruction_real() {
    let mut e = Env::real_or_panic(harness!());
    let w = MatrixWorld::real(&mut e).expect("real matrix world");
    let resolver = e.resolver.insecure_clone();
    let tried = run_rejections(&mut e, &w, &resolver, RESOLVER_OWN);
    // The real world has no private market, channel or dispute, so the
    // matrix has its 25 unconditional attempts minus `res.post_outcome`.
    assert!(tried.len() >= 24, "matrix too small: {tried:?}");

    e.h.settle_market(&resolver, &w.open)
        .expect_mkt(M::ResolutionNotFinal, "resolver settles before Final");
    let ta = e.h.token_account(&resolver.pubkey(), 100 * USDC);
    let vault_before = e.h.balance(&w.open.vault);
    e.h.buy(&resolver, &ta, &w.open, 0, 10 * USDC, 0)
        .expect_ok("resolver buys like any wallet");
    assert_eq!(e.h.balance(&ta), 90 * USDC, "charged the full amount");
    assert_eq!(e.h.balance(&w.open.vault), vault_before + 10 * USDC);
}

// ---------------------------------------------------------------- Adversarial

/// Adversarial: a resolver posts an out-of-range outcome index.
#[test]
fn adversarial_out_of_range_outcome_index_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    for index in [rec.outcome_count, rec.outcome_count + 1, u8::MAX] {
        e.h.post_outcome(
            &resolver,
            &rec.record,
            &rec.template.address(),
            rec.outcome(index),
        )
        .expect_res(R::InvalidOutcomeIndex, &format!("outcome index {index}"));
    }
    assert_eq!(e.h.data(&rec.record), before);
    // The last valid index is accepted.
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(rec.outcome_count - 1),
    )
    .expect_ok("last valid index");
}

/// Adversarial: a resolver posts before the earliest resolution time.
#[test]
fn adversarial_post_before_earliest_resolution_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    for t in [rec.trading_cutoff, rec.earliest_resolution - 1] {
        e.h.set_time(t);
        e.h.post_outcome(
            &resolver,
            &rec.record,
            &rec.template.address(),
            rec.outcome(0),
        )
        .expect_res(R::TooEarlyToResolve, &format!("post at {t}"));
    }
    assert_eq!(e.h.data(&rec.record), before);
    e.h.set_time(rec.earliest_resolution);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_ok("post at the earliest resolution time");
}

/// Adversarial: a removed resolver posts.
#[test]
fn adversarial_removed_resolver_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let resolver = e.resolver.insecure_clone();
    e.h.remove_resolver(&resolver.pubkey())
        .expect_ok("remove resolver");
    let r: res::Resolver =
        e.h.get(&trayse_invariants::pda::resolver(&resolver.pubkey()));
    assert_eq!(r.status, res::ResolverStatus::Removed);
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_res(R::ResolverNotActive, "removed resolver posts");
    assert_eq!(
        e.h.record(&rec.record).state,
        res::ResolutionState::Registered
    );
}

#[test]
fn adversarial_removed_resolver_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let resolver = e.resolver.insecure_clone();
    e.h.seed_resolver(&resolver.pubkey(), res::ResolverStatus::Removed);
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let before = e.h.data(&rec.record);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_res(R::ResolverNotActive, "removed resolver posts");
    assert_eq!(e.h.data(&rec.record), before);
}

/// A key that was never a resolver: no Resolver PDA.
#[test]
fn adversarial_never_a_resolver_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let stranger = e.h.funded();
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    e.h.post_outcome(
        &stranger,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_anchor(Anchor::AccountNotInitialized, "non-resolver posts");
}
