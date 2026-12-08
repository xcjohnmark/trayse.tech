//! Phase 3.4.3: the job procedure against scripted providers. Each source
//! answers from a queue and stamps the read with the time it was made, so
//! the tests check when reads happen as well as what is decided.

use std::cell::RefCell;
use std::collections::VecDeque;

use trayse_resolver::job::{Job, JobState, RETRY_SECS};
use trayse_resolver::modules::football::CONFIRMATION_DELAY_SECS;
use trayse_resolver::modules::{Decision, Escalation, FootballParams, VoidReason};
use trayse_resolver::providers::{FixtureSource, ProviderError};
use trayse_resolver::report::{MatchReport, MatchStatus, Score};

const K: i64 = 1_796_751_900; // kick-off
const EARLIEST: i64 = K + 110 * 60;
const H: i64 = 3_600;

struct Scripted {
    name: &'static str,
    answers: RefCell<VecDeque<Result<MatchReport, ProviderError>>>,
    reads: RefCell<Vec<(String, i64)>>,
}

impl Scripted {
    fn new(name: &'static str, answers: Vec<Result<MatchReport, ProviderError>>) -> Self {
        Self {
            name,
            answers: RefCell::new(answers.into()),
            reads: RefCell::new(Vec::new()),
        }
    }
    fn times(&self) -> Vec<i64> {
        self.reads.borrow().iter().map(|r| r.1).collect()
    }
}

impl FixtureSource for Scripted {
    fn provider(&self) -> &'static str {
        self.name
    }
    fn read(&self, fixture_id: &str, now: i64) -> Result<MatchReport, ProviderError> {
        self.reads.borrow_mut().push((fixture_id.into(), now));
        let mut a = self
            .answers
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| panic!("{}: unexpected read at {now}", self.name));
        if let Ok(r) = &mut a {
            r.read_at = now;
        }
        a
    }
}

fn report(id: &str, status: MatchStatus, reg: Option<(u16, u16)>) -> MatchReport {
    MatchReport {
        provider: "scripted".into(),
        fixture_id: id.into(),
        request: String::new(),
        read_at: 0,
        response_sha256: "00".repeat(32),
        status,
        provider_status: format!("{status:?}"),
        provider_kickoff: Some(K),
        actual_kickoff: None,
        home_team: "Villarreal CF".into(),
        away_team: "Sabah FK".into(),
        competition: "UEFA Champions League".into(),
        regulation: reg.map(|(home, away)| Score { home, away }),
    }
}

fn fd(status: MatchStatus, reg: Option<(u16, u16)>) -> Result<MatchReport, ProviderError> {
    Ok(report("575413", status, reg))
}
fn af(status: MatchStatus, reg: Option<(u16, u16)>) -> Result<MatchReport, ProviderError> {
    let mut r = report("1635749", status, reg);
    r.actual_kickoff = Some(K);
    Ok(r)
}

fn job(template: &str) -> Job {
    Job::new(
        "market".into(),
        "resolution".into(),
        template.into(),
        1,
        FootballParams {
            fixture_id: "575413".into(),
            secondary_fixture_id: "1635749".into(),
            home_team: "Villarreal CF".into(),
            away_team: "Sabah FK".into(),
            competition: "UEFA Champions League".into(),
            scheduled_kickoff_utc: K,
            resolve_deadline: K + 7 * 24 * H,
            line_halves: None,
        },
        EARLIEST,
    )
}

use MatchStatus::*;

#[test]
fn happy_path_reads_at_the_right_times_and_posts() {
    let p = Scripted::new(
        "fd",
        vec![fd(Finished, Some((2, 1))), fd(Finished, Some((2, 1)))],
    );
    let s = Scripted::new("af", vec![af(Finished, Some((2, 1)))]);
    let mut j = job("football.match_result.ft");

    // Before the earliest resolution time: no read, due at that time.
    j.tick(&p, &s, EARLIEST - 60);
    assert_eq!(j.due(), Some(EARLIEST));
    assert!(p.times().is_empty());

    // First read, then the confirmation delay.
    j.tick(&p, &s, EARLIEST);
    assert_eq!(j.due(), Some(EARLIEST + CONFIRMATION_DELAY_SECS));
    // Ticking early does not read again.
    j.tick(&p, &s, EARLIEST + 60);
    assert_eq!(p.times(), [EARLIEST]);

    // Confirmation and secondary in one tick, then the outcome.
    let t = EARLIEST + CONFIRMATION_DELAY_SECS;
    j.tick(&p, &s, t);
    assert_eq!(p.times(), [EARLIEST, t]);
    assert_eq!(s.times(), [t]);
    assert_eq!(s.reads.borrow()[0].0, "1635749");
    assert_eq!(j.decision(), Some(&Decision::Outcome { index: 0 }));
    assert_eq!(j.attempts, 3);

    // A decided job makes no further reads.
    j.tick(&p, &s, t + H);
    assert_eq!(p.times().len(), 2);
}

#[test]
fn unfinished_match_retries_from_a_fresh_first_read() {
    let p = Scripted::new(
        "fd",
        vec![
            fd(Live, None),
            fd(Finished, Some((0, 0))),
            fd(Finished, Some((0, 0))),
        ],
    );
    let s = Scripted::new("af", vec![af(Finished, Some((0, 0)))]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    assert_eq!(j.due(), Some(EARLIEST + RETRY_SECS));
    assert!(j.first.is_none(), "an unfinished read is not kept");

    let t1 = EARLIEST + RETRY_SECS;
    j.tick(&p, &s, t1);
    assert_eq!(j.due(), Some(t1 + CONFIRMATION_DELAY_SECS));
    j.tick(&p, &s, t1 + CONFIRMATION_DELAY_SECS);
    assert_eq!(j.decision(), Some(&Decision::Outcome { index: 1 }));
}

#[test]
fn failed_confirmation_read_retries_only_that_read() {
    let p = Scripted::new(
        "fd",
        vec![
            fd(Finished, Some((1, 3))),
            Err(ProviderError::Unavailable("503".into())),
            fd(Finished, Some((1, 3))),
        ],
    );
    let s = Scripted::new("af", vec![af(Finished, Some((1, 3)))]);
    let mut j = job("football.btts");
    j.tick(&p, &s, EARLIEST);
    let t = EARLIEST + CONFIRMATION_DELAY_SECS;
    j.tick(&p, &s, t);
    assert_eq!(j.due(), Some(t + RETRY_SECS));
    assert!(j.first.is_some(), "the first read is kept");
    j.tick(&p, &s, t + RETRY_SECS);
    assert_eq!(p.times(), [EARLIEST, t, t + RETRY_SECS]);
    assert_eq!(j.decision(), Some(&Decision::Outcome { index: 0 }));
}

#[test]
fn failed_first_read_retries_then_escalates_near_the_deadline() {
    let down = || Err(ProviderError::Unavailable("timeout".into()));
    let p = Scripted::new("fd", vec![down(), down()]);
    let s = Scripted::new("af", vec![]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    assert_eq!(j.due(), Some(EARLIEST + RETRY_SECS));
    // Inside the last 24 hours before the deadline it goes to a reviewer.
    j.tick(&p, &s, K + 6 * 24 * H);
    assert!(matches!(
        j.decision(),
        Some(Decision::Escalate {
            why: Escalation::PrimaryUnavailable(_)
        })
    ));
}

#[test]
fn sources_disagree_escalates() {
    let p = Scripted::new(
        "fd",
        vec![fd(Finished, Some((2, 2))), fd(Finished, Some((2, 2)))],
    );
    let s = Scripted::new("af", vec![af(Finished, Some((2, 1)))]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    j.tick(&p, &s, EARLIEST + CONFIRMATION_DELAY_SECS);
    assert!(matches!(
        j.decision(),
        Some(Decision::Escalate {
            why: Escalation::SourcesDisagree(_)
        })
    ));
}

#[test]
fn postponed_waits_out_the_grace_period_then_voids() {
    let p = Scripted::new(
        "fd",
        vec![
            fd(Postponed, None),
            fd(Postponed, None),
            fd(Postponed, None),
        ],
    );
    let s = Scripted::new("af", vec![af(Postponed, None)]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    let grace_end = K + 48 * H;
    assert_eq!(j.due(), Some(grace_end + 1));
    assert!(
        j.first.is_none(),
        "reads inside the grace period are not kept"
    );

    j.tick(&p, &s, grace_end + 1);
    let t = grace_end + 1 + CONFIRMATION_DELAY_SECS;
    assert_eq!(j.due(), Some(t));
    j.tick(&p, &s, t);
    assert_eq!(
        j.decision(),
        Some(&Decision::Void {
            reason: VoidReason::Postponed
        })
    );
}

#[test]
fn unknown_template_version_escalates_without_reading() {
    let p = Scripted::new("fd", vec![]);
    let s = Scripted::new("af", vec![]);
    let mut j = job("football.match_result.ft");
    j.template_version = 2;
    j.tick(&p, &s, EARLIEST);
    assert!(matches!(j.decision(), Some(Decision::Escalate { .. })));
    assert!(p.times().is_empty());
}

#[test]
fn job_survives_a_restart() {
    let p = Scripted::new("fd", vec![fd(Finished, Some((0, 1)))]);
    let s = Scripted::new("af", vec![]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    let saved = serde_json::to_string(&j).unwrap();

    // A new process loads the job and carries on from the confirmation read.
    let mut j: Job = serde_json::from_str(&saved).unwrap();
    let p = Scripted::new("fd", vec![fd(Finished, Some((0, 1)))]);
    let s = Scripted::new("af", vec![af(Finished, Some((0, 1)))]);
    let t = EARLIEST + CONFIRMATION_DELAY_SECS;
    j.tick(&p, &s, t);
    assert_eq!(p.times(), [t]);
    assert_eq!(j.decision(), Some(&Decision::Outcome { index: 2 }));
    assert!(matches!(j.state, JobState::Decided { .. }));
}

// ------------------------------------------------------------- 3.4.4 evidence

use trayse_resolver::evidence::{self, Context, ManualDecision, PostedResult};

fn ctx() -> Context<'static> {
    Context {
        cluster: "devnet",
        spec_sha256: "5ebe38f3ed21bf097204d5128e88430352b33822045e34461065feaa3c0f7538",
        parameters_json: r#"{"parameters":{"fixture_id":"575413"},"template":"football.match_result.ft@1"}"#,
        salt_hex: "07",
        parameter_commitment_hex: "08",
        signer: "9XaV7bKiD1eNNjAbMUmSW5UWc6b6LojbsKfXwdvugQV7",
        created_at: EARLIEST + 3 * H,
    }
}

fn decided(home: u16, away: u16, secondary: (u16, u16)) -> Job {
    let p = Scripted::new(
        "fd",
        vec![
            fd(Finished, Some((home, away))),
            fd(Finished, Some((home, away))),
        ],
    );
    let s = Scripted::new("af", vec![af(Finished, Some(secondary))]);
    let mut j = job("football.match_result.ft");
    j.tick(&p, &s, EARLIEST);
    j.tick(&p, &s, EARLIEST + CONFIRMATION_DELAY_SECS);
    j
}

#[test]
fn evidence_bundle_records_every_read_and_hashes_its_canonical_bytes() {
    let j = decided(3, 1, (3, 1));
    let b = evidence::build(&j, &ctx(), None).unwrap();
    assert_eq!(b["reads"].as_array().unwrap().len(), 3);
    assert_eq!(b["reads"][2]["extracted"]["fixture_id"], "1635749");
    assert_eq!(b["evaluation"]["result"]["kind"], "outcome");
    assert_eq!(b["evaluation"]["result"]["index"], 0);
    assert_eq!(b["parameters"]["template"], "football.match_result.ft@1");
    let (bytes, hash) = evidence::seal(&b).unwrap();
    // The stored bytes are canonical, so their plain SHA-256 is the hash.
    assert_eq!(hash, trayse_commit::sha256(&bytes));
    // Any change to the bundle changes the hash.
    let mut tampered = b.clone();
    tampered["reads"][0]["extracted"]["regulation_score"]["home"] = 2.into();
    assert_ne!(evidence::seal(&tampered).unwrap().1, hash);
}

#[test]
fn escalated_job_needs_a_reviewer_and_automatic_takes_none() {
    let auto = decided(1, 1, (1, 1));
    let m = ManualDecision {
        reviewer: "reviewer".into(),
        decided_at: EARLIEST + 5 * H,
        result: PostedResult::Outcome { index: 1 },
        reasoning: "both sources".into(),
        documents: vec![],
    };
    assert!(evidence::build(&auto, &ctx(), Some(&m)).is_err());

    let esc = decided(1, 1, (1, 0));
    assert!(matches!(esc.decision(), Some(Decision::Escalate { .. })));
    assert!(evidence::build(&esc, &ctx(), None).is_err());
    let b = evidence::build(&esc, &ctx(), Some(&m)).unwrap();
    assert_eq!(b["manual"]["reasoning"], "both sources");
    assert_eq!(b["evaluation"]["module_decision"]["decision"], "escalate");
    let bad_void = ManualDecision {
        result: PostedResult::Void { reason: 9 },
        ..m
    };
    assert!(evidence::build(&esc, &ctx(), Some(&bad_void)).is_err());
}
