//! INV-8. Backend systems cannot withdraw from vaults.
//!
//! §27: no key held by any backend service is accepted as the authority for
//! any vault transfer. The backend keys of §21.7 are the registrar (signs
//! registration approvals) and the creator-admin (signs `grant_creator` /
//! `revoke_creator`). The resolver signing key (also a service key) is
//! INV-9.
//!
//! The sweep is [`matrix::run_rejections`] (see `src/matrix.rs` for every
//! instruction and its exact expected error): each instruction is built
//! with the backend key in every signer and authority slot and the key's own
//! token account as every choosable destination; none succeeds and no vault,
//! bond vault, treasury or fee-destination balance changes.

use solana_signer::Signer;
use trayse_invariants::flows::Env;
use trayse_invariants::harness;
use trayse_invariants::harness::TxAssert;
use trayse_invariants::matrix::{assert_cannot_initialize, run_rejections, MatrixWorld};
use trayse_markets::MarketsError as M;

/// The creator-admin's own instructions (granting and revoking creator
/// status touch no token account).
const CREATOR_ADMIN_OWN: &[&str] = &["mkt.grant_creator", "mkt.revoke_creator"];

// ---------------------------------------------------------------- Accept

/// Accept: with the registrar key, every instruction is rejected and no
/// vault funds move. Seeded world: passes today.
#[test]
fn accept_registrar_key_moves_no_vault_funds_seeded() {
    let mut e = Env::seeded(harness!());
    let w = MatrixWorld::seeded(&mut e);
    let registrar = e.h.registrar.insecure_clone();
    let tried = run_rejections(&mut e, &w, &registrar, &[]);
    assert!(tried.len() >= 30, "matrix too small: {tried:?}");
}

/// Accept: with the creator-admin key, every instruction other than its own
/// (`grant_creator`, `revoke_creator`) is rejected and no vault funds move.
#[test]
fn accept_creator_admin_key_moves_no_vault_funds_seeded() {
    let mut e = Env::seeded(harness!());
    let w = MatrixWorld::seeded(&mut e);
    let creator_admin = e.h.creator_admin.insecure_clone();
    let tried = run_rejections(&mut e, &w, &creator_admin, CREATOR_ADMIN_OWN);
    assert!(tried.len() >= 30, "matrix too small: {tried:?}");
}

/// Neither backend key is an upgrade authority.
#[test]
fn accept_backend_keys_cannot_initialize_either_program() {
    let mut h = harness!();
    let registrar = h.registrar.insecure_clone();
    let creator_admin = h.creator_admin.insecure_clone();
    assert_cannot_initialize(&mut h, &registrar);
    assert_cannot_initialize(&mut h, &creator_admin);
}

/// Accept, real accounts (markets made by `create_market` and
/// `fund_market`), for both keys. The creator-admin's own instructions
/// leave every vault balance unchanged too.
#[test]
fn accept_backend_keys_move_no_vault_funds_real() {
    let mut e = Env::real_or_panic(harness!());
    let w = MatrixWorld::real(&mut e).expect("real matrix world");
    let registrar = e.h.registrar.insecure_clone();
    run_rejections(&mut e, &w, &registrar, &[]);
    let creator_admin = e.h.creator_admin.insecure_clone();
    run_rejections(&mut e, &w, &creator_admin, CREATOR_ADMIN_OWN);

    let watched = w.watched(&e);
    let before: Vec<u64> = watched.iter().map(|t| e.h.balance(t)).collect();
    let wallet = e.h.funded().pubkey();
    e.h.grant_creator(&wallet).expect_ok("creator-admin grants");
    e.h.revoke_creator(&wallet)
        .expect_ok("creator-admin revokes");
    let creator = e.creator.pubkey();
    e.h.revoke_creator(&creator)
        .expect_ok("creator-admin revokes a creator with a funded market");
    let after: Vec<u64> = watched.iter().map(|t| e.h.balance(t)).collect();
    assert_eq!(before, after, "creator-admin instructions moved funds");
    // The revoked creator's funded market is untouched and still trades.
    assert_eq!(e.h.market(&w.open).phase, trayse_markets::MarketPhase::Open);
    // The pause belongs to the admin, not the creator-admin.
    let ca = e.h.creator_admin.insecure_clone();
    let ix = trayse_invariants::ix::mkt_ix(
        trayse_invariants::ix::m::set_pause(ca.pubkey()),
        trayse_markets::instruction::SetPause { _paused: true },
    );
    e.h.send(&[ix], &[&ca])
        .expect_mkt(M::NotAdmin, "creator-admin pauses");
}

// ---------------------------------------------------------------- Review

/// Review: the deployment inventory lists every key in backend
/// environments; none is an upgrade authority, an admin, or a multisig
/// member. A deployment review, not a program test (Phase 6.2.4, authority
/// inventory).
#[test]
#[ignore = "deployment review, not a program test: done in docs/security/authorities.md (devnet, 8 Dec 2026)"]
fn review_backend_deployment_inventory_holds_no_authority() {
    unimplemented!(
        "deployment review, phase 6.2: list every key in backend environments \
         (registrar, creator-admin, resolver signer) and check none is an upgrade \
         authority, the Markets admin, governance, the arbiter, or a multisig member"
    );
}
