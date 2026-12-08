//! Phase 3.4.2: the football modules replayed against real matches and the
//! templates' edge cases.
//!
//! Each `real_*` report holds the facts extracted from a real read made on
//! 8 Dec 2026 (status, regulation score, teams, times), not the provider's
//! response body. On the free plans a counterpart at the other provider is
//! not always available (football-data.org serves only the current season;
//! API-Football serves current fixtures only within a day of today), so
//! where one is missing it is built with [`counterpart`] and marked
//! "synthetic". Abandoned, awarded and cancelled matches were not found in
//! any range the free plans serve; those cases are synthetic on both sides.

use trayse_resolver::modules::football::{
    evaluate, rule_for, Btts1, FootballRule, MatchResultFt1, Reads, TotalGoalsOu1,
    CONFIRMATION_DELAY_SECS, GRACE_SECS,
};
use trayse_resolver::modules::{Decision, Escalation, FootballParams, VoidReason};
use trayse_resolver::providers::ProviderError;
use trayse_resolver::report::{MatchReport, MatchStatus, Score};

const H: i64 = 3_600;

#[allow(clippy::too_many_arguments)]
fn report(
    provider: &str,
    id: &str,
    status: MatchStatus,
    provider_status: &str,
    kickoff: i64,
    actual: Option<i64>,
    home: &str,
    away: &str,
    reg: Option<(u16, u16)>,
) -> MatchReport {
    MatchReport {
        provider: provider.into(),
        fixture_id: id.into(),
        request: String::new(),
        read_at: 0,
        response_sha256: "00".repeat(32),
        status,
        provider_status: provider_status.into(),
        provider_kickoff: Some(kickoff),
        actual_kickoff: actual,
        home_team: home.into(),
        away_team: away.into(),
        competition: String::new(),
        regulation: reg.map(|(home, away)| Score { home, away }),
    }
}

/// A synthetic counterpart at the other provider with the same facts.
fn counterpart(
    r: &MatchReport,
    id: &str,
    status: MatchStatus,
    provider_status: &str,
) -> MatchReport {
    MatchReport {
        provider: "synthetic".into(),
        fixture_id: id.into(),
        status,
        provider_status: provider_status.into(),
        ..r.clone()
    }
}

fn params(primary: &MatchReport, secondary_id: &str, kickoff: i64) -> FootballParams {
    FootballParams {
        fixture_id: primary.fixture_id.clone(),
        secondary_fixture_id: secondary_id.into(),
        home_team: primary.home_team.clone(),
        away_team: primary.away_team.clone(),
        competition: primary.competition.clone(),
        scheduled_kickoff_utc: kickoff,
        resolve_deadline: kickoff + 7 * 24 * H,
        line_halves: None,
    }
}

fn at(mut r: MatchReport, t: i64) -> MatchReport {
    r.read_at = t;
    r
}

/// The full procedure with every read made: first read at `t`, the
/// confirmation read after the delay, then the secondary.
fn run(
    rule: &dyn FootballRule,
    p: &FootballParams,
    first: &MatchReport,
    second: &MatchReport,
    t: i64,
) -> Decision {
    let t2 = t + CONFIRMATION_DELAY_SECS;
    let reads = Reads {
        first: Ok(at(first.clone(), t)),
        confirm: Some(Ok(at(first.clone(), t2))),
        secondary: Some(Ok(at(second.clone(), t2))),
    };
    evaluate(rule, p, &reads, t2)
}

fn outcome(i: u8) -> Decision {
    Decision::Outcome { index: i }
}

fn is_escalation(d: &Decision) -> bool {
    matches!(d, Decision::Escalate { .. })
}

// ------------------------------------------------------------- real matches

/// Real: football-data.org 564855, Real Sociedad 0-4 Real Madrid,
/// 2 Dec 2026, FINISHED/REGULAR. Secondary: synthetic.
#[test]
fn real_regulation_finish() {
    let k = 1_796_234_400;
    let fd = report(
        "football-data.org",
        "564855",
        MatchStatus::Finished,
        "FINISHED",
        k,
        None,
        "Real Sociedad de Fútbol",
        "Real Madrid CF",
        Some((0, 4)),
    );
    let mut af = counterpart(&fd, "af-1", MatchStatus::Finished, "FT");
    af.home_team = "Real Sociedad".into();
    af.away_team = "Real Madrid".into();
    af.actual_kickoff = Some(k);
    let p = params(&fd, "af-1", k);
    let t = k + 110 * 60;
    assert_eq!(
        run(&MatchResultFt1, &p, &fd, &af, t),
        outcome(2),
        "away win"
    );
    assert_eq!(run(&Btts1, &p, &fd, &af, t), outcome(1), "BTTS No");
    let ou = |halves| FootballParams {
        line_halves: Some(halves),
        ..p.clone()
    };
    assert_eq!(
        run(&TotalGoalsOu1, &ou(7), &fd, &af, t),
        outcome(0),
        "4 > 3.5"
    );
    assert_eq!(
        run(&TotalGoalsOu1, &ou(9), &fd, &af, t),
        outcome(1),
        "4 < 4.5"
    );
}

/// Real: API-Football 866846, Linfield v The New Saints, 13 Jul 2022, AET:
/// fulltime 1-0, extratime 1-0 (goals 2-0). Primary: synthetic, shaped as
/// football-data.org documents a longer match (regularTime 1-0).
#[test]
fn real_extra_time_counts_regulation_only() {
    let k = 1_657_737_900;
    let af = report(
        "API-Football",
        "866846",
        MatchStatus::FinishedAfterExtraTime,
        "AET",
        k,
        Some(k),
        "Linfield",
        "The New Saints",
        Some((1, 0)),
    );
    let fd = counterpart(&af, "fd-1", MatchStatus::FinishedAfterExtraTime, "FINISHED");
    let p = params(&fd, "866846", k);
    let t = k + 3 * H;
    assert_eq!(
        run(&MatchResultFt1, &p, &fd, &af, t),
        outcome(0),
        "home win on 1-0"
    );
    assert_eq!(run(&Btts1, &p, &fd, &af, t), outcome(1));
    let ou = FootballParams {
        line_halves: Some(3),
        ..p
    };
    assert_eq!(
        run(&TotalGoalsOu1, &ou, &fd, &af, t),
        outcome(1),
        "1 goal in regulation < 1.5; the extra-time goal does not count"
    );
}

/// Real: API-Football 979139, the 2022 World Cup final, PEN: fulltime 2-2,
/// extratime 1-1, penalty 4-2. Primary: synthetic (regularTime 2-2).
#[test]
fn real_penalties_count_regulation_only() {
    let k = 1_671_375_600;
    let af = report(
        "API-Football",
        "979139",
        MatchStatus::FinishedAfterPenalties,
        "PEN",
        k,
        Some(k),
        "Argentina",
        "France",
        Some((2, 2)),
    );
    let fd = counterpart(&af, "fd-2", MatchStatus::FinishedAfterPenalties, "FINISHED");
    let p = params(&fd, "979139", k);
    let t = k + 4 * H;
    assert_eq!(
        run(&MatchResultFt1, &p, &fd, &af, t),
        outcome(1),
        "draw: the shoot-out does not count"
    );
    assert_eq!(run(&Btts1, &p, &fd, &af, t), outcome(0));
}

/// Real: API-Football 866842, Rīgas FS v HJK Helsinki, 12 Jul 2022, PEN,
/// with `score.fulltime` 2-1: a shoot-out after a 2-1 regulation score is
/// impossible in a single match (it is the second leg of a tie). A primary
/// reporting 1-1 must not be outvoted: the sources disagree and a reviewer
/// decides.
#[test]
fn real_provider_inconsistency_escalates() {
    let k = 1_657_639_800;
    let af = report(
        "API-Football",
        "866842",
        MatchStatus::FinishedAfterPenalties,
        "PEN",
        k,
        Some(k),
        "Rīgas FS",
        "HJK Helsinki",
        Some((2, 1)),
    );
    let mut fd = counterpart(&af, "fd-3", MatchStatus::FinishedAfterPenalties, "FINISHED");
    fd.regulation = Some(Score { home: 1, away: 1 });
    let p = params(&fd, "866842", k);
    let d = run(&MatchResultFt1, &p, &fd, &af, k + 4 * H);
    assert!(
        matches!(
            d,
            Decision::Escalate {
                why: Escalation::SourcesDisagree(_)
            }
        ),
        "{d:?}"
    );
}

/// Real: football-data.org 558810, ADO Den Haag v SBV Excelsior,
/// POSTPONED, its `utcDate` rewritten to 2026-12-06T00:00Z. The scheduled
/// kick-off is taken from the registration, never the provider. Secondary:
/// synthetic PST (as API-Football reported for 1585857, Mardin 1969 v
/// Sarıyer, 7 Dec 2026).
#[test]
fn real_postponed_waits_48h_then_voids() {
    let scheduled = 1_796_400_000; // registered kick-off
    let fd = report(
        "football-data.org",
        "558810",
        MatchStatus::Postponed,
        "POSTPONED",
        1_796_515_200,
        None,
        "ADO Den Haag",
        "SBV Excelsior",
        None,
    );
    let af = counterpart(&fd, "af-pst", MatchStatus::Postponed, "PST");
    let p = params(&fd, "af-pst", scheduled);
    let within = Reads {
        first: Ok(at(fd.clone(), scheduled + 3 * H)),
        confirm: None,
        secondary: None,
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &within, scheduled + 3 * H),
        Decision::Wait { until: Some(u), .. } if u == scheduled + GRACE_SECS + 1
    ));
    let t = scheduled + GRACE_SECS + 60;
    let d = run(&MatchResultFt1, &p, &fd, &af, t);
    assert_eq!(
        d,
        Decision::Void {
            reason: VoidReason::Postponed
        }
    );
    assert_eq!(VoidReason::Postponed.code(), 1);
}

// ------------------------------------------------------------- edge cases

fn finished(k: i64) -> (MatchReport, MatchReport, FootballParams) {
    let fd = report(
        "football-data.org",
        "1",
        MatchStatus::Finished,
        "FINISHED",
        k,
        None,
        "Villarreal CF",
        "Sabah FK",
        Some((3, 1)),
    );
    let mut af = counterpart(&fd, "2", MatchStatus::Finished, "FT");
    af.home_team = "Villarreal".into();
    af.away_team = "Sabah FA".into();
    af.actual_kickoff = Some(k);
    let p = params(&fd, "2", k);
    (fd, af, p)
}

#[test]
fn delayed_kickoff_within_48h_resolves() {
    let k = 1_796_751_900;
    let (fd, mut af, p) = finished(k);
    af.actual_kickoff = Some(k + 40 * H);
    assert_eq!(run(&MatchResultFt1, &p, &fd, &af, k + 44 * H), outcome(0));
}

#[test]
fn early_start_and_late_start_escalate() {
    let k = 1_796_751_900;
    let (fd, mut af, p) = finished(k);
    af.actual_kickoff = Some(k - 15 * 60);
    assert!(
        is_escalation(&run(&MatchResultFt1, &p, &fd, &af, k + 3 * H)),
        "early start"
    );
    af.actual_kickoff = Some(k + 49 * H);
    assert!(
        is_escalation(&run(&MatchResultFt1, &p, &fd, &af, k + 52 * H)),
        "played after the grace period"
    );
}

#[test]
fn abandoned_and_suspended_escalate() {
    let k = 1_796_751_900;
    let (mut fd, _, p) = finished(k);
    for (s, ps) in [
        (MatchStatus::Abandoned, "ABD"),
        (MatchStatus::Suspended, "SUSPENDED"),
        (MatchStatus::Unknown, "NEW"),
    ] {
        fd.status = s;
        fd.provider_status = ps.into();
        let reads = Reads {
            first: Ok(at(fd.clone(), k + 3 * H)),
            confirm: None,
            secondary: None,
        };
        assert!(
            matches!(
                evaluate(&MatchResultFt1, &p, &reads, k + 3 * H),
                Decision::Escalate {
                    why: Escalation::EdgeCaseStatus(_)
                }
            ),
            "{ps}"
        );
    }
}

#[test]
fn awarded_and_cancelled_void_only_when_both_agree() {
    let k = 1_796_751_900;
    let (mut fd, af, p) = finished(k);
    fd.regulation = None;
    fd.status = MatchStatus::Awarded;
    let aw = counterpart(&af, "2", MatchStatus::Awarded, "AWD");
    assert_eq!(
        run(&MatchResultFt1, &p, &fd, &aw, k + 3 * H),
        Decision::Void {
            reason: VoidReason::Awarded
        }
    );
    fd.status = MatchStatus::Cancelled;
    let cn = counterpart(&af, "2", MatchStatus::Cancelled, "CANC");
    assert_eq!(
        run(&MatchResultFt1, &p, &fd, &cn, k + 49 * H),
        Decision::Void {
            reason: VoidReason::Cancelled
        }
    );
    // One source only: escalate, never void.
    let d = run(&MatchResultFt1, &p, &fd, &af, k + 49 * H);
    assert!(
        matches!(
            d,
            Decision::Escalate {
                why: Escalation::SourcesDisagree(_)
            }
        ),
        "{d:?}"
    );
}

#[test]
fn reads_that_change_or_disagree_escalate() {
    let k = 1_796_751_900;
    let (fd, af, p) = finished(k);
    let t = k + 3 * H;
    let mut later = at(fd.clone(), t + CONFIRMATION_DELAY_SECS);
    later.regulation = Some(Score { home: 3, away: 2 });
    let reads = Reads {
        first: Ok(at(fd.clone(), t)),
        confirm: Some(Ok(later)),
        secondary: Some(Ok(af.clone())),
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &reads, t + CONFIRMATION_DELAY_SECS),
        Decision::Escalate {
            why: Escalation::PrimaryReadsDiffer(_)
        }
    ));
    let mut other = af.clone();
    other.regulation = Some(Score { home: 2, away: 1 });
    assert!(matches!(
        run(&MatchResultFt1, &p, &fd, &other, t),
        Decision::Escalate {
            why: Escalation::SourcesDisagree(_)
        }
    ));
    let missing = Reads {
        first: Ok(at(fd.clone(), t)),
        confirm: Some(Ok(at(fd.clone(), t + CONFIRMATION_DELAY_SECS))),
        secondary: Some(Err(ProviderError::NotFound)),
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &missing, t + CONFIRMATION_DELAY_SECS),
        Decision::Escalate {
            why: Escalation::SecondaryMissing(_)
        }
    ));
    let live = counterpart(&af, "2", MatchStatus::Live, "2H");
    assert!(matches!(
        run(&MatchResultFt1, &p, &fd, &live, t),
        Decision::Escalate {
            why: Escalation::SecondaryMissing(_)
        }
    ));
}

#[test]
fn confirmation_delay_is_enforced() {
    let k = 1_796_751_900;
    let (fd, af, p) = finished(k);
    let t = k + 110 * 60;
    let only_first = Reads {
        first: Ok(at(fd.clone(), t)),
        confirm: None,
        secondary: None,
    };
    assert_eq!(
        evaluate(&MatchResultFt1, &p, &only_first, t),
        Decision::Wait {
            until: Some(t + CONFIRMATION_DELAY_SECS),
            why: "confirmation delay".into()
        }
    );
    let early = Reads {
        first: Ok(at(fd.clone(), t)),
        confirm: Some(Ok(at(fd.clone(), t + 60))),
        secondary: Some(Ok(af)),
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &early, t + 60),
        Decision::Wait { .. }
    ));
}

#[test]
fn wrong_fixture_escalates() {
    let k = 1_796_751_900;
    let (fd, af, p) = finished(k);
    let mut other = af.clone();
    other.away_team = "Feyenoord".into();
    assert!(matches!(
        run(&MatchResultFt1, &p, &fd, &other, k + 3 * H),
        Decision::Escalate {
            why: Escalation::FixtureMismatch(_)
        }
    ));
    let wrong_id = counterpart(&af, "999", MatchStatus::Finished, "FT");
    assert!(matches!(
        run(&MatchResultFt1, &p, &fd, &wrong_id, k + 3 * H),
        Decision::Escalate {
            why: Escalation::FixtureMismatch(_)
        }
    ));
}

#[test]
fn unavailable_and_unfinished_wait_then_escalate_near_the_deadline() {
    let k = 1_796_751_900;
    let (fd, _, p) = finished(k);
    let down = Reads {
        first: Err(ProviderError::Unavailable("HTTP 503".into())),
        confirm: None,
        secondary: None,
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &down, k + 3 * H),
        Decision::Wait { .. }
    ));
    let late = p.resolve_deadline - 24 * H;
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &down, late),
        Decision::Escalate {
            why: Escalation::PrimaryUnavailable(_)
        }
    ));
    let mut live = fd.clone();
    live.status = MatchStatus::Live;
    live.regulation = None;
    let reads = Reads {
        first: Ok(at(live, late)),
        confirm: None,
        secondary: None,
    };
    assert!(matches!(
        evaluate(&MatchResultFt1, &p, &reads, late),
        Decision::Escalate {
            why: Escalation::StatusNotFinalByDeadline
        }
    ));
}

#[test]
fn modules_are_pinned_by_version() {
    assert_eq!(
        rule_for("football.match_result.ft", 1).map(|m| m.id()),
        Some("football.match_result.ft@1")
    );
    assert_eq!(
        rule_for("football.btts", 1).map(|m| m.id()),
        Some("football.btts@1")
    );
    assert_eq!(
        rule_for("football.total_goals.ou", 1).map(|m| m.id()),
        Some("football.total_goals.ou@1")
    );
    assert!(
        rule_for("football.match_result.ft", 2).is_none(),
        "no 'latest' fallback"
    );
    let hashes: serde_json::Value =
        serde_json::from_str(include_str!("../../../templates/hashes.json")).unwrap();
    for m in [&MatchResultFt1 as &dyn FootballRule, &Btts1, &TotalGoalsOu1] {
        assert_eq!(
            hashes["templates"][m.id()].as_str(),
            Some(m.spec_sha256()),
            "{}",
            m.id()
        );
    }
}

#[test]
fn total_goals_needs_a_valid_line() {
    let k = 1_796_751_900;
    let (fd, af, p) = finished(k);
    for bad in [None, Some(4), Some(15)] {
        let q = FootballParams {
            line_halves: bad,
            ..p.clone()
        };
        assert!(
            is_escalation(&run(&TotalGoalsOu1, &q, &fd, &af, k + 3 * H)),
            "{bad:?}"
        );
    }
}
