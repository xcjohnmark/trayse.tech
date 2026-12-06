//! Property tests for tasks 1.2.2 (cost bounds), 1.2.3 (trade rounding) and
//! 1.2.4 (reserve accounting over long random sequences).
//!
//! These tests use a 64-bit float model only as an approximate cross-check;
//! the authoritative "on the declared side of the exact value" check is
//! `scripts/check_reference.py` (100-digit reference). Inside these tests the
//! certified check is the exponential-only certificate `certify_reserve`.

mod common;

use common::Rng;
use trayse_lmsr::math::{exp_neg_up, exp_pos_down};
use trayse_lmsr::*;

const ONE: u128 = 1 << 64;

/// Float model of `C(q)` (approximate; for tolerance checks only).
fn cost_f64(q: &[u64], b: u64) -> f64 {
    let m = *q.iter().max().unwrap();
    let bf = b as f64;
    let s: f64 = q.iter().map(|&x| (-((m - x) as f64) / bf).exp()).sum();
    m as f64 + bf * s.ln()
}

/// Certified `r >= C(q)` using exponentials only: `exp((r - m)/b) >= Σ exp((q_j - m)/b)`.
fn certify_reserve(q: &[u64], b: u64, r: u64) -> bool {
    let m = *q.iter().max().unwrap();
    if r < m {
        return false;
    }
    let s_hi: u128 = q
        .iter()
        .map(|&x| {
            // Lower bound of (m - x)/b -> upper bound of the term.
            let x_lo = (((m - x) as u128) << 64) / b as u128;
            exp_neg_up(x_lo)
        })
        .sum();
    let y_lo = (((r - m) as u128) << 64) / b as u128;
    exp_pos_down(y_lo).unwrap() >= s_hi
}

fn random_b(rng: &mut Rng) -> u64 {
    match rng.range(0, 9) {
        0 => rng.range(1, 1_000),
        1 => rng.range(1_000, 1_000_000),
        _ => rng.range(1_000_000, 1_000_000_000_000),
    }
}

/// A state whose prices lie inside [1%, 99%]: spreads of at most 2b.
fn random_state(rng: &mut Rng, n: usize, b: u64) -> Vec<u64> {
    let base = if rng.chance(1, 3) {
        0
    } else {
        rng.log_uniform(1_000_000_000_000)
    };
    (0..n)
        .map(|_| base + (b as u128 * rng.range(0, 2_000) as u128 / 1_000) as u64)
        .collect()
}

#[test]
fn cost_upper_bound_dominates_cost_and_max_q() {
    // 1.2.2: C_up(q) >= C(q) >= max q, for random states.
    let mut rng = Rng::new(1);
    for _ in 0..20_000 {
        let n = rng.range(2, 8) as usize;
        let b = random_b(&mut rng);
        let q = random_state(&mut rng, n, b);
        let r = reserve(&q, b).unwrap();
        let c_floor = cost_floor(&q, b).unwrap();
        let (m, lo, hi) = cost_bounds_q64(&q, b).unwrap();
        let max_q = *q.iter().max().unwrap();
        assert_eq!(m, max_q);
        assert!(
            lo <= hi && hi - lo <= 256 * b as u128,
            "bounds too loose {q:?} {b}"
        );
        // Integer bounds: reserve = ceil(C_up) >= floor(C_down) >= max q.
        assert!(r >= c_floor && c_floor >= max_q, "{q:?} {b}");
        // Tight: they differ by at most one base unit.
        assert!(r - c_floor <= 1, "{q:?} {b}: {r} {c_floor}");
        // Strictly above max q for n >= 2 (C - m >= b ln(1 + ...) > 0).
        assert!(hi > 0);
        // Certified with exponentials only.
        assert!(certify_reserve(&q, b, r), "{q:?} {b} {r}");
        // Float cross-check.
        let cf = cost_f64(&q, b);
        assert!((r as f64) >= cf - 1e-6 * cf.max(1.0) * 1e-6);
        assert!((r as f64) - cf <= 1.0 + 1e-9 * cf);
        // C - m from the full-precision bounds agrees with the float model.
        let c_minus_m = lo as f64 / ONE as f64;
        assert!((m as f64 + c_minus_m - cf).abs() <= 1e-3 + 1e-12 * cf);
    }
}

#[test]
fn trades_round_in_the_vaults_favour() {
    // 1.2.3: buys never undercharge, sells never overpay (float cross-check;
    // the 100-digit check is scripts/check_reference.py), and round trips
    // never extract value.
    let mut rng = Rng::new(2);
    let bounds = PriceBounds::DEFAULT;
    let mut checked = 0u32;
    for _ in 0..20_000 {
        let n = rng.range(2, 8) as usize;
        let b = random_b(&mut rng).max(1_000);
        let q = random_state(&mut rng, n, b);
        let r = reserve(&q, b).unwrap();
        let i = rng.range(0, n as u64 - 1) as usize;
        let amount = rng.log_uniform(b);
        let Ok(buy) = quote_buy(&q, b, r, i, amount, &bounds) else {
            continue;
        };
        checked += 1;
        let mut q2 = q.clone();
        q2[i] += buy.shares;
        let exact = cost_f64(&q2, b) - cost_f64(&q, b);
        let tol = 1e-12 * cost_f64(&q2, b) + 1e-6;
        assert!(buy.amount as f64 >= exact - tol, "undercharged");
        // At most ~2 base units of slack (1 held back + share flooring).
        assert!(
            buy.amount as f64 - exact <= 2.0 + tol + 1.0,
            "slack {}",
            buy.amount as f64 - exact
        );
        assert_eq!(buy.new_reserve, reserve(&q2, b).unwrap());
        assert_eq!(r + buy.amount, buy.new_reserve + buy.dust);

        // Buying the same shares by count never costs more than the amount.
        let by_shares = quote_buy_shares(&q, b, r, i, buy.shares, &bounds).unwrap_or_else(|e| {
            panic!(
                "{e:?} q={q:?} b={b} r={r} i={i} shares={} amount={amount}",
                buy.shares
            )
        });
        assert!(by_shares.amount <= buy.amount);
        assert!(by_shares.amount as f64 >= exact - tol);

        // Selling them straight back never returns more than was paid.
        let sell = match quote_sell(&q2, b, buy.new_reserve, i, buy.shares) {
            Ok(s) => s,
            Err(LmsrError::TradeTooSmall) => continue,
            Err(e) => panic!("sell back failed: {e:?}"),
        };
        assert!(sell.amount <= buy.amount, "round trip profit");
        assert!(sell.amount as f64 <= exact + tol, "overpaid");
        assert_eq!(sell.new_reserve, r, "path independence");
        assert_eq!(buy.new_reserve, sell.new_reserve + sell.amount + sell.dust);
    }
    assert!(checked > 15_000, "too few trades exercised: {checked}");
}

#[derive(Default, Debug)]
struct SeqStats {
    trades: u64,
    rejected: u64,
    max_dust_per_trade: u64,
    total_dust: u64,
}

/// Runs a random sequence and checks the reserve rules after every trade.
fn run_sequence(seed: u64, n: usize, b: u64, len: usize) -> SeqStats {
    let mut rng = Rng::new(seed);
    let bounds = PriceBounds::DEFAULT;
    let mut q = vec![0u64; n];
    let funding = funding_for_liquidity(b, n).unwrap();
    let mut reserve_now = reserve(&q, b).unwrap();
    assert_eq!(reserve_now, funding);
    let mut vault: u128 = funding as u128;
    let mut stats = SeqStats::default();
    for t in 0..len {
        let i = rng.range(0, n as u64 - 1) as usize;
        let op = rng.range(0, 9);
        let result = match op {
            0..=3 => {
                let amount = if rng.chance(1, 10) {
                    2 // minimum-size trade
                } else {
                    rng.log_uniform(b / 2 + 2)
                };
                quote_buy(&q, b, reserve_now, i, amount, &bounds).map(|x| (x, true))
            }
            4..=5 => {
                let shares = rng.log_uniform(b / 2 + 2);
                quote_buy_shares(&q, b, reserve_now, i, shares, &bounds).map(|x| (x, true))
            }
            _ => {
                if q[i] == 0 {
                    continue;
                }
                let shares = if rng.chance(1, 10) {
                    1
                } else {
                    rng.range(1, q[i])
                };
                quote_sell(&q, b, reserve_now, i, shares).map(|x| (x, false))
            }
        };
        let (quote, is_buy) = match result {
            Ok(v) => v,
            Err(LmsrError::PriceBoundExceeded | LmsrError::TradeTooSmall) => {
                stats.rejected += 1;
                continue;
            }
            Err(e) => panic!("seed {seed} trade {t}: unexpected {e:?}"),
        };
        if is_buy {
            q[i] += quote.shares;
            vault += quote.amount as u128;
        } else {
            q[i] -= quote.shares;
            vault -= quote.amount as u128;
        }
        reserve_now = quote.new_reserve;
        stats.trades += 1;
        stats.total_dust += quote.dust;
        stats.max_dust_per_trade = stats.max_dust_per_trade.max(quote.dust);
        // No drift: the stored reserve is exactly the function of q.
        assert_eq!(reserve_now, reserve(&q, b).unwrap(), "drift at {t}");
        let max_q = *q.iter().max().unwrap();
        assert!(reserve_now >= max_q, "reserve below max q at {t}");
        // Vault conservation: vault = reserve + accumulated dust.
        assert_eq!(vault, reserve_now as u128 + stats.total_dust as u128);
        if t % 16 == 0 {
            assert!(certify_reserve(&q, b, reserve_now), "reserve < C(q) at {t}");
        }
    }
    // End state: reserve >= C(q) (certified), and settling on any outcome pays
    // every winner in full with a non-negative creator leftover.
    assert!(certify_reserve(&q, b, reserve_now));
    let c = cost_f64(&q, b);
    assert!(reserve_now as f64 + 1e-9 * c >= c);
    for &qw in &q {
        assert!(reserve_now >= qw);
        assert!(vault >= qw as u128);
    }
    stats
}

#[test]
fn reserve_never_drifts_over_10_000_trade_sequences() {
    // 1.2.4: sequences of 10,000 trades, 2 and 8 outcomes, small and large b.
    let cases: [(u64, usize, u64); 6] = [
        (11, 2, 100_000_000),
        (12, 8, 100_000_000),
        (13, 2, 1_000),
        (14, 8, 5_000_000_000_000),
        (15, 3, 7),
        (16, 5, 250_000_000),
    ];
    for (seed, n, b) in cases {
        let s = run_sequence(seed, n, b, 10_000);
        assert!(s.trades > 4_000, "{s:?}");
        // Dust is bounded per trade: a couple of base units.
        assert!(s.max_dust_per_trade <= 3, "{s:?}");
        std::println!("seed {seed} n {n} b {b}: {s:?}");
    }
}

#[test]
fn many_minimum_trades_do_not_erode_reserve() {
    // INV-1 adversarial: alternating minimum-size buys and sells.
    let b = 1_000_000;
    let bounds = PriceBounds::DEFAULT;
    let mut q = vec![0u64; 2];
    let mut r = reserve(&q, b).unwrap();
    let mut vault = r as u128;
    for k in 0..5_000 {
        let i = k % 2;
        let buy = quote_buy(&q, b, r, i, 2, &bounds).unwrap();
        q[i] += buy.shares;
        vault += buy.amount as u128;
        r = buy.new_reserve;
        if let Ok(sell) = quote_sell(&q, b, r, i, buy.shares) {
            q[i] -= sell.shares;
            vault -= sell.amount as u128;
            r = sell.new_reserve;
        }
        assert_eq!(r, reserve(&q, b).unwrap());
        assert!(vault >= r as u128);
        assert!(certify_reserve(&q, b, r));
    }
}

#[test]
fn overflow_is_rejected_not_wrapped() {
    let bounds = PriceBounds::DEFAULT;
    let b = 1_000_000;
    let q = [u64::MAX - 10, u64::MAX - 10];
    let r = reserve(&q, b);
    assert_eq!(r, Err(LmsrError::Overflow));
    let q = [u64::MAX - 2_000_000, u64::MAX - 2_000_000];
    let r = reserve(&q, b).unwrap();
    assert_eq!(
        quote_buy_shares(&q, b, r, 0, 5_000_000, &bounds),
        Err(LmsrError::Overflow)
    );
}

#[test]
fn input_validation() {
    let bounds = PriceBounds::DEFAULT;
    assert_eq!(reserve(&[0], 10), Err(LmsrError::InvalidOutcomeCount));
    assert_eq!(reserve(&[0; 9], 10), Err(LmsrError::InvalidOutcomeCount));
    assert_eq!(reserve(&[0, 0], 0), Err(LmsrError::InvalidLiquidity));
    assert_eq!(
        reserve(&[0, 0], MAX_LIQUIDITY + 1),
        Err(LmsrError::InvalidLiquidity)
    );
    let r = reserve(&[0, 0], 1_000).unwrap();
    assert_eq!(
        quote_buy(&[0, 0], 1_000, r, 2, 10, &bounds),
        Err(LmsrError::InvalidOutcome)
    );
    assert_eq!(
        quote_buy(&[0, 0], 1_000, r, 0, 0, &bounds),
        Err(LmsrError::ZeroAmount)
    );
    assert_eq!(
        quote_buy(&[0, 0], 1_000, r, 0, 1, &bounds),
        Err(LmsrError::TradeTooSmall)
    );
    assert_eq!(
        quote_sell(&[5, 0], 1_000, r, 0, 6),
        Err(LmsrError::InsufficientShares)
    );
    // A stored reserve that is too small is refused, not papered over.
    let q = [500u64, 0];
    let r = reserve(&q, 1_000).unwrap();
    assert_eq!(
        quote_buy(&q, 1_000, r - 100, 0, 50, &bounds),
        Err(LmsrError::ReserveMismatch)
    );
}

/// Invariant the Markets program keeps: the market's total cost basis equals
/// the sum of the open positions' bases. Subtracting exactly the `removed`
/// value from `basis_after_sale` keeps it exact over random partial sales.
#[test]
fn basis_total_tracks_the_sum_of_positions() {
    let mut rng = Rng::new(0xBA515);
    for _ in 0..50 {
        let n = rng.range(1, 12) as usize;
        // (basis, shares held)
        let mut pos: Vec<(u64, u64)> = (0..n)
            .map(|_| (rng.log_uniform(1u64 << 40), rng.log_uniform(1u64 << 40)))
            .collect();
        let mut total: u64 = pos.iter().map(|p| p.0).sum();
        for _ in 0..2_000 {
            let k = rng.range(0, n as u64 - 1) as usize;
            let (basis, held) = pos[k];
            if rng.chance(1, 4) {
                // A buy adds exactly what it adds to the position.
                let add = rng.log_uniform(1u64 << 30);
                let shares = rng.log_uniform(1u64 << 30);
                pos[k] = (basis + add, held + shares);
                total += add;
            } else if held > 0 {
                let sold = if rng.chance(1, 10) {
                    held
                } else {
                    rng.range(1, held)
                };
                let (nb, removed) = basis_after_sale(basis, held, sold).unwrap();
                assert_eq!(nb + removed, basis);
                if sold == held {
                    assert_eq!(nb, 0);
                }
                pos[k] = (nb, held - sold);
                total -= removed;
            }
            assert_eq!(total, pos.iter().map(|p| p.0).sum::<u64>());
        }
    }
}

/// At the largest liquidity one base unit is only ~2^14 ulps of `C/b`, so the
/// certificates' own rounding margins matter. Valid trades of any size must
/// never fail a certificate there (sales above all, P9).
#[test]
fn large_liquidity_trades_never_fail_on_rounding() {
    let mut rng = Rng::new(0x1A26E);
    let wide = PriceBounds {
        min_ppm: 1,
        max_ppm: 999_999,
    };
    let mut fails = [0u32; 4];
    let mut seen = [0u32; 4];
    for _ in 0..100_000 {
        let b = rng.range(MAX_LIQUIDITY / 1_000, MAX_LIQUIDITY);
        let n = rng.range(2, 8) as usize;
        let spread = [1, 3, 20][rng.range(0, 2) as usize];
        let q: Vec<u64> = (0..n).map(|_| rng.range(0, spread * b)).collect();
        let r = match reserve(&q, b) {
            Ok(r) => r,
            Err(e) => {
                fails[3] += 1;
                eprintln!("reserve {q:?} {b}: {e:?}");
                continue;
            }
        };
        seen[3] += 1;
        let i = rng.range(0, n as u64 - 1) as usize;
        let size = if rng.chance(1, 2) {
            rng.range(1, 64)
        } else {
            rng.log_uniform(b)
        };
        let res = [
            quote_buy(&q, b, r, i, size.max(2), &wide),
            quote_buy_shares(&q, b, r, i, size, &wide),
            if q[i] >= size {
                quote_sell(&q, b, r, i, size)
            } else {
                Err(LmsrError::InsufficientShares)
            },
        ];
        for (k, x) in res.iter().enumerate() {
            match x {
                Ok(_) => seen[k] += 1,
                Err(
                    LmsrError::PriceBoundExceeded
                    | LmsrError::TradeTooSmall
                    | LmsrError::InsufficientShares,
                ) => {}
                Err(e) => {
                    fails[k] += 1;
                    if fails[k] <= 3 {
                        eprintln!("op {k} {q:?} b={b} i={i} size={size}: {e:?}");
                    }
                }
            }
        }
    }
    eprintln!("ok [buy, shares, sell, reserve] = {seen:?}, fails = {fails:?}");
    assert_eq!(fails, [0; 4]);
}
