//! INV-7. Removed members can exit and be paid.
//!
//! §27: after removal, a holder can sell while the market trades, redeem
//! after resolution, and claim a refund after a void.
//!
//! Interface (Phase 4.3.2): `sell`, `redeem` and `claim_refund` take no
//! approval accounts, so removal cannot block them; only `buy` checks
//! access.
//!
//! **"Removal while a sale is in flight"** is modelled two ways: the
//! creator's `remove_member` and the member's `sell` as two instructions of
//! one transaction, in both orders; and as two transactions in the same
//! slot, in both orders. The sale succeeds every time.

use anchor_lang::prelude::Pubkey;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketRef, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::pyth::{PriceUpdate, RECEIVER_ID};
use trayse_markets::{self as mkt, MarketsError as M};

struct Setup {
    e: Env,
    channel: Pubkey,
    member: Keypair,
    mta: Pubkey,
}

/// A channel with one approved member holding 1,000 USDC.
fn setup() -> Setup {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let channel = e.h.create_channel(&creator).ok_or_panic("channel");
    let (member, mta) = e.trader(1_000 * USDC);
    e.h.approve_member(&creator, &channel, &member.pubkey())
        .expect_ok("approve member");
    Setup {
        e,
        channel,
        member,
        mta,
    }
}

impl Setup {
    fn private_market(&mut self, cutoff_offset: i64) -> MarketRef {
        let cutoff = self.e.h.now() + WEEK + cutoff_offset;
        self.e.open_market_or_panic(
            &MarketSpec::crypto_private(cutoff, Some(self.channel)),
            100 * USDC,
        )
    }

    fn member_buys(&mut self, mr: &MarketRef, amount: u64) -> u64 {
        let member = self.member.insecure_clone();
        self.e
            .h
            .buy(&member, &self.mta, mr, 0, amount, 0)
            .expect_ok("member buys");
        self.e.h.position(mr, &member.pubkey()).unwrap().shares[0]
    }

    fn remove(&mut self) {
        let creator = self.e.creator.insecure_clone();
        let channel = self.channel;
        let member = self.member.pubkey();
        self.e
            .h
            .remove_member(&creator, &channel, &member)
            .expect_ok("remove member");
        let rec: mkt::ChannelMember = self
            .e
            .h
            .get(&trayse_invariants::pda::channel_member(&channel, &member));
        assert_eq!(rec.status, mkt::MemberStatus::Removed);
    }

    fn remove_ix(&self) -> anchor_lang::solana_program::instruction::Instruction {
        mkt_ix(
            m::remove_member(self.e.creator.pubkey(), self.channel, &self.member.pubkey()),
            mkt::instruction::RemoveMember {},
        )
    }

    /// Pyth update at the strike (outcome 0, "Yes"), then Final.
    fn resolve_yes(&mut self, mr: &MarketRef) {
        let e = &mut self.e;
        e.h.set_time(mr.earliest_resolution + 60);
        let r = e.h.record(&mr.record);
        let update = PriceUpdate::first_at_or_after(
            r.price.feed_id,
            r.price.strike_price,
            r.price.strike_expo,
            r.earliest_resolution,
        );
        let pu = e.h.write_price_update(&update, RECEIVER_ID);
        let anyone = e.anyone.insecure_clone();
        e.h.resolve_with_pyth(&anyone, &mr.record, &mr.template.address(), &pu)
            .expect_ok("pyth");
        e.h.warp(mr.template.dispute_window + 1);
        e.h.finalize(&anyone, &mr.record).expect_ok("finalize");
    }
}

// ---------------------------------------------------------------- Accept

/// Accept: remove a member holding a position; selling, redeeming after
/// resolution and claiming a refund after a void each succeed; `buy` is
/// rejected.
#[test]
#[ignore = "phase 4.3"]
fn accept_removed_member_sells_redeems_and_claims_refund_but_cannot_buy() {
    let mut s = setup();
    let resolved = s.private_market(0);
    let voided = s.private_market(1);
    let shares = s.member_buys(&resolved, 50 * USDC);
    s.member_buys(&voided, 20 * USDC);
    s.remove();
    let member = s.member.insecure_clone();
    let mta = s.mta;

    s.e.h
        .buy(&member, &mta, &resolved, 0, 10 * USDC, 0)
        .expect_mkt(M::AccessDenied, "removed member buys");
    let start = s.e.h.balance(&mta);
    s.e.h
        .sell(&member, &mta, &resolved, 0, shares / 2, 0)
        .expect_ok("removed member sells");
    assert!(s.e.h.balance(&mta) > start);
    let left = s.e.h.position(&resolved, &member.pubkey()).unwrap().shares[0];

    s.resolve_yes(&resolved);
    let start = s.e.h.balance(&mta);
    s.e.h
        .redeem(&member, &mta, &resolved)
        .expect_ok("removed member redeems");
    assert_eq!(s.e.h.balance(&mta) - start, left);

    s.e.h.set_time(voided.resolve_deadline + 1);
    let anyone = s.e.anyone.insecure_clone();
    s.e.h.expire(&anyone, &voided.record).expect_ok("expire");
    let start = s.e.h.balance(&mta);
    s.e.h
        .claim_refund(&member, &mta, &voided)
        .expect_ok("removed member claims refund");
    assert_eq!(s.e.h.balance(&mta) - start, 20 * USDC);
}

/// The same for a market-level approval that is revoked: the holder sells
/// and cannot buy.
#[test]
#[ignore = "phase 4.3"]
fn accept_revoked_trader_sells_but_cannot_buy() {
    let mut s = setup();
    let mr = s.private_market(0);
    let creator = s.e.creator.insecure_clone();
    let (t, ta) = s.e.trader(1_000 * USDC);
    s.e.h
        .approve_trader(&creator, &mr, &t.pubkey())
        .expect_ok("approve trader");
    s.e.h.buy(&t, &ta, &mr, 1, 30 * USDC, 0).expect_ok("buy");
    s.e.h
        .revoke_trader(&creator, &mr, &t.pubkey())
        .expect_ok("revoke");
    s.e.h
        .buy(&t, &ta, &mr, 1, 10 * USDC, 0)
        .expect_mkt(M::AccessDenied, "revoked trader buys");
    let held = s.e.h.position(&mr, &t.pubkey()).unwrap().shares[1];
    s.e.h
        .sell(&t, &ta, &mr, 1, held, 0)
        .expect_ok("revoked trader sells everything");
    assert_eq!(s.e.h.position(&mr, &t.pubkey()).unwrap().shares[1], 0);
}

// ---------------------------------------------------------------- Boundary

/// Boundary: removal while a sale is in flight, in one transaction (both
/// orders) and in two transactions of the same slot (both orders).
#[test]
#[ignore = "phase 4.3"]
fn boundary_removal_while_sale_in_flight() {
    for (same_tx, remove_first) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut s = setup();
        let mr = s.private_market(0);
        let shares = s.member_buys(&mr, 40 * USDC);
        let member = s.member.insecure_clone();
        let creator = s.e.creator.insecure_clone();
        let sell =
            s.e.h
                .sell_ix(&member.pubkey(), &s.mta, &mr, 0, shares / 4, 0);
        let remove = s.remove_ix();
        let what = format!("same_tx={same_tx}, remove_first={remove_first}");
        if same_tx {
            let ixs = if remove_first {
                [remove, sell]
            } else {
                [sell, remove]
            };
            s.e.h.send(&ixs, &[&member, &creator]).expect_ok(&what);
        } else {
            let slot = s.e.h.slot();
            let (first, second) = if remove_first {
                (
                    s.e.h.send(&[remove], &[&creator]),
                    s.e.h.send(&[sell], &[&member]),
                )
            } else {
                (
                    s.e.h.send(&[sell], &[&member]),
                    s.e.h.send(&[remove], &[&creator]),
                )
            };
            assert_eq!(s.e.h.slot(), slot);
            first.expect_ok(&what);
            second.expect_ok(&what);
        }
        let left = s.e.h.position(&mr, &member.pubkey()).unwrap().shares[0];
        assert_eq!(left, shares - shares / 4, "{what}: the sale went through");
    }
}

/// Boundary: removal after the cut-off; the member still redeems after
/// resolution.
#[test]
#[ignore = "phase 4.3"]
fn boundary_removal_after_cutoff() {
    let mut s = setup();
    let mr = s.private_market(0);
    let shares = s.member_buys(&mr, 40 * USDC);
    s.e.h.set_time(mr.trading_cutoff + 10);
    s.remove();
    s.resolve_yes(&mr);
    let member = s.member.insecure_clone();
    let mta = s.mta;
    let start = s.e.h.balance(&mta);
    s.e.h
        .redeem(&member, &mta, &mr)
        .expect_ok("redeem after removal past the cut-off");
    assert_eq!(s.e.h.balance(&mta) - start, shares);
}

/// Boundary: removal and re-approval: the member buys again.
#[test]
#[ignore = "phase 4.3"]
fn boundary_removal_and_reapproval() {
    let mut s = setup();
    let mr = s.private_market(0);
    let first = s.member_buys(&mr, 20 * USDC);
    s.remove();
    let member = s.member.insecure_clone();
    let mta = s.mta;
    s.e.h
        .buy(&member, &mta, &mr, 0, 10 * USDC, 0)
        .expect_mkt(M::AccessDenied, "removed");
    let creator = s.e.creator.insecure_clone();
    let channel = s.channel;
    s.e.h
        .approve_member(&creator, &channel, &member.pubkey())
        .expect_ok("re-approve");
    let after = s.member_buys(&mr, 10 * USDC);
    assert!(after > first);
}

// ---------------------------------------------------------------- Interface

/// Interface test: the removed member can still open the market page and
/// resolution view for markets where they hold a position.
#[test]
#[ignore = "phase 4.6"]
fn interface_removed_member_with_position_sees_market_and_resolution_view() {
    unimplemented!(
        "interface test, phase 4.6: signed in as a removed channel member holding a position, \
         the private market page and its resolution view load; for a private market of the \
         same channel where they hold nothing, both return not found"
    );
}
