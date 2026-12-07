//! INV-11. Rounding never creates a deficit.
//!
//! §27: for any trade, the amount credited to reserve is at least the exact
//! cost; the amount paid out is at most the exact proceeds, payout or
//! refund.
//!
//! "Exact" is the real-valued LMSR cost `C(q) = b·ln Σ exp(q_j/b)`,
//! bracketed by `trayse_lmsr::cost_bounds_q64` (validated against a
//! 100-digit reference in Phase 1.2). For each real trade the test requires
//! the vault-favouring sign against the **far** end of the bracket:
//!
//! * buy: the trader's net amount (after the fee), all of which enters the
//!   vault, ≥ C(q') − C(q), and the reserve increase ≤ that net amount (the
//!   rest is dust). The reserve increase alone can sit a few base units
//!   below C(q') − C(q), because the stored reserve before the trade was
//!   already rounded up above C(q); solvency is the separate check below;
//! * sell: gross proceeds ≤ C(q) − C(q'), and the reserve falls by at least
//!   the gross proceeds; the seller gets gross minus the fee;
//! * after every trade: reserve ≥ C(q') ([`certify_reserve`], exponentials
//!   only);
//! * refunds: `refund ≤ basis × pool / total` exactly.

use trayse_invariants::flows::{Env, MarketSpec, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::sim::{
    certify_reserve, charge_covers_exact_cost, payment_within_exact_proceeds, refund_within_exact,
    Rng, SimMarket,
};
use trayse_invariants::trading::{near_one_refund_history, Book, Observed, Trade};
use trayse_lmsr::PriceBounds;
use trayse_markets::{self as mkt, MarketsError as M};

/// The vault-favouring checks for one observed trade.
fn assert_rounds_toward_vault(o: &Observed) {
    if !o.succeeded() {
        return;
    }
    assert!(
        certify_reserve(&o.q_after, o.b, o.reserve_after),
        "{o:?}: reserve below C(q')"
    );
    if let Some(buy) = o.buy {
        let credited = o.reserve_after - o.reserve_before;
        assert!(
            charge_covers_exact_cost(&o.q_before, &o.q_after, o.b, buy.net),
            "{o:?}: net charge below the exact cost"
        );
        assert!(
            buy.net >= credited,
            "{o:?}: credited more than the trader paid"
        );
    }
    if let Some(sell) = o.sell {
        assert!(
            payment_within_exact_proceeds(&o.q_before, &o.q_after, o.b, sell.gross),
            "{o:?}: paid more than the exact proceeds"
        );
        assert!(
            o.reserve_before - o.reserve_after >= sell.gross,
            "{o:?}: reserve fell less than the payout"
        );
        assert_eq!(sell.net + sell.fee, sell.gross);
    }
}

// ---------------------------------------------------------------- Accept

/// Accept: property test. Random real trades on markets with 2, 3 and 8
/// outcomes; every result compared with the certified exact value has the
/// vault-favouring sign, and the program's state equals the model.
#[test]
fn accept_property_every_trade_rounds_toward_the_vault() {
    for (n, seed) in [(2u8, 0x1101), (3, 0x1102), (8, 0x1103)] {
        let mut e = Env::seeded(harness!());
        let mut book = e.seeded_book(n, 50 * USDC, 4, 100_000 * USDC);
        let mut rng = Rng::new(seed);
        let mut checked = 0;
        for _ in 0..150 {
            let t = e.random_trade(&mut rng, &book);
            let o = e.trade(&mut book, t);
            assert_rounds_toward_vault(&o);
            checked += o.succeeded() as usize;
        }
        assert!(checked > 100, "too few successful trades: {checked}");
    }
}

// ---------------------------------------------------------------- Boundary

/// Boundary: one-unit trades. A 1-unit buy is below the minimum trade; a
/// buy of exactly the minimum is accepted; a 1-share sale is either paid at
/// most its exact proceeds or rejected exactly as the model says.
#[test]
fn boundary_one_unit_trades() {
    let mut e = Env::seeded(harness!());
    let mut book = e.seeded_book(2, 10 * USDC, 1, 10_000 * USDC);
    let o = e.trade(
        &mut book,
        Trade::Buy {
            who: 0,
            outcome: 0,
            amount: 1,
            min_shares: 0,
        },
    );
    assert!(o.rejected_with(M::TradeBelowMinimum), "{o:?}");
    let min = book.sim.min_trade;
    let o = e.trade(
        &mut book,
        Trade::Buy {
            who: 0,
            outcome: 0,
            amount: min,
            min_shares: 0,
        },
    );
    assert!(o.succeeded(), "{o:?}");
    assert_rounds_toward_vault(&o);
    for _ in 0..5 {
        let o = e.trade(
            &mut book,
            Trade::Sell {
                who: 0,
                outcome: 0,
                shares: 1,
                min_proceeds: 0,
            },
        );
        assert_rounds_toward_vault(&o);
    }
}

/// Boundary: trades at the price bounds. Outcome 0 is bought up to the
/// upper bound (outcome 1 sits at the lower one); a minimum trade at the
/// edge, and sales of both sides there, all round toward the vault.
#[test]
fn boundary_trades_at_the_price_bounds() {
    let mut e = Env::seeded(harness!());
    let mut book = e.seeded_book(2, 10 * USDC, 2, 1_000_000 * USDC);
    let b = book.sim.b;
    let mut amount = b;
    while amount >= book.sim.min_trade {
        let o = e.trade(
            &mut book,
            Trade::Buy {
                who: 0,
                outcome: 0,
                amount,
                min_shares: 0,
            },
        );
        assert_rounds_toward_vault(&o);
        if !o.succeeded() {
            assert!(o.rejected_with(M::PriceBoundExceeded), "{o:?}");
            amount /= 2;
        }
    }
    let (_, hi) = trayse_lmsr::price_bounds_ppm(&book.sim.q, b, 0).unwrap();
    assert!(
        hi > 980_000,
        "price of outcome 0 reached the band: {hi} ppm"
    );
    let min = book.sim.min_trade;
    let o = e.trade(
        &mut book,
        Trade::Buy {
            who: 1,
            outcome: 1,
            amount: min,
            min_shares: 0,
        },
    );
    assert_rounds_toward_vault(&o);
    let held = book.sim.positions[&0].shares[0];
    let o = e.trade(
        &mut book,
        Trade::Sell {
            who: 0,
            outcome: 0,
            shares: held / 3,
            min_proceeds: 0,
        },
    );
    assert_rounds_toward_vault(&o);
    if let Some(p) = book.sim.positions.get(&1) {
        if p.shares[1] > 0 {
            let s = p.shares[1];
            let o = e.trade(
                &mut book,
                Trade::Sell {
                    who: 1,
                    outcome: 1,
                    shares: s,
                    min_proceeds: 0,
                },
            );
            assert_rounds_toward_vault(&o);
        }
    }
}

/// The base model of the near-one refund history: a two-outcome market
/// at the minimum funding under the test configuration.
fn near_one_base() -> SimMarket {
    SimMarket::funded(2, 10 * USDC, 100, 10_000, PriceBounds::DEFAULT)
}

/// Fixture check (model only, passes today): a trade history exists whose
/// void refund factor is just below 1.
#[test]
fn fixture_near_one_refund_history_exists() {
    let (trades, sim) = near_one_refund_history(&near_one_base()).expect("history found");
    let f = sim.refund_factor_ppm();
    assert!((990_000..1_000_000).contains(&f), "factor {f}");
    assert_eq!(trades.len(), 6);
    let pool = sim.reserve + sim.accrued_fees;
    for who in [1, 3] {
        let basis: u64 = sim.positions[&who].cost_basis.iter().sum();
        assert!(refund_within_exact(
            sim.refund(who),
            basis,
            pool,
            sim.total_cost_basis
        ));
    }
}

/// Replays the near-one history on a real crypto market (minimum funding),
/// lets it expire with nobody resolving, and settles it as void.
fn voided_near_one_market(e: &mut Env) -> Book {
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 10 * USDC);
    let mut book = e.book_for(mr, 10 * USDC, 4, 100_000 * USDC);
    let (trades, model) = near_one_refund_history(&book.sim).expect("history");
    for t in trades {
        let o = e.trade(&mut book, t);
        assert!(o.succeeded(), "{o:?}");
        assert_rounds_toward_vault(&o);
    }
    assert_eq!(book.sim.refund_factor_ppm(), model.refund_factor_ppm());
    e.h.set_time(book.mr.resolve_deadline + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.expire(&anyone, &book.mr.record).expect_ok("expire");
    e.h.settle_market(&anyone, &book.mr)
        .expect_ok("settle as void");
    let m = e.h.market(&book.mr);
    assert_eq!(m.phase, mkt::MarketPhase::SettledVoided);
    assert_eq!(m.refund_pool, book.sim.reserve + book.sim.accrued_fees);
    assert_eq!(m.void_total_cost_basis, book.sim.total_cost_basis);
    assert_eq!(m.refund_factor_ppm, book.sim.refund_factor_ppm());
    assert!(m.refund_factor_ppm < 1_000_000);
    book
}

/// Boundary: refund factor just below 1. Every refund is at most the exact
/// pro-rata amount and equals `void_refund` of the settlement snapshot.
#[test]
fn boundary_refund_factor_just_below_one() {
    let mut e = Env::real_or_panic(harness!());
    let book = voided_near_one_market(&mut e);
    let m = e.h.market(&book.mr);
    for who in [1usize, 3] {
        let basis: u64 = book.sim.positions[&who].cost_basis.iter().sum();
        let expected =
            trayse_lmsr::void_refund(basis, m.refund_pool, m.void_total_cost_basis).unwrap();
        assert!(expected < basis, "factor below 1 scales the refund down");
        assert!(refund_within_exact(
            expected,
            basis,
            m.refund_pool,
            m.void_total_cost_basis
        ));
        let tr = &book.traders[who];
        let kp = tr.kp.insecure_clone();
        let start = e.h.balance(&tr.ta);
        e.h.claim_refund(&kp, &tr.ta, &book.mr)
            .expect_ok("claim refund");
        assert_eq!(e.h.balance(&tr.ta) - start, expected);
    }
}

/// Boundary: the last claimant on a voided market can still be paid, in
/// either claim order, and the vault never goes short.
#[test]
fn boundary_last_claimant_on_voided_market_is_paid() {
    for order in [[1usize, 3], [3, 1]] {
        let mut e = Env::real_or_panic(harness!());
        let book = voided_near_one_market(&mut e);
        let m = e.h.market(&book.mr);
        let mut vault = e.h.balance(&book.mr.vault);
        for who in order {
            let basis: u64 = book.sim.positions[&who].cost_basis.iter().sum();
            let expected =
                trayse_lmsr::void_refund(basis, m.refund_pool, m.void_total_cost_basis).unwrap();
            let tr = &book.traders[who];
            let kp = tr.kp.insecure_clone();
            e.h.claim_refund(&kp, &tr.ta, &book.mr)
                .expect_ok("claim refund");
            vault -= expected;
            assert_eq!(
                e.h.balance(&book.mr.vault),
                vault,
                "vault paid exactly the refund"
            );
        }
        // Sellers who hold nothing have no refund basis; the creator's
        // leftover (pool − total, floored at 0) is 0 here.
        assert_eq!(m.creator_leftover, 0);
    }
}
