//! Reproduces the numbers in the specification and tests the price bounds:
//! tasks 1.2.6 (price bounds), 1.2.7 (§16.4 worked numbers, funding and
//! prices for 2..=8 outcomes) and 1.2.8 (§16.9 void refunds).

use trayse_lmsr::*;

const USDC: u64 = 1_000_000;
const B: u64 = 100 * USDC; // §16.4: b = 100 USDC

fn round2(v: u64) -> f64 {
    ((v as f64) / 1e4).round() / 100.0
}

#[test]
fn worked_numbers_table_16_4() {
    // Funding 100 ln 2 ≈ 69.31 USDC.
    let funding = funding_for_liquidity(B, 2).unwrap();
    assert_eq!(funding, 69_314_719); // ceil(69.3147180559...)
    assert_eq!(round2(funding), 69.31);

    // (target price, shares bought, USDC paid, average price) from §16.4.
    let table: [(f64, f64, f64, f64); 5] = [
        (0.55, 20.07, 10.54, 0.525),
        (0.60, 40.55, 22.31, 0.550),
        (0.75, 109.86, 69.31, 0.631),
        (0.90, 219.72, 160.94, 0.732),
        (0.99, 459.51, 391.20, 0.851),
    ];
    // The 99% row sits exactly on the placeholder 99% bound, so the table is
    // reproduced with a wider band; the default band is tested separately.
    let wide = PriceBounds {
        min_ppm: 1_000,
        max_ppm: 999_000,
    };
    let q0 = [0u64, 0];
    let r0 = reserve(&q0, B).unwrap();
    assert_eq!(r0, funding);
    for (p, shares_t, paid_t, avg_t) in table {
        // Shares that move "Yes" from 50% to p: b ln(p / (1 - p)).
        let shares = (B as f64 * (p / (1.0 - p)).ln()).round() as u64;
        assert_eq!(round2(shares), shares_t, "shares for {p}");
        let by_shares = quote_buy_shares(&q0, B, r0, 0, shares, &wide).unwrap();
        assert_eq!(round2(by_shares.amount), paid_t, "paid for {p}");
        let avg = by_shares.amount as f64 / shares as f64;
        assert_eq!((avg * 1000.0).round() / 1000.0, avg_t, "avg for {p}");
        // Price after the trade.
        let (lo, hi) = price_bounds_ppm(&[shares, 0], B, 0).unwrap();
        let target = (p * 1e6).round() as u32;
        assert!(
            lo.abs_diff(target) <= 2 && hi.abs_diff(target) <= 2,
            "price {p}: {lo} {hi}"
        );
        // Spending the table amount buys the table share count (closed form).
        let by_amount = quote_buy(&q0, B, r0, 0, by_shares.amount, &wide).unwrap();
        assert!(by_amount.shares <= shares + 2 && by_amount.shares + 3 >= shares);
        assert_eq!(round2(by_amount.shares), shares_t);
    }
    // "Near 50%, each USDC moves the price by about 0.5/b": 10 USDC ≈ 5 points.
    let ten = quote_buy(&q0, B, r0, 0, 10 * USDC, &PriceBounds::DEFAULT).unwrap();
    let (lo, _) = price_bounds_ppm(&[ten.shares, 0], B, 0).unwrap();
    assert!((547_000..=550_000).contains(&lo), "{lo}");
}

#[test]
fn funding_and_prices_for_2_to_8_outcomes() {
    for n in MIN_OUTCOMES..=MAX_OUTCOMES {
        let f = funding_for_liquidity(B, n).unwrap();
        let exact = B as f64 * (n as f64).ln();
        assert!(
            f as f64 >= exact && (f as f64) - exact < 1.0,
            "n {n}: {f} vs {exact}"
        );
        // Inverse: the b a funding amount buys never needs more than it.
        let b = liquidity_for_funding(f, n).unwrap();
        assert!(funding_for_liquidity(b, n).unwrap() <= f);
        assert!(b.abs_diff(B) <= 2, "n {n}: b {b}");
        // Starting prices are 1/n and sum to 1.
        let q = vec![0u64; n];
        let mut lo_sum = 0u64;
        let mut hi_sum = 0u64;
        for i in 0..n {
            let (lo, hi) = price_bounds_ppm(&q, B, i).unwrap();
            let target = 1_000_000 / n as u32;
            assert!(lo <= target + 1 && hi + 1 >= target);
            lo_sum += lo as u64;
            hi_sum += hi as u64;
        }
        assert!(lo_sum <= 1_000_000 && hi_sum >= 1_000_000);
        // A skewed state: prices still sum to 1 within rounding.
        let q: Vec<u64> = (0..n as u64).map(|j| j * 37 * USDC).collect();
        let (mut lo_sum, mut hi_sum) = (0u64, 0u64);
        for i in 0..n {
            let (lo, hi) = price_bounds_ppm(&q, B, i).unwrap();
            lo_sum += lo as u64;
            hi_sum += hi as u64;
        }
        assert!(lo_sum <= 1_000_000 && hi_sum >= 1_000_000 && hi_sum - lo_sum <= 2 * n as u64);
    }
}

#[test]
fn price_bounds_configuration() {
    let ok = PriceBounds::DEFAULT;
    for n in 2..=8 {
        assert_eq!(ok.validate(n), Ok(()));
    }
    let bad = [
        (0, 990_000),
        (500_000, 500_000),
        (600_000, 500_000),
        (10_000, 1_000_000),
        (200_000, 990_000), // 1/8 = 12.5% is below the minimum
        (10_000, 400_000),  // 1/2 = 50% is above the maximum
    ];
    for (min_ppm, max_ppm) in bad {
        let pb = PriceBounds { min_ppm, max_ppm };
        let n = if min_ppm == 200_000 { 8 } else { 2 };
        assert_eq!(pb.validate(n), Err(LmsrError::InvalidPriceBounds), "{pb:?}");
        let r = reserve(&vec![0; n], B).unwrap();
        assert_eq!(
            quote_buy(&vec![0; n], B, r, 0, USDC, &pb),
            Err(LmsrError::InvalidPriceBounds)
        );
    }
}

#[test]
fn buy_up_to_the_upper_bound() {
    let pb = PriceBounds::DEFAULT;
    let q0 = [0u64, 0];
    let r0 = reserve(&q0, B).unwrap();
    // p = 99% exactly at shares = b ln 99 = 459.511985... USDC.
    let edge = (B as f64 * 99f64.ln()) as u64;
    assert!(quote_buy_shares(&q0, B, r0, 0, edge - 1_000, &pb).is_ok());
    assert_eq!(
        quote_buy_shares(&q0, B, r0, 0, edge + 1_000, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
    // Configurable: an 80% cap sits at b ln 4 = 138.629436... USDC.
    let pb80 = PriceBounds {
        min_ppm: 200_000,
        max_ppm: 800_000,
    };
    let edge80 = (B as f64 * 4f64.ln()) as u64;
    assert!(quote_buy_shares(&q0, B, r0, 0, edge80 - 1_000, &pb80).is_ok());
    assert_eq!(
        quote_buy_shares(&q0, B, r0, 0, edge80 + 1_000, &pb80),
        Err(LmsrError::PriceBoundExceeded)
    );
    // By amount: the cost to reach 99% is b ln 50 = 391.202300... USDC.
    let cost99 = (B as f64 * 50f64.ln()) as u64;
    assert!(quote_buy(&q0, B, r0, 0, cost99 - 1_000, &pb).is_ok());
    assert_eq!(
        quote_buy(&q0, B, r0, 0, cost99 + 1_000, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
    // Huge amounts (> 14 b) are rejected before any exponential is formed.
    assert_eq!(
        quote_buy(&q0, B, r0, 0, u64::MAX / 2, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
}

/// Certified `r >= C(q)` with exponentials only, plus `r >= max q`.
fn solvent(q: &[u64], b: u64, r: u64) -> bool {
    solvent_b(q, b, r)
}

fn solvent_b(q: &[u64], b: u64, r: u64) -> bool {
    use trayse_lmsr::math::{exp_neg_up, exp_pos_down};
    let m = *q.iter().max().unwrap();
    if r < m {
        return false;
    }
    let s_hi: u128 = q
        .iter()
        .map(|&x| exp_neg_up((((m - x) as u128) << 64) / b as u128))
        .sum();
    exp_pos_down((((r - m) as u128) << 64) / b as u128).unwrap() >= s_hi
}

/// Applies a sale and checks solvency and vault conservation.
fn checked_sell(q: &mut [u64], r: &mut u64, i: usize, shares: u64) -> Quote {
    let x = quote_sell(q, B, *r, i, shares).unwrap();
    assert_eq!(*r, x.new_reserve + x.amount + x.dust, "conservation");
    q[i] -= shares;
    assert_eq!(x.new_reserve, reserve(q, B).unwrap(), "no drift");
    assert!(solvent(q, B, x.new_reserve), "solvent after sale");
    *r = x.new_reserve;
    x
}

#[test]
fn sells_are_never_blocked_by_the_price_band() {
    // P9: restrictions never block exit. Yes at ~1.01%; the 1% edge is at
    // q_no - q_yes = 459.511985 USDC.
    let pb = PriceBounds::DEFAULT;
    let mut q = [100 * USDC, 559 * USDC];
    let mut r = reserve(&q, B).unwrap();
    let (lo, _) = price_bounds_ppm(&q, B, 0).unwrap();
    assert!((10_000..10_200).contains(&lo));
    // A buy of "No" that would push "Yes" below 1% is refused ...
    assert!(quote_buy_shares(&q, B, r, 1, 500_000, &pb).is_ok());
    assert_eq!(
        quote_buy_shares(&q, B, r, 1, 530_000, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
    // ... but selling "Yes" below 1% always succeeds, down to the last share.
    checked_sell(&mut q, &mut r, 0, 530_000);
    let (_, hi) = price_bounds_ppm(&q, B, 0).unwrap();
    assert!(hi < 10_000, "Yes is now below the 1% floor: {hi}");
    let all = q[0];
    checked_sell(&mut q, &mut r, 0, all);
    assert_eq!(q[0], 0);
    // Out of band, buying the leader is still refused, but a buy that moves
    // the low outcome back towards the band is allowed.
    assert_eq!(
        quote_buy(&q, B, r, 1, USDC, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
    let back = quote_buy(&q, B, r, 0, USDC, &pb).unwrap();
    assert!(back.shares > 0);
}

#[test]
fn a_sale_may_push_another_outcome_above_the_cap() {
    // Three outcomes, 1%/90% band: selling an underdog raises the leader.
    let pb = PriceBounds {
        min_ppm: 10_000,
        max_ppm: 900_000,
    };
    let mut q = [350 * USDC, 80 * USDC, 80 * USDC];
    let mut r = reserve(&q, B).unwrap();
    let (lead, _) = price_bounds_ppm(&q, B, 0).unwrap();
    assert!((880_000..=885_000).contains(&lead), "{lead}");
    // A buy that would take the leader past 90% is refused ...
    assert_eq!(
        quote_buy_shares(&q, B, r, 0, 30 * USDC, &pb),
        Err(LmsrError::PriceBoundExceeded)
    );
    // ... while the sale that does the same succeeds.
    checked_sell(&mut q, &mut r, 1, 80 * USDC);
    let (lead, _) = price_bounds_ppm(&q, B, 0).unwrap();
    assert!(lead > 900_000, "{lead}");
    // Holders of the other underdog can still exit too.
    checked_sell(&mut q, &mut r, 2, 80 * USDC);
}

#[test]
fn tiny_sales_with_zero_proceeds_succeed() {
    // One base-unit share at ~50% is worth ~0.5 base units: proceeds round to
    // zero, the sale still goes through and the freed reserve becomes dust.
    let mut q = [USDC, 0];
    let mut r = reserve(&q, B).unwrap();
    let x = checked_sell(&mut q, &mut r, 0, 1);
    assert_eq!(x.amount, 0);
    assert_eq!(q, [USDC - 1, 0]);
    // Selling zero shares is still an input error.
    assert_eq!(quote_sell(&q, B, r, 0, 0), Err(LmsrError::ZeroAmount));
}

#[test]
fn tiny_sales_succeed_at_maximum_liquidity() {
    // At b = 10^15 one share of a cheap outcome changes C by far less than the
    // rounding of the sums; the sale must still go through.
    let b = MAX_LIQUIDITY;
    for (q0, q1) in [(b, 16 * b), (b, b), (16 * b, b), (1, 2)] {
        let q = [q0, q1];
        let r = reserve(&q, b).unwrap();
        for (i, shares) in [(0, 1), (1, 1), (0, 1_000), (1, 1_000_000)] {
            if shares > q[i] {
                continue;
            }
            let x = quote_sell(&q, b, r, i, shares)
                .unwrap_or_else(|e| panic!("{q:?} sell {shares} of {i}: {e:?}"));
            assert_eq!(r, x.new_reserve + x.amount + x.dust);
            let mut q2 = q;
            q2[i] -= shares;
            assert!(solvent_b(&q2, b, x.new_reserve));
        }
    }
}

#[test]
fn extreme_sales_and_recovery_buys() {
    // Both outcomes at 100,000 USDC (1,000 b): selling one side completely
    // drives its price to about e^-1000. The sale must still succeed, and a
    // later buy of that outcome must still quote (far-below-leader path).
    let pb = PriceBounds::DEFAULT;
    let mut q = [100_000 * USDC, 100_000 * USDC];
    let mut r = reserve(&q, B).unwrap();
    let x = checked_sell(&mut q, &mut r, 1, 100_000 * USDC);
    // Proceeds ≈ C(q) - C(q') = 100,000 + b ln 2 - (100,000 + b ln(1 + e^-1000)).
    assert!(x.amount.abs_diff(69_314_718) <= 2, "{}", x.amount);
    for amount in [2, 1_000, USDC, 50 * USDC] {
        let buy = quote_buy(&q, B, r, 1, amount, &pb).unwrap();
        assert!(buy.shares > 0);
        let mut q2 = q;
        q2[1] += buy.shares;
        assert!(solvent(&q2, B, buy.new_reserve));
        assert_eq!(r + buy.amount, buy.new_reserve + buy.dust);
    }
}

/// The §16.9 example passes through 99.3% (500 Yes shares against 0 No),
/// beyond the placeholder 99% cap, so the void examples use a wider band.
const WIDE: PriceBounds = PriceBounds {
    min_ppm: 1_000,
    max_ppm: 999_000,
};

/// Applies a buy-by-shares and returns the amount paid.
fn buy(q: &mut [u64], r: &mut u64, vault: &mut u64, i: usize, shares: u64) -> u64 {
    let x = quote_buy_shares(q, B, *r, i, shares, &WIDE).unwrap();
    q[i] += shares;
    *r = x.new_reserve;
    *vault += x.amount;
    x.amount
}

/// Applies a sell and returns the proceeds.
fn sell(q: &mut [u64], r: &mut u64, vault: &mut u64, i: usize, shares: u64) -> u64 {
    let x = quote_sell(q, B, *r, i, shares).unwrap();
    q[i] -= shares;
    *r = x.new_reserve;
    *vault -= x.amount;
    x.amount
}

#[test]
fn void_insolvency_example_16_9() {
    // §16.9 describes the sequence only in words. Constructed sequence (the
    // spec does not list the amounts): each round, an early buyer takes 100
    // shares, a larger buyer then takes 400 shares on the same side, and the
    // early buyer sells their 100 at a profit; once on Yes, once on No.
    // With b = 100 this reproduces both published figures exactly.
    let mut q = [0u64, 0];
    let mut r = reserve(&q, B).unwrap();
    let funding = r;
    let mut vault = funding;
    let mut basis = Vec::new();
    let mut profit_taken = 0i64;
    for side in 0..2 {
        let early_paid = buy(&mut q, &mut r, &mut vault, side, 100 * USDC);
        let large_paid = buy(&mut q, &mut r, &mut vault, side, 400 * USDC);
        let early_back = sell(&mut q, &mut r, &mut vault, side, 100 * USDC);
        assert!(early_back > early_paid, "early buyer sells at a profit");
        profit_taken += early_back as i64 - early_paid as i64;
        basis.push(large_paid); // the early buyer's basis is now 0
    }
    let total_basis: u64 = basis.iter().sum();
    assert_eq!(q, [400 * USDC, 400 * USDC]);
    assert_eq!(round2(total_basis), 495.81);
    assert_eq!(round2(r), 469.31);
    // The profit-takers removed more than the creator's 69.31 of funding.
    assert!(profit_taken as u64 > funding);

    // Uncapped refunds would exceed the pool (fees are zero in this example).
    let pool = r;
    assert!(total_basis > pool);
    // The capped rule: factor = pool / total basis ≈ 0.9465.
    assert!((946_000..947_000).contains(&refund_factor_ppm(pool, total_basis)));
    let refunds: Vec<u64> = basis
        .iter()
        .map(|&c| void_refund(c, pool, total_basis).unwrap())
        .collect();
    let paid: u64 = refunds.iter().sum();
    println!(
        "16.9: total cost basis {total_basis}, pool {pool}, factor {} ppm, refunds {refunds:?} (sum {paid}), creator {}",
        refund_factor_ppm(pool, total_basis),
        pool - paid
    );
    assert!(paid <= pool, "refunds fit the pool");
    assert!(
        pool - paid < basis.len() as u64,
        "only rounding dust is left"
    );
    for (&c, &refund) in basis.iter().zip(&refunds) {
        assert!(refund <= c, "nobody is refunded more than they paid");
    }
    // Every claimant, in either order, can be paid (the last one included).
    let mut left = pool;
    for &refund in refunds.iter().rev() {
        left = left.checked_sub(refund).expect("last claimant paid");
    }
    // Rounding dust from trading stays in the vault for the creator.
    assert!(vault >= r);
}

#[test]
fn void_without_profit_taking_refunds_in_full() {
    // Without profit-taking the factor is 1 and the creator recovers the
    // full funding (plus rounding dust).
    let mut q = [0u64, 0, 0];
    let mut r = reserve(&q, B).unwrap();
    let funding = r;
    let mut vault = funding;
    let paid = [
        buy(&mut q, &mut r, &mut vault, 0, 120 * USDC),
        buy(&mut q, &mut r, &mut vault, 1, 80 * USDC),
        buy(&mut q, &mut r, &mut vault, 0, 30 * USDC),
        buy(&mut q, &mut r, &mut vault, 2, 55 * USDC),
    ];
    let total: u64 = paid.iter().sum();
    let pool = r;
    assert!(pool >= total);
    assert_eq!(refund_factor_ppm(pool, total), 1_000_000);
    let refunds: u64 = paid
        .iter()
        .map(|&c| void_refund(c, pool, total).unwrap())
        .sum();
    assert_eq!(refunds, total);
    // Creator: pool - refunds plus dust outside the reserve >= funding.
    assert!(vault - refunds >= funding);
}

#[test]
fn refund_helpers() {
    assert_eq!(void_refund(10, 100, 50), Some(10));
    assert_eq!(void_refund(10, 50, 100), Some(5));
    assert_eq!(void_refund(3, 2, 3), Some(2));
    assert_eq!(void_refund(4, 2, 3), None);
    assert_eq!(void_refund(0, 0, 0), Some(0));
    // Refund factor just below 1: every refund rounds down, the sum fits.
    let bases = [333_333u64, 333_333, 333_334];
    let total: u64 = bases.iter().sum();
    let pool = total - 1;
    let sum: u64 = bases
        .iter()
        .map(|&c| void_refund(c, pool, total).unwrap())
        .sum();
    assert!(sum <= pool);
    assert_eq!(basis_after_sale(1_000, 10, 3), Some((700, 300)));
    assert_eq!(basis_after_sale(1_000, 3, 1), Some((666, 334)));
    assert_eq!(basis_after_sale(1_000, 3, 4), None);
}
