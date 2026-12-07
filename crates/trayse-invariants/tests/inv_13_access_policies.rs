//! INV-13. Public and private markets obey their own access policies.
//!
//! §27: any signed-in wallet can buy in a public market. Only approved
//! wallets can buy in a private one. Visibility never changes.

use std::collections::BTreeSet;

use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{harness, idl, pda};
use trayse_markets::{self as mkt, MarketsError as M};

// ---------------------------------------------------------------- Accept

/// Accept (public half): a wallet with no approvals buys in a public
/// market.
#[test]
#[ignore = "phase 2.3"]
fn accept_wallet_without_approvals_buys_in_public_market() {
    let mut e = Env::real_or_panic(harness!());
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(e.h.now() + WEEK), 100 * USDC);
    let (w, ta) = e.trader(100 * USDC);
    assert!(!e.h.exists(&pda::market_access(&mr.market, &w.pubkey())));
    e.h.buy(&w, &ta, &mr, 0, 10 * USDC, 0)
        .expect_ok("public buy with no approvals");
    let p = e.h.position(&mr, &w.pubkey()).expect("position");
    assert!(p.shares[0] > 0);
    assert_eq!(e.h.balance(&ta), 90 * USDC);
}

/// Accept (private half): the same kind of wallet is rejected in a private
/// market, with no approval account and with none existing.
#[test]
#[ignore = "phase 4.3"]
fn accept_wallet_without_approvals_rejected_in_private_market() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let channel = e.h.create_channel(&creator).ok_or_panic("channel");
    let mr = e.open_market_or_panic(
        &MarketSpec::crypto_private(e.h.now() + WEEK, Some(channel)),
        100 * USDC,
    );
    let (w, ta) = e.trader(100 * USDC);
    let before = e.h.data(&mr.market);
    e.h.buy(&w, &ta, &mr, 0, 10 * USDC, 0)
        .expect_mkt(M::AccessDenied, "private buy with no approvals");
    assert_eq!(e.h.data(&mr.market), before);
    assert_eq!(e.h.balance(&ta), 100 * USDC);
    assert!(
        e.h.position(&mr, &w.pubkey()).is_none(),
        "no position left behind"
    );
}

// ---------------------------------------------------------------- Negative

/// Negative: no instruction changes visibility. It is an argument only of
/// `create_market`; INV-2's accept tests check the stored value never
/// changes. Passes today.
#[test]
fn negative_no_instruction_changes_visibility() {
    assert_eq!(
        idl::instructions_accepting(idl::MARKETS_IDL, &["visibility"]),
        BTreeSet::from(["create_market".to_string()])
    );
    assert!(idl::instructions_accepting(idl::RESOLUTION_IDL, &["visibility"]).is_empty());
}

fn public_market_with_channel(
    e: &Env,
    channel: anchor_lang::prelude::Pubkey,
) -> anchor_lang::solana_program::instruction::Instruction {
    let spec = MarketSpec {
        channel: Some(channel),
        ..MarketSpec::crypto_public(e.h.now() + WEEK)
    };
    let (n, _) = e.h.creator_counts(&e.creator.pubkey());
    mkt_ix(
        m::create_market(
            e.creator.pubkey(),
            n,
            Some(channel),
            spec.template.address(),
            None,
        ),
        mkt::instruction::CreateMarket {
            _args: spec.create_args(4),
        },
    )
}

/// Negative: a public market cannot be assigned a channel.
#[test]
#[ignore = "phase 4.3"]
fn negative_public_market_cannot_have_a_channel() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let channel = e.h.create_channel(&creator).ok_or_panic("channel");
    let ix = public_market_with_channel(&e, channel);
    e.h.send(&[ix], &[&creator])
        .expect_mkt(M::ChannelRequiresPrivate, "public market in a channel");
}

#[test]
fn negative_public_market_cannot_have_a_channel_seeded() {
    let mut e = Env::seeded(harness!());
    let creator = e.creator.insecure_clone();
    let channel = e.h.seed_channel(&creator.pubkey(), 0, 0);
    e.h.seed_creator(&creator.pubkey(), mkt::CreatorStatus::Active, 0, 1);
    let ix = public_market_with_channel(&e, channel);
    e.h.send(&[ix], &[&creator])
        .expect_mkt(M::ChannelRequiresPrivate, "public market in a channel");
    assert!(!e.h.exists(&pda::market(&creator.pubkey(), 0)));
}

// ---------------------------------------------------------------- Backend

/// Backend test: private markets never appear in discovery, search, public
/// profiles or the explorer's content fields, for any caller without
/// access.
#[test]
#[ignore = "phase 4.4"]
fn backend_private_markets_absent_from_discovery_for_callers_without_access() {
    unimplemented!(
        "backend test, phase 4.4: with a private market indexed, discovery, search, the \
         creator's public profile and the explorer's content fields return nothing about it \
         for an anonymous caller and for a signed-in wallet with no approval"
    );
}

/// Backend test: unauthorised requests for a private market return "not
/// found".
#[test]
#[ignore = "phase 4.4"]
fn backend_unauthorised_private_market_request_returns_not_found() {
    unimplemented!(
        "backend test, phase 4.4: GET of a private market (by id and by any content route) \
         without access returns the same not-found response as a market that does not exist"
    );
}
