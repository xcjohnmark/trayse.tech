//! Private markets on-chain (Phase 4.3): the bookkeeping of channels and
//! approvals that the invariant suites do not pin down, and the cost of
//! approvals (4.3.4, open question U8).
//!
//! Approving, removing or revoking a second time is a no-op, not an error
//! **[Proposed]**: the creator's batch of approvals does not fail because one
//! wallet in it was already approved.

use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::Instruction;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;
use trayse_invariants::flows::{approve_trader_ix, Env, MarketRef, MarketSpec, OkOrPanic, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{harness, pda};
use trayse_markets as mkt;

/// The maximum size of a serialized transaction (`PACKET_DATA_SIZE`).
const PACKET: usize = 1232;

/// Wire size of a legacy transaction: the signature count (one byte below
/// 128), the signatures and the message.
fn wire_size(tx: &Transaction) -> usize {
    1 + 64 * tx.signatures.len() + tx.message_data().len()
}

fn private_market(e: &mut Env) -> MarketRef {
    let cutoff = e.h.now() + WEEK;
    e.open_market_or_panic(&MarketSpec::crypto_private(cutoff, None), 100 * USDC)
}

fn channel(e: &Env, address: &Pubkey) -> mkt::Channel {
    e.h.get(address)
}

/// `create_channel` numbers channels from the creator's `channel_count`;
/// `member_count` follows approvals, removals and leaving; repeating an
/// approval or a removal changes nothing.
#[test]
fn channel_numbers_and_member_count() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let first = e.h.create_channel(&creator).ok_or_panic("channel 0");
    let second = e.h.create_channel(&creator).ok_or_panic("channel 1");
    assert_eq!(channel(&e, &first).channel_number, 0);
    assert_eq!(channel(&e, &second).channel_number, 1);
    assert_eq!(e.h.creator_counts(&creator.pubkey()).1, 2);
    assert!(channel(&e, &first).creator == creator.pubkey());
    assert!(channel(&e, &first).status == mkt::ChannelStatus::Active);

    let a = Keypair::new().pubkey();
    let b = e.h.funded();
    e.h.approve_member(&creator, &first, &a)
        .expect_ok("approve a");
    assert_eq!(channel(&e, &first).member_count, 1);
    e.h.approve_member(&creator, &first, &a)
        .expect_ok("approve a again");
    assert_eq!(
        channel(&e, &first).member_count,
        1,
        "re-approval is a no-op"
    );
    e.h.approve_member(&creator, &first, &b.pubkey())
        .expect_ok("approve b");
    assert_eq!(channel(&e, &first).member_count, 2);
    let record: mkt::ChannelMember = e.h.get(&pda::channel_member(&first, &a));
    assert!(record.status == mkt::MemberStatus::Approved);
    assert!(record.channel == first && record.wallet == a);

    e.h.remove_member(&creator, &first, &a)
        .expect_ok("remove a");
    assert_eq!(channel(&e, &first).member_count, 1);
    e.h.remove_member(&creator, &first, &a)
        .expect_ok("remove a again");
    assert_eq!(channel(&e, &first).member_count, 1, "re-removal is a no-op");
    let record: mkt::ChannelMember = e.h.get(&pda::channel_member(&first, &a));
    assert!(record.status == mkt::MemberStatus::Removed);

    e.h.leave_channel(&b, &first).expect_ok("b leaves");
    assert_eq!(channel(&e, &first).member_count, 0);
    let record: mkt::ChannelMember = e.h.get(&pda::channel_member(&first, &b.pubkey()));
    assert!(record.status == mkt::MemberStatus::Removed);

    e.h.approve_member(&creator, &first, &a)
        .expect_ok("re-approve a");
    assert_eq!(channel(&e, &first).member_count, 1);
    assert_eq!(
        channel(&e, &second).member_count,
        0,
        "other channel untouched"
    );
}

/// `approve_trader` and `revoke_trader`: the record follows the last call;
/// repeating either changes nothing.
#[test]
fn trader_approval_lifecycle() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let mr = private_market(&mut e);
    let w = Keypair::new().pubkey();
    let access = pda::market_access(&mr.market, &w);
    let status = |e: &Env| e.h.get::<mkt::MarketAccess>(&access).status;

    e.h.approve_trader(&creator, &mr, &w).expect_ok("approve");
    let record: mkt::MarketAccess = e.h.get(&access);
    assert!(record.market == mr.market && record.wallet == w);
    assert!(status(&e) == mkt::AccessStatus::Approved);
    e.h.approve_trader(&creator, &mr, &w)
        .expect_ok("approve again");
    assert!(status(&e) == mkt::AccessStatus::Approved);
    e.h.revoke_trader(&creator, &mr, &w).expect_ok("revoke");
    assert!(status(&e) == mkt::AccessStatus::Revoked);
    e.h.revoke_trader(&creator, &mr, &w)
        .expect_ok("revoke again");
    assert!(status(&e) == mkt::AccessStatus::Revoked);
    e.h.approve_trader(&creator, &mr, &w)
        .expect_ok("re-approve");
    assert!(status(&e) == mkt::AccessStatus::Approved);
}

/// 4.3.4 (U8): the rent each approval record locks, the compute units of
/// one approval, and the most approvals that fit in one legacy transaction
/// signed by the creator alone. Prints the figures for the progress log.
#[test]
fn approval_cost_and_batch_size() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let ch = e.h.create_channel(&creator).ok_or_panic("channel");
    let mr = private_market(&mut e);
    let me = creator.pubkey();

    let member_ix = |w: &Pubkey| {
        mkt_ix(
            m::approve_member(me, ch, w),
            mkt::instruction::ApproveMember { _wallet: *w },
        )
    };
    let trader_ix = |w: &Pubkey| approve_trader_ix(&me, &mr, w);

    // One approval of each kind: rent and compute units.
    let w = Keypair::new().pubkey();
    let one_member =
        e.h.send(&[member_ix(&w)], &[&creator])
            .expect_ok("one member");
    let member_rent =
        e.h.svm
            .get_account(&pda::channel_member(&ch, &w))
            .unwrap()
            .lamports;
    let member_len = e.h.data(&pda::channel_member(&ch, &w)).len();
    let one_trader =
        e.h.send(&[trader_ix(&w)], &[&creator])
            .expect_ok("one trader");
    let access_rent =
        e.h.svm
            .get_account(&pda::market_access(&mr.market, &w))
            .unwrap()
            .lamports;
    let access_len = e.h.data(&pda::market_access(&mr.market, &w)).len();

    // The largest batch that fits in one packet, for each kind.
    let report = [
        largest_batch(&mut e, &creator, "approve_member", &member_ix),
        largest_batch(&mut e, &creator, "approve_trader", &trader_ix),
    ];
    assert_eq!(channel(&e, &ch).member_count, 1 + report[0].1 as u32);

    println!(
        "approval record: ChannelMember {member_len} bytes, rent {member_rent} lamports; \
         MarketAccess {access_len} bytes, rent {access_rent} lamports"
    );
    println!(
        "one approval: approve_member {} CU, approve_trader {} CU",
        one_member.compute_units_consumed, one_trader.compute_units_consumed
    );
    for (kind, fits, size, cu, spent) in &report {
        println!(
            "{kind}: {fits} per legacy transaction ({size} of {PACKET} bytes), \
             {cu} CU, creator paid {spent} lamports (rent + fee)"
        );
    }
}

/// Grows a batch of approvals for fresh wallets until the next one would
/// exceed one packet, then sends the largest that fits. Returns the kind,
/// the count, the wire size, the compute units and the lamports the creator
/// paid (rent and fee).
fn largest_batch(
    e: &mut Env,
    creator: &Keypair,
    kind: &'static str,
    build: &dyn Fn(&Pubkey) -> Instruction,
) -> (&'static str, usize, usize, u64, u64) {
    let mut wallets: Vec<Pubkey> = Vec::new();
    let mut fits = 0;
    loop {
        wallets.push(Keypair::new().pubkey());
        let ixs: Vec<Instruction> = wallets.iter().map(build).collect();
        if wire_size(&e.h.build_tx(&ixs, &[creator])) > PACKET {
            break;
        }
        fits = wallets.len();
    }
    wallets.truncate(fits);
    let ixs: Vec<Instruction> = wallets.iter().map(build).collect();
    let size = wire_size(&e.h.build_tx(&ixs, &[creator]));
    let before = e.h.svm.get_account(&creator.pubkey()).unwrap().lamports;
    let meta = e.h.send(&ixs, &[creator]).expect_ok(kind);
    let spent = before - e.h.svm.get_account(&creator.pubkey()).unwrap().lamports;
    assert!(fits >= 5, "{kind}: at least five approvals per transaction");
    (kind, fits, size, meta.compute_units_consumed, spent)
}
