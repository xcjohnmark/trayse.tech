//! INV-10. Resolution references the attached template version.
//!
//! §27: `post_outcome` fails unless the supplied template identifier and
//! version equal those stored in the registration.
//!
//! Two ways to name a template are tested: the `PostOutcomeArgs`
//! identifier and version (checked by the handler), and the `template`
//! account (checked by the `has_one = template` constraint, so those cases
//! pass today).
//!
//! **Assumption:** the error for mismatched arguments is
//! `TemplateMismatch`, the same code the account constraint uses; §11.4 and
//! the program docs name the check but not its error code.

use anchor_lang::prelude::Pubkey;
use trayse_invariants::fixtures;
use trayse_invariants::flows::{evidence, Env, OkOrPanic, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::TxAssert;
use trayse_invariants::pyth::{PriceUpdate, RECEIVER_ID};
use trayse_resolution::{self as res, ResolutionError as R};

// ---------------------------------------------------------------- Accept

/// Accept: the correct identifier and version succeed.
#[test]
#[ignore = "phase 2.1"]
fn accept_correct_template_version_succeeds() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(
        &resolver,
        &rec.record,
        &rec.template.address(),
        rec.outcome(2),
    )
    .expect_ok("post with the registration's template version");
    let r = e.h.record(&rec.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert_eq!(r.posted_outcome, 2);
    assert_eq!(
        (r.template_id, r.template_version),
        (rec.template.id, rec.template.version)
    );
}

/// Accept (negative half): any other version of the same template is
/// rejected, by arguments.
#[test]
#[ignore = "phase 2.1"]
fn accept_other_version_of_same_template_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    for version in [0, rec.template.version + 1, u16::MAX] {
        let args = res::PostOutcomeArgs {
            template_version: version,
            ..rec.outcome(0)
        };
        e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), args)
            .expect_res(R::TemplateMismatch, &format!("args version {version}"));
    }
    assert_eq!(e.h.data(&rec.record), before);
}

/// Accept (negative half): any other template is rejected, by arguments.
#[test]
#[ignore = "phase 2.1"]
fn accept_other_template_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    let before = e.h.data(&rec.record);
    for other in [fixtures::crypto_gte(), fixtures::test_multi_outcome()] {
        let args = res::PostOutcomeArgs {
            template_id: other.id,
            template_version: other.version,
            ..rec.outcome(0)
        };
        e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), args)
            .expect_res(R::TemplateMismatch, &format!("args name {}", other.name));
    }
    assert_eq!(e.h.data(&rec.record), before);
}

/// Accept (negative half), by account: another template account (another
/// version of the same template, or another template) is rejected by the
/// `has_one = template` constraint. Passes today.
#[test]
fn accept_other_template_account_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let resolver = e.resolver.insecure_clone();

    // A record on crypto gte v1, with the v2 account and the lt account.
    let cutoff = e.h.now() + WEEK;
    let crypto = e.seed_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    e.h.set_time(crypto.earliest_resolution);
    for other in [fixtures::crypto_gte_v2(), fixtures::crypto_lt()] {
        let args = res::PostOutcomeArgs {
            template_id: other.id,
            template_version: other.version,
            ..crypto.outcome(0)
        };
        e.h.post_outcome(&resolver, &crypto.record, &other.address(), args)
            .expect_res(
                R::TemplateMismatch,
                &format!("template account {}", other.name),
            );
    }

    // A football record with the multi-outcome template account.
    let football = e.football_record(Pubkey::new_unique());
    e.h.set_time(football.earliest_resolution);
    let multi = fixtures::test_multi_outcome();
    e.h.post_outcome(
        &resolver,
        &football.record,
        &multi.address(),
        football.outcome(0),
    )
    .expect_res(
        R::TemplateMismatch,
        "football record, multi-outcome template account",
    );
    assert_eq!(
        e.h.record(&football.record).state,
        res::ResolutionState::Registered
    );
}

/// The same for `resolve_with_pyth`: the update cannot be evaluated under
/// another version's (or another template's) rule. Passes today.
#[test]
fn accept_pyth_with_other_template_account_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let cutoff = e.h.now() + WEEK;
    let rec = e.seed_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
    e.h.set_time(rec.earliest_resolution + 60);
    let update = PriceUpdate::first_at_or_after(
        rec.price.feed_id,
        rec.price.strike_price,
        rec.price.strike_expo,
        rec.earliest_resolution,
    );
    let pu = e.h.write_price_update(&update, RECEIVER_ID);
    let anyone = e.anyone.insecure_clone();
    for other in [fixtures::crypto_gte_v2(), fixtures::crypto_lt()] {
        e.h.resolve_with_pyth(&anyone, &rec.record, &other.address(), &pu)
            .expect_res(R::TemplateMismatch, &format!("pyth with {}", other.name));
    }
    assert_eq!(
        e.h.record(&rec.record).state,
        res::ResolutionState::Registered
    );
}

// ---------------------------------------------------------------- Off-chain

/// Off-chain test: the resolver worker loads its module by the
/// registration's template version, not "latest".
#[test]
#[ignore = "phase 3.4"]
fn offchain_resolver_worker_loads_module_by_registration_version() {
    unimplemented!(
        "resolver worker test, phase 3.4: with versions 1 and 2 of a template registered, \
         a record on version 1 is resolved by the version-1 module (not the latest)"
    );
}

/// Off-chain test: deprecating a template does not change how existing
/// markets resolve. On-chain half: after `set_template_status(Deprecated)`,
/// a record registered earlier on that template still accepts its
/// `post_outcome` (Phase 3.2.3, template deprecation).
#[test]
#[ignore = "phase 3.2"]
fn deprecating_a_template_does_not_change_existing_resolution() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let rec = e.football_record(Pubkey::new_unique());
    e.h.set_template_status(&rec.template, res::TemplateStatus::Deprecated)
        .expect_ok("deprecate template");
    let t: res::Template = e.h.get(&rec.template.address());
    assert_eq!(t.status, res::TemplateStatus::Deprecated);
    e.h.set_time(rec.earliest_resolution);
    let resolver = e.resolver.insecure_clone();
    let args = res::PostOutcomeArgs {
        evidence_hash: evidence(77),
        ..rec.outcome(1)
    };
    e.h.post_outcome(&resolver, &rec.record, &rec.template.address(), args)
        .ok_or_panic("post on a deprecated template's existing record");
    assert_eq!(e.h.record(&rec.record).posted_outcome, 1);
}
