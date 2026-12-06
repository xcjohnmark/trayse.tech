//! RFC 8785 JSON Canonicalization Scheme (JCS).
//!
//! [`canonicalize`] takes a JSON text and returns its canonical UTF-8 bytes:
//!
//! * no whitespace between tokens (RFC 8785 §3.2.1);
//! * literals as `null`, `true`, `false`;
//! * strings escaped as ECMAScript `JSON.stringify` does: `\"`, `\\`, the
//!   short forms `\b \t \n \f \r`, other U+0000..U+001F as `\u00xx` (lower-case
//!   hex), everything else emitted as raw UTF-8 (§3.2.2.2);
//! * numbers parsed to IEEE 754 doubles and printed with the ECMAScript
//!   `Number.prototype.toString` algorithm (§3.2.2.3);
//! * object members sorted by their names as arrays of UTF-16 code units,
//!   recursively; array order is kept (§3.2.3).
//!
//! Input must be I-JSON (RFC 7493): UTF-8, no duplicate member names, no
//! unpaired surrogate escapes, and every number representable as a finite
//! double. Anything else is rejected rather than silently repaired, because a
//! repaired document would hash differently in another implementation.
//!
//! # Number modes
//!
//! RFC 8785 rounds every number to the nearest IEEE 754 double, so two
//! different decimals (`9007199254740993` and `9007199254740992`, or
//! `1.00000000000000001` and `1`) can canonicalise to the same bytes. For a
//! commitment that would let one committed document stand for another, so
//! this crate defaults to [`NumberMode::Exact`] **[Proposed]**: a number is
//! rejected ([`Error::InexactNumber`]) unless its decimal value is exactly the
//! value of its canonical form. `0.1`, `1.0`, `1e2`, `4.50` and `-0` are
//! accepted (`-0` and `0` count as equal); the two examples above are not.
//! Large integers in Trayse documents must therefore be JSON strings.
//! [`NumberMode::Rfc8785`] is plain RFC 8785 (round to the nearest double);
//! it exists for conformance with the RFC test vectors and is not used by the
//! hashing helpers.
//!
//! Implemented in this crate rather than taken from a dependency: the only
//! number-formatting primitive it needs is `core`'s shortest round-trip
//! `{:e}` formatting, and `core`'s `str::parse::<f64>` is correctly rounded.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::Error;

/// Maximum nesting depth of arrays and objects accepted by the parser and the
/// serialiser. **[Proposed]**: Trayse documents nest far less than this; the
/// cap bounds recursion on the host and in the browser. Parsing and
/// canonicalising are off-chain only: each nesting level costs two call
/// frames, so this depth would exceed SBF's 64-frame call-depth limit.
pub const MAX_DEPTH: usize = 32;

/// How numbers are treated during parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberMode {
    /// Default, used by every hashing helper: reject any number whose decimal
    /// value would change in canonicalisation ([`Error::InexactNumber`]).
    #[default]
    Exact,
    /// Plain RFC 8785: round every number to the nearest double, even when
    /// that changes its value. For RFC conformance tests only.
    Rfc8785,
}

/// A parsed JSON value.
///
/// Numbers are IEEE 754 doubles, as RFC 8785 requires. Object members keep
/// their input order here; the canonical order is applied when serialising.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// A finite double.
    Number(f64),
    /// A string (always valid Unicode scalar values).
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An object, as `(name, value)` pairs.
    Object(Vec<(String, Value)>),
}

impl Value {
    /// Serialise this value canonically (RFC 8785).
    ///
    /// Fails on non-finite numbers, duplicate member names or nesting deeper
    /// than [`MAX_DEPTH`].
    pub fn to_canonical(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        write_value(self, &mut out, 0)?;
        Ok(out)
    }
}

/// Parse a JSON text (strict RFC 8259 grammar, I-JSON restrictions) in
/// [`NumberMode::Exact`].
pub fn parse(input: &[u8]) -> Result<Value, Error> {
    parse_with(input, NumberMode::Exact)
}

/// Parse a JSON text with an explicit [`NumberMode`].
pub fn parse_with(input: &[u8], mode: NumberMode) -> Result<Value, Error> {
    core::str::from_utf8(input).map_err(|_| Error::InvalidUtf8)?;
    let mut p = Parser {
        b: input,
        pos: 0,
        mode,
    };
    p.skip_ws();
    let v = p.value(0)?;
    p.skip_ws();
    if p.pos != p.b.len() {
        return Err(Error::TrailingCharacters { offset: p.pos });
    }
    Ok(v)
}

/// Parse a JSON text and return its RFC 8785 canonical UTF-8 bytes, in
/// [`NumberMode::Exact`]. This is what every Trayse hash uses.
pub fn canonicalize(input: &[u8]) -> Result<Vec<u8>, Error> {
    canonicalize_with(input, NumberMode::Exact)
}

/// [`canonicalize`] with an explicit [`NumberMode`].
pub fn canonicalize_with(input: &[u8], mode: NumberMode) -> Result<Vec<u8>, Error> {
    parse_with(input, mode)?.to_canonical()
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Parser<'a> {
    b: &'a [u8],
    pos: usize,
    mode: NumberMode,
}

/// A decimal number reduced to `(negative, digits, exponent)` with value
/// `±digits × 10^exponent`, `digits` free of leading and trailing zeros.
/// Zero is `(false, [], 0)`, so `-0` and `0` compare equal.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exponent: i64,
}

/// Normalise a number that already matched the RFC 8259 grammar.
fn normalise_decimal(text: &[u8]) -> Decimal {
    let (negative, rest) = match text.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, text),
    };
    let (mantissa, exp_part) = match rest.iter().position(|&c| c == b'e' || c == b'E') {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, &rest[rest.len()..]),
    };
    // Exponent, saturating far beyond any finite double's range.
    const CLAMP: i64 = 1 << 40;
    let (exp_negative, exp_digits) = match exp_part.split_first() {
        Some((b'-', d)) => (true, d),
        Some((b'+', d)) => (false, d),
        _ => (false, exp_part),
    };
    let mut exponent: i64 = 0;
    for &c in exp_digits {
        exponent = (exponent * 10 + i64::from(c - b'0')).min(CLAMP);
    }
    if exp_negative {
        exponent = -exponent;
    }
    let mut digits: Vec<u8> = Vec::new();
    let mut seen_point = false;
    for &c in mantissa {
        if c == b'.' {
            seen_point = true;
            continue;
        }
        if seen_point {
            exponent -= 1;
        }
        if !(digits.is_empty() && c == b'0') {
            digits.push(c);
        }
    }
    while digits.last() == Some(&b'0') {
        digits.pop();
        exponent += 1;
    }
    if digits.is_empty() {
        return Decimal {
            negative: false,
            digits,
            exponent: 0,
        };
    }
    Decimal {
        negative,
        digits,
        exponent,
    }
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    fn next(&mut self) -> Result<u8, Error> {
        let c = self.peek().ok_or(Error::UnexpectedEnd)?;
        self.pos += 1;
        Ok(c)
    }

    fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), Error> {
        let at = self.pos;
        if self.next()? == c {
            Ok(())
        } else {
            Err(Error::UnexpectedChar { offset: at })
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        match self.peek().ok_or(Error::UnexpectedEnd)? {
            b'{' => self.object(depth + 1),
            b'[' => self.array(depth + 1),
            b'"' => Ok(Value::String(self.string()?)),
            b't' => self.literal(b"true", Value::Bool(true)),
            b'f' => self.literal(b"false", Value::Bool(false)),
            b'n' => self.literal(b"null", Value::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(Error::UnexpectedChar { offset: self.pos }),
        }
    }

    fn literal(&mut self, word: &[u8], v: Value) -> Result<Value, Error> {
        for &c in word {
            self.expect(c)?;
        }
        Ok(v)
    }

    fn object(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::TooDeep { offset: self.pos });
        }
        self.expect(b'{')?;
        let mut members = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(members));
        }
        loop {
            self.skip_ws();
            let key_at = self.pos;
            if self.peek() != Some(b'"') {
                return Err(match self.peek() {
                    None => Error::UnexpectedEnd,
                    Some(_) => Error::UnexpectedChar { offset: self.pos },
                });
            }
            let key = self.string()?;
            if !seen.insert(key.clone()) {
                return Err(Error::DuplicateKey { offset: key_at });
            }
            self.skip_ws();
            self.expect(b':')?;
            self.skip_ws();
            let v = self.value(depth)?;
            members.push((key, v));
            self.skip_ws();
            let at = self.pos;
            match self.next()? {
                b',' => continue,
                b'}' => return Ok(Value::Object(members)),
                _ => return Err(Error::UnexpectedChar { offset: at }),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::TooDeep { offset: self.pos });
        }
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.value(depth)?);
            self.skip_ws();
            let at = self.pos;
            match self.next()? {
                b',' => continue,
                b']' => return Ok(Value::Array(items)),
                _ => return Err(Error::UnexpectedChar { offset: at }),
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, Error> {
        let at = self.pos;
        let mut v: u16 = 0;
        for _ in 0..4 {
            let c = self.next()?;
            let d = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => return Err(Error::InvalidEscape { offset: at }),
            };
            v = (v << 4) | u16::from(d);
        }
        Ok(v)
    }

    fn string(&mut self) -> Result<String, Error> {
        self.expect(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let at = self.pos;
            let c = self.next()?;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = self.next()?;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{08}',
                        b'f' => '\u{0C}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode_escape(at)?,
                        _ => return Err(Error::InvalidEscape { offset: at }),
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                0x00..=0x1F => return Err(Error::ControlCharacter { offset: at }),
                _ => out.push(c),
            }
        }
        // The whole input was checked as UTF-8 and escapes only add whole
        // scalar values, so this cannot fail; map the error anyway.
        String::from_utf8(out).map_err(|_| Error::InvalidUtf8)
    }

    /// Decode the rest of a `\uXXXX` escape (the `\u` is consumed), including
    /// a following low-surrogate escape when the first is a high surrogate.
    fn unicode_escape(&mut self, at: usize) -> Result<char, Error> {
        let hi = self.hex4()?;
        let cp = match hi {
            0xD800..=0xDBFF => {
                if self.peek() != Some(b'\\') || self.b.get(self.pos + 1) != Some(&b'u') {
                    return Err(Error::LoneSurrogate { offset: at });
                }
                self.pos += 2;
                let lo = self.hex4()?;
                if !(0xDC00..=0xDFFF).contains(&lo) {
                    return Err(Error::LoneSurrogate { offset: at });
                }
                0x1_0000 + ((u32::from(hi) - 0xD800) << 10) + (u32::from(lo) - 0xDC00)
            }
            0xDC00..=0xDFFF => return Err(Error::LoneSurrogate { offset: at }),
            _ => u32::from(hi),
        };
        char::from_u32(cp).ok_or(Error::LoneSurrogate { offset: at })
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        let bad = Error::InvalidNumber { offset: start };
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(bad),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return Err(bad);
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(bad);
            }
        }
        let text = core::str::from_utf8(&self.b[start..self.pos]).map_err(|_| bad)?;
        // `core`'s decimal-to-double conversion is correctly rounded
        // (round-half-to-even), as RFC 8785 requires of the parser.
        let x: f64 = text.parse().map_err(|_| bad)?;
        if !x.is_finite() {
            return Err(Error::NumberOutOfRange { offset: start });
        }
        if self.mode == NumberMode::Exact {
            let canonical = format_number(x).map_err(|_| bad)?;
            if normalise_decimal(text.as_bytes()) != normalise_decimal(canonical.as_bytes()) {
                return Err(Error::InexactNumber { offset: start });
            }
        }
        Ok(Value::Number(x))
    }
}

// ---------------------------------------------------------------------------
// Serialiser
// ---------------------------------------------------------------------------

fn write_value(v: &Value, out: &mut Vec<u8>, depth: usize) -> Result<(), Error> {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(x) => write_number(*x, out)?,
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            if depth >= MAX_DEPTH {
                return Err(Error::TooDeep { offset: 0 });
            }
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(item, out, depth + 1)?;
            }
            out.push(b']');
        }
        Value::Object(members) => {
            if depth >= MAX_DEPTH {
                return Err(Error::TooDeep { offset: 0 });
            }
            let mut sorted: Vec<&(String, Value)> = members.iter().collect();
            sorted.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            if sorted.windows(2).any(|w| w[0].0 == w[1].0) {
                return Err(Error::DuplicateKey { offset: 0 });
            }
            out.push(b'{');
            for (i, (k, val)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(k, out);
                out.push(b':');
                write_value(val, out, depth + 1)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

/// ECMAScript `QuoteJSONString` (as used by `JSON.stringify`), applied to a
/// string that contains no lone surrogates.
fn write_string(s: &str, out: &mut Vec<u8>) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push(b'"');
    for &c in s.as_bytes() {
        match c {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x09 => out.extend_from_slice(b"\\t"),
            0x0A => out.extend_from_slice(b"\\n"),
            0x0C => out.extend_from_slice(b"\\f"),
            0x0D => out.extend_from_slice(b"\\r"),
            0x00..=0x1F => {
                out.extend_from_slice(b"\\u00");
                out.push(HEX[usize::from(c >> 4)]);
                out.push(HEX[usize::from(c & 0x0F)]);
            }
            // Multi-byte UTF-8 sequences never contain bytes below 0x80, so
            // copying byte by byte keeps them intact.
            _ => out.push(c),
        }
    }
    out.push(b'"');
}

/// ECMAScript `Number::toString(x)` for a finite double (RFC 8785 §3.2.2.3).
///
/// `core`'s `{:e}` formatting yields the shortest digit string that
/// round-trips (the `s`, `k`, `n` of the ECMAScript algorithm). When two
/// shortest strings are exactly equally close to `x`, ECMAScript requires the
/// even one; [`prefer_even_on_tie`] enforces that. The rest only lays the
/// digits out the ECMAScript way.
fn write_number(x: f64, out: &mut Vec<u8>) -> Result<(), Error> {
    let fail = Error::NumberOutOfRange { offset: 0 };
    if !x.is_finite() {
        return Err(fail);
    }
    if x == 0.0 {
        // Both +0 and -0 serialise as "0".
        out.push(b'0');
        return Ok(());
    }
    if x < 0.0 {
        out.push(b'-');
    }
    let abs = x.abs();
    let (mut digits, mut exp) = sci_digits(abs, None).ok_or(fail)?;
    prefer_even_on_tie(abs, &mut digits, &mut exp).ok_or(fail)?;
    // digits = s (k digits, no trailing zeros); value = 0.s * 10^n.
    let k = i32::try_from(digits.len()).map_err(|_| fail)?;
    let n = exp + 1;
    let zeros = |out: &mut Vec<u8>, count: i32| {
        for _ in 0..count {
            out.push(b'0');
        }
    };
    if k <= n && n <= 21 {
        out.extend_from_slice(&digits);
        zeros(out, n - k);
    } else if 0 < n && n <= 21 {
        let split = usize::try_from(n).map_err(|_| fail)?;
        out.extend_from_slice(&digits[..split]);
        out.push(b'.');
        out.extend_from_slice(&digits[split..]);
    } else if -6 < n && n <= 0 {
        out.extend_from_slice(b"0.");
        zeros(out, -n);
        out.extend_from_slice(&digits);
    } else {
        out.push(digits[0]);
        if k > 1 {
            out.push(b'.');
            out.extend_from_slice(&digits[1..]);
        }
        out.push(b'e');
        let e = n - 1;
        out.push(if e < 0 { b'-' } else { b'+' });
        let mut s = String::new();
        write!(s, "{}", e.unsigned_abs()).map_err(|_| fail)?;
        out.extend_from_slice(s.as_bytes());
    }
    Ok(())
}

/// Significant digits (trailing zeros removed) and decimal exponent of a
/// positive finite double, from `core`'s `{:e}` (shortest round-trip) or
/// `{:.p$e}` (exactly rounded to `p + 1` digits) formatting.
fn sci_digits(abs: f64, precision: Option<usize>) -> Option<(Vec<u8>, i32)> {
    let mut sci = String::new();
    match precision {
        None => write!(sci, "{abs:e}").ok()?,
        Some(p) => write!(sci, "{abs:.p$e}").ok()?,
    }
    let (mantissa, exp) = sci.split_once('e')?;
    let exp: i32 = exp.parse().ok()?;
    let mut digits: Vec<u8> = mantissa.bytes().filter(|&b| b != b'.').collect();
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }
    Some((digits, exp))
}

/// ECMAScript `Number::toString`: "If there are two such possible values of
/// n, choose the one that is even." A tie between two shortest candidates
/// happens only when the exact decimal value of `abs` has exactly `k + 1`
/// significant digits ending in 5 (RFC 8785 Appendix B note 4, e.g.
/// 1424953923781206.25).
fn prefer_even_on_tie(abs: f64, digits: &mut Vec<u8>, exp: &mut i32) -> Option<()> {
    let k = digits.len();
    // Cheap filter: 20 exactly-rounded significant digits. A tie needs digit
    // k+1 to be '5' and nothing non-zero after it.
    let (approx, approx_exp) = sci_digits(abs, Some(19))?;
    if approx_exp != *exp || approx.len() != k + 1 || approx[k] != b'5' {
        return Some(());
    }
    // Confirm with the exact expansion. A double has at most 767 significant
    // decimal digits, so 800 digits of precision is exact.
    let (exact, exact_exp) = sci_digits(abs, Some(800))?;
    if exact_exp != *exp || exact.len() != k + 1 || exact[k] != b'5' {
        return Some(());
    }
    // Candidates: truncated `lo` and `lo + 1` in the last place.
    let lo = &exact[..k];
    let want_lo = (lo[k - 1] - b'0') % 2 == 0;
    let (mut cand, mut cand_exp) = (lo.to_vec(), *exp);
    if !want_lo {
        // Increment with carry.
        let mut i = k;
        loop {
            if i == 0 {
                cand.insert(0, b'1');
                cand.pop();
                cand_exp += 1;
                break;
            }
            i -= 1;
            if cand[i] == b'9' {
                cand[i] = b'0';
            } else {
                cand[i] += 1;
                break;
            }
        }
    }
    while cand.len() > 1 && cand.last() == Some(&b'0') {
        cand.pop();
    }
    if cand == *digits {
        return Some(());
    }
    // Only switch if the even candidate also round-trips to `abs`.
    let mut text = String::new();
    text.push(char::from(cand[0]));
    text.push('.');
    for &d in &cand[1..] {
        text.push(char::from(d));
    }
    write!(text, "0e{cand_exp}").ok()?;
    if text.parse::<f64>().ok()? == abs {
        *digits = cand;
        *exp = cand_exp;
    }
    Some(())
}

/// Format one double the RFC 8785 / ECMAScript way. Exposed for tests and for
/// cross-checking against a JavaScript engine.
pub fn format_number(x: f64) -> Result<String, Error> {
    let mut out = Vec::new();
    write_number(x, &mut out)?;
    String::from_utf8(out).map_err(|_| Error::InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_forms_and_errors() {
        assert_eq!(
            canonicalize(b" { \"b\" : [ 1 , 2 ] , \"a\" : { } } ").unwrap(),
            br#"{"a":{},"b":[1,2]}"#
        );
        for bad in [
            &b""[..],
            b"{",
            b"[1,]",
            b"{\"a\":1,}",
            b"01",
            b"1.",
            b".5",
            b"+1",
            b"1e",
            b"--1",
            b"NaN",
            b"Infinity",
            b"tru",
            b"nul",
            b"\"abc",
            b"\"\\x\"",
            b"\"\\u12\"",
            b"[1] x",
            b"\xEF\xBB\xBF{}",
            b"'a'",
        ] {
            assert!(
                canonicalize(bad).is_err(),
                "accepted {:?}",
                core::str::from_utf8(bad)
            );
        }
    }

    #[test]
    fn rejects_i_json_violations() {
        assert_eq!(
            canonicalize(br#"{"a":1,"a":2}"#),
            Err(Error::DuplicateKey { offset: 7 })
        );
        assert_eq!(
            canonicalize(br#""\ud800""#),
            Err(Error::LoneSurrogate { offset: 1 })
        );
        assert_eq!(
            canonicalize(br#""\udc00\ud800""#),
            Err(Error::LoneSurrogate { offset: 1 })
        );
        assert_eq!(
            canonicalize(br#""\ud800\u0041""#),
            Err(Error::LoneSurrogate { offset: 1 })
        );
        assert_eq!(
            canonicalize(b"1e400"),
            Err(Error::NumberOutOfRange { offset: 0 })
        );
        assert_eq!(
            canonicalize(b"-1e400"),
            Err(Error::NumberOutOfRange { offset: 0 })
        );
        assert_eq!(
            canonicalize(b"\"a\x01\""),
            Err(Error::ControlCharacter { offset: 2 })
        );
        assert_eq!(canonicalize(b"\"\xff\""), Err(Error::InvalidUtf8));
    }

    #[test]
    fn exact_mode_accepts_value_preserving_forms() {
        for (input, canonical) in [
            ("0.1", "0.1"),
            ("1.0", "1"),
            ("1e2", "100"),
            ("1E+2", "100"),
            ("-0", "0"),
            ("-0.0e5", "0"),
            ("0e999999999999999999999", "0"),
            ("4.50", "4.5"),
            ("2e-3", "0.002"),
            ("1E30", "1e+30"),
            ("0.000000000000000000000000001", "1e-27"),
            ("9007199254740992", "9007199254740992"),
            ("-9007199254740992", "-9007199254740992"),
            ("1424953923781206.25", "1424953923781206.2"),
            ("123456789012345678901234567890", "1.2345678901234568e+29"),
        ] {
            let got = canonicalize_with(input.as_bytes(), NumberMode::Rfc8785).unwrap();
            assert_eq!(got, canonical.as_bytes(), "rfc mode {input}");
            let exact = canonicalize(input.as_bytes());
            let lossless =
                normalise_decimal(input.as_bytes()) == normalise_decimal(canonical.as_bytes());
            if lossless {
                assert_eq!(exact.unwrap(), canonical.as_bytes(), "exact mode {input}");
            } else {
                assert_eq!(exact, Err(Error::InexactNumber { offset: 0 }), "{input}");
            }
        }
    }

    #[test]
    fn exact_mode_rejects_lossy_numbers() {
        for lossy in [
            "9007199254740993",
            "-9007199254740993",
            "1.00000000000000001",
            "333333333.33333329",
            "1424953923781206.25",
            "123456789012345678901234567890",
            "1e-400",
            "0.1000000000000000055511151231257827",
        ] {
            assert_eq!(
                canonicalize(lossy.as_bytes()),
                Err(Error::InexactNumber { offset: 0 }),
                "{lossy}"
            );
            // Plain RFC 8785 accepts and rounds them.
            assert!(canonicalize_with(lossy.as_bytes(), NumberMode::Rfc8785).is_ok());
        }
        // The motivating collision: these two differ in exact mode only.
        let a = br#"{"amount":9007199254740993}"#;
        let b = br#"{"amount":9007199254740992}"#;
        assert_eq!(
            canonicalize_with(a, NumberMode::Rfc8785),
            canonicalize_with(b, NumberMode::Rfc8785)
        );
        assert_eq!(canonicalize(a), Err(Error::InexactNumber { offset: 10 }));
        assert!(canonicalize(b).is_ok());
        // Large integers belong in strings, which are exact.
        assert_eq!(
            canonicalize(br#"{"amount":"9007199254740993"}"#).unwrap(),
            br#"{"amount":"9007199254740993"}"#
        );
    }

    #[test]
    fn depth_limit() {
        let mut ok = Vec::new();
        ok.resize(MAX_DEPTH, b'[');
        ok.resize(MAX_DEPTH * 2, b']');
        assert!(canonicalize(&ok).is_ok());
        let mut deep = Vec::new();
        deep.resize(MAX_DEPTH + 1, b'[');
        deep.resize((MAX_DEPTH + 1) * 2, b']');
        assert!(matches!(canonicalize(&deep), Err(Error::TooDeep { .. })));
    }

    #[test]
    fn built_values_are_checked() {
        let dup = Value::Object(alloc::vec![
            ("a".into(), Value::Null),
            ("a".into(), Value::Null)
        ]);
        assert_eq!(dup.to_canonical(), Err(Error::DuplicateKey { offset: 0 }));
        assert!(Value::Number(f64::NAN).to_canonical().is_err());
        assert!(Value::Number(f64::INFINITY).to_canonical().is_err());
    }

    #[test]
    fn escapes() {
        let s =
            Value::String("\u{0}\u{8}\u{9}\u{a}\u{b}\u{c}\u{d}\u{1f} \u{7f}\u{2028}\"\\/".into());
        assert_eq!(
            s.to_canonical().unwrap(),
            "\"\\u0000\\b\\t\\n\\u000b\\f\\r\\u001f \u{7f}\u{2028}\\\"\\\\/\"".as_bytes()
        );
    }

    #[test]
    fn utf16_sort_differs_from_utf8_sort() {
        // By code point (and UTF-8 bytes) U+FB33 < U+1F600, but U+1F600 is
        // the surrogate pair D83D DE00 in UTF-16, and 0xD83D < 0xFB33.
        let v = parse("{\"\u{fb33}\":1,\"\u{1f600}\":2}".as_bytes()).unwrap();
        assert_eq!(
            v.to_canonical().unwrap(),
            "{\"\u{1f600}\":2,\"\u{fb33}\":1}".as_bytes()
        );
    }
}
