//! The job procedure (phase 3.4.3, spec §13.3 steps 1–6, Flow 13).
//!
//! One [`Job`] per registration. [`Job::tick`] is called by the runner
//! whenever the job is due; it makes the reads the procedure needs at that
//! moment, runs the pinned module's [`evaluate`], and returns either the
//! next time it is due or a final [`Decision`]. The job serialises to JSON,
//! so a restarted worker carries on where it stopped.
//!
//! 1. Not due before the record's earliest resolution time.
//! 2. First primary read; it must show a final status.
//! 3. A second primary read after the confirmation delay.
//! 4. The secondary read, by `secondary_fixture_id`.
//! 5. Agreement: the module's outcome or void.
//! 6. Any difference, missing source or edge case: escalation.
//!
//! **[Proposed]** retry choices the specification leaves open:
//! - A match not yet finished, or a failed first read, discards every read
//!   and retries after [`RETRY_SECS`]; the confirmation delay restarts from
//!   the next first read that shows a final status.
//! - A failed confirmation read retries only that read.
//! - During a 48-hour grace period the reads are discarded and the job is
//!   due again when the grace period ends.

use serde::{Deserialize, Serialize};

use crate::modules::football::{evaluate, rule_for, Reads, CONFIRMATION_DELAY_SECS};
use crate::modules::{Decision, Escalation, FootballParams};
use crate::providers::{FixtureSource, ProviderError};
use crate::report::MatchReport;

/// **[Proposed]** Wait between attempts while a match is unfinished or a
/// provider fails.
pub const RETRY_SECS: i64 = 15 * 60;

/// Where a job stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum JobState {
    /// Due again at `due`.
    Waiting { due: i64, why: String },
    /// The module reached a decision (outcome, void or escalation).
    Decided { decision: Decision },
}

/// One registration's resolution job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    /// The Markets market address (the record's `market_ref`).
    pub market: String,
    /// The Resolution record address.
    pub resolution: String,
    pub template_id: String,
    pub template_version: u16,
    pub params: FootballParams,
    pub earliest_resolution: i64,
    pub first: Option<Result<MatchReport, ProviderError>>,
    pub confirm: Option<Result<MatchReport, ProviderError>>,
    pub secondary: Option<Result<MatchReport, ProviderError>>,
    /// Reads made in all, retries included.
    pub attempts: u32,
    pub state: JobState,
}

impl Job {
    /// A new job, due at the earliest resolution time.
    pub fn new(
        market: String,
        resolution: String,
        template_id: String,
        template_version: u16,
        params: FootballParams,
        earliest_resolution: i64,
    ) -> Self {
        Self {
            market,
            resolution,
            template_id,
            template_version,
            params,
            earliest_resolution,
            first: None,
            confirm: None,
            secondary: None,
            attempts: 0,
            state: JobState::Waiting {
                due: earliest_resolution,
                why: "earliest resolution time".into(),
            },
        }
    }

    /// When the job next needs a tick, or `None` once decided.
    pub fn due(&self) -> Option<i64> {
        match &self.state {
            JobState::Waiting { due, .. } => Some(*due),
            JobState::Decided { .. } => None,
        }
    }

    /// The decision, once there is one.
    pub fn decision(&self) -> Option<&Decision> {
        match &self.state {
            JobState::Decided { decision } => Some(decision),
            JobState::Waiting { .. } => None,
        }
    }

    fn reads(&self) -> Option<Reads> {
        Some(Reads {
            first: self.first.clone()?,
            confirm: self.confirm.clone(),
            secondary: self.secondary.clone(),
        })
    }

    fn reset(&mut self) {
        self.first = None;
        self.confirm = None;
        self.secondary = None;
    }

    fn wait(&mut self, due: i64, why: impl Into<String>) -> &JobState {
        self.state = JobState::Waiting {
            due,
            why: why.into(),
        };
        &self.state
    }

    /// Advances the job at time `now`, reading from the sources as needed.
    /// A decided job is left as it is.
    pub fn tick(
        &mut self,
        primary: &dyn FixtureSource,
        secondary: &dyn FixtureSource,
        now: i64,
    ) -> &JobState {
        if matches!(self.state, JobState::Decided { .. }) {
            return &self.state;
        }
        // Never "latest": no module for this version means a reviewer.
        let Some(rule) = rule_for(&self.template_id, self.template_version) else {
            self.state = JobState::Decided {
                decision: Decision::Escalate {
                    why: Escalation::EdgeCaseStatus(format!(
                        "no resolver module for {}@{}",
                        self.template_id, self.template_version
                    )),
                },
            };
            return &self.state;
        };
        if now < self.earliest_resolution {
            let due = self.earliest_resolution;
            return self.wait(due, "earliest resolution time");
        }
        if self.first.is_none() {
            self.attempts += 1;
            self.first = Some(primary.read(&self.params.fixture_id, now));
        }
        // At most three reads per tick: first, confirmation, secondary.
        loop {
            let reads = self.reads().expect("first read made above");
            let decision = evaluate(rule, &self.params, &reads, now);
            let Decision::Wait { until, why } = decision else {
                self.state = JobState::Decided { decision };
                return &self.state;
            };
            let first_ok = matches!(&self.first, Some(Ok(_)));
            let confirm_at = match &self.first {
                Some(Ok(r)) => r.read_at + CONFIRMATION_DELAY_SECS,
                _ => i64::MAX,
            };
            match (&self.confirm, &self.secondary) {
                // Confirmation delay: read again once it has passed.
                (None, _) if first_ok && until == Some(confirm_at) => {
                    if now < confirm_at {
                        return self.wait(confirm_at, why);
                    }
                    self.attempts += 1;
                    self.confirm = Some(primary.read(&self.params.fixture_id, now));
                }
                // A confirmation read made too early (clock skew): redo it.
                (Some(Ok(c)), _) if c.read_at < confirm_at => {
                    self.confirm = None;
                }
                (Some(Err(_)), _) => {
                    self.confirm = None;
                    return self.wait(now + RETRY_SECS, why);
                }
                (Some(Ok(_)), None) => {
                    self.attempts += 1;
                    self.secondary = Some(secondary.read(&self.params.secondary_fixture_id, now));
                }
                // Not finished, a failed first read, or a grace period:
                // start again from a fresh first read.
                _ => {
                    self.reset();
                    let due = until.unwrap_or(now + RETRY_SECS).max(now + 1);
                    return self.wait(due, why);
                }
            }
        }
    }
}
