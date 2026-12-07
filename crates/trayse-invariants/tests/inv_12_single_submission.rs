//! INV-12. Duplicate or invalid resolution submissions are rejected.
//!
//! §27: a registration accepts exactly one `post_outcome`. Invalid
//! submissions change nothing.
//!
//! **Same-slot race.** LiteSVM executes transactions one at a time, as the
//! runtime does for two transactions that write the same account (the
//! record is writable in both, so the scheduler serialises them inside the
//! block). The race is modelled as two transactions signed by two different
//! resolvers against the same blockhash, both built before either is sent,
//! with the clock not advanced between them: the same slot. Exactly one
//! succeeds; the other fails with `InvalidState`.
//!
//! The same rule covers `resolve_with_pyth` (Phase 2.2): it posts into the
//! same single submission slot.

use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use trayse_invariants::fixtures;
use trayse_invariants::flows::{record_in_state, Env, RecordRef, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::TxAssert;
use trayse_invariants::ix::{r, res_ix};
use trayse_invariants::pyth::{PriceUpdate, Verification, RECEIVER_ID};
use trayse_resolution::{self as res, ResolutionError as R};

fn football(e: &mut Env) -> RecordRef {
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    rec
}

// ---------------------------------------------------------------- Accept

/// Accept: a second submission is rejected, and changes nothing.
#[test]
#[ignore = "phase 2.1"]
fn accept_second_submission_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = football(&mut e);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(0),
    )
    .expect_ok("first submission");
    let after_first = e.h.data(&rec.record);
    let r = e.h.record(&rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert_eq!(r.posted_outcome, 0);

    e.h.warp(60);
    for args in [rec.outcome(0), rec.outcome(1), rec.void(1)] {
        e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), args)
            .expect_res(R::InvalidState, "second submission");
    }
    // Another active resolver is rejected the same way.
    let second = e.h.funded();
    e.h.add_resolver(&second.pubkey())
        .expect_ok("add a second resolver");
    e.h.post_outcome(
        &second,
        &rec.record,
        &rec.template.address(),
        rec.outcome(1),
    )
    .expect_res(R::InvalidState, "second submission by another resolver");
    assert_eq!(
        e.h.data(&rec.record),
        after_first,
        "rejected submissions changed the record"
    );
}

/// Accept: two submissions racing in the same slot: exactly one succeeds.
#[test]
#[ignore = "phase 2.1"]
fn accept_same_slot_race_exactly_one_succeeds() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = football(&mut e);
    let a = e.resolver.insecure_clone();
    let b = e.h.funded();
    e.h.add_resolver(&b.pubkey())
        .expect_ok("add a second resolver");
    e.h.svm.expire_blockhash();

    let slot = e.h.slot();
    let ix_a = res_ix(
        r::post_outcome(a.pubkey(), rec.record, rec.template.address()),
        res::instruction::PostOutcome {
            _args: rec.outcome(0),
        },
    );
    let ix_b = res_ix(
        r::post_outcome(b.pubkey(), rec.record, rec.template.address()),
        res::instruction::PostOutcome {
            _args: rec.outcome(1),
        },
    );
    let tx_a = e.h.build_tx(&[ix_a], &[&a]);
    let tx_b = e.h.build_tx(&[ix_b], &[&b]);
    assert_eq!(
        tx_a.message.recent_blockhash, tx_b.message.recent_blockhash,
        "same block"
    );

    let first = e.h.send_tx(tx_a);
    let second = e.h.send_tx(tx_b);
    assert_eq!(e.h.slot(), slot, "both landed in the same slot");
    first.expect_ok("first of the race");
    second.expect_res(R::InvalidState, "second of the race");
    let r = e.h.record(&rec.record);
    assert_eq!(r.posted_outcome, 0);
    assert_eq!(r.posted_by, a.pubkey());
}

// ---------------------------------------------------------------- Negative

/// Negative: missing (all-zero) evidence hash.
#[test]
#[ignore = "phase 2.1"]
fn negative_missing_evidence_hash_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = football(&mut e);
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    for args in [rec.outcome(0), rec.void(1)] {
        let args = res::PostOutcomeArgs {
            evidence_hash: [0; 32],
            ..args
        };
        e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), args)
            .expect_res(R::ZeroHash, "zero evidence hash");
    }
    assert_eq!(e.h.data(&rec.record), before);
}

/// Negative: void with a reason code the template does not allow (0, one
/// past the template's count, and a protocol-reserved code). The template's
/// last reason is accepted.
#[test]
#[ignore = "phase 2.1"]
fn negative_void_reason_not_allowed_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = football(&mut e);
    let resolver = e.resolver.insecure_clone();
    let count = rec.template.void_reason_count as u16;
    let before = e.h.data(&rec.record);
    for reason in [
        res::VOID_REASON_NONE,
        count + 1,
        res::VOID_REASON_EXPIRED,
        res::VOID_REASON_RULING_TIMEOUT,
        res::VOID_REASON_ARBITER,
        u16::MAX,
    ] {
        e.h.post_outcome(
            &resolver,
            &rec.record,
            &rec.template.address(),
            rec.void(reason),
        )
        .expect_res(R::VoidReasonNotAllowed, &format!("void reason {reason:#x}"));
    }
    assert_eq!(e.h.data(&rec.record), before);
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.void(count),
    )
    .expect_ok("the template's last void reason");
    let r = e.h.record(&rec.record);
    assert!(r.posted_void);
    assert_eq!(r.posted_void_reason, count);
}

/// Negative: submission on a Cancelled record and on a Final record.
#[test]
#[ignore = "phase 2.1"]
fn negative_submission_on_cancelled_or_final_record_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let resolver = e.resolver.insecure_clone();
    for state in [res::ResolutionState::Cancelled, res::ResolutionState::Final] {
        let rec = football(&mut e);
        let now = e.h.now();
        e.h.update_record(&rec.record, |r| {
            if state == res::ResolutionState::Cancelled {
                r.state = state;
            } else {
                record_in_state(r, state, now);
            }
        });
        let before = e.h.data(&rec.record);
        e.h.post_outcome(
            &resolver,
            &rec.record,
            &rec.template.address(),
            rec.outcome(1),
        )
        .expect_res(R::InvalidState, &format!("post on {state:?}"));
        assert_eq!(e.h.data(&rec.record), before);
    }
}

// ---------------------------------------------------------------- resolve_with_pyth (Phase 2.2)

struct PythCase {
    e: Env,
    rec: RecordRef,
}

fn pyth_case() -> PythCase {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.real_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    e.h.set_time(rec.earliest_resolution + 60);
    PythCase { e, rec }
}

impl PythCase {
    /// The valid update: the first at or after expiry, price = strike.
    fn valid(&self) -> PriceUpdate {
        PriceUpdate::first_at_or_after(
            self.rec.price.feed_id,
            self.rec.price.strike_price,
            self.rec.price.strike_expo,
            self.rec.earliest_resolution,
        )
    }

    fn submit(&mut self, update: &PriceUpdate, owner: Pubkey) -> trayse_invariants::TxResult {
        let pu = self.e.h.write_price_update(update, owner);
        let anyone = self.e.anyone.insecure_clone();
        let t = self.rec.template.address();
        self.e
            .h
            .resolve_with_pyth(&anyone, &self.rec.record, &t, &pu)
    }

    fn rejects(&mut self, update: &PriceUpdate, owner: Pubkey, err: R, what: &str) {
        let before = self.e.h.data(&self.rec.record);
        self.submit(update, owner).expect_res(err, what);
        assert_eq!(
            self.e.h.data(&self.rec.record),
            before,
            "{what}: record changed"
        );
    }
}

/// A valid update is accepted once (price = strike: "Yes" under `gte`); a
/// second update, or a later `post_outcome`, is rejected.
#[test]
#[ignore = "phase 2.2"]
fn pyth_valid_update_accepted_once() {
    let mut c = pyth_case();
    let valid = c.valid();
    c.submit(&valid, RECEIVER_ID).expect_ok("valid update");
    let r = c.e.h.record(&c.rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert_eq!(
        r.posted_outcome, 0,
        "price equal to strike resolves gte to Yes"
    );
    assert!(!r.posted_void);
    let after = c.e.h.data(&c.rec.record);

    c.e.h.warp(1);
    c.rejects(
        &valid,
        RECEIVER_ID,
        R::InvalidState,
        "second pyth submission",
    );
    let resolver = c.e.resolver.insecure_clone();
    let t = c.rec.template.address();
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.outcome(1))
        .expect_res(R::InvalidState, "post_outcome after pyth");
    assert_eq!(c.e.h.data(&c.rec.record), after);
}

/// Invalid updates change nothing: wrong feed, partial verification,
/// published before expiry, not the first update at or after expiry, and an
/// account not owned by the Pyth receiver.
///
/// **Assumption:** "not the first update" (`prev_publish_time >= expiry`)
/// fails with `InvalidPriceUpdate`; the interface names no dedicated code.
#[test]
#[ignore = "phase 2.2"]
fn pyth_invalid_updates_rejected() {
    let mut c = pyth_case();
    let valid = c.valid();
    let expiry = c.rec.earliest_resolution;

    let wrong_feed = PriceUpdate {
        feed_id: fixtures::unlisted_feed(),
        ..valid
    };
    c.rejects(&wrong_feed, RECEIVER_ID, R::PriceFeedMismatch, "wrong feed");
    let other_listed = PriceUpdate {
        feed_id: c.rec.template.feeds[1],
        ..valid
    };
    c.rejects(
        &other_listed,
        RECEIVER_ID,
        R::PriceFeedMismatch,
        "another allowlisted feed",
    );

    let partial = PriceUpdate {
        verification: Verification::Partial { num_signatures: 5 },
        ..valid
    };
    c.rejects(
        &partial,
        RECEIVER_ID,
        R::InvalidPriceUpdate,
        "partially verified",
    );

    let early = PriceUpdate {
        publish_time: expiry - 1,
        prev_publish_time: expiry - 2,
        ..valid
    };
    c.rejects(
        &early,
        RECEIVER_ID,
        R::PriceUpdateTooEarly,
        "published before expiry",
    );

    let not_first = PriceUpdate {
        publish_time: expiry + 10,
        prev_publish_time: expiry,
        ..valid
    };
    c.rejects(
        &not_first,
        RECEIVER_ID,
        R::InvalidPriceUpdate,
        "not the first update at or after expiry",
    );

    c.rejects(
        &valid,
        Pubkey::new_unique(),
        R::InvalidPriceUpdate,
        "not owned by the Pyth receiver",
    );

    c.submit(&valid, RECEIVER_ID)
        .expect_ok("the valid update still resolves");
}
