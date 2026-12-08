//! football-data.org v4 (primary source in `football.*@1`).
//!
//! Mapping, from the v4 documentation (match, lookup tables and "Dealing
//! with scores" pages, read 8 Dec 2026):
//! - `status`: SCHEDULED, TIMED → not started; IN_PLAY, PAUSED,
//!   EXTRA_TIME, PENALTY_SHOOTOUT → live; FINISHED → finished, refined by
//!   `score.duration` (REGULAR, EXTRA_TIME, PENALTY_SHOOTOUT); SUSPENDED,
//!   POSTPONED, CANCELLED, AWARDED as named. The docs do not describe the
//!   last four beyond their names.
//! - Regulation score: `score.fullTime` when `duration` is REGULAR,
//!   otherwise `score.regularTime` ("the goals scored after 90 minutes",
//!   v4 changelog). `fullTime` may include extra time and shoot-out goals
//!   after a longer match, so it is never used then. Score objects use
//!   `home`/`away` in v4; the older `homeTeam`/`awayTeam` keys shown in one
//!   docs sample are accepted too.
//! - There is no actual kick-off field, and `utcDate` can be rewritten on a
//!   postponement (seen 8 Dec 2026: a postponed match moved to 00:00).

use serde_json::Value;

use super::{hex, http_get, parse_utc, FixtureSource, ProviderError};
use crate::report::{MatchReport, MatchStatus, Score};

pub const PROVIDER: &str = "football-data.org";
const BASE: &str = "https://api.football-data.org/v4";

/// The request path for one match, without credentials.
pub fn match_request(fixture_id: &str) -> String {
    format!("{BASE}/matches/{fixture_id}")
}

fn status(provider: &str, duration: Option<&str>) -> MatchStatus {
    match provider {
        "SCHEDULED" | "TIMED" => MatchStatus::NotStarted,
        "IN_PLAY" | "PAUSED" | "EXTRA_TIME" | "PENALTY_SHOOTOUT" | "LIVE" => MatchStatus::Live,
        "FINISHED" => match duration {
            Some("REGULAR") | None => MatchStatus::Finished,
            Some("EXTRA_TIME") => MatchStatus::FinishedAfterExtraTime,
            Some("PENALTY_SHOOTOUT") => MatchStatus::FinishedAfterPenalties,
            Some(_) => MatchStatus::Unknown,
        },
        "SUSPENDED" => MatchStatus::Suspended,
        "POSTPONED" => MatchStatus::Postponed,
        "CANCELLED" => MatchStatus::Cancelled,
        "AWARDED" => MatchStatus::Awarded,
        _ => MatchStatus::Unknown,
    }
}

fn side(v: &Value, new: &str, old: &str) -> Option<u16> {
    v.get(new)
        .or_else(|| v.get(old))
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
}

fn score(v: Option<&Value>) -> Option<Score> {
    let v = v?;
    Some(Score {
        home: side(v, "home", "homeTeam")?,
        away: side(v, "away", "awayTeam")?,
    })
}

/// Maps one `/v4/matches/{id}` response body to a report.
pub fn parse(body: &[u8], fixture_id: &str, read_at: i64) -> Result<MatchReport, ProviderError> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| ProviderError::Malformed(e.to_string()))?;
    if v.get("errorCode").is_some() {
        return Err(ProviderError::Malformed(
            v.get("message")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .into(),
        ));
    }
    let id = v.get("id").and_then(Value::as_u64).map(|n| n.to_string());
    if id.as_deref() != Some(fixture_id) {
        return Err(ProviderError::Malformed(format!(
            "expected match {fixture_id}, got {id:?}"
        )));
    }
    Ok(report_from_match(
        &v,
        match_request(fixture_id),
        hex(&trayse_commit::sha256(body)),
        read_at,
    ))
}

/// Maps one match object to a report. The caller has checked it is the
/// match it asked for.
pub fn report_from_match(
    v: &Value,
    request: String,
    response_sha256: String,
    read_at: i64,
) -> MatchReport {
    let fixture_id = v
        .get("id")
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_default();
    let text = |path: &[&str]| -> String {
        let mut cur = v;
        for p in path {
            match cur.get(p) {
                Some(n) => cur = n,
                None => return String::new(),
            }
        }
        cur.as_str().unwrap_or_default().to_string()
    };
    let provider_status = text(&["status"]);
    let sc = v.get("score");
    let duration = sc.and_then(|s| s.get("duration")).and_then(Value::as_str);
    let st = status(&provider_status, duration);
    let regulation = if st.is_finished() {
        match duration {
            Some("REGULAR") | None => score(sc.and_then(|s| s.get("fullTime"))),
            _ => score(sc.and_then(|s| s.get("regularTime"))),
        }
    } else {
        None
    };
    MatchReport {
        provider: PROVIDER.into(),
        fixture_id,
        request,
        read_at,
        response_sha256,
        status: st,
        provider_status,
        provider_kickoff: parse_utc(&text(&["utcDate"])),
        actual_kickoff: None,
        home_team: text(&["homeTeam", "name"]),
        away_team: text(&["awayTeam", "name"]),
        competition: text(&["competition", "name"]),
        regulation,
    }
}

/// Reads matches from football-data.org with an API token.
pub struct FootballData {
    pub token: String,
}

impl FixtureSource for FootballData {
    fn provider(&self) -> &'static str {
        PROVIDER
    }

    fn read(&self, fixture_id: &str, now: i64) -> Result<MatchReport, ProviderError> {
        let body = http_get(&match_request(fixture_id), "X-Auth-Token", &self.token)?;
        parse(&body, fixture_id, now)
    }
}

impl FootballData {
    /// Every match on one UTC date across the plan's competitions, with
    /// each match's competition code.
    pub fn all_on(
        &self,
        date: &str,
        now: i64,
    ) -> Result<Vec<(String, MatchReport)>, ProviderError> {
        // `/matches` with dateFrom = dateTo returns nothing (the range end
        // is exclusive there); `date=` selects the one day.
        let url = format!("{BASE}/matches?date={date}");
        let body = http_get(&url, "X-Auth-Token", &self.token)?;
        let sha = hex(&trayse_commit::sha256(&body));
        let v: Value =
            serde_json::from_slice(&body).map_err(|e| ProviderError::Malformed(e.to_string()))?;
        Ok(v.get("matches")
            .and_then(Value::as_array)
            .map(|ms| {
                ms.iter()
                    .map(|m| {
                        let code = m
                            .get("competition")
                            .and_then(|c| c.get("code"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        (code, report_from_match(m, url.clone(), sha.clone(), now))
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// One competition's matches on one UTC date, as reports (used by
    /// fixture matching and the admission check).
    pub fn matches_on(
        &self,
        competition_code: &str,
        date: &str,
        now: i64,
    ) -> Result<Vec<MatchReport>, ProviderError> {
        let url =
            format!("{BASE}/competitions/{competition_code}/matches?dateFrom={date}&dateTo={date}");
        let body = http_get(&url, "X-Auth-Token", &self.token)?;
        let sha = hex(&trayse_commit::sha256(&body));
        let v: Value =
            serde_json::from_slice(&body).map_err(|e| ProviderError::Malformed(e.to_string()))?;
        Ok(v.get("matches")
            .and_then(Value::as_array)
            .map(|ms| {
                ms.iter()
                    .map(|m| report_from_match(m, url.clone(), sha.clone(), now))
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like the responses read on 8 Dec 2026 (only the fields used).
    fn body(status: &str, score: &str) -> Vec<u8> {
        format!(
            r#"{{"id": 564855, "utcDate": "2026-12-02T18:00:00Z", "status": "{status}",
            "competition": {{"name": "Primera Division"}},
            "homeTeam": {{"name": "Real Sociedad de Fútbol"}},
            "awayTeam": {{"name": "Real Madrid CF"}}, "score": {score}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn finished_in_regulation_uses_full_time() {
        let r = parse(
            &body(
                "FINISHED",
                r#"{"duration": "REGULAR", "fullTime": {"home": 0, "away": 4}}"#,
            ),
            "564855",
            1,
        )
        .unwrap();
        assert_eq!(r.status, MatchStatus::Finished);
        assert_eq!(r.regulation, Some(Score { home: 0, away: 4 }));
        assert_eq!(r.provider_kickoff, parse_utc("2026-12-02T18:00:00Z"));
        assert_eq!(r.home_team, "Real Sociedad de Fútbol");
        assert_eq!(r.response_sha256.len(), 64);
        assert_eq!(r.actual_kickoff, None);
    }

    #[test]
    fn longer_match_uses_regular_time_never_full_time() {
        // The docs' shoot-out sample (older key names): fullTime 7-6
        // includes the shoot-out; regularTime is 1-1.
        let s = r#"{"duration": "PENALTY_SHOOTOUT", "fullTime": {"homeTeam": 7, "awayTeam": 6},
            "regularTime": {"homeTeam": 1, "awayTeam": 1}, "extraTime": {"homeTeam": 0, "awayTeam": 0},
            "penalties": {"homeTeam": 6, "awayTeam": 5}}"#;
        let r = parse(&body("FINISHED", s), "564855", 1).unwrap();
        assert_eq!(r.status, MatchStatus::FinishedAfterPenalties);
        assert_eq!(r.regulation, Some(Score { home: 1, away: 1 }));

        let s = r#"{"duration": "EXTRA_TIME", "fullTime": {"home": 2, "away": 1}}"#;
        let r = parse(&body("FINISHED", s), "564855", 1).unwrap();
        assert_eq!(r.status, MatchStatus::FinishedAfterExtraTime);
        assert_eq!(r.regulation, None, "no regularTime: no regulation score");
    }

    #[test]
    fn statuses() {
        for (s, want) in [
            ("TIMED", MatchStatus::NotStarted),
            ("PAUSED", MatchStatus::Live),
            ("POSTPONED", MatchStatus::Postponed),
            ("SUSPENDED", MatchStatus::Suspended),
            ("CANCELLED", MatchStatus::Cancelled),
            ("AWARDED", MatchStatus::Awarded),
            ("SOMETHING_NEW", MatchStatus::Unknown),
        ] {
            let r = parse(
                &body(s, r#"{"fullTime": {"home": null, "away": null}}"#),
                "564855",
                1,
            )
            .unwrap();
            assert_eq!(r.status, want, "{s}");
            assert_eq!(r.regulation, None);
        }
    }

    #[test]
    fn rejects_another_match_and_errors() {
        assert!(matches!(
            parse(&body("FINISHED", "{}"), "1", 1),
            Err(ProviderError::Malformed(_))
        ));
        let err = br#"{"errorCode": 403, "message": "restricted"}"#;
        assert!(matches!(
            parse(err, "1", 1),
            Err(ProviderError::Malformed(_))
        ));
        assert!(parse(b"not json", "1", 1).is_err());
    }
}
