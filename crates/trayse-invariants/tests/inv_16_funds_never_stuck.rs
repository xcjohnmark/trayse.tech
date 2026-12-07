//! INV-16. Funds are never permanently stuck.
//!
//! §27: for any market, some sequence of permissionless or holder-signed
//! instructions returns every holder's entitlement, even if Trayse's
//! services are offline.
//!
//! "Services offline" is modelled by never signing with the resolver,
//! arbiter, registrar, creator-admin or admin keys after the market is
//! open: every step below is signed by an arbitrary wallet or by the
//! holder.
//!
//! **Plan split.** `phaseplan.md` maps "the expiry half of INV-16" to Phase
//! 2.1, but holders claim refunds through `claim_refund`, which is Phase
//! 3.1 (void settlement). The record-level half (anyone expires the record
//! after the deadline) is Phase 2.1; the holder half is Phase 3.1.
//!
//! **Open point (not decided here):** void rounding dust and unclaimed
//! winnings have no withdrawal path (`docs/protocol/accounts.md`, open
//! point 1). The last test states the §27 property for the whole vault and
//! is expected to stay red until a rule is chosen.

use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use trayse_invariants::fixtures;
use trayse_invariants::flows::{Env, MarketSpec, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::trading::near_one_refund_history;
use trayse_markets as mkt;
use trayse_resolution::{self as res, ResolutionError as R};

// ---------------------------------------------------------------- Accept: expiry

/// Accept (record half): with nobody resolving, anyone expires the record
/// after the resolve deadline: Final as void with the reserved reason.
/// Before the deadline it is rejected.
///
/// **Spec gap:** whether `expire` is allowed exactly at the deadline is not
/// stated; the test uses one second before and one second after.
#[test]
#[ignore = "phase 2.1"]
fn accept_anyone_expires_record_after_resolve_deadline() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.real_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    let anyone = e.h.funded();
    e.h.set_time(rec.resolve_deadline - 1);
    e.h.expire(&anyone, &rec.record)
        .expect_res(R::ResolveDeadlineNotPassed, "expire before the deadline");
    assert_eq!(
        e.h.record(&rec.record).state,
        res::ResolutionState::Registered
    );
    e.h.set_time(rec.resolve_deadline + 1);
    e.h.expire(&anyone, &rec.record)
        .expect_ok("expire after the deadline, by anyone");
    let r = e.h.record(&rec.record);
    assert_eq!(r.state, res::ResolutionState::Final);
    assert!(r.void);
    assert_eq!(r.void_reason, res::VOID_REASON_EXPIRED);
}

/// Accept (holder half): with the backend, resolver and arbiter all
/// stopped, after the resolve deadline anyone expires the record, anyone
/// settles the market, and every holder claims a refund of their full
/// cost basis (the pool covers it here).
#[test]
#[ignore = "phase 3.1"]
fn accept_holders_claim_refunds_with_services_stopped() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let mut holders = Vec::new();
    for (i, amount) in [10 * USDC, 25 * USDC, 7 * USDC].into_iter().enumerate() {
        let (t, ta) = e.trader(1_000 * USDC);
        e.h.buy(&t, &ta, &mr, (i % 2) as u8, amount, 0)
            .expect_ok("buy");
        holders.push((t, ta, amount));
    }
    e.h.set_time(mr.resolve_deadline + 1);
    let anyone = e.h.funded();
    e.h.expire(&anyone, &mr.record).expect_ok("anyone expires");
    e.h.settle_market(&anyone, &mr).expect_ok("anyone settles");
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::SettledVoided);
    for (t, ta, amount) in &holders {
        let start = e.h.balance(ta);
        e.h.claim_refund(t, ta, &mr).expect_ok("holder claims");
        assert_eq!(e.h.balance(ta) - start, *amount, "full cost basis refunded");
    }
}

/// Accept: with a dispute opened and no ruling, after the maximum ruling
/// period the record is voided (by anyone) and holders claim; the
/// disputer's bond is returned.
///
/// The ruling period's start (dispute time or window end) is not pinned by
/// the interface docs, so the test rejects one second before it could
/// possibly end and accepts one second after it must have ended.
#[test]
#[ignore = "phase 3.1"]
fn accept_dispute_without_ruling_voids_after_max_ruling_period() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::multi_public(e.h.now() + WEEK, 3),
        Some(100 * USDC),
    );
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 2, 30 * USDC, 0).expect_ok("buy");

    e.h.set_time(mr.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(0))
        .expect_ok("post");
    let disputer = e.h.funded();
    let bond = fixtures::protocol_params(&e.h).dispute_bond_amount;
    let dta = e.h.token_account(&disputer.pubkey(), bond);
    e.h.dispute(&disputer, &mr.record, &dta, 1)
        .expect_ok("dispute");
    let r = e.h.record(&mr.record);
    assert_eq!(r.state, res::ResolutionState::Disputed);
    let max = fixtures::protocol_params(&e.h).max_ruling_period;

    let anyone = e.h.funded();
    e.h.set_time(r.disputed_at + max - 1);
    e.h.expire(&anyone, &mr.record).expect_res(
        R::RulingPeriodNotElapsed,
        "expire before the ruling period ends",
    );
    e.h.set_time(r.disputed_at.max(r.dispute_deadline) + max + 1);
    e.h.expire(&anyone, &mr.record)
        .expect_ok("anyone voids after the ruling period");
    let r = e.h.record(&mr.record);
    assert_eq!(r.state, res::ResolutionState::Final);
    assert!(r.void);
    assert_eq!(r.void_reason, res::VOID_REASON_RULING_TIMEOUT);

    e.h.settle_market(&anyone, &mr).expect_ok("settle as void");
    let start = e.h.balance(&ta);
    e.h.claim_refund(&t, &ta, &mr).expect_ok("holder claims");
    assert_eq!(e.h.balance(&ta) - start, 30 * USDC);
    e.h.settle_bond(&anyone, &mr.record, &disputer.pubkey(), &dta)
        .expect_ok("bond settled");
    assert_eq!(e.h.balance(&dta), bond, "bond returned on a ruling timeout");
}

/// The §27 statement for the whole vault: after a void at a refund factor
/// below 1, every holder claims and the creator withdraws, yet rounding
/// dust (`refund_pool − Σ refunds`) stays in the vault with no instruction
/// to release it. Expected to fail until accounts.md open point 1 is
/// decided (a sweep after a deadline, or a last-claimant rule).
#[test]
#[ignore = "phase 3.1 (blocked: void dust has no withdrawal path, docs/protocol/accounts.md open point 1)"]
fn void_dust_reaches_someone() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 10 * USDC);
    let mut book = e.book_for(mr, 10 * USDC, 4, 100_000 * USDC);
    let (trades, _) = near_one_refund_history(&book.sim).expect("history");
    for t in trades {
        assert!(e.trade(&mut book, t).succeeded());
    }
    e.h.set_time(book.mr.resolve_deadline + 1);
    let anyone = e.h.funded();
    e.h.expire(&anyone, &book.mr.record).expect_ok("expire");
    e.h.settle_market(&anyone, &book.mr)
        .expect_ok("settle as void");
    for who in [1usize, 3] {
        let tr = &book.traders[who];
        let kp = tr.kp.insecure_clone();
        e.h.claim_refund(&kp, &tr.ta, &book.mr).expect_ok("claim");
    }
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    e.h.withdraw_liquidity(&creator, &cta, &book.mr)
        .expect_ok("creator withdraws");
    assert_eq!(
        e.h.balance(&book.mr.vault),
        0,
        "funds left in the vault with no path out"
    );
}
