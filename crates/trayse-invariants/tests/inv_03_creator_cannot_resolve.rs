//! INV-3. The creator cannot submit their own market's resolution.
//!
//! §27: `post_outcome` fails if the signer equals the registration's
//! declared creator, regardless of resolver-set membership.
//!
//! Resolution-only cases use a seeded record on `football.match_result.ft@1`
//! (resolved by `post_outcome`); the protocol, resolver set and templates
//! around it are created by the real instructions in the ignored variants.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness::TxAssert;
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{harness, idl, pda};
use trayse_markets as mkt;
use trayse_resolution::{self as res, ResolutionError as R};

// ---------------------------------------------------------------- Accept

/// Accept: with the creator's key added to the resolver set, submission on
/// their own market is rejected; the same key succeeds on another
/// creator's market.
#[test]
#[ignore = "phase 2.1"]
fn accept_creator_in_resolver_set_rejected_on_own_market_succeeds_on_another() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let creator = e.h.funded();
    e.h.add_resolver(&creator.pubkey())
        .expect_ok("add the creator to the resolver set");
    let own = e.football_record(creator.pubkey());
    let other = e.football_record(Pubkey::new_unique());
    e.h.set_time(own.earliest_resolution);

    let before = e.h.data(&own.record);
    e.h.post_outcome(
        &creator,
        &own.record,
        &own.template.address(),
        own.outcome(0),
    )
    .expect_res(R::CreatorCannotResolve, "creator posts on own market");
    assert_eq!(
        e.h.data(&own.record),
        before,
        "rejected submission changed the record"
    );

    e.h.post_outcome(
        &creator,
        &other.record,
        &other.template.address(),
        other.outcome(1),
    )
    .expect_ok("same key posts on another creator's market");
    let r = e.h.record(&other.record);
    assert_eq!(r.state, res::ResolutionState::OutcomePosted);
    assert_eq!(r.posted_outcome, 1);
    assert!(!r.posted_void);
    assert_eq!(r.posted_by, creator.pubkey());
    assert_eq!(r.evidence_hash, other.outcome(1).evidence_hash);
}

/// The rejection half of the accept case, decided by the `post_outcome`
/// account constraint alone: passes today on seeded accounts.
#[test]
fn accept_creator_in_resolver_set_rejected_on_own_market_seeded() {
    let mut e = Env::seeded(harness!());
    let creator = e.h.funded();
    e.h.seed_resolver(&creator.pubkey(), res::ResolverStatus::Active);
    let own = e.football_record(creator.pubkey());
    e.h.set_time(own.earliest_resolution);
    let before = e.h.data(&own.record);
    e.h.post_outcome(
        &creator,
        &own.record,
        &own.template.address(),
        own.outcome(0),
    )
    .expect_res(
        R::CreatorCannotResolve,
        "creator in resolver set posts on own market",
    );
    assert_eq!(e.h.data(&own.record), before);
}

// ---------------------------------------------------------------- Negative

/// Negative: a non-resolver creator is rejected by the resolver-set check
/// (their Resolver PDA does not exist).
#[test]
#[ignore = "phase 2.1"]
fn negative_non_resolver_creator_rejected() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let creator = e.h.funded();
    let own = e.football_record(creator.pubkey());
    e.h.set_time(own.earliest_resolution);
    e.h.post_outcome(
        &creator,
        &own.record,
        &own.template.address(),
        own.outcome(0),
    )
    .expect_anchor(Anchor::AccountNotInitialized, "non-resolver creator posts");
    assert_eq!(
        e.h.record(&own.record).state,
        res::ResolutionState::Registered
    );
}

#[test]
fn negative_non_resolver_creator_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let creator = e.h.funded();
    let own = e.football_record(creator.pubkey());
    e.h.set_time(own.earliest_resolution);
    let before = e.h.data(&own.record);
    e.h.post_outcome(
        &creator,
        &own.record,
        &own.template.address(),
        own.outcome(0),
    )
    .expect_anchor(Anchor::AccountNotInitialized, "non-resolver creator posts");
    assert_eq!(e.h.data(&own.record), before);
}

// ---------------------------------------------------------------- Adversarial

/// Adversarial: the declared creator is the `create_market` signer; the
/// creator has no way to name another key.
#[test]
#[ignore = "phase 2.3"]
fn adversarial_declared_creator_is_the_create_market_signer() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let creator = e.creator.insecure_clone();
    let mr =
        e.h.create_market(&creator, &MarketSpec::crypto_public(cutoff))
            .ok_or_panic("create_market");
    let r = e.h.record(&mr.record);
    assert_eq!(r.declared_creator, creator.pubkey());
    assert_eq!(r.integrator, pda::app_integrator());
    assert_eq!(r.market_ref, mr.market.to_bytes());
}

/// Adversarial (interface): `create_market` accepts no declared-creator,
/// integrator or market-reference argument, so the creator cannot choose
/// them.
#[test]
fn adversarial_create_market_has_no_declared_creator_argument() {
    let fields = idl::instruction_fields(idl::MARKETS_IDL);
    let create = &fields["create_market"];
    for f in ["declared_creator", "market_ref", "integrator", "creator"] {
        assert!(!create.contains(f), "create_market accepts `{f}`");
    }
}

/// Adversarial: a signer cannot create a market under another creator's
/// Creator account (whose record would then name the other creator).
#[test]
#[ignore = "phase 2.3"]
fn adversarial_signer_cannot_use_another_creators_account() {
    let mut e = Env::real_or_panic(harness!());
    let intruder = e.h.funded();
    let ix = create_under_other_creator(&e, &intruder.pubkey());
    e.h.send(&[ix], &[&intruder]).expect_anchor(
        Anchor::ConstraintSeeds,
        "create_market under another creator's account",
    );
}

#[test]
fn adversarial_signer_cannot_use_another_creators_account_seeded() {
    let mut e = Env::seeded(harness!());
    let intruder = e.h.funded();
    let ix = create_under_other_creator(&e, &intruder.pubkey());
    e.h.send(&[ix], &[&intruder]).expect_anchor(
        Anchor::ConstraintSeeds,
        "create_market under another creator's account",
    );
    assert!(
        !e.h.exists(&pda::market(&intruder.pubkey(), 0)),
        "no market was created"
    );
}

fn create_under_other_creator(
    e: &Env,
    intruder: &Pubkey,
) -> anchor_lang::solana_program::instruction::Instruction {
    let spec = MarketSpec::crypto_public(e.h.now() + WEEK);
    let (count, _) = e.h.creator_counts(&e.creator.pubkey());
    let accounts = mkt::accounts::CreateMarket {
        creator_account: pda::creator(&e.creator.pubkey()),
        ..m::create_market(*intruder, count, None, spec.template.address(), None)
    };
    mkt_ix(
        accounts,
        mkt::instruction::CreateMarket {
            _args: spec.create_args(3),
        },
    )
}
