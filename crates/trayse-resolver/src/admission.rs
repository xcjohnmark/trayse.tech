//! Market parameters for a football fixture: what the protocol API (3.5)
//! will do at admission, available now as a command so a devnet market can
//! be created on a real fixture (3.4.7).
//!
//! **[Proposed]** The committed parameter document is
//! `{"template": "<id>@<version>", "parameters": {…}}` with every
//! `question.parameters` value of the template (creator and provider
//! derived), canonicalised with RFC 8785 before the salted commitment.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::modules::FootballParams;
use crate::report::MatchReport;

/// `timing` in the football templates: earliest resolution 110 minutes after
/// the scheduled kick-off, resolve deadline 7 days after it.
pub const EARLIEST_AFTER_KICKOFF_SECS: i64 = 110 * 60;
pub const DEADLINE_AFTER_KICKOFF_SECS: i64 = 7 * 24 * 3_600;

/// Everything needed to create the market and later resolve it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prepared {
    pub template_id: String,
    pub template_version: u16,
    pub params: FootballParams,
    pub parameters_json: String,
    pub question: String,
    pub outcomes: Vec<String>,
    pub salt: String,
    pub parameter_commitment: String,
    pub question_commitment: String,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub primary: MatchReport,
    pub secondary: MatchReport,
}

fn hex(b: &[u8]) -> String {
    crate::providers::hex(b)
}

/// Renders the question with the template's own renderer and commits to it.
#[allow(clippy::too_many_arguments)]
pub fn prepare(
    spec_json: &[u8],
    template_id: &str,
    template_version: u16,
    primary: MatchReport,
    secondary: MatchReport,
    line: Option<&str>,
    salt: [u8; 32],
) -> Result<Prepared, String> {
    let kickoff = primary
        .provider_kickoff
        .ok_or("primary has no kick-off time")?;
    let spec = trayse_templates::TemplateSpec::load(spec_json).map_err(|e| format!("{e:?}"))?;
    let line_halves = match line {
        None => None,
        Some(l) => {
            let (w, f) = l.split_once('.').ok_or("line must be like 2.5")?;
            if f != "5" {
                return Err("line must end in .5".into());
            }
            let w: u8 = w.parse().map_err(|_| "bad line")?;
            Some(w * 2 + 1)
        }
    };
    let mut creator = json!({ "fixture_id": primary.fixture_id });
    if let Some(l) = line {
        creator["line"] = json!(l);
    }
    let derived = json!({
        "secondary_fixture_id": secondary.fixture_id,
        "home_team": primary.home_team,
        "away_team": primary.away_team,
        "competition": primary.competition,
        "scheduled_kickoff_utc": kickoff,
    });
    let rendered = spec
        .render(
            creator.to_string().as_bytes(),
            derived.to_string().as_bytes(),
        )
        .map_err(|e| format!("render: {e:?}"))?;
    let mut all = derived.clone();
    for (k, v) in creator.as_object().expect("object") {
        all[k] = v.clone();
    }
    let doc: Value = json!({
        "template": format!("{template_id}@{template_version}"),
        "parameters": all,
    });
    let parameters_json = doc.to_string();
    let pc = trayse_commit::market_params_commitment(parameters_json.as_bytes(), &salt)
        .map_err(|e| format!("{e:?}"))?;
    let qc = trayse_commit::question_text_commitment(&rendered.question, &salt);
    Ok(Prepared {
        template_id: template_id.into(),
        template_version,
        params: FootballParams {
            fixture_id: primary.fixture_id.clone(),
            secondary_fixture_id: secondary.fixture_id.clone(),
            home_team: primary.home_team.clone(),
            away_team: primary.away_team.clone(),
            competition: primary.competition.clone(),
            scheduled_kickoff_utc: kickoff,
            resolve_deadline: kickoff + DEADLINE_AFTER_KICKOFF_SECS,
            line_halves,
        },
        parameters_json,
        question: rendered.question,
        outcomes: rendered.outcomes,
        salt: hex(&salt),
        parameter_commitment: hex(&pc),
        question_commitment: hex(&qc),
        trading_cutoff: kickoff,
        earliest_resolution: kickoff + EARLIEST_AFTER_KICKOFF_SECS,
        resolve_deadline: kickoff + DEADLINE_AFTER_KICKOFF_SECS,
        primary,
        secondary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::MatchStatus;

    const MATCH_RESULT: &[u8] =
        include_bytes!("../../../templates/football.match_result.ft/1.json");
    const TOTAL_GOALS: &[u8] = include_bytes!("../../../templates/football.total_goals.ou/1.json");

    fn report(provider: &str, id: &str) -> MatchReport {
        MatchReport {
            provider: provider.into(),
            fixture_id: id.into(),
            request: String::new(),
            read_at: 1_796_700_000,
            response_sha256: String::new(),
            status: MatchStatus::NotStarted,
            provider_status: "TIMED".into(),
            provider_kickoff: Some(1_796_751_900),
            actual_kickoff: None,
            home_team: "Villarreal CF".into(),
            away_team: "Sabah FK".into(),
            competition: "UEFA Champions League".into(),
            regulation: None,
        }
    }

    #[test]
    fn prepares_match_result_and_commits_to_the_parameters() {
        let p = prepare(
            MATCH_RESULT,
            "football.match_result.ft",
            1,
            report("football-data.org", "575413"),
            report("api-football", "1635749"),
            None,
            [7; 32],
        )
        .unwrap();
        assert_eq!(p.outcomes, ["Villarreal CF win", "Draw", "Sabah FK win"]);
        assert!(p.question.starts_with("Villarreal CF v Sabah FK"));
        assert_eq!(p.trading_cutoff, 1_796_751_900);
        assert_eq!(p.earliest_resolution, 1_796_751_900 + 110 * 60);
        assert_eq!(p.params.resolve_deadline, p.resolve_deadline);
        assert_eq!(p.params.secondary_fixture_id, "1635749");
        // The commitment is reproducible from the stored document and salt.
        let pc = trayse_commit::market_params_commitment(p.parameters_json.as_bytes(), &[7; 32])
            .unwrap();
        assert_eq!(p.parameter_commitment, hex(&pc));
        // A different salt gives a different commitment.
        let q = prepare(
            MATCH_RESULT,
            "football.match_result.ft",
            1,
            report("football-data.org", "575413"),
            report("api-football", "1635749"),
            None,
            [8; 32],
        )
        .unwrap();
        assert_ne!(p.parameter_commitment, q.parameter_commitment);
    }

    #[test]
    fn total_goals_line_is_half_goals_and_validated() {
        let ok = |line| {
            prepare(
                TOTAL_GOALS,
                "football.total_goals.ou",
                1,
                report("football-data.org", "1"),
                report("api-football", "2"),
                Some(line),
                [1; 32],
            )
        };
        assert_eq!(ok("2.5").unwrap().params.line_halves, Some(5));
        assert!(ok("2").is_err());
        assert!(ok("2.0").is_err());
    }
}
