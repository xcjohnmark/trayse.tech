//! INV-6. No payout before the outcome is final.
//!
//! §27: `redeem`, `claim_refund`, `withdraw_liquidity` and `claim_fees` fail
//! unless the resolution record is Final, or for `withdraw_liquidity`, the
//! market is cancelled.
//!
//! How each is gated in the interface: `withdraw_liquidity` and
//! `claim_fees` require a settled (or cancelled) market phase, and a market
//! only settles from a Final record, so in states Registered, OutcomePosted
//! and Disputed the market is still Open and the phase constraint rejects
//! them (`InvalidPhase`): those cases pass today. `redeem` and
//! `claim_refund` accept an Open market and settle it first from the record
//! (`ResolutionNotFinal` if it is not Final): a handler check (Phase 2.3
//! for `redeem`, Phase 3.1 for the void path `claim_refund`). The record
//! states are written as the Resolution handlers leave them
//! ([`record_in_state`]); the real-flow test reaches them through real
//! instructions.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::flows::{record_in_state, Env, MarketRef, MarketSpec, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::pyth::{PriceUpdate, RECEIVER_ID};
use trayse_invariants::{fixtures, harness};
use trayse_markets::{self as mkt, MarketsError as M};
use trayse_resolution::{self as res, ResolutionState as S};

const NOT_FINAL: [S; 3] = [S::Registered, S::OutcomePosted, S::Disputed];

/// A seeded open market with one holder of `shares` outcome-0 shares (who
/// paid `paid`), consistent with the handler contracts.
fn seeded_with_holder(e: &mut Env) -> (MarketRef, Keypair, Pubkey) {
    let cutoff = e.h.now() + WEEK;
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::crypto_public(cutoff),
        Some(100 * USDC),
    );
    let (holder, hta) = e.trader(1_000 * USDC);
    let (shares, paid) = (30 * USDC, 20 * USDC);
    e.h.update_market(&mr, |m| {
        m.q[0] = shares;
        m.reserve = trayse_lmsr::reserve(&m.q[..2], m.b).unwrap();
        m.total_cost_basis = paid;
        m.accrued_fees = paid / 100;
    });
    let mint = e.h.mint;
    let m = e.h.market(&mr);
    e.h.write_token_account(mr.vault, mint, &mr.market, m.reserve + m.accrued_fees + 1);
    let mut p = fixtures::empty_position(mr.market, holder.pubkey(), e.h.now());
    p.shares[0] = shares;
    p.cost_basis[0] = paid;
    e.h.seed_position(&p);
    (mr, holder, hta)
}

fn set_state(e: &mut Env, record: &Pubkey, state: S) {
    let now = e.h.now();
    e.h.update_record(record, |r| record_in_state(r, state, now));
}

// ---------------------------------------------------------------- Accept (fails before Final)

/// `withdraw_liquidity` and both `claim_fees` shares fail in states
/// Registered, OutcomePosted and Disputed (the market is still Open), and so
/// does `settle_market`, the only way to a settled phase. Passes today.
#[test]
fn accept_withdraw_and_claim_fees_fail_before_final_seeded() {
    let mut e = Env::seeded(harness!());
    let (mr, _, _) = seeded_with_holder(&mut e);
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let admin = e.h.admin.insecure_clone();
    let dest = e.h.fee_destination;
    let anyone = e.anyone.insecure_clone();
    for state in NOT_FINAL {
        set_state(&mut e, &mr.record, state);
        let vault = e.h.balance(&mr.vault);
        e.h.withdraw_liquidity(&creator, &cta, &mr)
            .expect_mkt(M::InvalidPhase, &format!("withdraw_liquidity in {state:?}"));
        e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
            .expect_mkt(M::InvalidPhase, &format!("creator claim_fees in {state:?}"));
        e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest)
            .expect_mkt(M::InvalidPhase, &format!("app claim_fees in {state:?}"));
        e.h.settle_market(&anyone, &mr).expect_mkt(
            M::ResolutionNotFinal,
            &format!("settle_market in {state:?}"),
        );
        assert_eq!(e.h.balance(&mr.vault), vault);
    }
}

/// `redeem` fails in states Registered, OutcomePosted and Disputed.
#[test]
#[ignore = "phase 2.3"]
fn accept_redeem_fails_before_final() {
    let mut e = Env::seeded(harness!());
    let (mr, holder, hta) = seeded_with_holder(&mut e);
    for state in NOT_FINAL {
        set_state(&mut e, &mr.record, state);
        let vault = e.h.balance(&mr.vault);
        e.h.redeem(&holder, &hta, &mr)
            .expect_mkt(M::ResolutionNotFinal, &format!("redeem in {state:?}"));
        assert_eq!(e.h.balance(&mr.vault), vault);
        assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::Open);
    }
}

/// `claim_refund` fails in states Registered, OutcomePosted and Disputed.
#[test]
#[ignore = "phase 3.1"]
fn accept_claim_refund_fails_before_final() {
    let mut e = Env::seeded(harness!());
    let (mr, holder, hta) = seeded_with_holder(&mut e);
    for state in NOT_FINAL {
        set_state(&mut e, &mr.record, state);
        let vault = e.h.balance(&mr.vault);
        e.h.claim_refund(&holder, &hta, &mr)
            .expect_mkt(M::ResolutionNotFinal, &format!("claim_refund in {state:?}"));
        assert_eq!(e.h.balance(&mr.vault), vault);
    }
}

/// All four through real instructions: the record reaches Registered,
/// OutcomePosted (Pyth) and Disputed (bonded dispute), and each payout
/// instruction fails in each state.
#[test]
#[ignore = "phase 3.1"]
fn accept_all_four_fail_before_final_real() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0).expect_ok("buy");
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let admin = e.h.admin.insecure_clone();
    let dest = e.h.fee_destination;
    let check = |e: &mut Env, state: &str| {
        assert_eq!(format!("{:?}", e.h.record(&mr.record).state), state);
        e.h.redeem(&t, &ta, &mr)
            .expect_mkt(M::ResolutionNotFinal, &format!("redeem, {state}"));
        e.h.claim_refund(&t, &ta, &mr)
            .expect_mkt(M::ResolutionNotFinal, &format!("claim_refund, {state}"));
        e.h.withdraw_liquidity(&creator, &cta, &mr)
            .expect_mkt(M::InvalidPhase, &format!("withdraw, {state}"));
        e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
            .expect_mkt(M::InvalidPhase, &format!("creator fees, {state}"));
        e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest)
            .expect_mkt(M::InvalidPhase, &format!("app fees, {state}"));
    };
    check(&mut e, "Registered");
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
    check(&mut e, "OutcomePosted");
    let disputer = e.h.funded();
    let dta = e.h.token_account(&disputer.pubkey(), 1_000 * USDC);
    e.h.dispute(&disputer, &mr.record, &dta, 1)
        .expect_ok("dispute");
    check(&mut e, "Disputed");
}

// ---------------------------------------------------------------- Accept (succeeds after Final)

/// After Final: `redeem` pays, then `withdraw_liquidity` and both
/// `claim_fees` shares pay.
#[test]
#[ignore = "phase 2.3"]
fn accept_redeem_withdraw_and_claim_fees_succeed_after_final() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0).expect_ok("buy");
    let shares = e.h.position(&mr, &t.pubkey()).unwrap().shares[0];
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
    assert_eq!(e.h.record(&mr.record).state, S::Final);

    let start = e.h.balance(&ta);
    e.h.redeem(&t, &ta, &mr).expect_ok("redeem after Final");
    assert_eq!(e.h.balance(&ta) - start, shares);
    let m = e.h.market(&mr);
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let start = e.h.balance(&cta);
    e.h.withdraw_liquidity(&creator, &cta, &mr)
        .expect_ok("withdraw after Final");
    assert_eq!(e.h.balance(&cta) - start, m.creator_leftover);
    e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
        .expect_ok("creator fees after Final");
    let admin = e.h.admin.insecure_clone();
    let dest = e.h.fee_destination;
    e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest)
        .expect_ok("app fees after Final");
}

/// `withdraw_liquidity` succeeds on a cancelled market (no Final record).
#[test]
#[ignore = "phase 2.3"]
fn accept_withdraw_succeeds_on_cancelled_market() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    e.h.cancel_market(&creator, &cta, &mr, true)
        .expect_ok("cancel with no shares");
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::Cancelled);
    assert_eq!(e.h.record(&mr.record).state, S::Cancelled);
    e.h.withdraw_liquidity(&creator, &cta, &mr)
        .expect_ok("withdraw on Cancelled");
    assert!(e.h.market(&mr).creator_withdrawn);
}

/// `claim_refund` succeeds after the record is Final as void.
#[test]
#[ignore = "phase 3.1"]
fn accept_claim_refund_succeeds_after_final_void() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0).expect_ok("buy");
    e.h.set_time(mr.resolve_deadline + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.expire(&anyone, &mr.record).expect_ok("expire");
    let start = e.h.balance(&ta);
    e.h.claim_refund(&t, &ta, &mr)
        .expect_ok("claim refund after Final void");
    assert_eq!(e.h.balance(&ta) - start, 20 * USDC, "full cost basis back");
}

// ---------------------------------------------------------------- Adversarial

/// A copy of the market's record in state Final, at a new address owned by
/// `owner` (not the Resolution program).
fn look_alike(e: &mut Env, mr: &MarketRef, owner: Pubkey) -> Pubkey {
    let mut r: res::Resolution = e.h.get(&mr.record);
    let now = e.h.now();
    record_in_state(&mut r, S::Final, now);
    let mut data = Vec::new();
    anchor_lang::AccountSerialize::try_serialize(&r, &mut data).unwrap();
    let addr = Pubkey::new_unique();
    e.h.set_raw(addr, owner, data);
    addr
}

/// Adversarial: a look-alike account not owned by the Resolution program,
/// in state Final, is rejected by `settle_market`, `redeem` and
/// `claim_refund` (owner check). Passes today.
#[test]
fn adversarial_look_alike_final_record_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let (mr, holder, hta) = seeded_with_holder(&mut e);
    let mint = e.h.mint;
    for owner in [
        Pubkey::new_unique(),
        mkt::ID,
        anchor_lang::system_program::ID,
    ] {
        let fake = look_alike(&mut e, &mr, owner);
        let anyone = e.anyone.insecure_clone();
        let ixs = [
            (
                "settle_market",
                mkt_ix(
                    m::settle_market(mr.market, fake),
                    mkt::instruction::SettleMarket {},
                ),
                &anyone,
            ),
            (
                "redeem",
                mkt_ix(
                    m::redeem(holder.pubkey(), mr.market, fake, mint, hta),
                    mkt::instruction::Redeem {},
                ),
                &holder,
            ),
            (
                "claim_refund",
                mkt_ix(
                    m::claim_refund(holder.pubkey(), mr.market, fake, mint, hta),
                    mkt::instruction::ClaimRefund {},
                ),
                &holder,
            ),
        ];
        for (name, ix, signer) in ixs {
            let vault = e.h.balance(&mr.vault);
            e.h.send(&[ix], &[signer]).expect_anchor(
                Anchor::AccountOwnedByWrongProgram,
                &format!("{name} with look-alike owned by {owner}"),
            );
            assert_eq!(e.h.balance(&mr.vault), vault);
        }
    }
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::Open);
}

/// Adversarial: a Final record belonging to a different market is
/// rejected (`has_one = resolution`). Passes today.
#[test]
fn adversarial_final_record_of_other_market_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let (mr, holder, hta) = seeded_with_holder(&mut e);
    let cutoff = e.h.now() + WEEK;
    let creator = e.creator.pubkey();
    let other = e.seed_market(
        &creator,
        &MarketSpec::crypto_public(cutoff),
        Some(100 * USDC),
    );
    set_state(&mut e, &other.record, S::Final);
    let mint = e.h.mint;
    let anyone = e.anyone.insecure_clone();
    let ixs = [
        (
            "settle_market",
            mkt_ix(
                m::settle_market(mr.market, other.record),
                mkt::instruction::SettleMarket {},
            ),
            &anyone,
        ),
        (
            "redeem",
            mkt_ix(
                m::redeem(holder.pubkey(), mr.market, other.record, mint, hta),
                mkt::instruction::Redeem {},
            ),
            &holder,
        ),
        (
            "claim_refund",
            mkt_ix(
                m::claim_refund(holder.pubkey(), mr.market, other.record, mint, hta),
                mkt::instruction::ClaimRefund {},
            ),
            &holder,
        ),
    ];
    for (name, ix, signer) in ixs {
        let vault = e.h.balance(&mr.vault);
        e.h.send(&[ix], &[signer]).expect_mkt(
            M::ResolutionMismatch,
            &format!("{name} with another market's record"),
        );
        assert_eq!(e.h.balance(&mr.vault), vault);
    }
}

/// The look-alike case on real accounts (a market made by `create_market`
/// with a real position).
#[test]
#[ignore = "phase 2.3"]
fn adversarial_look_alike_final_record_rejected_real() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0).expect_ok("buy");
    let fake = look_alike(&mut e, &mr, Pubkey::new_unique());
    let mint = e.h.mint;
    let ix = mkt_ix(
        m::redeem(t.pubkey(), mr.market, fake, mint, ta),
        mkt::instruction::Redeem {},
    );
    e.h.send(&[ix], &[&t])
        .expect_anchor(Anchor::AccountOwnedByWrongProgram, "redeem with look-alike");
}
