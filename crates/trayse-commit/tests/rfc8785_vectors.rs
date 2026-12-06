//! RFC 8785 (JSON Canonicalization Scheme) test vectors.
//!
//! Sources:
//! * `tests/vectors/jcs/{input,output}/*.json`: byte-exact copies of
//!   `testdata/input/*.json` and `testdata/output/*.json` from the reference
//!   implementation repository by the RFC's author,
//!   <https://github.com/cyberphone/json-canonicalization> (branch `master`,
//!   Apache-2.0), fetched 2026-12-06.
//! * RFC 8785 §3.2.2–§3.2.4 (the primitive-serialisation example and its
//!   UTF-8 hex dump, and the UTF-16 sorting example) and Appendix B (number
//!   serialisation samples), <https://www.rfc-editor.org/rfc/rfc8785.txt>.
//!
//! Every vector is checked in `NumberMode::Rfc8785` (plain RFC conformance).
//! In the default `NumberMode::Exact`, a vector must give the same output,
//! except the ones whose input contains a number that RFC 8785 rounds to a
//! different decimal value: those must be rejected with `InexactNumber`.
//! Only `values.json` and the identical §3.2.2 example do this, both because
//! of `333333333.33333329` (canonical `333333333.3333333`).

use trayse_commit::jcs::{self, canonicalize, canonicalize_with, format_number, NumberMode};
use trayse_commit::Error;

/// Check one vector in both number modes.
fn check(input: &[u8], expected: &[u8], lossy_in_exact_mode: bool) {
    let got = canonicalize_with(input, NumberMode::Rfc8785).expect("canonicalize (rfc)");
    assert_eq!(
        got,
        expected,
        "\n got: {}\nwant: {}",
        String::from_utf8_lossy(&got),
        String::from_utf8_lossy(expected)
    );
    // Canonical output is a fixed point, and always exact.
    assert_eq!(canonicalize(&got).unwrap(), got);
    match canonicalize(input) {
        Ok(exact) => {
            assert!(!lossy_in_exact_mode, "exact mode accepted a lossy number");
            assert_eq!(exact, got);
        }
        Err(Error::InexactNumber { .. }) => assert!(lossy_in_exact_mode, "unexpected rejection"),
        Err(e) => panic!("exact mode: {e}"),
    }
}

macro_rules! vector {
    ($name:ident, $lossy:expr) => {
        #[test]
        fn $name() {
            check(
                include_bytes!(concat!("vectors/jcs/input/", stringify!($name), ".json")),
                include_bytes!(concat!("vectors/jcs/output/", stringify!($name), ".json")),
                $lossy,
            );
        }
    };
}

vector!(arrays, false);
vector!(french, false);
vector!(structures, false);
vector!(unicode, false);
vector!(values, true);
vector!(weird, false);

/// Turn `%u` placeholders back into the JSON escape prefix (backslash, `u`).
fn unescape_placeholders(s: &str) -> String {
    s.replace("%u", concat!('\\', 'u'))
}

/// RFC 8785 §3.2.2 input, §3.2.4 expected UTF-8 bytes.
#[test]
fn rfc_section_3_2_4_hex_dump() {
    // The RFC text, with each JSON `\u` escape written as `%u` here and
    // restored below (keeps this source file free of escape look-alikes).
    let input = unescape_placeholders(
        r#"{
       "numbers": [333333333.33333329, 1E30, 4.50,
                   2e-3, 0.000000000000000000000000001],
       "string": "%u20ac$%u000F%u000aA'%u0042%u0022%u005c\\\"\/",
       "literals": [null, true, false]
     }"#,
    );
    let input = input.as_bytes();
    let hex = "7b 22 6c 69 74 65 72 61 6c 73 22 3a 5b 6e 75 6c 6c 2c 74 72
     75 65 2c 66 61 6c 73 65 5d 2c 22 6e 75 6d 62 65 72 73 22 3a
     5b 33 33 33 33 33 33 33 33 33 2e 33 33 33 33 33 33 33 2c 31
     65 2b 33 30 2c 34 2e 35 2c 30 2e 30 30 32 2c 31 65 2d 32 37
     5d 2c 22 73 74 72 69 6e 67 22 3a 22 e2 82 ac 24 5c 75 30 30
     30 66 5c 6e 41 27 42 5c 22 5c 5c 5c 5c 5c 22 2f 22 7d";
    let expected: Vec<u8> = hex
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    check(input, &expected, true);
}

/// RFC 8785 §3.2.3 sorting example and its expected value order.
#[test]
fn rfc_section_3_2_3_sorting() {
    let input = unescape_placeholders(
        r#"{
       "%u20ac": "Euro Sign",
       "\r": "Carriage Return",
       "%ufb33": "Hebrew Letter Dalet With Dagesh",
       "1": "One",
       "%ud83d%ude00": "Emoji: Grinning Face",
       "%u0080": "Control",
       "%u00f6": "Latin Small Letter O With Diaeresis"
     }"#,
    );
    let input = input.as_bytes();
    let order = [
        "Carriage Return",
        "One",
        "Control",
        "Latin Small Letter O With Diaeresis",
        "Euro Sign",
        "Emoji: Grinning Face",
        "Hebrew Letter Dalet With Dagesh",
    ];
    let v = jcs::parse(&canonicalize(input).unwrap()).unwrap();
    let jcs::Value::Object(members) = v else {
        panic!("not an object")
    };
    let got: Vec<&str> = members
        .iter()
        .map(|(_, v)| match v {
            jcs::Value::String(s) => s.as_str(),
            _ => panic!("not a string"),
        })
        .collect();
    assert_eq!(got, order);
}

/// RFC 8785 Appendix B, Table 1: ECMAScript-compatible number serialisation.
#[test]
fn rfc_appendix_b_numbers() {
    let table: &[(u64, &str)] = &[
        (0x0000000000000000, "0"),
        (0x8000000000000000, "0"),
        (0x0000000000000001, "5e-324"),
        (0x8000000000000001, "-5e-324"),
        (0x7fefffffffffffff, "1.7976931348623157e+308"),
        (0xffefffffffffffff, "-1.7976931348623157e+308"),
        (0x4340000000000000, "9007199254740992"),
        (0xc340000000000000, "-9007199254740992"),
        (0x4430000000000000, "295147905179352830000"),
        (0x44b52d02c7e14af5, "9.999999999999997e+22"),
        (0x44b52d02c7e14af6, "1e+23"),
        (0x44b52d02c7e14af7, "1.0000000000000001e+23"),
        (0x444b1ae4d6e2ef4e, "999999999999999700000"),
        (0x444b1ae4d6e2ef4f, "999999999999999900000"),
        (0x444b1ae4d6e2ef50, "1e+21"),
        (0x3eb0c6f7a0b5ed8c, "9.999999999999997e-7"),
        (0x3eb0c6f7a0b5ed8d, "0.000001"),
        (0x41b3de4355555553, "333333333.3333332"),
        (0x41b3de4355555554, "333333333.33333325"),
        (0x41b3de4355555555, "333333333.3333333"),
        (0x41b3de4355555556, "333333333.3333334"),
        (0x41b3de4355555557, "333333333.33333343"),
        (0xbecbf647612f3696, "-0.0000033333333333333333"),
        (0x43143ff3c1cb0959, "1424953923781206.2"),
    ];
    for &(bits, want) in table {
        let x = f64::from_bits(bits);
        assert_eq!(format_number(x).unwrap(), want, "bits {bits:016x}");
        // Parsing the expected text gives back the same double.
        let parsed = jcs::parse(want.as_bytes()).unwrap();
        assert_eq!(parsed, jcs::Value::Number(x));
    }
    // NaN and Infinity (Table 1 rows with no JSON representation).
    for bits in [0x7fffffffffffffffu64, 0x7ff0000000000000] {
        assert!(format_number(f64::from_bits(bits)).is_err());
    }
}
