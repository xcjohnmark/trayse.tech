//! API-Football v3 (secondary source in `football.*@1`).
//!
//! Mapping, from responses read on 8 Dec 2026 (including the 2022 World Cup
//! final and 2022 UEFA qualifiers that went to extra time or penalties):
//! - `fixture.status.short`: TBD, NS → not started; 1H, HT, 2H, ET, BT, P,
//!   LIVE → live; FT, AET, PEN → finished, after extra time, after
//!   penalties; PST postponed; CANC cancelled; ABD abandoned; SUSP, INT
//!   suspended; AWD, WO awarded.
//! - Regulation score: `score.fulltime`, which is the 90-minute score (the
//!   2022 final: fulltime 2-2, extratime 1-1, penalty 4-2, goals 3-3).
//!   `goals` includes extra time and is never used.
//! - Actual kick-off: `fixture.periods.first`; scheduled: `fixture.timestamp`.

use serde_json::Value;

use super::{hex, http_get, FixtureSource, ProviderError};
use crate::report::{MatchReport, MatchStatus, Score};

pub const PROVIDER: &str = "API-Football";
const BASE: &str = "https://v3.football.api-sports.io";

/// The request for one fixture, without credentials.
pub fn fixture_request(fixture_id: &str) -> String {
    format!("{BASE}/fixtures?id={fixture_id}")
}

fn status(short: &str) -> MatchStatus {
    match short {
        "TBD" | "NS" => MatchStatus::NotStarted,
        "1H" | "HT" | "2H" | "ET" | "BT" | "P" | "LIVE" => MatchStatus::Live,
        "FT" => MatchStatus::Finished,
        "AET" => MatchStatus::FinishedAfterExtraTime,
        "PEN" => MatchStatus::FinishedAfterPenalties,
        "PST" => MatchStatus::Postponed,
        "CANC" => MatchStatus::Cancelled,
        "ABD" => MatchStatus::Abandoned,
        "SUSP" | "INT" => MatchStatus::Suspended,
        "AWD" | "WO" => MatchStatus::Awarded,
        _ => MatchStatus::Unknown,
    }
}

/// Maps one fixture object (an element of `response`) to a report.
pub fn report_from_fixture(
    f: &Value,
    request: String,
    response_sha256: String,
    read_at: i64,
) -> Result<MatchReport, ProviderError> {
    let get = |path: &[&str]| -> Option<&Value> {
        let mut cur = f;
        for p in path {
            cur = cur.get(p)?;
        }
        Some(cur)
    };
    let text = |path: &[&str]| {
        get(path)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let int = |path: &[&str]| get(path).and_then(Value::as_i64);
    let fixture_id = int(&["fixture", "id"])
        .ok_or_else(|| ProviderError::Malformed("no fixture.id".into()))?
        .to_string();
    let provider_status = text(&["fixture", "status", "short"]);
    let st = status(&provider_status);
    let goal = |side: &str| {
        get(&["score", "fulltime", side])
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
    };
    let regulation = if st.is_finished() {
        match (goal("home"), goal("away")) {
            (Some(home), Some(away)) => Some(Score { home, away }),
            _ => None,
        }
    } else {
        None
    };
    Ok(MatchReport {
        provider: PROVIDER.into(),
        fixture_id,
        request,
        read_at,
        response_sha256,
        status: st,
        provider_status,
        provider_kickoff: int(&["fixture", "timestamp"]),
        actual_kickoff: int(&["fixture", "periods", "first"]),
        home_team: text(&["teams", "home", "name"]),
        away_team: text(&["teams", "away", "name"]),
        competition: text(&["league", "name"]),
        regulation,
    })
}

fn fixtures(body: &[u8]) -> Result<Vec<Value>, ProviderError> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| ProviderError::Malformed(e.to_string()))?;
    // `errors` is `[]` when fine, an object of messages otherwise.
    if let Some(e) = v.get("errors").and_then(Value::as_object) {
        if !e.is_empty() {
            return Err(ProviderError::Unavailable(format!("{e:?}")));
        }
    }
    Ok(v.get("response")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// Maps one `/fixtures?id=` response body to a report.
pub fn parse(body: &[u8], fixture_id: &str, read_at: i64) -> Result<MatchReport, ProviderError> {
    let list = fixtures(body)?;
    let f = match list.as_slice() {
        [] => return Err(ProviderError::NotFound),
        [f] => f,
        _ => return Err(ProviderError::Malformed("more than one fixture".into())),
    };
    let r = report_from_fixture(
        f,
        fixture_request(fixture_id),
        hex(&trayse_commit::sha256(body)),
        read_at,
    )?;
    if r.fixture_id != fixture_id {
        return Err(ProviderError::Malformed(format!(
            "expected fixture {fixture_id}, got {}",
            r.fixture_id
        )));
    }
    Ok(r)
}

/// Reads fixtures from API-Football with an API key.
pub struct ApiFootball {
    pub key: String,
}

impl FixtureSource for ApiFootball {
    fn provider(&self) -> &'static str {
        PROVIDER
    }

    fn read(&self, fixture_id: &str, now: i64) -> Result<MatchReport, ProviderError> {
        let body = http_get(&fixture_request(fixture_id), "x-apisports-key", &self.key)?;
        parse(&body, fixture_id, now)
    }
}

impl ApiFootball {
    /// Every fixture on one UTC date with its league id.
    pub fn all_on(&self, date: &str, now: i64) -> Result<Vec<(u32, MatchReport)>, ProviderError> {
        let url = format!("{BASE}/fixtures?date={date}");
        let body = http_get(&url, "x-apisports-key", &self.key)?;
        let sha = hex(&trayse_commit::sha256(&body));
        fixtures(&body)?
            .iter()
            .map(|f| {
                let league = f
                    .get("league")
                    .and_then(|l| l.get("id"))
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0);
                report_from_fixture(f, url.clone(), sha.clone(), now).map(|r| (league, r))
            })
            .collect()
    }

    /// One league's fixtures on one UTC date, as reports (for matching).
    ///
    /// Asks for the whole date and filters by league locally: the free plan
    /// refuses `league` + `season` queries outside 2022–2024 ("Free plans do
    /// not have access to this season", 8 Dec 2026) but serves any date.
    pub fn fixtures_on(
        &self,
        league: u32,
        date: &str,
        now: i64,
    ) -> Result<Vec<MatchReport>, ProviderError> {
        let url = format!("{BASE}/fixtures?date={date}");
        let body = http_get(&url, "x-apisports-key", &self.key)?;
        let sha = hex(&trayse_commit::sha256(&body));
        fixtures(&body)?
            .iter()
            .filter(|f| {
                f.get("league")
                    .and_then(|l| l.get("id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(league))
            })
            .map(|f| report_from_fixture(f, url.clone(), sha.clone(), now))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 2022 World Cup final as read on 8 Dec 2026 (fields used only).
    const WC_FINAL: &[u8] = br#"{"errors": [], "results": 1, "response": [{
        "fixture": {"id": 979139, "timestamp": 1671375600,
            "periods": {"first": 1671375600, "second": 1671379200},
            "status": {"long": "Match Finished", "short": "PEN", "elapsed": 120}},
        "league": {"id": 1, "name": "World Cup", "season": 2022},
        "teams": {"home": {"name": "Argentina"}, "away": {"name": "France"}},
        "goals": {"home": 3, "away": 3},
        "score": {"halftime": {"home": 2, "away": 0}, "fulltime": {"home": 2, "away": 2},
            "extratime": {"home": 1, "away": 1}, "penalty": {"home": 4, "away": 2}}}]}"#;

    #[test]
    fn penalties_use_the_ninety_minute_score() {
        let r = parse(WC_FINAL, "979139", 7).unwrap();
        assert_eq!(r.status, MatchStatus::FinishedAfterPenalties);
        assert_eq!(r.regulation, Some(Score { home: 2, away: 2 }));
        assert_eq!(r.actual_kickoff, Some(1_671_375_600));
        assert_eq!(r.provider_kickoff, Some(1_671_375_600));
        assert_eq!(
            (r.home_team.as_str(), r.away_team.as_str()),
            ("Argentina", "France")
        );
        assert_eq!(
            r.request,
            "https://v3.football.api-sports.io/fixtures?id=979139"
        );
    }

    #[test]
    fn statuses_and_missing() {
        for (s, want) in [
            ("NS", MatchStatus::NotStarted),
            ("HT", MatchStatus::Live),
            ("PST", MatchStatus::Postponed),
            ("ABD", MatchStatus::Abandoned),
            ("INT", MatchStatus::Suspended),
            ("WO", MatchStatus::Awarded),
            ("CANC", MatchStatus::Cancelled),
            ("XYZ", MatchStatus::Unknown),
        ] {
            let body = format!(
                r#"{{"errors": [], "response": [{{"fixture": {{"id": 5, "status": {{"short": "{s}"}}}},
                "score": {{"fulltime": {{"home": null, "away": null}}}}}}]}}"#
            );
            let r = parse(body.as_bytes(), "5", 1).unwrap();
            assert_eq!(r.status, want, "{s}");
            assert_eq!(r.regulation, None);
        }
        assert_eq!(
            parse(br#"{"errors": [], "response": []}"#, "5", 1),
            Err(ProviderError::NotFound)
        );
        assert!(matches!(
            parse(br#"{"errors": {"token": "bad"}, "response": []}"#, "5", 1),
            Err(ProviderError::Unavailable(_))
        ));
    }
}
