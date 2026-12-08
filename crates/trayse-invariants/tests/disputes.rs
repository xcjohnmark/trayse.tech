//! Phase 3.1: disputes, arbiter review, rulings, bond settlement and the
//! ruling timeout (spec §13.5, Flows 16 and 17, R20).
//!
//! Every test runs the real programs. The market is the test-only
//! three-outcome manual template (two template void reasons), resolved by
//! the environment's resolver posting outcome 0.

use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::fixtures;
use trayse_invariants::flows::{Env, MarketRef, MarketSpec, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::pda;
use trayse_markets as mkt;
use trayse_resolution::{self as res, ResolutionError as R};

/// A funded three-outcome market with a 30 USDC holder on each of outcomes
/// 0 and 2, and outcome 0 posted by the resolver. Returns the market and
/// the holders `(keypair, token account)` for outcomes 0 and 2.
fn posted_market(
    e: &mut Env,
) -> (
    MarketRef,
    (Keypair, anchor_lang::prelude::Pubkey),
    (Keypair, anchor_lang::prelude::Pubkey),
) {
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::multi_public(e.h.now() + WEEK, 3),
        Some(100 * USDC),
    );
    let (t0, ta0) = e.trader(1_000 * USDC);
    e.h.buy(&t0, &ta0, &mr, 0, 30 * USDC, 0).expect_ok("buy 0");
    let (t2, ta2) = e.trader(1_000 * USDC);
    e.h.buy(&t2, &ta2, &mr, 2, 30 * USDC, 0).expect_ok("buy 2");
    e.h.set_time(mr.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(0))
        .expect_ok("post outcome 0");
    (mr, (t0, ta0), (t2, ta2))
}

/// A disputer wallet holding exactly one bond.
fn disputer(e: &mut Env) -> (Keypair, anchor_lang::prelude::Pubkey, u64) {
    let bond = fixtures::protocol_params(&e.h).dispute_bond_amount;
    let d = e.h.funded();
    let dta = e.h.token_account(&d.pubkey(), bond);
    (d, dta, bond)
}

/// Flow 16 steps 3–5: the first dispute moves the bond into the vault and
/// the record to Disputed, which blocks `finalize`; a second disputer joins
/// the same case; the same disputer cannot file twice; after the window a
/// dispute is rejected.
#[test]
fn dispute_holds_bond_blocks_finalize_and_joins_one_case() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    let (d1, dta1, bond) = disputer(&mut e);
    let vault = pda::bond_vault();
    let before = e.h.balance(&vault);

    e.h.dispute(&d1, &mr.record, &dta1, 1)
        .expect_ok("first dispute");
    let r = e.h.record(&mr.record);
    assert_eq!(r.state, res::ResolutionState::Disputed);
    assert_eq!(r.dispute_count, 1);
    assert_eq!(r.disputed_at, e.h.now());
    assert_eq!(e.h.balance(&dta1), 0, "bond taken from the disputer");
    assert_eq!(e.h.balance(&vault), before + bond, "bond held in the vault");
    let d: res::Dispute = e.h.get(&pda::dispute(&mr.record, &d1.pubkey()));
    assert_eq!(d.bond_amount, bond);
    assert_eq!(d.state, res::DisputeState::Open);

    let (d2, dta2, _) = disputer(&mut e);
    e.h.warp(60);
    e.h.dispute(&d2, &mr.record, &dta2, 2)
        .expect_ok("second disputer joins");
    let r2 = e.h.record(&mr.record);
    assert_eq!(r2.dispute_count, 2);
    assert_eq!(
        r2.disputed_at, r.disputed_at,
        "one case: the opening time stays"
    );

    let more = e.h.token_account(&d1.pubkey(), bond);
    assert!(
        e.h.dispute(&d1, &mr.record, &more, 3).is_err(),
        "one dispute per disputer per record"
    );

    let anyone = e.anyone.insecure_clone();
    e.h.set_time(r.dispute_deadline + 1);
    e.h.finalize(&anyone, &mr.record)
        .expect_res(R::InvalidState, "finalize is blocked while disputed");
    let (d3, dta3, _) = disputer(&mut e);
    e.h.dispute(&d3, &mr.record, &dta3, 4)
        .expect_res(R::DisputeWindowClosed, "dispute after the window");
    assert_eq!(e.h.balance(&dta3), bond, "rejected dispute moves nothing");
}

/// The window includes its deadline second (as `finalize` excludes it).
#[test]
fn dispute_accepted_at_the_deadline_second() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    let deadline = e.h.record(&mr.record).dispute_deadline;
    let (d, dta, _) = disputer(&mut e);
    e.h.set_time(deadline);
    e.h.dispute(&d, &mr.record, &dta, 1)
        .expect_ok("dispute at the deadline");
}

/// Disputes need a posted outcome: Registered and Final records reject them.
#[test]
fn dispute_rejected_before_posting_and_after_final() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::multi_public(e.h.now() + WEEK, 3),
        Some(100 * USDC),
    );
    let (d, dta, bond) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1)
        .expect_res(R::InvalidState, "dispute on a Registered record");

    e.h.set_time(mr.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(1))
        .expect_ok("post");
    let deadline = e.h.record(&mr.record).dispute_deadline;
    e.h.set_time(deadline + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.finalize(&anyone, &mr.record).expect_ok("finalize");
    e.h.dispute(&d, &mr.record, &dta, 2)
        .expect_res(R::InvalidState, "dispute on a Final record");
    assert_eq!(e.h.balance(&dta), bond);
}

/// Confirm: the posted outcome stands and every bond is forfeited to the
/// treasury; a bond settles once; holders of the posted outcome redeem.
#[test]
fn confirm_keeps_outcome_and_forfeits_every_bond() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, (t0, ta0), _) = posted_market(&mut e);
    let (d1, dta1, bond) = disputer(&mut e);
    let (d2, dta2, _) = disputer(&mut e);
    e.h.dispute(&d1, &mr.record, &dta1, 1)
        .expect_ok("dispute 1");
    e.h.dispute(&d2, &mr.record, &dta2, 2)
        .expect_ok("dispute 2");
    let anyone = e.anyone.insecure_clone();
    e.h.settle_bond(&anyone, &mr.record, &d1.pubkey(), &dta1)
        .expect_res(
            R::InvalidState,
            "bond settles only once the record is Final",
        );

    e.h.rule_dispute(&mr.record, &mr.template.address(), res::RulingArg::Confirm)
        .expect_ok("confirm");
    let r = e.h.record(&mr.record);
    assert_eq!(r.state, res::ResolutionState::Final);
    assert_eq!(r.ruling, res::RulingKind::Confirm);
    assert_eq!((r.outcome, r.void), (0, false));
    assert_ne!(r.ruling_reasons_hash, [0u8; 32]);

    let treasury = e.h.treasury;
    let t_before = e.h.balance(&treasury);
    e.h.settle_bond(&anyone, &mr.record, &d1.pubkey(), &dta1)
        .expect_ok("forfeit 1");
    e.h.settle_bond(&anyone, &mr.record, &d2.pubkey(), &dta2)
        .expect_ok("forfeit 2");
    assert_eq!(e.h.balance(&treasury) - t_before, 2 * bond);
    assert_eq!(e.h.balance(&dta1), 0);
    assert_eq!(e.h.balance(&pda::bond_vault()), 0);
    let d: res::Dispute = e.h.get(&pda::dispute(&mr.record, &d1.pubkey()));
    assert_eq!(d.state, res::DisputeState::BondForfeited);
    e.h.warp(1);
    e.h.settle_bond(&anyone, &mr.record, &d1.pubkey(), &dta1)
        .expect_res(R::BondAlreadySettled, "second settlement");

    e.h.settle_market(&anyone, &mr).expect_ok("settle");
    let shares = e.h.position(&mr, &t0.pubkey()).unwrap().shares[0];
    let start = e.h.balance(&ta0);
    e.h.redeem(&t0, &ta0, &mr)
        .expect_ok("redeem the confirmed outcome");
    assert_eq!(e.h.balance(&ta0) - start, shares);
}

/// Correct: the ruled outcome replaces the posted one, the bond is
/// returned, and the market pays the corrected outcome's holders.
#[test]
fn correct_replaces_outcome_returns_bond_and_pays_corrected_holders() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, (t0, ta0), (t2, ta2)) = posted_market(&mut e);
    let (d, dta, bond) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");
    let tpl = mr.template.address();
    e.h.rule_dispute(&mr.record, &tpl, res::RulingArg::Correct { index: 0 })
        .expect_res(R::InvalidRuling, "a correction must change the outcome");
    e.h.rule_dispute(&mr.record, &tpl, res::RulingArg::Correct { index: 3 })
        .expect_res(R::InvalidRuling, "outcome index out of range");
    e.h.rule_dispute(&mr.record, &tpl, res::RulingArg::Correct { index: 2 })
        .expect_ok("correct to outcome 2");
    let r = e.h.record(&mr.record);
    assert_eq!(r.ruling, res::RulingKind::Correct);
    assert_eq!((r.outcome, r.void), (2, false));
    assert_eq!(r.posted_outcome, 0, "the posted result stays on record");

    let anyone = e.anyone.insecure_clone();
    e.h.settle_bond(&anyone, &mr.record, &d.pubkey(), &dta)
        .expect_ok("return bond");
    assert_eq!(e.h.balance(&dta), bond);

    e.h.settle_market(&anyone, &mr).expect_ok("settle");
    assert_eq!(e.h.market(&mr).winning_outcome, 2);
    let shares = e.h.position(&mr, &t2.pubkey()).unwrap().shares[2];
    let start = e.h.balance(&ta2);
    e.h.redeem(&t2, &ta2, &mr)
        .expect_ok("corrected holder redeems");
    assert_eq!(e.h.balance(&ta2) - start, shares);
    let start0 = e.h.balance(&ta0);
    let _ = e.h.redeem(&t0, &ta0, &mr);
    assert_eq!(
        e.h.balance(&ta0),
        start0,
        "the posted outcome now pays nothing"
    );
}

/// Void: a template reason or the arbiter's reserved reason; any other code
/// is rejected. The bond is returned and holders claim refunds.
#[test]
fn void_ruling_returns_bond_and_holders_claim_refunds() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, (t0, ta0), _) = posted_market(&mut e);
    let (d, dta, bond) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");
    let tpl = mr.template.address();
    for bad in [0u16, 3, res::VOID_REASON_EXPIRED] {
        e.h.rule_dispute(&mr.record, &tpl, res::RulingArg::Void { reason: bad })
            .expect_res(R::VoidReasonNotAllowed, &format!("void reason {bad}"));
    }
    e.h.rule_dispute(
        &mr.record,
        &tpl,
        res::RulingArg::Void {
            reason: res::VOID_REASON_ARBITER,
        },
    )
    .expect_ok("arbiter void");
    let r = e.h.record(&mr.record);
    assert_eq!(r.ruling, res::RulingKind::Void);
    assert!(r.void);
    assert_eq!(r.void_reason, res::VOID_REASON_ARBITER);

    let anyone = e.anyone.insecure_clone();
    e.h.settle_bond(&anyone, &mr.record, &d.pubkey(), &dta)
        .expect_ok("return bond");
    assert_eq!(e.h.balance(&dta), bond);
    e.h.settle_market(&anyone, &mr).expect_ok("settle as void");
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::SettledVoided);
    let start = e.h.balance(&ta0);
    e.h.claim_refund(&t0, &ta0, &mr).expect_ok("refund");
    assert_eq!(e.h.balance(&ta0) - start, 30 * USDC);
}

/// A template void reason is accepted too.
#[test]
fn void_ruling_accepts_a_template_reason() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    let (d, dta, _) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");
    e.h.rule_dispute(
        &mr.record,
        &mr.template.address(),
        res::RulingArg::Void { reason: 2 },
    )
    .expect_ok("template reason 2");
    assert_eq!(e.h.record(&mr.record).void_reason, 2);
}

/// The arbiter rules up to and including the last second of the maximum
/// ruling period, which starts when the dispute window ends [Proposed];
/// after it, only `expire` can finalise (as a void), and a ruling is
/// rejected. There is one ruling: a second is rejected.
#[test]
fn ruling_period_bounds_the_arbiter() {
    let mut e = Env::real_or_panic(harness!());
    let max = fixtures::protocol_params(&e.h).max_ruling_period;
    let tpl;
    let (late, on_time);
    {
        let (mr, _, _) = posted_market(&mut e);
        let (d, dta, _) = disputer(&mut e);
        e.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");
        late = mr;
        tpl = late.template.address();
    }
    let r = e.h.record(&late.record);
    e.h.set_time(r.dispute_deadline + max + 1);
    e.h.rule_dispute(&late.record, &tpl, res::RulingArg::Confirm)
        .expect_res(R::RulingPeriodElapsed, "ruling after the period");
    let anyone = e.anyone.insecure_clone();
    e.h.expire(&anyone, &late.record)
        .expect_ok("expire after the period");
    assert_eq!(e.h.record(&late.record).ruling, res::RulingKind::None);

    let mut e2 = Env::real_or_panic(harness!());
    {
        let (mr, _, _) = posted_market(&mut e2);
        let (d, dta, _) = disputer(&mut e2);
        e2.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");
        on_time = mr;
    }
    let r = e2.h.record(&on_time.record);
    let anyone2 = e2.anyone.insecure_clone();
    e2.h.set_time(r.dispute_deadline + max);
    e2.h.expire(&anyone2, &on_time.record).expect_res(
        R::RulingPeriodNotElapsed,
        "expire at the last ruling second",
    );
    e2.h.rule_dispute(
        &on_time.record,
        &on_time.template.address(),
        res::RulingArg::Confirm,
    )
    .expect_ok("ruling at the last second");
    e2.h.warp(1);
    e2.h.rule_dispute(
        &on_time.record,
        &on_time.template.address(),
        res::RulingArg::Confirm,
    )
    .expect_res(R::InvalidState, "a second ruling");
    e2.h.expire(&anyone2, &on_time.record)
        .expect_res(R::InvalidState, "expire after a ruling");
}

/// Arbiter-initiated review: no bond, the record becomes Disputed and
/// finalisation is blocked; once per record; within the window only. A
/// Confirm with no bonded disputes moves no funds.
#[test]
fn open_review_without_bond() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    let vault = pda::bond_vault();
    let before = e.h.balance(&vault);
    e.h.open_review(&mr.record).expect_ok("open review");
    let r = e.h.record(&mr.record);
    assert_eq!(r.state, res::ResolutionState::Disputed);
    assert!(r.arbiter_review);
    assert_eq!(r.dispute_count, 0);
    assert_eq!(e.h.balance(&vault), before);
    e.h.warp(1);
    e.h.open_review(&mr.record)
        .expect_res(R::ReviewAlreadyOpen, "second review");

    let (d, dta, _) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1)
        .expect_ok("a bonded dispute joins the review");
    assert_eq!(e.h.record(&mr.record).dispute_count, 1);

    let anyone = e.anyone.insecure_clone();
    e.h.set_time(r.dispute_deadline + 1);
    e.h.finalize(&anyone, &mr.record)
        .expect_res(R::InvalidState, "finalize blocked by the review");
    e.h.rule_dispute(&mr.record, &mr.template.address(), res::RulingArg::Confirm)
        .expect_ok("confirm");
}

/// A review cannot be opened after the window, nor before an outcome is
/// posted.
#[test]
fn open_review_needs_an_open_window() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.pubkey();
    let mr = e.seed_market(
        &creator,
        &MarketSpec::multi_public(e.h.now() + WEEK, 3),
        Some(100 * USDC),
    );
    e.h.open_review(&mr.record)
        .expect_res(R::InvalidState, "review of a Registered record");
    e.h.set_time(mr.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(&resolver, &mr.record, &mr.template.address(), mr.outcome(1))
        .expect_ok("post");
    let deadline = e.h.record(&mr.record).dispute_deadline;
    e.h.set_time(deadline + 1);
    e.h.open_review(&mr.record)
        .expect_res(R::DisputeWindowClosed, "review after the window");
}

/// The arbiter needs a Disputed record: a ruling on a posted, undisputed
/// record is rejected.
#[test]
fn ruling_requires_a_dispute() {
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    e.h.rule_dispute(&mr.record, &mr.template.address(), res::RulingArg::Confirm)
        .expect_res(R::InvalidState, "ruling without a dispute");
}

/// Only the arbiter reviews and rules; a bond's destination cannot be
/// redirected: returning it to another wallet's token account is rejected.
#[test]
fn only_arbiter_rules_and_bonds_go_where_the_program_decides() {
    use trayse_invariants::ix::{r, res_ix};
    let mut e = Env::real_or_panic(harness!());
    let (mr, _, _) = posted_market(&mut e);
    let (d, dta, _) = disputer(&mut e);
    e.h.dispute(&d, &mr.record, &dta, 1).expect_ok("dispute");

    let impostor = e.h.funded();
    let ix = res_ix(
        r::rule_dispute(impostor.pubkey(), mr.record, mr.template.address()),
        res::instruction::RuleDispute {
            _args: res::RuleDisputeArgs {
                ruling: res::RulingArg::Void {
                    reason: res::VOID_REASON_ARBITER,
                },
                reasons_hash: [7u8; 32],
            },
        },
    );
    e.h.send(&[ix], &[&impostor])
        .expect_res(R::NotArbiter, "a non-arbiter rules");
    let ix = res_ix(
        r::open_review(impostor.pubkey(), mr.record),
        res::instruction::OpenReview {},
    );
    e.h.send(&[ix], &[&impostor])
        .expect_res(R::NotArbiter, "a non-arbiter opens a review");

    e.h.rule_dispute(
        &mr.record,
        &mr.template.address(),
        res::RulingArg::Correct { index: 1 },
    )
    .expect_ok("correct");
    let thief = e.h.funded();
    let thief_ta = e.h.token_account(&thief.pubkey(), 0);
    e.h.settle_bond(&thief, &mr.record, &d.pubkey(), &thief_ta)
        .expect_res(R::InvalidTokenOwner, "bond sent to someone else");
    assert_eq!(e.h.balance(&thief_ta), 0);
}
