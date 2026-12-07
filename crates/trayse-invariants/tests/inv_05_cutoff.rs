//! INV-5. No trading after market closure.
//!
//! §27: `buy` and `sell` fail when the clock is at or after the trading
//! cut-off. The check is the first step of both handlers (Phase 2.3).

use std::collections::BTreeSet;

use solana_signer::Signer;
use trayse_invariants::flows::{Env, MarketSpec, WEEK};
use trayse_invariants::harness;
use trayse_invariants::harness::{TxAssert, USDC};
use trayse_invariants::idl;
use trayse_markets::MarketsError as M;

// ---------------------------------------------------------------- Accept

/// Accept: a trade one second before the cut-off succeeds; at the
/// cut-off, and after it, `buy` and `sell` fail and change nothing.
#[test]
#[ignore = "phase 2.3"]
fn accept_trade_one_second_before_cutoff_succeeds_at_cutoff_fails() {
    let mut e = Env::real_or_panic(harness!());
    let cutoff = e.h.now() + WEEK;
    let mr = e.open_market_or_panic(&MarketSpec::crypto_public(cutoff), 100 * USDC);
    let (t, ta) = e.trader(1_000 * USDC);
    e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0)
        .expect_ok("buy well before the cut-off");

    e.h.set_time(cutoff - 1);
    e.h.buy(&t, &ta, &mr, 1, 10 * USDC, 0)
        .expect_ok("buy one second before the cut-off");
    let held = e.h.position(&mr, &t.pubkey()).unwrap().shares[0];
    e.h.sell(&t, &ta, &mr, 0, held / 2, 0)
        .expect_ok("sell one second before the cut-off");

    for at in [cutoff, cutoff + 1, cutoff + WEEK] {
        e.h.set_time(at);
        let market = e.h.data(&mr.market);
        let vault = e.h.balance(&mr.vault);
        e.h.buy(&t, &ta, &mr, 0, 10 * USDC, 0).expect_mkt(
            M::TradingCutoffPassed,
            &format!("buy at cut-off {:+}", at - cutoff),
        );
        e.h.sell(&t, &ta, &mr, 0, 1, 0).expect_mkt(
            M::TradingCutoffPassed,
            &format!("sell at cut-off {:+}", at - cutoff),
        );
        assert_eq!(e.h.data(&mr.market), market);
        assert_eq!(e.h.balance(&mr.vault), vault);
    }
}

// ---------------------------------------------------------------- Negative

/// Negative: no instruction changes the cut-off. From the IDLs, the
/// cut-off is an argument only of the two instructions that create a
/// registration (`register_resolution`) or a market (`create_market`);
/// INV-2's accept test checks the stored value never changes. Passes today.
#[test]
fn negative_no_instruction_changes_the_cutoff() {
    let fields = ["trading_cutoff", "cutoff"];
    assert_eq!(
        idl::instructions_accepting(idl::RESOLUTION_IDL, &fields),
        BTreeSet::from(["register_resolution".to_string()])
    );
    assert_eq!(
        idl::instructions_accepting(idl::MARKETS_IDL, &fields),
        BTreeSet::from(["create_market".to_string()])
    );
}
