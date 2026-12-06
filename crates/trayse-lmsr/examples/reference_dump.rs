//! Dumps library results for checking against a high-precision reference.
//!
//! ```text
//! cargo run --release -p trayse-lmsr --example reference_dump -- grid   > grid.txt
//! cargo run --release -p trayse-lmsr --example reference_dump -- trades > trades.jsonl
//! python3 crates/trayse-lmsr/scripts/check_reference.py grid   grid.txt
//! python3 crates/trayse-lmsr/scripts/check_reference.py trades trades.jsonl
//! ```
//!
//! `grid` prints `fn x lo hi` lines (raw Q64.64 integers) over a dense grid of
//! `exp(-x)`, `exp(x)` and `ln(y)` arguments, including every range-reduction
//! boundary. `trades` prints one JSON object per cost evaluation or trade.

#[path = "../tests/common/mod.rs"]
mod common;

use common::Rng;
use std::io::{BufWriter, Write};
use trayse_lmsr::math::{exp_neg_down, exp_neg_up, exp_pos_down, exp_pos_up, ln_down, ln_up};
use trayse_lmsr::*;

const ONE: u128 = 1 << 64;

fn emit_exp(out: &mut dyn Write, x: u128) {
    writeln!(out, "exp_neg {x} {} {}", exp_neg_down(x), exp_neg_up(x)).unwrap();
    if x <= 43 * ONE {
        writeln!(
            out,
            "exp_pos {x} {} {}",
            exp_pos_down(x).unwrap(),
            exp_pos_up(x).unwrap()
        )
        .unwrap();
    }
}

fn emit_ln(out: &mut dyn Write, y: u128) {
    writeln!(out, "ln {y} {} {}", ln_down(y).unwrap(), ln_up(y).unwrap()).unwrap();
}

fn grid(out: &mut dyn Write) {
    let mut rng = Rng::new(0x1A2B_3C4D);
    let ln2 = 0xb17217f7d1cf79abu128;
    // Uniform grid over [0, 50].
    let steps = 100_000u128;
    for k in 0..=steps {
        emit_exp(out, 50 * ONE * k / steps);
    }
    // Random raw arguments, log-uniform magnitude.
    for _ in 0..40_000 {
        let hi = rng.next_u64() as u128 % (50 << 6);
        let x = (hi << 58) | (rng.next_u64() as u128 >> 6);
        emit_exp(out, x);
        emit_exp(out, rng.log_uniform(u64::MAX) as u128);
    }
    // Range-reduction boundaries: multiples of ln2 and table steps j/32.
    for k in 0..=72u128 {
        for j in 0..24u128 {
            let base = (k * ln2) as i128 + (j << 59) as i128;
            for d in [-1_000_000i128, -3, -2, -1, 0, 1, 2, 3, 1_000_000] {
                for c in [base + d, (k * ln2) as i128 - (j << 59) as i128 + d] {
                    if c >= 0 {
                        emit_exp(out, c as u128);
                    }
                }
            }
        }
    }
    // Tiny arguments.
    for e in 0..64 {
        emit_exp(out, 1u128 << e);
        emit_exp(out, (1u128 << e) + 1);
    }
    // Log-uniform over [1, 2^63].
    for _ in 0..100_000 {
        let e = rng.range(0, 62) as u32;
        let frac = rng.next_u64() as u128;
        let y = (ONE << e) + (frac << e).min((ONE << e) - 1);
        emit_ln(out, y);
    }
    // Near 1 and the table boundaries 2^k (1 + j/32).
    for d in 0..2_000u128 {
        emit_ln(out, ONE + d);
    }
    for k in 0..63u32 {
        for j in 0..=32u128 {
            let base = (ONE + (j << 59)) << k;
            for d in [0u128, 1, 2, 3, 1_000] {
                emit_ln(out, base + d);
                if base - d >= ONE {
                    emit_ln(out, base - d);
                }
            }
        }
    }
    // Small integers (ln N for funding).
    for n in 1..=64u128 {
        emit_ln(out, n * ONE);
    }
}

fn random_state(rng: &mut Rng, n: usize, b: u64) -> Vec<u64> {
    let base = if rng.chance(1, 4) {
        0
    } else {
        rng.log_uniform(1_000_000_000_000)
    };
    (0..n)
        .map(|_| {
            // Spread of at most 2b keeps every price inside [1%, 99%] for n <= 8.
            let spread = (b as u128 * rng.range(0, 2_000) as u128 / 1_000) as u64;
            base + spread
        })
        .collect()
}

fn random_b(rng: &mut Rng) -> u64 {
    if rng.chance(1, 10) {
        rng.range(1, 1_000)
    } else {
        rng.range(1_000, 10_000_000_000_000)
    }
}

fn q_json(q: &[u64]) -> String {
    let parts: Vec<String> = q.iter().map(|v| v.to_string()).collect();
    format!("[{}]", parts.join(","))
}

fn trades(out: &mut impl Write) {
    let mut rng = Rng::new(0x5EED_0001);
    let bounds = PriceBounds::DEFAULT;
    let mut rejected = 0u64;
    for _ in 0..6_000 {
        let n = rng.range(2, 8) as usize;
        let b = random_b(&mut rng);
        let q = random_state(&mut rng, n, b);
        let qj = q_json(&q);
        let (m, lo, hi) = cost_bounds_q64(&q, b).unwrap();
        let r = reserve(&q, b).unwrap();
        let cf = cost_floor(&q, b).unwrap();
        writeln!(
            out,
            r#"{{"k":"cost","b":{b},"q":{qj},"m":{m},"lo":{lo},"hi":{hi},"r":{r},"cf":{cf}}}"#
        )
        .unwrap();
        let i = rng.range(0, n as u64 - 1) as usize;
        let amount = rng.log_uniform(b.saturating_mul(3).max(2));
        match quote_buy(&q, b, r, i, amount, &bounds) {
            Ok(x) => writeln!(
                out,
                r#"{{"k":"buy","b":{b},"q":{qj},"i":{i},"r":{r},"amount":{},"shares":{},"nr":{},"dust":{}}}"#,
                x.amount, x.shares, x.new_reserve, x.dust
            )
            .unwrap(),
            Err(_) => rejected += 1,
        }
        let shares = rng.log_uniform(b.saturating_mul(3).max(2));
        match quote_buy_shares(&q, b, r, i, shares, &bounds) {
            Ok(x) => writeln!(
                out,
                r#"{{"k":"shares","b":{b},"q":{qj},"i":{i},"r":{r},"amount":{},"shares":{},"nr":{},"dust":{}}}"#,
                x.amount, x.shares, x.new_reserve, x.dust
            )
            .unwrap(),
            Err(_) => rejected += 1,
        }
        if q[i] > 0 {
            let sell = rng.range(1, q[i].min(b.saturating_mul(3)));
            match quote_sell(&q, b, r, i, sell) {
                Ok(x) => writeln!(
                    out,
                    r#"{{"k":"sell","b":{b},"q":{qj},"i":{i},"r":{r},"amount":{},"shares":{},"nr":{},"dust":{}}}"#,
                    x.amount, x.shares, x.new_reserve, x.dust
                )
                .unwrap(),
                Err(_) => rejected += 1,
            }
        }
        // One-unit trades (INV-11 boundary).
        if let Ok(x) = quote_buy_shares(&q, b, r, i, 1, &bounds) {
            writeln!(
                out,
                r#"{{"k":"shares","b":{b},"q":{qj},"i":{i},"r":{r},"amount":{},"shares":{},"nr":{},"dust":{}}}"#,
                x.amount, x.shares, x.new_reserve, x.dust
            )
            .unwrap();
        }
        if q[i] > 0 {
            if let Ok(x) = quote_sell(&q, b, r, i, 1) {
                writeln!(
                    out,
                    r#"{{"k":"sell","b":{b},"q":{qj},"i":{i},"r":{r},"amount":{},"shares":{},"nr":{},"dust":{}}}"#,
                    x.amount, x.shares, x.new_reserve, x.dust
                )
                .unwrap();
            }
        }
    }
    eprintln!("rejected quotes (price bound / too small): {rejected}");
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    match mode.as_str() {
        "grid" => grid(&mut out),
        "trades" => trades(&mut out),
        _ => {
            eprintln!("usage: reference_dump grid|trades");
            std::process::exit(2);
        }
    }
}
