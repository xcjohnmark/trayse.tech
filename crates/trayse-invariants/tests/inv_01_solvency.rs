//! INV-1. The vault can always cover the largest possible payout.
//!
//! §27: after every instruction, for every market: reserve ≥ the largest
//! share count across outcomes; and vault token balance ≥ reserve + accrued
//! fees − amounts already paid out of them.
//!
//! Trades are real `buy`/`sell` instructions; [`Env::trade`] checks after
//! each one that the program's market, positions and vault equal the
//! [`SimMarket`] model of the handler contract (built on `trayse-lmsr`), and
//! that a trade the model rejects fails with the same error and changes
//! nothing. Each test then checks the INV-1 conditions on the program's own
//! state, plus [`certify_reserve`] (reserve ≥ C(q), certified with
//! exponentials only, independent of the logarithm the program uses).
//!
//! Random sequences use a fixed seed ([`Rng`]), so a failure is
//! reproducible. Markets with more than three outcomes use the test-only
//! `test.multi_outcome@1` template (the real templates have two or three);
//! they are seeded (market, vault and Registered record written exactly as
//! `create_market` + `fund_market` write them) so these tests depend only on
//! the trading handlers.

use solana_signer::Signer;
use trayse_invariants::fixtures;
use trayse_invariants::flows::{Env, MarketRef, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{markets_code, TxAssert, USDC};
use trayse_invariants::sim::{certify_reserve, Rng, SimMarket};
use trayse_invariants::trading::{Book, Trade};
use trayse_lmsr::{LmsrError, PriceBounds};
use trayse_markets::{self as mkt, MarketsError as M};

/// The two INV-1 conditions and the certified cost check, on the program's
/// state. Before settlement nothing has been paid out.
fn assert_solvent(e: &Env, mr: &MarketRef, what: &str) {
    let m = e.h.market(mr);
    let n = m.outcome_count as usize;
    let max_q = *m.q[..n].iter().max().unwrap();
    assert!(
        m.reserve >= max_q,
        "{what}: reserve {} < max q {max_q}",
        m.reserve
    );
    let vault = e.h.balance(&mr.vault);
    assert!(
        vault as u128 >= m.reserve as u128 + m.accrued_fees as u128,
        "{what}: vault {vault} < reserve {} + fees {}",
        m.reserve,
        m.accrued_fees
    );
    assert!(
        certify_reserve(&m.q[..n], m.b, m.reserve),
        "{what}: reserve below C(q)"
    );
}

fn random_run(e: &mut Env, book: &mut Book, seed: u64, trades: usize) {
    let mut rng = Rng::new(seed);
    for i in 0..trades {
        let t = e.random_trade(&mut rng, book);
        e.trade(book, t);
        assert_solvent(e, &book.mr, &format!("seed {seed}, trade {i}: {t:?}"));
    }
}

// ---------------------------------------------------------------- Accept

/// Accept: randomised sequences of buys and sells across outcomes,
/// including extreme prices (one buy in ten is far past the price band),
/// never violate either condition. Boundary: two outcomes and the maximum
/// outcome count (8), plus three.
#[test]
fn accept_random_sequences_never_violate_solvency() {
    for (n, seed) in [
        (2u8, 0x1001),
        (3, 0x1002),
        (mkt::OUTCOME_SLOTS as u8, 0x1003),
    ] {
        let mut e = Env::seeded(harness!());
        let mut book = e.seeded_book(n, 100 * USDC, 4, 100_000 * USDC);
        random_run(&mut e, &mut book, seed, 150);
    }
}

/// Accept: settling on any outcome pays all winners in full and leaves a
/// non-negative creator leftover. For each outcome of a three-outcome
/// market: the same random history, then `post_outcome` → `finalize` →
/// `settle_market`; every holder of the winning outcome redeems exactly
/// their shares; the creator withdraws `reserve − q[w]`; both fee shares
/// are claimed; nothing is left owed.
#[test]
fn accept_settling_on_any_outcome_pays_every_winner() {
    for w in 0..3u8 {
        let mut e = Env::real_or_panic(harness!());
        let mut book = e.seeded_book(3, 100 * USDC, 4, 100_000 * USDC);
        random_run(&mut e, &mut book, 0x2000 + w as u64, 80);
        settle_and_pay_everyone(&mut e, &book, w);
    }
}

/// Resolves `book`'s market to `w` through the real resolution path and
/// pays every winner, the creator's leftover and both fee shares.
fn settle_and_pay_everyone(e: &mut Env, book: &Book, w: u8) {
    let mr = book.mr.clone();
    e.h.set_time(mr.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(w))
        .expect_ok("post outcome");
    e.h.warp(mr.template.dispute_window + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.finalize(&anyone, &mr.record).expect_ok("finalize");

    let before = e.h.market(&mr);
    assert!(
        before.reserve >= before.q[w as usize],
        "leftover would be negative"
    );
    e.h.settle_market(&anyone, &mr).expect_ok("settle");
    let m = e.h.market(&mr);
    assert_eq!(m.phase, mkt::MarketPhase::SettledResolved);
    assert_eq!(m.winning_outcome, w);
    assert_eq!(m.creator_leftover, before.reserve - before.q[w as usize]);

    let mut paid = 0u64;
    for (who, p) in &book.sim.positions {
        let owed = p.shares[w as usize];
        if owed == 0 {
            continue;
        }
        let tr = &book.traders[*who];
        let kp = tr.kp.insecure_clone();
        let start = e.h.balance(&tr.ta);
        e.h.redeem(&kp, &tr.ta, &mr).expect_ok("winner redeems");
        assert_eq!(
            e.h.balance(&tr.ta) - start,
            owed,
            "winner {who} paid in full"
        );
        paid += owed;
    }
    assert_eq!(paid, before.q[w as usize], "every winning share paid");

    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let start = e.h.balance(&cta);
    e.h.withdraw_liquidity(&creator, &cta, &mr)
        .expect_ok("creator withdraws leftover");
    assert_eq!(e.h.balance(&cta) - start, m.creator_leftover);
    let start = e.h.balance(&cta);
    e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
        .expect_ok("creator fee share");
    let creator_fees = e.h.balance(&cta) - start;
    let admin = e.h.admin.insecure_clone();
    let dest = e.h.fee_destination;
    let start = e.h.balance(&dest);
    e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest)
        .expect_ok("app fee share");
    let app_fees = e.h.balance(&dest) - start;
    assert_eq!(creator_fees + app_fees, m.accrued_fees);
    assert_eq!(
        e.h.balance(&mr.vault),
        book.sim.vault - paid - m.creator_leftover - m.accrued_fees,
        "only rounding dust remains"
    );
}

// ---------------------------------------------------------------- Negative and adversarial

/// Negative: many minimum-size trades alternating buy and sell do not
/// reduce the reserve below the cost function.
#[test]
fn negative_min_size_alternating_trades_keep_reserve_above_cost() {
    let mut e = Env::seeded(harness!());
    let mut book = e.seeded_book(2, 10 * USDC, 2, 100_000 * USDC);
    let min = book.sim.min_trade;
    for i in 0..300 {
        let who = i % 2;
        let outcome = (i / 2) % 2;
        let before = book
            .sim
            .positions
            .get(&who)
            .map(|p| p.shares[outcome])
            .unwrap_or(0);
        e.trade(
            &mut book,
            Trade::Buy {
                who,
                outcome,
                amount: min,
                min_shares: 0,
            },
        );
        let bought = book.sim.positions[&who].shares[outcome] - before;
        if bought > 0 {
            e.trade(
                &mut book,
                Trade::Sell {
                    who,
                    outcome,
                    shares: bought,
                    min_proceeds: 0,
                },
            );
        }
        assert_solvent(&e, &book.mr, &format!("round {i}"));
    }
}

/// Negative: a trade that would push a price past the bound is rejected
/// (and changes nothing: checked by [`Env::trade`]).
#[test]
fn negative_trade_past_price_bound_rejected() {
    let mut e = Env::seeded(harness!());
    let mut book = e.seeded_book(2, 100 * USDC, 1, 1_000_000 * USDC);
    let b = book.sim.b;
    let o = e.trade(
        &mut book,
        Trade::Buy {
            who: 0,
            outcome: 0,
            amount: 20 * b,
            min_shares: 0,
        },
    );
    assert!(o.rejected_with(M::PriceBoundExceeded), "{o:?}");
    assert_solvent(&e, &book.mr, "after the rejected trade");
}

/// The overflow fixture: two outcomes at `u64::MAX − 2,000,000` shares,
/// `b = 1,000,000`. Buying 3 × b more of either outcome needs more than
/// `u64::MAX` shares, before the price reaches the band.
fn overflow_state() -> (Vec<u64>, u64, u64, u64) {
    let q = vec![u64::MAX - 2_000_000; 2];
    let b = 1_000_000;
    let reserve = trayse_lmsr::reserve(&q, b).expect("reserve fits");
    (q, b, reserve, 3 * b)
}

/// Precondition of the overflow test (model only, passes today):
/// `trayse-lmsr` reports `Overflow` on the fixture, not a wrapped result.
#[test]
fn fixture_overflow_state_overflows_in_the_maths_crate() {
    let (q, b, reserve, amount) = overflow_state();
    let r = trayse_lmsr::quote_buy(&q, b, reserve, 0, amount, &PriceBounds::DEFAULT);
    assert_eq!(r.err(), Some(LmsrError::Overflow));
}

/// Adversarial: a forced arithmetic overflow is rejected, not wrapped.
#[test]
fn adversarial_forced_overflow_rejected_not_wrapped() {
    let mut e = Env::seeded(harness!());
    let (q, b, reserve, amount) = overflow_state();
    let cutoff = e.h.now() + WEEK;
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::crypto_public(cutoff),
        Some(100 * USDC),
    );
    e.h.update_market(&mr, |m| {
        m.b = b;
        m.q[..2].copy_from_slice(&q);
        m.reserve = reserve;
    });
    let mint = e.h.mint;
    e.h.write_token_account(mr.vault, mint, &mr.market, reserve);
    let (trader, ta) = e.trader(1_000 * USDC);
    let before = e.h.data(&mr.market);
    e.h.buy(&trader, &ta, &mr, 0, amount + amount / 50, 0)
        .expect_mkt(M::MathOverflow, "buy that overflows the share count");
    assert_eq!(e.h.data(&mr.market), before);
    assert_eq!(e.h.balance(&ta), 1_000 * USDC);
}

// ---------------------------------------------------------------- Boundary

/// Boundary: the smallest allowed funding is accepted (one unit less is
/// rejected) and the market is solvent through trading.
#[test]
fn boundary_smallest_allowed_funding() {
    let mut e = Env::real_or_panic(harness!());
    let min = fixtures::app_params(&e.h).min_funding;
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let mr =
        e.h.create_market(&creator, &MarketSpec::crypto_public(e.h.now() + WEEK))
            .ok_or_panic("create");
    e.h.fund_market(&creator, &cta, &mr, min - 1)
        .expect_mkt(M::FundingBelowMinimum, "funding one unit below the minimum");
    e.h.fund_market(&creator, &cta, &mr, min)
        .expect_ok("minimum funding");
    let m = e.h.market(&mr);
    assert_eq!(m.b, trayse_lmsr::liquidity_for_funding(min, 2).unwrap());
    assert_eq!(e.h.balance(&mr.vault), min);
    let mut book = e.book_for(mr, min, 3, 10_000 * USDC);
    random_run(&mut e, &mut book, 0x3001, 100);
}

/// Boundary: the largest allowed funding. **Spec gap:** no maximum funding
/// is configured (§16.4 and the configuration set none); the largest the
/// maths supports is `funding_for_liquidity(MAX_LIQUIDITY, n)`, used here.
#[test]
fn boundary_largest_allowed_funding() {
    let mut e = Env::real_or_panic(harness!());
    let funding = trayse_lmsr::funding_for_liquidity(trayse_lmsr::MAX_LIQUIDITY, 2).unwrap();
    let creator = e.creator.insecure_clone();
    let big = e.h.token_account(&creator.pubkey(), funding);
    let mr =
        e.h.create_market(&creator, &MarketSpec::crypto_public(e.h.now() + WEEK))
            .ok_or_panic("create");
    e.h.fund_market(&creator, &big, &mr, funding)
        .expect_ok("largest funding");
    let m = e.h.market(&mr);
    assert!(m.b <= trayse_lmsr::MAX_LIQUIDITY);
    assert_eq!(e.h.balance(&mr.vault), funding);
    // Random buys reach 20·b (past the band) and b ≈ 1.44·funding, so each
    // trader holds 30× the funding: a rejection must come from the program,
    // never from an empty token account.
    let mut book = e.book_for(mr, funding, 2, 30 * funding);
    random_run(&mut e, &mut book, 0x3002, 40);
}

/// Boundary: all shares on one outcome. Buy only outcome 0 until the price
/// band stops it; the market stays solvent and settling on that outcome
/// pays every holder.
#[test]
fn boundary_all_shares_on_one_outcome() {
    let mut e = Env::real_or_panic(harness!());
    let mut book = e.seeded_book(2, 100 * USDC, 3, 1_000_000 * USDC);
    let b = book.sim.b;
    for i in 0..200 {
        let o = e.trade(
            &mut book,
            Trade::Buy {
                who: i % 3,
                outcome: 0,
                amount: b / 4,
                min_shares: 0,
            },
        );
        assert_solvent(&e, &book.mr, &format!("buy {i}"));
        if o.rejected_with(M::PriceBoundExceeded) {
            break;
        }
        assert!(i < 199, "the price band never stopped one-sided buying");
    }
    assert_eq!(book.sim.q[1], 0);
    settle_and_pay_everyone(&mut e, &book, 0);
}

/// Model sanity for the boundary above (passes today): one-sided buying
/// reaches the band in the model.
#[test]
fn fixture_one_sided_buying_reaches_the_band_in_the_model() {
    let mut sim = SimMarket::funded(2, 100 * USDC, 100, 10_000, PriceBounds::DEFAULT);
    let b = sim.b;
    let mut stopped = false;
    for _ in 0..200 {
        if sim.buy(0, 0, b / 4, 0).err().map(markets_code)
            == Some(markets_code(M::PriceBoundExceeded))
        {
            stopped = true;
            break;
        }
    }
    assert!(stopped);
}
