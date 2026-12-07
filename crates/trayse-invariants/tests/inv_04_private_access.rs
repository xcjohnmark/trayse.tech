//! INV-4. Unapproved wallets cannot trade private markets, even by direct
//! program call.
//!
//! §27: `buy` on a private market succeeds only for the creator or a
//! signer with an approved record for that market or its channel.
//!
//! Every transaction here is built by hand from the program's instruction
//! and account types: no interface, no client checks. The approval
//! accounts are passed explicitly, including other wallets', other
//! markets' and other channels' records, and look-alikes.
//!
//! Which check decides each case in the interface: substituted records
//! fail the account seed constraint (`ConstraintSeeds`: the PDA must derive
//! from this market or its channel and the signer); look-alikes fail the
//! owner check (`AccountOwnedByWrongProgram`); both pass today on seeded
//! accounts. Missing, revoked and removed records are decided by the
//! handler's access check (`AccessDenied`, Phase 4.3).
//!
//! **Same-transaction boundary.** "Approval granted in the same block as
//! the purchase, after it in the same transaction" is two instructions in
//! one transaction: [`buy`, `approve_trader`] fails at instruction 0 (the
//! buy names the approval record the later instruction would create, which
//! does not exist yet); [`approve_trader`, `buy`] succeeds. The transaction
//! needs the creator's and the trader's signatures.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::Instruction;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::flows::{approve_trader_ix, Env, MarketRef, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness::{anchor_code, Expected, TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{harness, pda};
use trayse_markets::{self as mkt, MarketsError as M};

/// A `buy` of 10 USDC on outcome 0 with the given approval accounts.
fn buy_with(
    e: &Env,
    trader: &Pubkey,
    ta: &Pubkey,
    mr: &MarketRef,
    access: Option<Pubkey>,
    member: Option<Pubkey>,
) -> Instruction {
    let accounts = mkt::accounts::Buy {
        market_access: access,
        channel_member: member,
        ..m::buy(*trader, mr.market, e.h.mint, *ta)
    };
    mkt_ix(
        accounts,
        mkt::instruction::Buy {
            _args: mkt::BuyArgs {
                outcome: 0,
                amount: 10 * USDC,
                min_shares: 0,
            },
        },
    )
}

struct Private {
    mr: MarketRef,
    channel: Pubkey,
    /// A second private market of the same creator, in a second channel.
    other: MarketRef,
    other_channel: Pubkey,
}

/// Seeded: two private markets, each in its own channel of the creator.
fn seeded_private(e: &mut Env) -> Private {
    let creator = e.creator.pubkey();
    let channel = e.h.seed_channel(&creator, 0, 0);
    let other_channel = e.h.seed_channel(&creator, 1, 0);
    e.h.seed_creator(&creator, mkt::CreatorStatus::Active, 0, 2);
    let cutoff = e.h.now() + WEEK;
    let mr = e.seed_market(
        &creator,
        &MarketSpec::crypto_private(cutoff, Some(channel)),
        Some(100 * USDC),
    );
    let other = e.seed_market(
        &creator,
        &MarketSpec::crypto_private(cutoff, Some(other_channel)),
        Some(100 * USDC),
    );
    Private {
        mr,
        channel,
        other,
        other_channel,
    }
}

/// Real: the same, through `create_channel`, `create_market`, `fund_market`.
fn real_private(e: &mut Env) -> Private {
    let creator = e.creator.insecure_clone();
    let channel = e.h.create_channel(&creator).ok_or_panic("channel");
    let other_channel = e.h.create_channel(&creator).ok_or_panic("second channel");
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(
        &MarketSpec::crypto_private(cutoff, Some(channel)),
        100 * USDC,
    );
    let other = e.open_market_or_panic(
        &MarketSpec::crypto_private(cutoff + 1, Some(other_channel)),
        100 * USDC,
    );
    Private {
        mr,
        channel,
        other,
        other_channel,
    }
}

fn rejected(e: &mut Env, p: &Private, t: &Keypair, ix: Instruction, code: Expected, what: &str) {
    let market = e.h.data(&p.mr.market);
    let vault = e.h.balance(&p.mr.vault);
    code.assert(e.h.send(&[ix], &[t]), what);
    assert_eq!(e.h.data(&p.mr.market), market, "{what}: market changed");
    assert_eq!(e.h.balance(&p.mr.vault), vault, "{what}: vault changed");
    assert!(
        e.h.position(&p.mr, &t.pubkey()).is_none(),
        "{what}: position created"
    );
}

// ---------------------------------------------------------------- Accept

/// Accept: an approved trader, an approved channel member and the creator
/// each buy, by direct program call.
#[test]
#[ignore = "phase 4.3"]
fn accept_approved_wallets_and_creator_buy_by_direct_call() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let creator = e.creator.insecure_clone();
    let (t, ta) = e.trader(100 * USDC);
    e.h.approve_trader(&creator, &p.mr, &t.pubkey())
        .expect_ok("approve trader");
    let ix = buy_with(
        &e,
        &t.pubkey(),
        &ta,
        &p.mr,
        Some(pda::market_access(&p.mr.market, &t.pubkey())),
        None,
    );
    e.h.send(&[ix], &[&t]).expect_ok("approved trader buys");

    let (mbr, mta) = e.trader(100 * USDC);
    e.h.approve_member(&creator, &p.channel, &mbr.pubkey())
        .expect_ok("approve member");
    let ix = buy_with(
        &e,
        &mbr.pubkey(),
        &mta,
        &p.mr,
        None,
        Some(pda::channel_member(&p.channel, &mbr.pubkey())),
    );
    e.h.send(&[ix], &[&mbr]).expect_ok("channel member buys");

    let cta = e.creator_ta;
    let ix = buy_with(&e, &creator.pubkey(), &cta, &p.mr, None, None);
    e.h.send(&[ix], &[&creator])
        .expect_ok("creator buys with no record");
    for w in [t.pubkey(), mbr.pubkey(), creator.pubkey()] {
        assert!(e.h.position(&p.mr, &w).unwrap().shares[0] > 0);
    }
}

// ---------------------------------------------------------------- Negative and adversarial

/// Negative: no approval account supplied (none exists).
#[test]
#[ignore = "phase 4.3"]
fn negative_no_approval_account_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let (t, ta) = e.trader(100 * USDC);
    let ix = buy_with(&e, &t.pubkey(), &ta, &p.mr, None, None);
    rejected(
        &mut e,
        &p,
        &t,
        ix,
        Expected::Mkt(M::AccessDenied),
        "no approval account",
    );
}

/// Negative: no approval account supplied although one exists (the client
/// omits it): still the handler's decision, `AccessDenied`.
#[test]
#[ignore = "phase 4.3"]
fn negative_existing_approval_omitted_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let creator = e.creator.insecure_clone();
    let (t, ta) = e.trader(100 * USDC);
    e.h.approve_trader(&creator, &p.mr, &t.pubkey())
        .expect_ok("approve");
    let ix = buy_with(&e, &t.pubkey(), &ta, &p.mr, None, None);
    rejected(
        &mut e,
        &p,
        &t,
        ix,
        Expected::Mkt(M::AccessDenied),
        "approval omitted",
    );
}

/// The substitution cases: another wallet's approval, an approval for
/// another market, an approval (membership) for another channel. Each is a
/// valid, Approved record of the Markets program.
fn substitution_cases(
    e: &mut Env,
    p: &Private,
    t: &Pubkey,
    ta: &Pubkey,
    seeded: bool,
) -> Vec<(&'static str, Instruction)> {
    let w = Pubkey::new_unique();
    let creator = e.creator.insecure_clone();
    if seeded {
        e.h.seed_access(&p.mr.market, &w, mkt::AccessStatus::Approved);
        e.h.seed_member(&p.channel, &w, mkt::MemberStatus::Approved);
        e.h.seed_access(&p.other.market, t, mkt::AccessStatus::Approved);
        e.h.seed_member(&p.other_channel, t, mkt::MemberStatus::Approved);
    } else {
        e.h.approve_trader(&creator, &p.mr, &w)
            .expect_ok("approve another wallet");
        e.h.approve_member(&creator, &p.channel, &w)
            .expect_ok("another wallet as member");
        e.h.approve_trader(&creator, &p.other, t)
            .expect_ok("approve on the other market");
        e.h.approve_member(&creator, &p.other_channel, t)
            .expect_ok("member of the other channel");
    }
    vec![
        (
            "another wallet's market approval",
            buy_with(
                e,
                t,
                ta,
                &p.mr,
                Some(pda::market_access(&p.mr.market, &w)),
                None,
            ),
        ),
        (
            "another wallet's channel membership",
            buy_with(
                e,
                t,
                ta,
                &p.mr,
                None,
                Some(pda::channel_member(&p.channel, &w)),
            ),
        ),
        (
            "an approval for another market",
            buy_with(
                e,
                t,
                ta,
                &p.mr,
                Some(pda::market_access(&p.other.market, t)),
                None,
            ),
        ),
        (
            "a membership of another channel",
            buy_with(
                e,
                t,
                ta,
                &p.mr,
                None,
                Some(pda::channel_member(&p.other_channel, t)),
            ),
        ),
    ]
}

/// Negative: another wallet's approval, an approval for another market, an
/// approval for another channel: rejected by the seed constraint. Passes
/// today.
#[test]
fn negative_substituted_approvals_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let p = seeded_private(&mut e);
    let (t, ta) = e.trader(100 * USDC);
    for (what, ix) in substitution_cases(&mut e, &p, &t.pubkey(), &ta, true) {
        rejected(
            &mut e,
            &p,
            &t,
            ix,
            Expected::Anchor(Anchor::ConstraintSeeds),
            what,
        );
    }
}

#[test]
#[ignore = "phase 4.3"]
fn negative_substituted_approvals_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let (t, ta) = e.trader(100 * USDC);
    for (what, ix) in substitution_cases(&mut e, &p, &t.pubkey(), &ta, false) {
        rejected(
            &mut e,
            &p,
            &t,
            ix,
            Expected::Anchor(Anchor::ConstraintSeeds),
            what,
        );
    }
}

/// Negative: a record with status revoked (market approval) or removed
/// (channel membership), at the right address.
#[test]
#[ignore = "phase 4.3"]
fn negative_revoked_or_removed_record_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let creator = e.creator.insecure_clone();
    let (t, ta) = e.trader(100 * USDC);
    e.h.approve_trader(&creator, &p.mr, &t.pubkey())
        .expect_ok("approve");
    e.h.revoke_trader(&creator, &p.mr, &t.pubkey())
        .expect_ok("revoke");
    let a: mkt::MarketAccess = e.h.get(&pda::market_access(&p.mr.market, &t.pubkey()));
    assert_eq!(a.status, mkt::AccessStatus::Revoked);
    let ix = buy_with(
        &e,
        &t.pubkey(),
        &ta,
        &p.mr,
        Some(pda::market_access(&p.mr.market, &t.pubkey())),
        None,
    );
    rejected(
        &mut e,
        &p,
        &t,
        ix,
        Expected::Mkt(M::AccessDenied),
        "revoked approval",
    );

    let (u, uta) = e.trader(100 * USDC);
    e.h.approve_member(&creator, &p.channel, &u.pubkey())
        .expect_ok("approve member");
    e.h.remove_member(&creator, &p.channel, &u.pubkey())
        .expect_ok("remove member");
    let ix = buy_with(
        &e,
        &u.pubkey(),
        &uta,
        &p.mr,
        None,
        Some(pda::channel_member(&p.channel, &u.pubkey())),
    );
    rejected(
        &mut e,
        &p,
        &u,
        ix,
        Expected::Mkt(M::AccessDenied),
        "removed member",
    );
}

/// Adversarial: an account not owned by the program, made to look like an
/// approval (an Approved `MarketAccess` / `ChannelMember` for this market
/// or channel and this signer, byte for byte), at the record's own address
/// and at a fresh one: rejected by the owner check. Passes today.
#[test]
fn adversarial_look_alike_approval_rejected_seeded() {
    let mut e = Env::seeded(harness!());
    let p = seeded_private(&mut e);
    let (t, ta) = e.trader(100 * USDC);
    let access =
        e.h.seed_access(&p.mr.market, &t.pubkey(), mkt::AccessStatus::Approved);
    let member =
        e.h.seed_member(&p.channel, &t.pubkey(), mkt::MemberStatus::Approved);
    let access_bytes = e.h.data(&access);
    let member_bytes = e.h.data(&member);
    let foreign = Pubkey::new_unique();
    // At a fresh address.
    let fake_access = Pubkey::new_unique();
    e.h.set_raw(fake_access, foreign, access_bytes.clone());
    let fake_member = Pubkey::new_unique();
    e.h.set_raw(fake_member, foreign, member_bytes.clone());
    // At the records' own addresses (the genuine records replaced).
    e.h.set_raw(access, foreign, access_bytes);
    e.h.set_raw(member, foreign, member_bytes);
    let cases = [
        (
            "look-alike approval, fresh address",
            Some(fake_access),
            None,
        ),
        (
            "look-alike membership, fresh address",
            None,
            Some(fake_member),
        ),
        (
            "look-alike approval at the record address",
            Some(access),
            None,
        ),
        (
            "look-alike membership at the record address",
            None,
            Some(member),
        ),
    ];
    for (what, a, mbr) in cases {
        let ix = buy_with(&e, &t.pubkey(), &ta, &p.mr, a, mbr);
        rejected(
            &mut e,
            &p,
            &t,
            ix,
            Expected::Anchor(Anchor::AccountOwnedByWrongProgram),
            what,
        );
    }
}

// ---------------------------------------------------------------- Boundary

/// Boundary, first half: [`buy`, `approve_trader`] in one transaction
/// fails at instruction 0 (the approval record does not exist yet when the
/// buy runs) and nothing is approved. Passes today.
#[test]
fn boundary_purchase_before_approval_in_same_transaction_fails_seeded() {
    let mut e = Env::seeded(harness!());
    let p = seeded_private(&mut e);
    let creator = e.creator.insecure_clone();
    let (t, ta) = e.trader(100 * USDC);
    let access = pda::market_access(&p.mr.market, &t.pubkey());
    let buy = buy_with(&e, &t.pubkey(), &ta, &p.mr, Some(access), None);
    let approve = approve_trader_ix(&creator.pubkey(), &p.mr, &t.pubkey());
    e.h.send(&[buy, approve], &[&t, &creator]).expect_code_at(
        0,
        anchor_code(Anchor::AccountNotInitialized),
        "buy placed before approve",
    );
    assert!(
        !e.h.exists(&access),
        "the failed transaction approved nothing"
    );
}

/// Boundary, both halves: the purchase placed first fails, placed second
/// (same transaction, so same block) succeeds.
#[test]
#[ignore = "phase 4.3"]
fn boundary_approval_and_purchase_in_same_transaction() {
    let mut e = Env::real_or_panic(harness!());
    let p = real_private(&mut e);
    let creator = e.creator.insecure_clone();
    let (t, ta) = e.trader(100 * USDC);
    let access = pda::market_access(&p.mr.market, &t.pubkey());
    let buy = buy_with(&e, &t.pubkey(), &ta, &p.mr, Some(access), None);
    let approve = approve_trader_ix(&creator.pubkey(), &p.mr, &t.pubkey());
    e.h.send(&[buy.clone(), approve.clone()], &[&t, &creator])
        .expect_code_at(
            0,
            anchor_code(Anchor::AccountNotInitialized),
            "buy placed before approve",
        );
    assert!(!e.h.exists(&access));
    e.h.send(&[approve, buy], &[&t, &creator])
        .expect_ok("approve placed before buy");
    assert!(e.h.position(&p.mr, &t.pubkey()).unwrap().shares[0] > 0);
    assert_eq!(e.h.balance(&ta), 90 * USDC);
}
