//! The football templates' collection procedure and their three rules
//! (`football.match_result.ft@1`, `football.btts@1`,
//! `football.total_goals.ou@1`). The three specifications share fields,
//! timing, edge cases and void reasons; only the rule differs.
//!
//! [`evaluate`] is pure: the job (3.4.3) performs the reads and passes them
//! in, so every branch is tested offline and replayed against real reads.
//!
//! Choices the specifications leave open are marked **[Proposed]**:
//! - A void needs both sources to report the same status class, after the
//!   confirmation delay; one source alone escalates.
//! - A provider naming different teams than the registration escalates
//!   (the reviewer may void with FIXTURE_MISIDENTIFIED), because the name
//!   match is a heuristic.
//! - EARLY_START is a primary-source condition in the specification, but
//!   football-data.org reports no actual kick-off; an early or very late
//!   kick-off reported by API-Football escalates.

use super::{status_class, Decision, Escalation, FootballParams, VoidReason};
use crate::matching::same_team;
use crate::providers::ProviderError;
use crate::report::{MatchReport, MatchStatus, Score};

/// `collection_and_verification.confirmation_delay_minutes` = 120.
pub const CONFIRMATION_DELAY_SECS: i64 = 120 * 60;
/// "within 48 hours after scheduled_kickoff_utc" (postponed, cancelled).
pub const GRACE_SECS: i64 = 48 * 3_600;
/// "resolution_deadline minus 24 hours" (primary_unavailable,
/// status_not_final_near_deadline).
pub const DEADLINE_MARGIN_SECS: i64 = 24 * 3_600;
/// **[Proposed]** An actual kick-off this much before the scheduled one is
/// an early start; providers round kick-off times to the minute.
pub const EARLY_START_TOLERANCE_SECS: i64 = 60;

/// One football template version's rule.
pub trait FootballRule: Sync {
    /// `template_id@version`.
    fn id(&self) -> &'static str;
    /// The frozen specification's hash (`templates/hashes.json`).
    fn spec_sha256(&self) -> &'static str;
    /// The outcome index for a regulation-time score, or `None` if the
    /// parameters do not allow one (for example a missing line).
    fn outcome(&self, score: Score, params: &FootballParams) -> Option<u8>;
}

/// `football.match_result.ft@1`: home win 0, draw 1, away win 2.
pub struct MatchResultFt1;
impl FootballRule for MatchResultFt1 {
    fn id(&self) -> &'static str {
        "football.match_result.ft@1"
    }
    fn spec_sha256(&self) -> &'static str {
        "5ebe38f3ed21bf097204d5128e88430352b33822045e34461065feaa3c0f7538"
    }
    fn outcome(&self, s: Score, _: &FootballParams) -> Option<u8> {
        Some(match s.home.cmp(&s.away) {
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Less => 2,
        })
    }
}

/// `football.btts@1`: Yes 0 when both teams scored, otherwise No 1.
pub struct Btts1;
impl FootballRule for Btts1 {
    fn id(&self) -> &'static str {
        "football.btts@1"
    }
    fn spec_sha256(&self) -> &'static str {
        "7ba0cbe590140d66927405781901f8b842d58bb4a28d4af570b6877754cafd61"
    }
    fn outcome(&self, s: Score, _: &FootballParams) -> Option<u8> {
        Some(if s.home > 0 && s.away > 0 { 0 } else { 1 })
    }
}

/// `football.total_goals.ou@1`: Over 0 when the total exceeds the line,
/// otherwise Under 1. The line is a half-goal value from 0.5 to 6.5.
pub struct TotalGoalsOu1;
impl FootballRule for TotalGoalsOu1 {
    fn id(&self) -> &'static str {
        "football.total_goals.ou@1"
    }
    fn spec_sha256(&self) -> &'static str {
        "24519c6414e02d767b810d392c87a3403706ad8bff0a2d42460a87960be0483a"
    }
    fn outcome(&self, s: Score, p: &FootballParams) -> Option<u8> {
        let line = p.line_halves?;
        // allowed_values 0.5 … 6.5: odd half-goal counts 1 … 13.
        if line % 2 == 0 || line > 13 {
            return None;
        }
        let total = u32::from(s.home) + u32::from(s.away);
        Some(if total * 2 > u32::from(line) { 0 } else { 1 })
    }
}

/// The module for a registration's template version. Never "latest": an
/// unknown version has no module and its jobs escalate.
pub fn rule_for(template_id: &str, version: u16) -> Option<&'static dyn FootballRule> {
    match (template_id, version) {
        ("football.match_result.ft", 1) => Some(&MatchResultFt1),
        ("football.btts", 1) => Some(&Btts1),
        ("football.total_goals.ou", 1) => Some(&TotalGoalsOu1),
        _ => None,
    }
}

/// The reads the job has made so far.
#[derive(Debug, Clone)]
pub struct Reads {
    /// First primary read.
    pub first: Result<MatchReport, ProviderError>,
    /// Primary read after the confirmation delay.
    pub confirm: Option<Result<MatchReport, ProviderError>>,
    /// Secondary read (by `secondary_fixture_id`).
    pub secondary: Option<Result<MatchReport, ProviderError>>,
}

fn escalate(why: Escalation) -> Decision {
    Decision::Escalate { why }
}

fn wait(until: Option<i64>, why: &str) -> Decision {
    Decision::Wait {
        until,
        why: why.into(),
    }
}

fn names_match(r: &MatchReport, p: &FootballParams) -> bool {
    same_team(&r.home_team, &p.home_team) && same_team(&r.away_team, &p.away_team)
}

/// Applies the template's procedure and edge cases to the reads.
pub fn evaluate(rule: &dyn FootballRule, p: &FootballParams, reads: &Reads, now: i64) -> Decision {
    let near_deadline = now >= p.resolve_deadline - DEADLINE_MARGIN_SECS;
    let grace_end = p.scheduled_kickoff_utc + GRACE_SECS;

    // Primary first read.
    let first = match &reads.first {
        Ok(r) => r,
        Err(e) if near_deadline => return escalate(Escalation::PrimaryUnavailable(e.to_string())),
        Err(e) => return wait(None, &format!("primary read failed, retrying: {e}")),
    };
    if !names_match(first, p) {
        return escalate(Escalation::FixtureMismatch(format!(
            "primary names {} v {}",
            first.home_team, first.away_team
        )));
    }

    // Which kind of ending the primary reports.
    let void_candidate = match first.status {
        MatchStatus::Finished
        | MatchStatus::FinishedAfterExtraTime
        | MatchStatus::FinishedAfterPenalties => None,
        MatchStatus::NotStarted if now > grace_end => Some(VoidReason::Postponed),
        MatchStatus::NotStarted | MatchStatus::Live => {
            return if near_deadline {
                escalate(Escalation::StatusNotFinalByDeadline)
            } else {
                wait(None, "not finished")
            };
        }
        MatchStatus::Postponed | MatchStatus::Cancelled if now <= grace_end => {
            return wait(
                Some(grace_end + 1),
                "48-hour grace after the scheduled kick-off",
            );
        }
        MatchStatus::Postponed => Some(VoidReason::Postponed),
        MatchStatus::Cancelled => Some(VoidReason::Cancelled),
        MatchStatus::Awarded => Some(VoidReason::Awarded),
        MatchStatus::Abandoned | MatchStatus::Suspended | MatchStatus::Unknown => {
            return escalate(Escalation::EdgeCaseStatus(format!(
                "primary status {}",
                first.provider_status
            )));
        }
    };
    if void_candidate.is_none() {
        if first.regulation.is_none() {
            return escalate(Escalation::EdgeCaseStatus(
                "primary reports no regulation-time score".into(),
            ));
        }
        if first.provider_kickoff.is_some_and(|k| k > grace_end) {
            return escalate(Escalation::EdgeCaseStatus(
                "primary kick-off moved more than 48 hours".into(),
            ));
        }
    }

    // Primary again after the confirmation delay.
    let confirm_at = first.read_at + CONFIRMATION_DELAY_SECS;
    let confirm = match &reads.confirm {
        None => return wait(Some(confirm_at), "confirmation delay"),
        Some(Err(e)) if near_deadline => {
            return escalate(Escalation::PrimaryUnavailable(e.to_string()))
        }
        Some(Err(e)) => return wait(None, &format!("confirmation read failed, retrying: {e}")),
        Some(Ok(c)) => c,
    };
    if confirm.read_at < confirm_at {
        return wait(Some(confirm_at), "confirmation read made too early");
    }
    if status_class(confirm.status) != status_class(first.status)
        || confirm.regulation != first.regulation
        || !names_match(confirm, p)
    {
        return escalate(Escalation::PrimaryReadsDiffer(format!(
            "{} {:?} then {} {:?}",
            first.provider_status, first.regulation, confirm.provider_status, confirm.regulation
        )));
    }

    // Secondary cross-check.
    let second = match &reads.secondary {
        None => return wait(None, "secondary not read"),
        Some(Err(e)) => return escalate(Escalation::SecondaryMissing(e.to_string())),
        Some(Ok(s)) => s,
    };
    if second.fixture_id != p.secondary_fixture_id || !names_match(second, p) {
        return escalate(Escalation::FixtureMismatch(format!(
            "secondary {} names {} v {}",
            second.fixture_id, second.home_team, second.away_team
        )));
    }
    if let Some(actual) = second.actual_kickoff {
        if actual < p.scheduled_kickoff_utc - EARLY_START_TOLERANCE_SECS {
            return escalate(Escalation::EdgeCaseStatus(format!(
                "secondary reports kick-off at {actual}, before the cut-off (EARLY_START)"
            )));
        }
        if actual > grace_end {
            return escalate(Escalation::EdgeCaseStatus(format!(
                "secondary reports kick-off at {actual}, more than 48 hours late (POSTPONED)"
            )));
        }
    }

    if let Some(reason) = void_candidate {
        let agrees = match reason {
            // Not started past the grace period counts as postponed.
            VoidReason::Postponed => matches!(
                second.status,
                MatchStatus::Postponed | MatchStatus::NotStarted
            ),
            VoidReason::Cancelled => second.status == MatchStatus::Cancelled,
            VoidReason::Awarded => second.status == MatchStatus::Awarded,
            _ => false,
        };
        return if agrees {
            Decision::Void { reason }
        } else {
            escalate(Escalation::SourcesDisagree(format!(
                "primary {} (void {}), secondary {}",
                first.provider_status,
                reason.name(),
                second.provider_status
            )))
        };
    }

    if !second.status.is_finished() || second.regulation.is_none() {
        return escalate(Escalation::SecondaryMissing(format!(
            "secondary status {} with no final regulation score",
            second.provider_status
        )));
    }
    if second.regulation != first.regulation {
        return escalate(Escalation::SourcesDisagree(format!(
            "primary {} {:?}, secondary {} {:?}",
            first.provider_status, first.regulation, second.provider_status, second.regulation
        )));
    }
    let score = first.regulation.expect("checked above");
    match rule.outcome(score, p) {
        Some(index) => Decision::Outcome { index },
        None => escalate(Escalation::EdgeCaseStatus(
            "the parameters allow no outcome".into(),
        )),
    }
}
