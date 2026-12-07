//! INV-15. Links never grant access.
//!
//! §27: no backend action changes on-chain approval state. The §27 cases
//! are backend tests (invitation links, Phase 4.4); they are written here
//! as ignored placeholders with the exact cases, and turn into real tests
//! when the backend exists.
//!
//! On-chain complement (passes today): the keys the backend holds (the
//! registrar and the creator-admin) cannot create or change an approval
//! record: `approve_trader` and `revoke_trader` need the market's creator,
//! `approve_member` and `remove_member` the channel's creator. INV-8's
//! matrix includes these rows for every instruction; this test isolates
//! them.

use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketSpec, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{harness, pda};
use trayse_markets::{self as mkt, MarketsError as M};

// ---------------------------------------------------------------- Accept (backend)

/// Accept: resolving a token, creating a request, rotating and revoking a
/// link produce no transactions.
#[test]
#[ignore = "phase 4.4"]
fn backend_link_actions_produce_no_transactions() {
    unimplemented!(
        "backend test, phase 4.4: resolve an invitation token, create an access request, \
         rotate the link, revoke the link; the backend submits no transaction and signs \
         nothing (no RPC sendTransaction, no signer use)"
    );
}

/// Accept: rotating or revoking leaves every approval record and pending
/// request unchanged.
#[test]
#[ignore = "phase 4.4"]
fn backend_rotate_or_revoke_leaves_approvals_and_requests_unchanged() {
    unimplemented!(
        "backend test, phase 4.4: with approved members, approved traders and pending requests, \
         rotate then revoke the link; every on-chain MarketAccess/ChannelMember account is \
         byte-identical and every pending request row is unchanged"
    );
}

// ---------------------------------------------------------------- Negative (backend)

/// Negative: a rotated or revoked token returns the generic invalid
/// response with no market information.
#[test]
#[ignore = "phase 4.4"]
fn backend_rotated_or_revoked_token_returns_generic_invalid() {
    unimplemented!(
        "backend test, phase 4.4: resolving a rotated token and a revoked token each returns \
         the same generic invalid response as a random token, with no market id, title, \
         creator or channel in the body"
    );
}

// ---------------------------------------------------------------- On-chain complement

/// The backend keys cannot approve or revoke on-chain. Passes today.
#[test]
fn onchain_backend_keys_cannot_change_approval_state_seeded() {
    let mut e = Env::seeded(harness!());
    let creator = e.creator.pubkey();
    let channel = e.h.seed_channel(&creator, 0, 1);
    let member = Pubkey::new_unique();
    let member_rec =
        e.h.seed_member(&channel, &member, mkt::MemberStatus::Approved);
    e.h.seed_creator(&creator, mkt::CreatorStatus::Active, 0, 1);
    let mr = e.seed_market(
        &creator,
        &MarketSpec::crypto_private(e.h.now() + WEEK, Some(channel)),
        Some(100 * USDC),
    );
    let approved = Pubkey::new_unique();
    let access_rec =
        e.h.seed_access(&mr.market, &approved, mkt::AccessStatus::Approved);
    let watched = [member_rec, access_rec];
    for key in [
        e.h.registrar.insecure_clone(),
        e.h.creator_admin.insecure_clone(),
    ] {
        let k = key.pubkey();
        let before: Vec<Vec<u8>> = watched.iter().map(|a| e.h.data(a)).collect();
        let cases = [
            (
                "approve_trader",
                mkt_ix(
                    m::approve_trader(k, mr.market, &k),
                    mkt::instruction::ApproveTrader { _wallet: k },
                ),
                M::NotMarketCreator,
            ),
            (
                "revoke_trader",
                mkt_ix(
                    m::revoke_trader(k, mr.market, &approved),
                    mkt::instruction::RevokeTrader {},
                ),
                M::NotMarketCreator,
            ),
            (
                "approve_member",
                mkt_ix(
                    m::approve_member(k, channel, &k),
                    mkt::instruction::ApproveMember { _wallet: k },
                ),
                M::NotChannelOwner,
            ),
            (
                "remove_member",
                mkt_ix(
                    m::remove_member(k, channel, &member),
                    mkt::instruction::RemoveMember {},
                ),
                M::NotChannelOwner,
            ),
        ];
        for (name, ix, err) in cases {
            e.h.send(&[ix], &[&key])
                .expect_mkt(err, &format!("{name} signed by {k}"));
        }
        let after: Vec<Vec<u8>> = watched.iter().map(|a| e.h.data(a)).collect();
        assert_eq!(before, after, "approval records changed");
        assert!(!e.h.exists(&pda::market_access(&mr.market, &k)));
        assert!(!e.h.exists(&pda::channel_member(&channel, &k)));
    }
}
