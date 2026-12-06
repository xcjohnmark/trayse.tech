//! Emit cross-check vectors (inputs and the Rust results) as JSON, for the
//! Node test in `crates/trayse-commit-wasm/tests/cross_check.mjs`, which
//! recomputes every value with the WebAssembly build and compares bytes.
//!
//! Usage: `cargo run -p trayse-commit --example cross_vectors -- <out.json> [random_docs]`

use std::fmt::Write as _;

use trayse_commit::jcs::NumberMode;
use trayse_commit::jcs::{self, Value};
use trayse_commit::{commitment_of_canonical, content_hash, sha256, Domain, Salt};

/// SplitMix64: small deterministic PRNG so runs are reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn salt(&mut self) -> Salt {
        core::array::from_fn(|_| self.next() as u8)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn random_char(r: &mut Rng) -> char {
    let pools: [(u32, u32); 6] = [
        (0x20, 0x7e),
        (0x00, 0x1f),
        (0x80, 0x7ff),
        (0x800, 0xd7ff),
        (0xe000, 0xffff),
        (0x1_0000, 0x10_ffff),
    ];
    let (lo, hi) = pools[r.below(pools.len() as u64) as usize];
    let cp = lo + r.below(u64::from(hi - lo + 1)) as u32;
    char::from_u32(cp).unwrap_or('?')
}

fn random_string(r: &mut Rng) -> String {
    (0..r.below(8)).map(|_| random_char(r)).collect()
}

fn random_number(r: &mut Rng) -> f64 {
    match r.below(4) {
        0 => (r.below(2_000_001) as f64) - 1_000_000.0,
        1 => (r.below(1_000_000) as f64) / 1000.0,
        _ => loop {
            let x = f64::from_bits(r.next());
            if x.is_finite() {
                break x;
            }
        },
    }
}

fn random_value(r: &mut Rng, depth: u32) -> Value {
    let k = if depth >= 4 { r.below(4) } else { r.below(6) };
    match k {
        0 => Value::Null,
        1 => Value::Bool(r.below(2) == 1),
        2 => Value::Number(random_number(r)),
        3 => Value::String(random_string(r)),
        4 => Value::Array(
            (0..r.below(5))
                .map(|_| random_value(r, depth + 1))
                .collect(),
        ),
        _ => {
            let mut members: Vec<(String, Value)> = Vec::new();
            for _ in 0..r.below(6) {
                let key = random_string(r);
                if members.iter().all(|(k, _)| *k != key) {
                    members.push((key, random_value(r, depth + 1)));
                }
            }
            Value::Object(members)
        }
    }
}

/// Write a value as valid but non-canonical JSON: random whitespace, input
/// key order, random `\u` escapes, numbers in 17-digit exponent form.
fn messy(v: &Value, r: &mut Rng, out: &mut String) {
    let ws = |r: &mut Rng, out: &mut String| {
        for _ in 0..r.below(3) {
            out.push([' ', '\n', '\t', '\r'][r.below(4) as usize]);
        }
    };
    ws(r, out);
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(x) => {
            messy_number(*x, r, out);
        }
        Value::String(s) => messy_string(s, r, out),
        Value::Array(items) => {
            out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                messy(it, r, out);
            }
            ws(r, out);
            out.push(']');
        }
        Value::Object(members) => {
            out.push('{');
            for (i, (k, val)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                ws(r, out);
                messy_string(k, r, out);
                ws(r, out);
                out.push(':');
                messy(val, r, out);
            }
            ws(r, out);
            out.push('}');
        }
    }
    ws(r, out);
}

/// Write a double as a valid, non-canonical JSON number with exactly the same
/// decimal value as its canonical form (so exact mode must accept it):
/// mantissa digits with optional trailing zeros, random exponent spelling.
fn messy_number(x: f64, r: &mut Rng, out: &mut String) {
    let canonical = jcs::format_number(x).expect("finite");
    if r.below(3) == 0 {
        out.push_str(&canonical);
        return;
    }
    let (neg, body) = match canonical.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, canonical.as_str()),
    };
    // Reduce to digits × 10^exp.
    let (mantissa, mut exp) = match body.split_once('e') {
        Some((m, e)) => (m, e.parse::<i64>().expect("exponent")),
        None => (body, 0),
    };
    let mut digits = String::new();
    for c in mantissa.chars() {
        if c == '.' {
            continue;
        }
        digits.push(c);
    }
    if let Some((_, frac)) = mantissa.split_once('.') {
        exp -= frac.len() as i64;
    }
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    if neg {
        out.push('-');
    }
    // d.ddd[000]E±n with value digits × 10^exp.
    out.push_str(&digits[..1]);
    out.push('.');
    out.push_str(if digits.len() > 1 { &digits[1..] } else { "0" });
    for _ in 0..r.below(3) {
        out.push('0');
    }
    let e = exp + digits.len() as i64 - 1;
    let marker = if r.below(2) == 0 { 'e' } else { 'E' };
    let sign = if e >= 0 && r.below(2) == 0 { "+" } else { "" };
    let _ = write!(out, "{marker}{sign}{e}");
}
fn messy_string(s: &str, r: &mut Rng, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        let must_escape = c == '"' || c == '\\' || (c as u32) < 0x20;
        if must_escape || r.below(4) == 0 {
            let mut units = [0u16; 2];
            for u in c.encode_utf16(&mut units) {
                out.push('\\');
                let _ = write!(out, "u{:04X}", *u);
            }
        } else {
            out.push(c);
        }
    }
    out.push('"');
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out_path = args
        .next()
        .expect("usage: cross_vectors <out.json> [random_docs]");
    let n_random: usize = args.next().map_or(500, |s| s.parse().expect("count"));
    let mut r = Rng(0x7472_6179_7365_0001);

    // (label, json text) documents.
    let mut docs: Vec<(String, Vec<u8>)> = Vec::new();
    for name in [
        "arrays",
        "french",
        "structures",
        "unicode",
        "values",
        "weird",
    ] {
        let path = format!(
            "{}/tests/vectors/jcs/input/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        docs.push((
            format!("rfc8785/{name}"),
            std::fs::read(path).expect("read vector"),
        ));
    }
    for i in 0..n_random {
        // Top-level object, as Trayse documents are.
        let v = loop {
            if let v @ Value::Object(_) = random_value(&mut r, 0) {
                break v;
            }
        };
        let mut text = String::new();
        messy(&v, &mut r, &mut text);
        docs.push((format!("random/{i}"), text.into_bytes()));
    }
    // Documents with numbers that RFC 8785 would round to a different value:
    // exact mode (every Trayse hash) must reject them.
    for (i, lossy) in [
        r#"{"amount":9007199254740993}"#,
        r#"{"x":1.00000000000000001}"#,
        r#"{"v":[1,333333333.33333329]}"#,
        r#"{"tiny":1e-400}"#,
    ]
    .iter()
    .enumerate()
    {
        docs.push((format!("lossy/{i}"), lossy.as_bytes().to_vec()));
    }

    let mut json = String::from("{\"domains\":[");
    for (i, d) in Domain::ALL.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        let _ = write!(json, "{{\"tag\":\"{}\",\"json\":{}}}", d.tag(), d.is_json());
    }
    json.push_str("],\"cases\":[");
    let mut first = true;
    for (label, text) in &docs {
        let canonical = jcs::canonicalize_with(text, NumberMode::Rfc8785).expect("canonicalize");
        // Exact mode accepts the document iff no number changes value.
        let exact = match content_hash(text) {
            Ok(h) => {
                assert_eq!(h, sha256(&canonical));
                true
            }
            Err(trayse_commit::Error::InexactNumber { .. }) => false,
            Err(e) => panic!("{label}: {e}"),
        };
        assert!(
            exact || !label.starts_with("random/"),
            "{label}: random documents must be exact"
        );
        let salt = r.salt();
        let content = sha256(&canonical);
        let mut commitments = String::new();
        for (i, d) in Domain::ALL.iter().enumerate() {
            // Text domains take the canonical bytes as text here: any valid
            // UTF-8 is acceptable text content.
            let h = commitment_of_canonical(*d, &canonical, &salt);
            if i > 0 {
                commitments.push(',');
            }
            let _ = write!(commitments, "\"{}\"", hex(&h));
        }
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            "{{\"label\":\"{label}\",\"input\":\"{}\",\"canonical\":\"{}\",\"salt\":\"{}\",\"exact\":{exact},\"content_hash\":\"{}\",\"commitments\":[{commitments}]}}",
            hex(text),
            hex(&canonical),
            hex(&salt),
            hex(&content)
        );
    }
    json.push_str("]}");
    std::fs::write(&out_path, json).expect("write output");
    eprintln!("wrote {} cases to {out_path}", docs.len());
}
