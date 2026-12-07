//! Phase 2.2: trustless settlement of on-chain-verified price templates
//! (`resolve_with_pyth`) and their void fallback.
//!
//! INV-12 (`inv_12_single_submission.rs`) covers the single-submission rule
//! and the rejected update kinds. This file covers the rest of task 2.2.2
//! (outcome derivation for both price rules, exact comparison across
//! exponents, the price window, the clock window, the second receiver,
//! the evidence hash and the events) and task 2.2.3 (the void path when no
//! valid update exists).
//!
//! The **[Proposed]** choices tested here are listed in
//! `docs/protocol/accounts.md` (Phase 2.2 implementation notes).

use anchor_lang::prelude::Pubkey;
use anchor_lang::{AnchorDeserialize, Discriminator};
use litesvm::types::TransactionMetadata;
use trayse_invariants::fixtures::{self, TemplateFixture};
use trayse_invariants::flows::{Env, RecordRef, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::TxAssert;
use trayse_invariants::pyth::{PriceUpdate, RECEIVER_ID, RECEIVER_PRO_COMPATIBLE};
use trayse_resolution::{self as res, ResolutionError as R};

const WINDOW: i64 = res::pyth::PYTH_PRICE_WINDOW_SECS;

fn event<E: AnchorDeserialize + Discriminator>(meta: &TransactionMetadata) -> E {
    let tag = anchor_lang::event::EVENT_IX_TAG_LE;
    for inner in meta.inner_instructions.iter().flatten() {
        let data = &inner.instruction.data;
        if data.starts_with(tag) && data[tag.len()..].starts_with(E::DISCRIMINATOR) {
            let mut body = &data[tag.len() + E::DISCRIMINATOR.len()..];
            return E::deserialize(&mut body).expect("event decodes");
        }
    }
    panic!("event not emitted; logs:\n{}", meta.logs.join("\n"));
}

struct Case {
    e: Env,
    rec: RecordRef,
}

fn case(template: TemplateFixture) -> Case {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.real_record(&template, Pubkey::new_unique(), cutoff);
    e.h.set_time(rec.earliest_resolution + 60);
    Case { e, rec }
}

impl Case {
    fn expiry(&self) -> i64 {
        self.rec.earliest_resolution
    }

    /// The first update at or after expiry for the record's feed, at `price`
    /// in exponent `expo`.
    fn update(&self, price: i64, expo: i32) -> PriceUpdate {
        PriceUpdate::first_at_or_after(self.rec.price.feed_id, price, expo, self.expiry())
    }

    fn submit_as(&mut self, u: &PriceUpdate, owner: Pubkey) -> trayse_invariants::TxResult {
        let pu = self.e.h.write_price_update(u, owner);
        let anyone = self.e.anyone.insecure_clone();
        let t = self.rec.template.address();
        self.e
            .h
            .resolve_with_pyth(&anyone, &self.rec.record, &t, &pu)
    }

    fn submit(&mut self, u: &PriceUpdate) -> trayse_invariants::TxResult {
        self.submit_as(u, RECEIVER_ID)
    }

    fn rejects(&mut self, u: &PriceUpdate, err: R, what: &str) {
        let before = self.e.h.data(&self.rec.record);
        self.submit(u).expect_res(err, what);
        assert_eq!(
            self.e.h.data(&self.rec.record),
            before,
            "{what}: record changed"
        );
    }

    fn outcome_for(template: TemplateFixture, price: i64, expo: i32) -> u8 {
        let mut c = case(template);
        let u = c.update(price, expo);
        c.submit(&u).expect_ok("settle");
        let r = c.e.h.record(&c.rec.record);
        assert_eq!(r.state, res::ResolutionState::OutcomePosted);
        assert!(!r.posted_void);
        r.posted_outcome
    }
}

/// The strike of every crypto fixture record: 100,000 USD at exponent -8.
const STRIKE: i64 = 100_000 * 100_000_000;

/// `gte`: Yes (0) at or above the strike, No (1) below; `lt`: Yes below,
/// No at or above. One base unit either side of the strike decides.
#[test]
fn outcome_follows_the_price_rule() {
    for (price, gte, lt) in [(STRIKE - 1, 1, 0), (STRIKE, 0, 1), (STRIKE + 1, 0, 1)] {
        assert_eq!(
            Case::outcome_for(fixtures::crypto_gte(), price, -8),
            gte,
            "gte at {price}"
        );
        assert_eq!(
            Case::outcome_for(fixtures::crypto_lt(), price, -8),
            lt,
            "lt at {price}"
        );
    }
}

/// The comparison is exact when the update's exponent differs from the
/// strike's (the program cannot know the feed exponent at registration).
#[test]
fn comparison_is_exact_across_exponents() {
    // 100,000.0000 at exponent -4 equals the strike; one base unit (0.0001)
    // below is below it.
    assert_eq!(
        Case::outcome_for(fixtures::crypto_gte(), 1_000_000_000, -4),
        0
    );
    assert_eq!(
        Case::outcome_for(fixtures::crypto_gte(), 999_999_999, -4),
        1
    );
    // Exponent 0: 100,000 equals, 99,999 is below.
    assert_eq!(Case::outcome_for(fixtures::crypto_gte(), 100_000, 0), 0);
    assert_eq!(Case::outcome_for(fixtures::crypto_gte(), 99_999, 0), 1);
    // Exponent -12: 100,000 minus 10^-12.
    assert_eq!(
        Case::outcome_for(fixtures::crypto_gte(), 100_000_000_000_000_000 - 1, -12),
        1
    );
    // Zero and negative prices compare like any other (template edge case).
    assert_eq!(Case::outcome_for(fixtures::crypto_gte(), 0, -8), 1);
    assert_eq!(Case::outcome_for(fixtures::crypto_lt(), -5, -8), 0);
}

/// Stores the result, the default `posted_by`, the template's dispute
/// window, and an evidence hash over the price message; emits
/// `PriceSettled` and `OutcomePosted`. Then the record finalises normally.
#[test]
fn stores_evidence_and_emits_events_then_finalizes() {
    let mut c = case(fixtures::crypto_gte());
    let mut u = c.update(STRIKE + 12_345, -8);
    u.conf = 777;
    u.publish_time = c.expiry() + 2;
    u.prev_publish_time = c.expiry() - 1;
    let now = c.e.h.now();
    let meta = c.submit(&u).expect_ok("settle");
    println!(
        "compute units: resolve_with_pyth = {}",
        meta.compute_units_consumed
    );

    let bytes = u.to_bytes();
    let message: [u8; trayse_commit::PYTH_PRICE_MESSAGE_LEN] = bytes
        [41..41 + res::pyth::PRICE_MESSAGE_LEN]
        .try_into()
        .unwrap();
    // The program and the shared library (used by the browser Verify check)
    // agree on the recipe.
    assert_eq!(
        res::pyth::PYTH_EVIDENCE_TAG,
        trayse_commit::PYTH_PRICE_EVIDENCE_TAG
    );
    let expected_hash = trayse_commit::pyth_price_evidence_hash(&message);
    assert_eq!(
        expected_hash,
        trayse_commit::sha256(&[trayse_commit::PYTH_PRICE_EVIDENCE_TAG, &message[..]].concat())
    );

    let r = c.e.h.record(&c.rec.record);
    assert_eq!(r.posted_outcome, 0);
    assert_eq!(r.posted_void_reason, res::VOID_REASON_NONE);
    assert_eq!(r.evidence_hash, expected_hash);
    assert_eq!(r.posted_by, Pubkey::default());
    assert_eq!(r.posted_at, now);
    assert_eq!(r.dispute_deadline, now + c.rec.template.dispute_window);

    let s: res::PriceSettled = event(&meta);
    assert_eq!(s.resolution, c.rec.record);
    assert_eq!(s.feed_id, c.rec.price.feed_id);
    assert_eq!((s.price, s.conf, s.exponent), (STRIKE + 12_345, 777, -8));
    assert_eq!(
        (s.publish_time, s.prev_publish_time),
        (c.expiry() + 2, c.expiry() - 1)
    );
    assert_eq!((s.strike_price, s.strike_expo), (STRIKE, -8));
    assert_eq!(s.outcome, 0);
    assert_eq!(s.overturned_void_reason, res::VOID_REASON_NONE);
    let p: res::OutcomePosted = event(&meta);
    assert_eq!(p.evidence_hash, expected_hash);
    assert_eq!(p.posted_by, Pubkey::default());

    let anyone = c.e.anyone.insecure_clone();
    c.e.h.set_time(r.dispute_deadline);
    c.e.h
        .finalize(&anyone, &c.rec.record)
        .expect_res(R::DisputeWindowOpen, "finalize inside the window");
    c.e.h.set_time(r.dispute_deadline + 1);
    c.e.h.finalize(&anyone, &c.rec.record).expect_ok("finalize");
    let f = c.e.h.record(&c.rec.record);
    assert_eq!(f.state, res::ResolutionState::Final);
    assert_eq!((f.outcome, f.void), (0, false));
}

/// [Proposed] The update must be published within the price window
/// (`expiry <= publish_time <= expiry + 300 s`), the template's
/// `price_window_seconds`.
#[test]
fn price_window_is_enforced() {
    let mut c = case(fixtures::crypto_gte());
    let mut late = c.update(STRIKE, -8);
    late.publish_time = c.expiry() + WINDOW + 1;
    late.prev_publish_time = c.expiry() - 1;
    c.e.h.set_time(c.expiry() + WINDOW + 60);
    c.rejects(
        &late,
        R::PriceUpdateOutsideWindow,
        "published after the window",
    );
    let mut edge = late;
    edge.publish_time = c.expiry() + WINDOW;
    c.submit(&edge)
        .expect_ok("published at the window's last second");
}

/// The clock must be inside `[earliest_resolution, resolve_deadline]`,
/// like `post_outcome`; after the deadline the record can only expire.
#[test]
fn clock_window_is_enforced() {
    let mut c = case(fixtures::crypto_gte());
    let u = c.update(STRIKE, -8);
    c.e.h.set_time(c.expiry() - 1);
    c.rejects(&u, R::TooEarlyToResolve, "before the expiry");
    c.e.h.set_time(c.rec.resolve_deadline + 1);
    c.rejects(&u, R::ResolveDeadlinePassed, "after the deadline");
    let anyone = c.e.anyone.insecure_clone();
    c.e.h
        .expire(&anyone, &c.rec.record)
        .expect_ok("expire instead");
    let r = c.e.h.record(&c.rec.record);
    assert!(r.void);
    assert_eq!(r.void_reason, res::VOID_REASON_EXPIRED);
    c.rejects(&u, R::InvalidState, "after expiry");
}

/// [Proposed] Both Pyth receivers ("Pyth Core" and "Pyth Core Compatible",
/// same interface per Pyth's contract-address page) are accepted; any other
/// owner, a wrong discriminator or a short account is refused.
#[test]
fn receiver_owner_and_layout_are_checked() {
    let mut c = case(fixtures::crypto_gte());
    let u = c.update(STRIKE, -8);

    // Wrong discriminator and truncated data, owned by the receiver.
    for (what, mut data) in [
        ("bad discriminator", u.to_bytes()),
        ("truncated", u.to_bytes()),
    ] {
        if what == "truncated" {
            data.truncate(100);
        } else {
            data[0] ^= 0xFF;
        }
        let pu = Pubkey::new_unique();
        c.e.h.set_raw(pu, RECEIVER_ID, data);
        let anyone = c.e.anyone.insecure_clone();
        let t = c.rec.template.address();
        let before = c.e.h.data(&c.rec.record);
        c.e.h
            .resolve_with_pyth(&anyone, &c.rec.record, &t, &pu)
            .expect_res(R::InvalidPriceUpdate, what);
        assert_eq!(c.e.h.data(&c.rec.record), before);
    }
    // The program itself, the system program, the Resolution program.
    for owner in [Pubkey::default(), res::ID, anchor_lang::system_program::ID] {
        c.submit_as(&u, owner)
            .expect_res(R::InvalidPriceUpdate, &format!("owner {owner}"));
    }
    c.submit_as(&u, RECEIVER_PRO_COMPATIBLE)
        .expect_ok("the Pyth Core Compatible receiver");
}

/// A record bound to a template that is not on-chain verified cannot be
/// settled from a price update, and the template account must be the
/// record's own.
#[test]
fn only_on_chain_verified_records_of_the_right_template() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let u =
        PriceUpdate::first_at_or_after(fixtures::btc_feed(), STRIKE, -8, rec.earliest_resolution);
    let pu = e.h.write_price_update(&u, RECEIVER_ID);
    let anyone = e.anyone.insecure_clone();
    e.h.resolve_with_pyth(&anyone, &rec.record, &rec.template.address(), &pu)
        .expect_res(R::NotOnChainVerified, "football record");

    let mut c = case(fixtures::crypto_gte());
    let u = c.update(STRIKE, -8);
    let pu = c.e.h.write_price_update(&u, RECEIVER_ID);
    let other = fixtures::crypto_lt().address();
    let anyone = c.e.anyone.insecure_clone();
    c.e.h
        .resolve_with_pyth(&anyone, &c.rec.record, &other, &pu)
        .expect_res(R::TemplateMismatch, "another template's account");
}

// ---------------------------------------------------------------- 2.2.3 fallback

/// [Proposed] If no valid update exists, the template's void path applies:
/// once the price window has closed, a resolver may post a **void** with a
/// template reason (`NO_PRICE_IN_WINDOW` = 1, `FEED_DEPRECATED` = 2), never
/// an outcome. Before the window closes it is too early. The void then
/// follows the normal dispute window to Final.
#[test]
fn resolver_void_after_the_price_window() {
    let mut c = case(fixtures::crypto_gte());
    let resolver = c.e.resolver.insecure_clone();
    let t = c.rec.template.address();
    let window_end = c.expiry() + WINDOW;
    let before = c.e.h.data(&c.rec.record);

    c.e.h.set_time(window_end);
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(1))
        .expect_res(R::TooEarlyToResolve, "void inside the price window");
    c.e.h.set_time(window_end + 1);
    for args in [c.rec.outcome(0), c.rec.outcome(1)] {
        c.e.h
            .post_outcome(&resolver, &c.rec.record, &t, args)
            .expect_res(R::OnChainVerifiedTemplate, "an outcome on tier 0");
    }
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(3))
        .expect_res(R::VoidReasonNotAllowed, "a reason the template lacks");
    c.e.h
        .post_outcome(
            &resolver,
            &c.rec.record,
            &t,
            c.rec.void(res::VOID_REASON_EXPIRED),
        )
        .expect_res(R::VoidReasonNotAllowed, "a protocol reason");
    assert_eq!(c.e.h.data(&c.rec.record), before);

    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(1))
        .expect_ok("NO_PRICE_IN_WINDOW");
    let r = c.e.h.record(&c.rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert!(r.posted_void);
    assert_eq!(r.posted_void_reason, 1);

    // With no update submitted, the void becomes final after its window.
    let anyone = c.e.anyone.insecure_clone();
    c.e.h.set_time(r.dispute_deadline + 1);
    c.e.h
        .finalize(&anyone, &c.rec.record)
        .expect_ok("finalize the void");
    let f = c.e.h.record(&c.rec.record);
    assert!(f.void);
    assert_eq!(f.void_reason, 1);
}

/// [Proposed] A valid update overturns a resolver's void while the void's
/// dispute window is open (the templates' evidence against a
/// `NO_PRICE_IN_WINDOW` void), starting a new dispute window; after the
/// window it is too late. A Pyth outcome itself is never overturned.
#[test]
fn valid_update_overturns_a_resolver_void() {
    let mut c = case(fixtures::crypto_gte());
    let resolver = c.e.resolver.insecure_clone();
    let t = c.rec.template.address();
    c.e.h.set_time(c.expiry() + WINDOW + 1);
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(1))
        .expect_ok("resolver void");
    let voided = c.e.h.record(&c.rec.record);

    // Inside the void's dispute window (its last second included).
    c.e.h.set_time(voided.dispute_deadline);
    let u = c.update(STRIKE - 1, -8);
    let meta = c.submit(&u).expect_ok("overturn the void");
    let r = c.e.h.record(&c.rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert!(!r.posted_void);
    assert_eq!(r.posted_void_reason, res::VOID_REASON_NONE);
    assert_eq!(r.posted_outcome, 1, "below the strike: No");
    assert_eq!(r.posted_by, Pubkey::default());
    assert_eq!(
        r.dispute_deadline,
        voided.dispute_deadline + c.rec.template.dispute_window
    );
    let s: res::PriceSettled = event(&meta);
    assert_eq!(s.overturned_void_reason, 1);

    // The Pyth outcome is final-bound: neither another update nor a resolver
    // can replace it.
    let again = c.update(STRIKE, -8);
    c.rejects(&again, R::InvalidState, "second update");
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(1))
        .expect_res(R::InvalidState, "void over a Pyth outcome");

    // After a void's dispute window, it can no longer be overturned.
    let mut c = case(fixtures::crypto_gte());
    let resolver = c.e.resolver.insecure_clone();
    let t = c.rec.template.address();
    c.e.h.set_time(c.expiry() + WINDOW + 1);
    c.e.h
        .post_outcome(&resolver, &c.rec.record, &t, c.rec.void(2))
        .expect_ok("resolver void");
    let voided = c.e.h.record(&c.rec.record);
    c.e.h.set_time(voided.dispute_deadline + 1);
    let u = c.update(STRIKE, -8);
    c.rejects(&u, R::DisputeWindowClosed, "after the void's window");
    // An invalid update cannot overturn it inside the window either.
    let mut c2 = case(fixtures::crypto_gte());
    let resolver = c2.e.resolver.insecure_clone();
    let t = c2.rec.template.address();
    c2.e.h.set_time(c2.expiry() + WINDOW + 1);
    c2.e.h
        .post_outcome(&resolver, &c2.rec.record, &t, c2.rec.void(1))
        .expect_ok("resolver void");
    let mut late = c2.update(STRIKE, -8);
    late.publish_time = c2.expiry() + 10;
    late.prev_publish_time = c2.expiry();
    c2.rejects(
        &late,
        R::InvalidPriceUpdate,
        "a later update cannot overturn",
    );
}

/// [Proposed] An on-chain-verified record needs a resolve deadline at least
/// 24 h after its expiry (the price templates' resolution period), so it
/// cannot be registered to expire before anyone can post the price.
#[test]
fn tier0_registration_needs_the_full_resolution_period() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let day = res::pyth::PYTH_MIN_RESOLVE_PERIOD_SECS;
    for (deadline_after, ok) in [
        (1, false),
        (WINDOW + 1, false),
        (day - 1, false),
        (day, true),
        (day + 1, true),
    ] {
        let (kp, mut rec) = e.record_spec(
            &fixtures::crypto_gte(),
            Pubkey::new_unique(),
            cutoff + deadline_after,
            2,
        );
        rec.resolve_deadline = rec.earliest_resolution + deadline_after;
        let r = e.register_record(&kp, &rec);
        if ok {
            r.expect("registers");
        } else {
            let f = r.expect_err("must fail");
            assert_eq!(
                f.custom().map(|c| c.1),
                Some(trayse_invariants::harness::resolution_code(
                    R::InvalidTiming
                )),
                "deadline expiry + {deadline_after}: {}",
                f.logs()
            );
        }
    }
}

/// The fallback with no resolver at all: after the resolution deadline
/// anyone expires the record to a void, so funds are never stuck.
#[test]
fn no_update_and_no_resolver_expires_to_void() {
    let mut c = case(fixtures::crypto_gte());
    let anyone = c.e.anyone.insecure_clone();
    c.e.h.set_time(c.rec.resolve_deadline);
    c.e.h
        .expire(&anyone, &c.rec.record)
        .expect_res(R::ResolveDeadlineNotPassed, "at the deadline");
    c.e.h.set_time(c.rec.resolve_deadline + 1);
    c.e.h.expire(&anyone, &c.rec.record).expect_ok("expire");
    let r = c.e.h.record(&c.rec.record);
    assert_eq!(r.state, res::ResolutionState::Final);
    assert!(r.void);
    assert_eq!(r.void_reason, res::VOID_REASON_EXPIRED);
}
