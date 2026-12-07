//! Driving real `buy` and `sell` instructions against the [`SimMarket`]
//! model: every trade is sent on-chain and the program's resulting state
//! must equal the model's exactly (INV-1, INV-11).

use anchor_lang::prelude::Pubkey;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_lmsr::PriceBounds;
use trayse_markets::{self as mkt, MarketsError};

use crate::fixtures;
use crate::flows::{Env, MarketRef, MarketSpec, WEEK};
use crate::harness::{markets_code, TxAssert};
use crate::sim::{Rng, SimBuy, SimMarket, SimSell};

/// A trader wallet.
pub struct Trader {
    pub kp: Keypair,
    pub ta: Pubkey,
}

/// A market, its model and its traders.
pub struct Book {
    pub mr: MarketRef,
    pub sim: SimMarket,
    pub traders: Vec<Trader>,
}

/// One trade request.
#[derive(Clone, Copy, Debug)]
pub enum Trade {
    Buy {
        who: usize,
        outcome: usize,
        amount: u64,
        min_shares: u64,
    },
    Sell {
        who: usize,
        outcome: usize,
        shares: u64,
        min_proceeds: u64,
    },
}

/// What a trade did, for the invariant checks.
#[derive(Clone, Debug)]
pub struct Observed {
    pub trade: Trade,
    pub q_before: Vec<u64>,
    pub q_after: Vec<u64>,
    pub reserve_before: u64,
    pub reserve_after: u64,
    pub b: u64,
    pub buy: Option<SimBuy>,
    pub sell: Option<SimSell>,
    /// The error, when the model (and therefore the program) rejects it.
    pub rejected: Option<MarketsError>,
}

impl Observed {
    /// True if the trade was rejected with exactly `e`.
    pub fn rejected_with(&self, e: MarketsError) -> bool {
        self.rejected.map(markets_code) == Some(markets_code(e))
    }

    /// True if the trade succeeded.
    pub fn succeeded(&self) -> bool {
        self.rejected.is_none()
    }
}

impl Env {
    /// A seeded open market with `n` outcomes on the test-only
    /// multi-outcome template (its Registered record included), its model,
    /// and `traders` wallets holding `each` collateral. Trades on it are
    /// real instructions.
    pub fn seeded_book(&mut self, n: u8, funding: u64, traders: usize, each: u64) -> Book {
        let cutoff = self.h.now() + WEEK;
        let creator = self.creator.pubkey();
        let mr = self.seed_market(
            &creator,
            &MarketSpec::multi_public(cutoff, n),
            Some(funding),
        );
        self.book_for(mr, funding, traders, each)
    }

    /// The model and traders for an already open market funded with
    /// `funding` under [`fixtures::app_params`].
    pub fn book_for(&mut self, mr: MarketRef, funding: u64, traders: usize, each: u64) -> Book {
        let p = fixtures::app_params(&self.h);
        let sim = SimMarket::funded(
            mr.outcome_count as usize,
            funding,
            p.fee_rate_bps,
            p.min_trade,
            PriceBounds {
                min_ppm: p.price_min_ppm,
                max_ppm: p.price_max_ppm,
            },
        );
        let traders = (0..traders)
            .map(|_| {
                let (kp, ta) = self.trader(each);
                Trader { kp, ta }
            })
            .collect();
        Book { mr, sim, traders }
    }

    /// Sends `t` on-chain, checks the outcome against the model, and
    /// applies it to the model. On success the program state must equal the
    /// model; on rejection the program must fail with the model's error and
    /// change nothing.
    pub fn trade(&mut self, book: &mut Book, t: Trade) -> Observed {
        let q_before = book.sim.q.clone();
        let reserve_before = book.sim.reserve;
        let mut next = book.sim.clone();
        let (expected_buy, expected_sell, expected_err) = match t {
            Trade::Buy {
                who,
                outcome,
                amount,
                min_shares,
            } => match next.buy(who, outcome, amount, min_shares) {
                Ok(b) => (Some(b), None, None),
                Err(e) => (None, None, Some(e)),
            },
            Trade::Sell {
                who,
                outcome,
                shares,
                min_proceeds,
            } => match next.sell(who, outcome, shares, min_proceeds) {
                Ok(s) => (None, Some(s), None),
                Err(e) => (None, None, Some(e)),
            },
        };
        let market_before = self.h.data(&book.mr.market);
        let vault_before = self.h.balance(&book.mr.vault);
        let (who, ix) = match t {
            Trade::Buy {
                who,
                outcome,
                amount,
                min_shares,
            } => {
                let tr = &book.traders[who];
                (
                    who,
                    self.h.buy_ix(
                        &tr.kp.pubkey(),
                        &tr.ta,
                        &book.mr,
                        outcome as u8,
                        amount,
                        min_shares,
                    ),
                )
            }
            Trade::Sell {
                who,
                outcome,
                shares,
                min_proceeds,
            } => {
                let tr = &book.traders[who];
                (
                    who,
                    self.h.sell_ix(
                        &tr.kp.pubkey(),
                        &tr.ta,
                        &book.mr,
                        outcome as u8,
                        shares,
                        min_proceeds,
                    ),
                )
            }
        };
        let trader_before = self.h.balance(&book.traders[who].ta);
        let signer = book.traders[who].kp.insecure_clone();
        let result = self.h.send(&[ix], &[&signer]);
        match expected_err {
            Some(err) => {
                result.expect_mkt(err, &format!("{t:?}"));
                assert_eq!(
                    self.h.data(&book.mr.market),
                    market_before,
                    "{t:?}: rejected trade changed the market"
                );
                assert_eq!(
                    self.h.balance(&book.mr.vault),
                    vault_before,
                    "{t:?}: rejected trade moved vault funds"
                );
            }
            None => {
                result.expect_ok(&format!("{t:?}"));
                book.sim = next;
                assert_matches_model(self, book);
                let paid = match (expected_buy, expected_sell, t) {
                    (Some(_), _, Trade::Buy { amount, .. }) => {
                        trader_before - self.h.balance(&book.traders[who].ta) == amount
                    }
                    (_, Some(s), _) => {
                        self.h.balance(&book.traders[who].ta) - trader_before == s.net
                    }
                    _ => unreachable!(),
                };
                assert!(paid, "{t:?}: trader balance moved by the wrong amount");
            }
        }
        Observed {
            trade: t,
            q_before,
            q_after: book.sim.q.clone(),
            reserve_before,
            reserve_after: book.sim.reserve,
            b: book.sim.b,
            buy: expected_buy,
            sell: expected_sell,
            rejected: expected_err,
        }
    }

    /// A random trade: mostly buys of log-uniform size (some far past the
    /// price band), and sales of part or all of a holding.
    pub fn random_trade(&self, rng: &mut Rng, book: &Book) -> Trade {
        let n = book.sim.n;
        let who = rng.range(0, book.traders.len() as u64 - 1) as usize;
        let holding: Vec<(usize, u64)> = book
            .sim
            .positions
            .get(&who)
            .map(|p| {
                p.shares
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, s)| *s > 0)
                    .collect()
            })
            .unwrap_or_default();
        if !holding.is_empty() && rng.chance(2, 5) {
            let (outcome, held) = holding[rng.range(0, holding.len() as u64 - 1) as usize];
            let shares = if rng.chance(1, 3) {
                held
            } else {
                rng.range(1, held)
            };
            return Trade::Sell {
                who,
                outcome,
                shares,
                min_proceeds: 0,
            };
        }
        let outcome = rng.range(0, n as u64 - 1) as usize;
        let b = book.sim.b;
        let amount = if rng.chance(1, 10) {
            rng.range(10 * b, 20 * b) // past the band: PriceBoundExceeded
        } else {
            rng.log_range(book.sim.min_trade, 2 * b)
        };
        Trade::Buy {
            who,
            outcome,
            amount,
            min_shares: 0,
        }
    }
}

/// The program's market, vault and positions equal the model.
pub fn assert_matches_model(e: &Env, book: &Book) {
    let m: mkt::Market = e.h.market(&book.mr);
    let n = book.sim.n;
    assert_eq!(&m.q[..n], &book.sim.q[..], "q");
    assert!(
        m.q[n..].iter().all(|x| *x == 0),
        "unused outcome slots stay 0"
    );
    assert_eq!(m.reserve, book.sim.reserve, "reserve");
    assert_eq!(m.accrued_fees, book.sim.accrued_fees, "accrued fees");
    assert_eq!(
        m.total_cost_basis, book.sim.total_cost_basis,
        "total cost basis"
    );
    assert_eq!(m.b, book.sim.b, "b");
    assert_eq!(e.h.balance(&book.mr.vault), book.sim.vault, "vault balance");
    for (who, sp) in &book.sim.positions {
        let p =
            e.h.position(&book.mr, &book.traders[*who].kp.pubkey())
                .expect("position exists");
        assert_eq!(
            &p.shares[..n],
            &sp.shares[..],
            "position shares of trader {who}"
        );
        assert_eq!(
            &p.cost_basis[..n],
            &sp.cost_basis[..],
            "position cost basis of trader {who}"
        );
    }
}

/// Applies `t` to a copy of `sim` (model only).
pub fn apply(sim: &mut SimMarket, t: Trade) -> Result<(), MarketsError> {
    match t {
        Trade::Buy {
            who,
            outcome,
            amount,
            min_shares,
        } => sim.buy(who, outcome, amount, min_shares).map(|_| ()),
        Trade::Sell {
            who,
            outcome,
            shares,
            min_proceeds,
        } => sim.sell(who, outcome, shares, min_proceeds).map(|_| ()),
    }
}

/// A trade history after which a void would pay refunds at a factor **just
/// below 1** (`990_000 <= factor < 1_000_000` ppm): the §16.9 situation where
/// the refund pool cannot cover every cost basis. Model only; the tests
/// replay it on-chain.
///
/// Shape (two outcomes, traders 0 to 3): trader 0 pushes outcome 0 up;
/// trader 1 buys outcome 0 at the high price; trader 0 sells out at a
/// profit; traders 2 and 3 do the same on outcome 1. Traders 1 and 3 are
/// left holding shares bought expensively, so their cost basis exceeds what
/// the reserve covers. The size `k` of the expensive purchases is scanned
/// upward until the factor first drops below 1.
pub fn near_one_refund_history(base: &SimMarket) -> Option<(Vec<Trade>, SimMarket)> {
    assert_eq!(base.n, 2, "the scenario uses two outcomes");
    let funding_scale = base.reserve; // = funding for an empty market
    let push = funding_scale * 23 / 10;
    let step = (funding_scale / 2_000).max(base.min_trade);
    let mut k = base.min_trade;
    while k <= funding_scale * 40 {
        let mut sim = base.clone();
        let mut trades = vec![
            Trade::Buy {
                who: 0,
                outcome: 0,
                amount: push,
                min_shares: 0,
            },
            Trade::Buy {
                who: 1,
                outcome: 0,
                amount: k,
                min_shares: 0,
            },
        ];
        let ok = trades.iter().all(|t| apply(&mut sim, *t).is_ok());
        if ok {
            let s0 = sim.positions[&0].shares[0];
            let sell0 = Trade::Sell {
                who: 0,
                outcome: 0,
                shares: s0,
                min_proceeds: 0,
            };
            let b2 = Trade::Buy {
                who: 2,
                outcome: 1,
                amount: push,
                min_shares: 0,
            };
            let b3 = Trade::Buy {
                who: 3,
                outcome: 1,
                amount: k,
                min_shares: 0,
            };
            if apply(&mut sim, sell0).is_ok()
                && apply(&mut sim, b2).is_ok()
                && apply(&mut sim, b3).is_ok()
            {
                let s2 = sim.positions[&2].shares[1];
                let sell2 = Trade::Sell {
                    who: 2,
                    outcome: 1,
                    shares: s2,
                    min_proceeds: 0,
                };
                if apply(&mut sim, sell2).is_ok() {
                    trades.extend([sell0, b2, b3, sell2]);
                    let f = sim.refund_factor_ppm();
                    if f < 1_000_000 {
                        return (f >= 990_000).then_some((trades, sim));
                    }
                }
            }
        }
        k += step;
    }
    None
}
