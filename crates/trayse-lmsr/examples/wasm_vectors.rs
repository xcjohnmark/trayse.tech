//! Writes native quote vectors for the WebAssembly cross-check (task 1.2.10).
//!
//! Usage: `cargo run -p trayse-lmsr --example wasm_vectors -- <out.json> [cases]`
//! (run via `crates/trayse-lmsr-wasm/scripts/cross-check.sh`).
//!
//! Each trade case is a random state and a random buy, buy-by-shares or sell;
//! the expected result is either `[shares, amount, new_reserve, dust]` or the
//! error code. Numbers are written as decimal strings (JavaScript `BigInt`).

#[path = "../tests/common/mod.rs"]
mod common;

use common::Rng;
use std::fmt::Write as _;
use trayse_lmsr::*;

fn s(v: u64) -> String {
    format!("\"{v}\"")
}

fn list(q: &[u64]) -> String {
    let parts: Vec<String> = q.iter().map(|&v| s(v)).collect();
    format!("[{}]", parts.join(","))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: wasm_vectors <out.json> [cases]");
    let cases: usize = args.next().map(|v| v.parse().unwrap()).unwrap_or(1000);
    let mut rng = Rng::new(0x3A5_3A5);
    let mut out = String::from("{\"trades\":[\n");
    let (mut ok, mut rejected) = (0, 0);
    for k in 0..cases {
        let n = rng.range(2, 8) as usize;
        let b = if rng.chance(1, 10) {
            rng.range(1, 1_000)
        } else {
            rng.range(1_000, 1_000_000_000_000)
        };
        let base = if rng.chance(1, 3) {
            0
        } else {
            rng.log_uniform(1_000_000_000_000)
        };
        let q: Vec<u64> = (0..n)
            .map(|_| base + (b as u128 * rng.range(0, 2_200) as u128 / 1_000) as u64)
            .collect();
        let r = reserve(&q, b).unwrap();
        let i = rng.range(0, n as u64 - 1) as usize;
        let op = ["buy", "buy_shares", "sell"][rng.range(0, 2) as usize];
        let arg = rng.log_uniform(b.saturating_mul(3).max(2));
        let (min_ppm, max_ppm) = if rng.chance(1, 4) {
            (
                rng.range(1, 50_000) as u32,
                rng.range(900_000, 999_999) as u32,
            )
        } else {
            (10_000, 990_000)
        };
        let bounds = PriceBounds { min_ppm, max_ppm };
        let result = match op {
            "buy" => quote_buy(&q, b, r, i, arg, &bounds),
            "buy_shares" => quote_buy_shares(&q, b, r, i, arg, &bounds),
            _ => quote_sell(&q, b, r, i, arg),
        };
        let expect = match result {
            Ok(x) => {
                ok += 1;
                format!(
                    "\"ok\":[{},{},{},{}]",
                    s(x.shares),
                    s(x.amount),
                    s(x.new_reserve),
                    s(x.dust)
                )
            }
            Err(e) => {
                rejected += 1;
                format!("\"err\":{}", e.code())
            }
        };
        let (plo, phi) = price_bounds_ppm(&q, b, i).unwrap();
        let cf = cost_floor(&q, b).unwrap();
        let sep = if k + 1 == cases { "" } else { "," };
        writeln!(
            out,
            "{{\"op\":\"{op}\",\"q\":{},\"b\":{},\"r\":{},\"i\":{i},\"arg\":{},\"min\":{min_ppm},\"max\":{max_ppm},{expect},\"price\":[{plo},{phi}],\"costFloor\":{}}}{sep}",
            list(&q),
            s(b),
            s(r),
            s(arg),
            s(cf)
        )
        .unwrap();
    }
    out.push_str("],\"funding\":[\n");
    for n in 2..=8u64 {
        for b in [1u64, 1_000, 100_000_000, 123_456_789_012, MAX_LIQUIDITY] {
            let f = funding_for_liquidity(b, n as usize).unwrap();
            let back = liquidity_for_funding(f, n as usize).unwrap();
            let sep = if n == 8 && b == MAX_LIQUIDITY {
                ""
            } else {
                ","
            };
            writeln!(
                out,
                "{{\"n\":{n},\"b\":{},\"funding\":{},\"back\":{}}}{sep}",
                s(b),
                s(f),
                s(back)
            )
            .unwrap();
        }
    }
    out.push_str("]}\n");
    std::fs::write(&path, out).unwrap();
    eprintln!("wrote {cases} trade cases ({ok} quotes, {rejected} rejections) to {path}");
}
