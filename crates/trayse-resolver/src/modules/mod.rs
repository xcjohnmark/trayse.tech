//! Resolver modules (phase 3.4.2): one per template version, chosen by the
//! registration's template id and version, never "latest" (INV-10). Each
//! module also pins the specification hash it was written for; the worker
//! refuses a template account whose `spec_hash` differs.

pub mod football;

use serde::{Deserialize, Serialize};

use crate::report::MatchStatus;

/// A template void reason. Codes are the template's own: `1..=7` in the
/// order `invalidation.reasons` lists them, the same in all three football
/// templates (`docs/protocol/accounts.md`, "Void reason codes").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VoidReason {
    Postponed,
    Abandoned,
    Cancelled,
    Awarded,
    EarlyStart,
    SourceUnavailable,
    FixtureMisidentified,
}

impl VoidReason {
    /// The on-chain `u16` code.
    pub fn code(self) -> u16 {
        match self {
            Self::Postponed => 1,
            Self::Abandoned => 2,
            Self::Cancelled => 3,
            Self::Awarded => 4,
            Self::EarlyStart => 5,
            Self::SourceUnavailable => 6,
            Self::FixtureMisidentified => 7,
        }
    }

    /// The code as the specification spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Postponed => "POSTPONED",
            Self::Abandoned => "ABANDONED",
            Self::Cancelled => "CANCELLED",
            Self::Awarded => "AWARDED",
            Self::EarlyStart => "EARLY_START",
            Self::SourceUnavailable => "SOURCE_UNAVAILABLE",
            Self::FixtureMisidentified => "FIXTURE_MISIDENTIFIED",
        }
    }
}

/// Why a job goes to a human reviewer (`resolver_behaviour.escalate_when`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "detail")]
pub enum Escalation {
    SourcesDisagree(String),
    SecondaryMissing(String),
    PrimaryUnavailable(String),
    PrimaryReadsDiffer(String),
    /// A status the template sends to a reviewer (abandoned, suspended,
    /// unknown), or a void condition only one source shows.
    EdgeCaseStatus(String),
    /// No final status by the resolve deadline minus 24 hours.
    StatusNotFinalByDeadline,
    /// The provider names different teams than the registration.
    FixtureMismatch(String),
}

/// What a module concludes from the reads it was given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "decision")]
pub enum Decision {
    /// Post this outcome index.
    Outcome { index: u8 },
    /// Post a void with this reason.
    Void { reason: VoidReason },
    /// Hand to a human reviewer.
    Escalate { why: Escalation },
    /// Not decidable yet (not finished, or a 48-hour grace period running).
    Wait { until: Option<i64>, why: String },
}

/// The registered market parameters a football module needs (the
/// template's `question.parameters`, plus the record's resolve deadline).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FootballParams {
    pub fixture_id: String,
    pub secondary_fixture_id: String,
    pub home_team: String,
    pub away_team: String,
    pub competition: String,
    pub scheduled_kickoff_utc: i64,
    pub resolve_deadline: i64,
    /// Total-goals line in half goals (2.5 → 5); other templates: `None`.
    pub line_halves: Option<u8>,
}

/// Status class used to compare sources: equal classes agree.
pub fn status_class(s: MatchStatus) -> &'static str {
    match s {
        MatchStatus::Finished
        | MatchStatus::FinishedAfterExtraTime
        | MatchStatus::FinishedAfterPenalties => "finished",
        MatchStatus::NotStarted => "not_started",
        MatchStatus::Live => "live",
        MatchStatus::Postponed => "postponed",
        MatchStatus::Cancelled => "cancelled",
        MatchStatus::Abandoned => "abandoned",
        MatchStatus::Suspended => "suspended",
        MatchStatus::Awarded => "awarded",
        MatchStatus::Unknown => "unknown",
    }
}
