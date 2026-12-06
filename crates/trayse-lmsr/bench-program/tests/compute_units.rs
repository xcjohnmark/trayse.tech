//! Measures the compute units of trayse-lmsr trades inside the SBF VM
//! (LiteSVM), for 2 and 8 outcomes (phase 1.2.9).
//!
//! Build the program first, then run this test (see README):
//!
//! ```text
//! cargo build-sbf --manifest-path crates/trayse-lmsr/bench-program/Cargo.toml
//! cargo test --manifest-path crates/trayse-lmsr/bench-program/Cargo.toml -- --nocapture
//! ```

use litesvm::LiteSVM;
use solana_address::Address;
use solana_instruction::Instruction;
use solana_keypair::Keypair;
use solana_message::Message;
use solana_signer::Signer;
use solana_transaction::Transaction;
use trayse_lmsr::{quote_buy, quote_buy_shares, quote_sell, reserve, PriceBounds};

const USDC: u64 = 1_000_000;
/// Solana's default per-instruction compute limit.
const DEFAULT_CU_LIMIT: u64 = 200_000;

fn program_bytes() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/trayse_lmsr_bench.so"
    );
    std::fs::read(path).unwrap_or_else(|e| {
        panic!("{path}: {e}. Build it first: cargo build-sbf --manifest-path crates/trayse-lmsr/bench-program/Cargo.toml")
    })
}

struct Bench {
    svm: LiteSVM,
    payer: Keypair,
    program: Address,
}

impl Bench {
    fn new() -> Self {
        let mut svm = LiteSVM::new();
        let program = Address::new_unique();
        svm.add_program(program, &program_bytes()).unwrap();
        let payer = Keypair::new();
        svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();
        Bench {
            svm,
            payer,
            program,
        }
    }

    /// Runs one instruction; returns (success, compute units consumed).
    fn run(&mut self, op: u8, q: &[u64], b: u64, r: u64, outcome: u8, arg: u64) -> (bool, u64) {
        self.run_checked(op, q, b, r, outcome, arg, None)
    }

    /// Like `run`, but the program also compares its result with `expected`.
    #[allow(clippy::too_many_arguments)]
    fn run_checked(
        &mut self,
        op: u8,
        q: &[u64],
        b: u64,
        r: u64,
        outcome: u8,
        arg: u64,
        expected: Option<[u64; 4]>,
    ) -> (bool, u64) {
        let mut data = vec![op, q.len() as u8, outcome, 0];
        data.extend_from_slice(&b.to_le_bytes());
        data.extend_from_slice(&r.to_le_bytes());
        data.extend_from_slice(&arg.to_le_bytes());
        for v in q {
            data.extend_from_slice(&v.to_le_bytes());
        }
        for v in expected.iter().flatten() {
            data.extend_from_slice(&v.to_le_bytes());
        }
        let ix = Instruction {
            program_id: self.program,
            accounts: vec![],
            data,
        };
        let msg = Message::new(&[ix], Some(&self.payer.pubkey()));
        let tx = Transaction::new(&[&self.payer], msg, self.svm.latest_blockhash());
        let out = match self.svm.send_transaction(tx) {
            Ok(meta) => (true, meta.compute_units_consumed),
            Err(failed) => (false, failed.meta.compute_units_consumed),
        };
        self.svm.expire_blockhash();
        out
    }
}

/// States covering the balanced start, skew towards the price bounds, and
/// large share counts.
fn states(n: usize) -> Vec<(&'static str, Vec<u64>, u64)> {
    let b = 100 * USDC;
    let mut skewed = vec![0u64; n];
    skewed[0] = 400 * USDC; // leader near the cap
    let ramp: Vec<u64> = (0..n as u64).map(|j| j * 25 * USDC).collect();
    let big: Vec<u64> = (0..n as u64)
        .map(|j| 1_000_000_000_000 + j * 300_000_000)
        .collect();
    vec![
        ("start", vec![0; n], b),
        ("skewed", skewed, b),
        ("ramp", ramp, b),
        ("large q, large b", big, 1_000_000_000),
        ("small b", (0..n as u64).map(|j| j * 3).collect(), 10),
    ]
}

#[test]
fn compute_units_for_buy_and_sell() {
    let mut bench = Bench::new();
    let bounds = PriceBounds::DEFAULT;
    let (ok, baseline) = bench.run(4, &[0, 0], 100, 0, 0, 0);
    assert!(ok);
    println!("baseline (entrypoint + parse, 2 outcomes): {baseline} CU");
    let mut worst = [(0u64, ""); 4];
    println!("| n | state | op | arg | CU |");
    println!("|---|---|---|---|---|");
    for n in [2usize, 8] {
        for (name, q, b) in states(n) {
            let r = reserve(&q, b).unwrap();
            let (ok, cu) = bench.run(3, &q, b, r, 0, 0);
            assert!(ok);
            println!("| {n} | {name} | reserve | - | {cu} |");
            worst[3] = worst[3].max((cu, "reserve"));
            for outcome in [0usize, n - 1] {
                for arg in [2u64, b / 10 + 2, b / 2 + 2, 2 * b] {
                    // Buy by amount: the program must agree with native code.
                    let native = quote_buy(&q, b, r, outcome, arg, &bounds);
                    let (ok, cu) = bench.run(0, &q, b, r, outcome as u8, arg);
                    assert_eq!(ok, native.is_ok(), "buy {n} {name} {arg}");
                    println!(
                        "| {n} | {name} | buy(o{outcome}) {} | {arg} | {cu} |",
                        if ok { "ok" } else { "rejected" }
                    );
                    if ok {
                        worst[0] = worst[0].max((cu, "buy"));
                    }
                    let native = quote_buy_shares(&q, b, r, outcome, arg, &bounds);
                    let (ok, cu) = bench.run(2, &q, b, r, outcome as u8, arg);
                    assert_eq!(ok, native.is_ok(), "buy_shares {n} {name} {arg}");
                    println!(
                        "| {n} | {name} | buy_shares(o{outcome}) {} | {arg} | {cu} |",
                        if ok { "ok" } else { "rejected" }
                    );
                    if ok {
                        worst[2] = worst[2].max((cu, "buy_shares"));
                    }
                    if q[outcome] >= arg {
                        let native = quote_sell(&q, b, r, outcome, arg);
                        let (ok, cu) = bench.run(1, &q, b, r, outcome as u8, arg);
                        assert_eq!(ok, native.is_ok(), "sell {n} {name} {arg}");
                        println!(
                            "| {n} | {name} | sell(o{outcome}) {} | {arg} | {cu} |",
                            if ok { "ok" } else { "rejected" }
                        );
                        if ok {
                            worst[1] = worst[1].max((cu, "sell"));
                        }
                    }
                }
            }
        }
    }
    println!("worst successful: {worst:?}");
    for (cu, op) in worst {
        assert!(cu > 0, "{op} never measured");
        assert!(
            cu < DEFAULT_CU_LIMIT / 2,
            "{op}: {cu} CU leaves under 50% margin"
        );
    }
}

#[test]
fn worst_case_by_outcome_count() {
    // Successful buy and sell at every outcome count, mid-sized trades.
    let mut bench = Bench::new();
    let b = 100 * USDC;
    println!("| n | buy CU | sell CU |");
    println!("|---|---|---|");
    for n in 2..=8usize {
        let q: Vec<u64> = (0..n as u64).map(|j| 50 * USDC + j * 20 * USDC).collect();
        let r = reserve(&q, b).unwrap();
        let (ok_b, cu_b) = bench.run(0, &q, b, r, 0, 30 * USDC);
        let (ok_s, cu_s) = bench.run(1, &q, b, r, (n - 1) as u8, 30 * USDC);
        assert!(ok_b && ok_s);
        println!("| {n} | {cu_b} | {cu_s} |");
        assert!(cu_b < DEFAULT_CU_LIMIT / 2 && cu_s < DEFAULT_CU_LIMIT / 2);
    }
}

/// SplitMix64, so the test needs no extra dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next() % (hi - lo + 1)
    }
}

#[test]
fn sbf_results_match_native_bit_for_bit() {
    // The same quotes computed natively and inside the SBF VM must be
    // identical (the program checks the expected values itself).
    let mut bench = Bench::new();
    let bounds = PriceBounds::DEFAULT;
    let mut rng = Rng(0xB0B);
    let (mut matched, mut rejected) = (0, 0);
    for _ in 0..1_000 {
        let n = rng.range(2, 8) as usize;
        let b = rng.range(1_000, 1_000_000_000_000);
        let base = rng.range(0, 1_000_000_000_000);
        let q: Vec<u64> = (0..n)
            .map(|_| base + (b as u128 * rng.range(0, 2_000) as u128 / 1_000) as u64)
            .collect();
        let r = reserve(&q, b).unwrap();
        let i = rng.range(0, n as u64 - 1) as usize;
        let op = rng.range(0, 2) as u8;
        let arg = rng.range(1, b);
        let native = match op {
            0 => quote_buy(&q, b, r, i, arg, &bounds),
            1 => quote_sell(&q, b, r, i, arg),
            _ => quote_buy_shares(&q, b, r, i, arg, &bounds),
        };
        match native {
            Ok(x) => {
                let expected = [x.shares, x.amount, x.new_reserve, x.dust];
                let (ok, _) = bench.run_checked(op, &q, b, r, i as u8, arg, Some(expected));
                assert!(
                    ok,
                    "SBF result differs: op {op} q {q:?} b {b} i {i} arg {arg}"
                );
                matched += 1;
            }
            Err(_) => {
                let (ok, _) = bench.run(op, &q, b, r, i as u8, arg);
                assert!(!ok, "SBF accepted a trade native code rejects");
                rejected += 1;
            }
        }
    }
    println!("SBF == native: {matched} identical quotes, {rejected} identical rejections");
    assert!(matched > 500);
}
