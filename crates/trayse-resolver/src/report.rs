//! The provider-neutral view of one read of one match (spec §13.3 step 2,
//! §14.3). Each provider adapter maps its response to a [`MatchReport`];
//! resolver modules only ever see reports.

use serde::{Deserialize, Serialize};

/// Match status, normalised across providers. The template edge cases
/// (`football.*@1`, `edge_cases`) are written against these values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    /// Not started (scheduled, timed, to be decided).
    NotStarted,
    /// In play, at half-time, in extra time or in a shoot-out.
    Live,
    /// Finished after regulation time.
    Finished,
    /// Finished after extra time.
    FinishedAfterExtraTime,
    /// Finished after a penalty shoot-out.
    FinishedAfterPenalties,
    Postponed,
    Cancelled,
    /// Abandoned before the end of regulation time.
    Abandoned,
    /// Suspended or interrupted; may resume.
    Suspended,
    /// Result awarded (walkover, forfeit, technical loss).
    Awarded,
    /// A status the adapter does not recognise. Always escalated.
    Unknown,
}

impl MatchStatus {
    /// A status the template accepts as a final result
    /// (`collection_and_verification.procedure`: finished, after extra time
    /// or after penalties).
    pub fn is_finished(self) -> bool {
        matches!(
            self,
            Self::Finished | Self::FinishedAfterExtraTime | Self::FinishedAfterPenalties
        )
    }
}

/// Goals at the end of regulation time (90 minutes plus stoppage time).
/// Extra time and shoot-outs are never included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub home: u16,
    pub away: u16,
}

/// One read of one fixture at one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchReport {
    /// `football-data.org` or `API-Football`.
    pub provider: String,
    pub fixture_id: String,
    /// The request made, without credentials.
    pub request: String,
    /// When the read was made, Unix seconds UTC.
    pub read_at: i64,
    /// SHA-256 of the raw response body, hex. The body itself is not kept:
    /// the providers' licences for republishing are unverified (§13.4).
    pub response_sha256: String,
    pub status: MatchStatus,
    /// The provider's own status value, as received.
    pub provider_status: String,
    /// The provider's current kick-off time. It can move on a reschedule:
    /// football-data.org rewrote a postponed match to midnight. Modules use
    /// the registered `scheduled_kickoff_utc`, never this, for the rule.
    pub provider_kickoff: Option<i64>,
    /// When the first half actually started, if the provider reports it
    /// (API-Football `fixture.periods.first`; football-data.org has none).
    pub actual_kickoff: Option<i64>,
    pub home_team: String,
    pub away_team: String,
    pub competition: String,
    /// Regulation-time score; `None` until the provider reports one.
    pub regulation: Option<Score>,
}
