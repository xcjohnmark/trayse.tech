//! Data adapters (phase 3.4.1). Each provider has a pure `parse` (tested
//! offline) and a `fetch` that performs the HTTP read. Credentials come from
//! the environment and never appear in a [`crate::report::MatchReport`].

pub mod api_football;
pub mod football_data;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::report::MatchReport;

/// A provider read that could not produce a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "error", content = "detail")]
pub enum ProviderError {
    /// The provider did not answer, or answered with an HTTP error.
    Unavailable(String),
    /// The provider has no such fixture.
    NotFound,
    /// The response could not be understood.
    Malformed(String),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(s) => write!(f, "provider unavailable: {s}"),
            Self::NotFound => write!(f, "fixture not found"),
            Self::Malformed(s) => write!(f, "malformed response: {s}"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// Something that can read one fixture. The job procedure (3.4.3) takes
/// sources through this trait so it can be tested without the network.
pub trait FixtureSource {
    fn provider(&self) -> &'static str;
    fn read(&self, fixture_id: &str, now: i64) -> Result<MatchReport, ProviderError>;
}

/// Lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Parses `YYYY-MM-DDTHH:MM:SS` followed by `Z` or `+00:00` as Unix
/// seconds UTC. Other offsets are rejected: both providers are asked for UTC.
pub fn parse_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let tail = &s[19..];
    if tail != "Z" && tail != "+00:00" {
        return None;
    }
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3_600 + mi * 60 + se)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (H. Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DD` of a Unix time, UTC.
pub fn utc_date(t: i64) -> String {
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Performs a GET with one credential header and returns the body. HTTP 404
/// maps to [`ProviderError::NotFound`]; every other failure to
/// [`ProviderError::Unavailable`]. The URL carries no credential.
pub(crate) fn http_get(url: &str, header: &str, key: &str) -> Result<Vec<u8>, ProviderError> {
    match ureq::get(url)
        .set(header, key)
        .timeout(std::time::Duration::from_secs(20))
        .call()
    {
        Ok(resp) => {
            let mut body = Vec::new();
            std::io::Read::read_to_end(&mut resp.into_reader(), &mut body)
                .map_err(|e| ProviderError::Unavailable(e.to_string()))?;
            Ok(body)
        }
        Err(ureq::Error::Status(404, _)) => Err(ProviderError::NotFound),
        Err(ureq::Error::Status(code, _)) => {
            Err(ProviderError::Unavailable(format!("HTTP {code}")))
        }
        Err(e) => Err(ProviderError::Unavailable(e.kind().to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_round_trip() {
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_utc("2022-12-18T15:00:00+00:00"), Some(1_671_375_600));
        assert_eq!(parse_utc("2026-12-08T17:45:00Z"), Some(1_796_751_900));
        assert_eq!(utc_date(1_796_751_900), "2026-12-08");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(parse_utc("2026-12-08T17:45:00+01:00"), None);
        assert_eq!(parse_utc("2026-13-08T17:45:00Z"), None);
    }
}
