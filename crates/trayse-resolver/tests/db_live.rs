//! Phase 3.4.6 against the real database (needs DATABASE_URL; ignored by
//! default): an escalated job enters the queue, a reviewer decision is
//! recorded once, read back, and refused a second time. The test rows are
//! deleted afterwards.
//!
//!   cargo test -p trayse-resolver --test db_live -- --ignored

use serde_json::json;
use trayse_resolver::db::Db;
use trayse_resolver::evidence::{ManualDecision, PostedResult};
use trayse_resolver::job::{Job, JobState};
use trayse_resolver::modules::{Decision, Escalation, FootballParams};

#[test]
#[ignore = "needs DATABASE_URL"]
fn escalation_queue_and_reviewer_decision() {
    let db = Db::new(&trayse_resolver::config::require("DATABASE_URL").unwrap()).unwrap();
    let id = format!("test-{}", std::process::id());
    let cleanup = |db: &Db| {
        for t in ["reviewer_decisions", "evidence_bundles", "resolution_jobs"] {
            db.query(
                &format!("delete from {t} where resolution = $1"),
                vec![json!(id)],
            )
            .unwrap();
        }
    };
    cleanup(&db);

    let mut job = Job::new(
        "market".into(),
        id.clone(),
        "football.match_result.ft".into(),
        1,
        FootballParams {
            fixture_id: "1".into(),
            secondary_fixture_id: "2".into(),
            home_team: "A".into(),
            away_team: "B".into(),
            competition: "C".into(),
            scheduled_kickoff_utc: 0,
            resolve_deadline: 1,
            line_halves: None,
        },
        0,
    );
    // Waiting: not in the reviewer queue; a decision is refused.
    db.save_job(&job, "test").unwrap();
    let decision = ManualDecision {
        reviewer: "tester".into(),
        decided_at: 1_796_700_000,
        result: PostedResult::Void { reason: 2 },
        reasoning: "abandoned at 60 minutes per the competition's statement".into(),
        documents: vec!["https://example.org/statement".into()],
    };
    assert!(db.decide(&id, &decision).is_err());
    assert!(!db
        .escalations()
        .unwrap()
        .iter()
        .any(|r| r["resolution"] == id.as_str()));

    // Escalated: queued with its reason; one decision accepted.
    job.state = JobState::Decided {
        decision: Decision::Escalate {
            why: Escalation::SourcesDisagree("1-1 v 1-0".into()),
        },
    };
    db.save_job(&job, "test").unwrap();
    let queued = db.escalations().unwrap();
    let row = queued
        .iter()
        .find(|r| r["resolution"] == id.as_str())
        .expect("queued");
    assert_eq!(row["escalation_reason"], "sources_disagree");
    assert!(db.decision(&id).unwrap().is_none());
    db.decide(&id, &decision).unwrap();
    assert_eq!(db.decision(&id).unwrap().unwrap(), decision);
    // A second decision is refused.
    let other = ManualDecision {
        result: PostedResult::Outcome { index: 0 },
        ..decision.clone()
    };
    assert!(db.decide(&id, &other).is_err());
    assert_eq!(db.decision(&id).unwrap().unwrap().result, decision.result);

    // Posted jobs are not overwritten by a stale save.
    db.mark_posted(&id, "00", "sig").unwrap();
    db.save_job(&job, "test").unwrap();
    let status = db
        .query(
            "select status from resolution_jobs where resolution = $1",
            vec![json!(id)],
        )
        .unwrap();
    assert_eq!(status[0]["status"], "posted");

    cleanup(&db);
}
