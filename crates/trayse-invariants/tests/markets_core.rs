//! Markets program core (Phase 2.3): handler behaviour the invariant suites
//! do not pin down on their own, and the compute units of `buy` and `sell`
//! (the phase's exit gate records them).

use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketRef, MarketSpec, WEEK};
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::ix::{m, mkt_ix};
use trayse_invariants::{fixtures, harness};
use trayse_markets::{self as mkt, MarketsError as M};

/// A resolver-template market with `n` outcomes, funded with 100 USDC.
fn multi(e: &mut Env, n: u8) -> MarketRef {
    let cutoff = e.h.now() + WEEK;
    e.open_market_or_panic(&MarketSpec::multi_public(cutoff, n), 100 * USDC)
}

/// Posts `winner` on the market's record and finalises it.
fn resolve(e: &mut Env, mr: &MarketRef, winner: u8) {
    e.h.set_time(mr.earliest_resolution + 1);
    let resolver = e.resolver.insecure_clone();
    e.h.post_outcome(
        &resolver,
        &mr.record,
        &mr.template.address(),
        mr.outcome(winner),
    )
    .expect_ok("post outcome");
    e.h.warp(mr.template.dispute_window + 1);
    let anyone = e.anyone.insecure_clone();
    e.h.finalize(&anyone, &mr.record).expect_ok("finalize");
}

/// Exit gate: compute units of a first buy (creates the position), a
/// second buy and a sale, at 2 and 8 outcomes.
#[test]
fn buy_and_sell_compute_units() {
    for n in [2u8, 8] {
        let mut e = Env::real_or_panic(harness!());
        let mr = multi(&mut e, n);
        let (t, ta) = e.trader(1_000 * USDC);
        let first =
            e.h.buy(&t, &ta, &mr, 0, 20 * USDC, 0)
                .expect_ok("first buy");
        let again =
            e.h.buy(&t, &ta, &mr, 1, 5 * USDC, 0)
                .expect_ok("second buy");
        let held = e.h.position(&mr, &t.pubkey()).unwrap().shares[0];
        let sell = e.h.sell(&t, &ta, &mr, 0, held / 2, 0).expect_ok("sell");
        println!(
            "compute units (n = {n}): first buy = {}, buy = {}, sell = {}",
            first.compute_units_consumed, again.compute_units_consumed, sell.compute_units_consumed
        );
        for cu in [
            first.compute_units_consumed,
            again.compute_units_consumed,
            sell.compute_units_consumed,
        ] {
            assert!(cu < 200_000, "fits the default per-instruction budget");
        }
    }
}

/// `initialize` and `set_config` reject out-of-range configuration.
#[test]
fn configuration_is_range_checked() {
    let mut h = harness!();
    let ua = h.upgrade_authority.insecure_clone();
    let good = fixtures::app_params(&h);
    let bad = [
        mkt::ConfigParams {
            fee_rate_bps: 10_001,
            ..good.clone()
        },
        mkt::ConfigParams {
            creator_fee_share_bps: 10_001,
            ..good.clone()
        },
        mkt::ConfigParams {
            min_trade: 0,
            ..good.clone()
        },
        mkt::ConfigParams {
            min_funding: 0,
            ..good.clone()
        },
        // 1/8 = 125,000 ppm must sit inside the band.
        mkt::ConfigParams {
            price_min_ppm: 200_000,
            ..good.clone()
        },
        mkt::ConfigParams {
            price_min_ppm: 0,
            ..good.clone()
        },
        mkt::ConfigParams {
            price_max_ppm: 1_000_000,
            ..good.clone()
        },
    ];
    for params in bad {
        let ix = mkt_ix(
            m::initialize(ua.pubkey(), h.mint, h.fee_destination),
            mkt::instruction::Initialize {
                _params: params.clone(),
            },
        );
        h.send(&[ix], &[&ua])
            .expect_mkt(M::InvalidConfig, &format!("initialize {params:?}"));
    }
    h.init_app().expect_ok("valid configuration");

    let admin = h.admin.insecure_clone();
    let ix = mkt_ix(
        m::set_config(admin.pubkey(), h.fee_destination),
        mkt::instruction::SetConfig {
            _params: mkt::ConfigParams {
                fee_rate_bps: 10_001,
                ..good.clone()
            },
        },
    );
    h.send(&[ix], &[&admin])
        .expect_mkt(M::InvalidConfig, "set_config with a fee above 100%");
    let ix = mkt_ix(
        m::set_config(admin.pubkey(), h.fee_destination),
        mkt::instruction::SetConfig {
            _params: mkt::ConfigParams {
                fee_rate_bps: 250,
                ..good
            },
        },
    );
    h.send(&[ix], &[&admin]).expect_ok("valid set_config");
    let config: mkt::AppConfig = h.get(&trayse_invariants::pda::app_config());
    assert_eq!(config.fee_rate_bps, 250);
}

/// A live market keeps the terms it snapshotted at creation.
#[test]
fn set_config_does_not_change_live_markets() {
    let mut e = Env::real_or_panic(harness!());
    let mr = multi(&mut e, 2);
    let admin = e.h.admin.insecure_clone();
    let params = mkt::ConfigParams {
        fee_rate_bps: 900,
        ..fixtures::app_params(&e.h)
    };
    let ix = mkt_ix(
        m::set_config(admin.pubkey(), e.h.fee_destination),
        mkt::instruction::SetConfig { _params: params },
    );
    e.h.send(&[ix], &[&admin]).expect_ok("raise the fee");
    let (t, ta) = e.trader(100 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0).expect_ok("buy");
    let market = e.h.market(&mr);
    assert_eq!(market.fee_rate_bps, 100);
    assert_eq!(market.accrued_fees, 100_000, "1% of 10 USDC");
}

/// Replacing the creator-admin key (threat T10): once `set_config` names a
/// new key, the old one can neither grant nor revoke creator status; the new
/// one can.
#[test]
fn replaced_creator_admin_key_is_refused() {
    let mut e = Env::real_or_panic(harness!());
    let admin = e.h.admin.insecure_clone();
    let old = e.h.creator_admin.insecure_clone();
    let new = e.h.funded();
    let params = mkt::ConfigParams {
        creator_admin: new.pubkey(),
        ..fixtures::app_params(&e.h)
    };
    let ix = mkt_ix(
        m::set_config(admin.pubkey(), e.h.fee_destination),
        mkt::instruction::SetConfig { _params: params },
    );
    e.h.send(&[ix], &[&admin])
        .expect_ok("replace the creator admin");

    let wallet = e.h.funded().pubkey();
    let grant = |ca: &Keypair| {
        mkt_ix(
            m::grant_creator(ca.pubkey(), ca.pubkey(), &wallet),
            mkt::instruction::GrantCreator { _wallet: wallet },
        )
    };
    let revoke = |ca: &Keypair| {
        mkt_ix(
            m::revoke_creator(ca.pubkey(), &wallet),
            mkt::instruction::RevokeCreator {},
        )
    };
    e.h.send(&[grant(&old)], &[&old])
        .expect_mkt(M::NotCreatorAdmin, "old key grants");
    e.h.send(&[grant(&new)], &[&new])
        .expect_ok("new key grants");
    e.h.send(&[revoke(&old)], &[&old])
        .expect_mkt(M::NotCreatorAdmin, "old key revokes");
    e.h.send(&[revoke(&new)], &[&new])
        .expect_ok("new key revokes");
}

/// Revoke and re-grant: counters survive, a revoked creator cannot create,
/// and revoking twice is rejected.
#[test]
fn creator_lifecycle() {
    let mut e = Env::real_or_panic(harness!());
    let creator = e.creator.insecure_clone();
    let _ = multi(&mut e, 2);
    assert_eq!(e.h.creator_counts(&creator.pubkey()).0, 1);
    e.h.revoke_creator(&creator.pubkey()).expect_ok("revoke");
    e.h.revoke_creator(&creator.pubkey())
        .expect_mkt(M::CreatorNotActive, "revoke twice");
    let cutoff = e.h.now() + WEEK;
    let (ix, _) =
        e.h.create_market_ix(&creator.pubkey(), &MarketSpec::multi_public(cutoff, 2), 9);
    let registrar = e.h.registrar.insecure_clone();
    e.h.send(&[ix], &[&creator, &registrar])
        .expect_mkt(M::CreatorNotActive, "revoked creator creates");
    e.h.grant_creator(&creator.pubkey()).expect_ok("re-grant");
    assert_eq!(
        e.h.creator_counts(&creator.pubkey()).0,
        1,
        "market numbers are never reused"
    );
    let _ = multi(&mut e, 2);
    assert_eq!(e.h.creator_counts(&creator.pubkey()).0, 2);
}

/// Every claim pays once, the fee split adds up, and the vault keeps only
/// rounding dust (8 outcomes, several holders, the winner is outcome 5).
#[test]
fn claims_pay_once_and_the_fee_split_adds_up() {
    let mut e = Env::real_or_panic(harness!());
    let mr = multi(&mut e, 8);
    let mut holders = Vec::new();
    for i in 0..4u8 {
        let (t, ta) = e.trader(1_000 * USDC);
        e.h.buy(&t, &ta, &mr, 5, (i as u64 + 1) * 7 * USDC, 0)
            .expect_ok("buy winner");
        e.h.buy(&t, &ta, &mr, i, 3 * USDC, 0).expect_ok("buy loser");
        holders.push((t, ta));
    }
    resolve(&mut e, &mr, 5);
    let anyone = e.anyone.insecure_clone();
    e.h.settle_market(&anyone, &mr).expect_ok("settle");
    e.h.settle_market(&anyone, &mr)
        .expect_mkt(M::InvalidPhase, "settle twice");

    let mut paid = 0;
    for (t, ta) in &holders {
        let shares = e.h.position(&mr, &t.pubkey()).unwrap().shares[5];
        let start = e.h.balance(ta);
        e.h.redeem(t, ta, &mr).expect_ok("redeem");
        assert_eq!(e.h.balance(ta) - start, shares);
        paid += shares;
        e.h.redeem(t, ta, &mr)
            .expect_mkt(M::AlreadyClaimed, "redeem twice");
    }

    let market = e.h.market(&mr);
    assert_eq!(market.q[5], paid);
    let creator = e.creator.insecure_clone();
    let cta = e.creator_ta;
    let start = e.h.balance(&cta);
    e.h.withdraw_liquidity(&creator, &cta, &mr)
        .expect_ok("withdraw");
    assert_eq!(e.h.balance(&cta) - start, market.creator_leftover);
    e.h.withdraw_liquidity(&creator, &cta, &mr)
        .expect_mkt(M::AlreadyWithdrawn, "withdraw twice");

    let start = e.h.balance(&cta);
    e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
        .expect_ok("creator fees");
    let creator_fees = e.h.balance(&cta) - start;
    e.h.claim_fees(&creator, &mr, mkt::FeeShare::Creator, &cta)
        .expect_mkt(M::FeesAlreadyClaimed, "creator fees twice");
    let admin = e.h.admin.insecure_clone();
    let dest = e.h.fee_destination;
    let start = e.h.balance(&dest);
    e.h.claim_fees(&admin, &mr, mkt::FeeShare::App, &dest)
        .expect_ok("app fees");
    let app_fees = e.h.balance(&dest) - start;
    assert_eq!(creator_fees + app_fees, market.accrued_fees);
    assert_eq!(creator_fees, market.accrued_fees / 2, "50% creator share");
    assert!(e.h.balance(&mr.vault) < 100, "only rounding dust remains");
}

/// `redeem` settles an Open market itself; a loser's redemption pays 0
/// and still closes the position.
#[test]
fn redeem_settles_first_and_losers_get_nothing() {
    let mut e = Env::real_or_panic(harness!());
    let mr = multi(&mut e, 3);
    let (w, wta) = e.trader(100 * USDC);
    let (l, lta) = e.trader(100 * USDC);
    e.h.buy(&w, &wta, &mr, 2, 10 * USDC, 0)
        .expect_ok("winner buys");
    e.h.buy(&l, &lta, &mr, 0, 10 * USDC, 0)
        .expect_ok("loser buys");
    resolve(&mut e, &mr, 2);
    assert_eq!(e.h.market(&mr).phase, mkt::MarketPhase::Open);
    let start = e.h.balance(&lta);
    e.h.redeem(&l, &lta, &mr).expect_ok("loser redeems first");
    assert_eq!(e.h.balance(&lta), start);
    let market = e.h.market(&mr);
    assert_eq!(market.phase, mkt::MarketPhase::SettledResolved);
    assert_eq!(market.winning_outcome, 2);
    assert!(e.h.position(&mr, &l.pubkey()).unwrap().claimed);
    e.h.redeem(&w, &wta, &mr).expect_ok("winner redeems");
}

/// Selling is closed at the cut-off; a sale needs the shares it sells.
#[test]
fn sell_limits() {
    let mut e = Env::real_or_panic(harness!());
    let mr = multi(&mut e, 2);
    let (t, ta) = e.trader(100 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0).expect_ok("buy");
    let held = e.h.position(&mr, &t.pubkey()).unwrap().shares[0];
    e.h.sell(&t, &ta, &mr, 0, held + 1, 0)
        .expect_mkt(M::InsufficientShares, "sell more than held");
    e.h.sell(&t, &ta, &mr, 1, 1, 0)
        .expect_mkt(M::InsufficientShares, "sell an outcome not held");
    e.h.sell(&t, &ta, &mr, 0, held, u64::MAX)
        .expect_mkt(M::SlippageExceeded, "minimum proceeds not met");
    e.h.set_time(mr.trading_cutoff);
    e.h.sell(&t, &ta, &mr, 0, held, 0)
        .expect_mkt(M::TradingCutoffPassed, "sell at the cut-off");
}

/// Buy slippage (threat T15): a minimum share count above what the amount
/// buys is rejected and nothing moves; the same buy with a met minimum
/// succeeds.
#[test]
fn buy_rejects_a_minimum_above_the_quote() {
    let mut e = Env::real_or_panic(harness!());
    let mr = multi(&mut e, 2);
    let (t, ta) = e.trader(100 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 10 * USDC, u64::MAX)
        .expect_mkt(M::SlippageExceeded, "minimum shares not met");
    assert_eq!(
        e.h.balance(&ta),
        100 * USDC,
        "nothing taken from the trader"
    );
    assert!(
        e.h.position(&mr, &t.pubkey()).is_none(),
        "no position opened"
    );
    e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 1)
        .expect_ok("minimum met");
    assert!(e.h.position(&mr, &t.pubkey()).unwrap().shares[0] > 1);
}

/// Funding above the largest supported liquidity is rejected: the excess
/// would never enter the reserve or the creator's leftover.
#[test]
fn funding_above_the_maximum_is_rejected() {
    let mut e = Env::real_or_panic(harness!());
    let max = trayse_lmsr::funding_for_liquidity(trayse_lmsr::MAX_LIQUIDITY, 2).unwrap();
    let creator = e.creator.insecure_clone();
    let big = e.h.token_account(&creator.pubkey(), max + 1);
    let mr =
        e.h.create_market(&creator, &MarketSpec::multi_public(e.h.now() + WEEK, 2))
            .unwrap_or_else(|f| panic!("create: {:?}", f.error()));
    e.h.fund_market(&creator, &big, &mr, max + 1)
        .expect_mkt(M::FundingAboveMaximum, "one unit above the maximum");
    e.h.fund_market(&creator, &big, &mr, max)
        .expect_ok("exactly the maximum");
}
