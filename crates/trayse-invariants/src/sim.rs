//! Deterministic randomness, an off-chain model of the Markets trading
//! handler contract, and certified LMSR cost bounds.
//!
//! [`SimMarket`] applies exactly the steps the `buy`/`sell`/`claim_refund`
//! handler contracts in `programs/trayse-markets/src/instructions/` specify,
//! using `trayse-lmsr` (the same crate the program will use). INV-1 and
//! INV-11 tests replay random trades on-chain and require the program's
//! state to equal the model's, and every amount to sit on the vault's side
//! of the exact value certified by [`cost_bounds`].

use std::collections::BTreeMap;

use trayse_lmsr::math::{exp_neg_up, exp_pos_down};
use trayse_lmsr::{LmsrError, PriceBounds};
use trayse_markets::MarketsError;

/// SplitMix64: a tiny deterministic PRNG, so property tests need no extra
/// dependency and every failure is reproducible from its seed (the same
/// generator `crates/trayse-lmsr/tests/common` uses).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        assert!(lo <= hi);
        let span = hi - lo;
        if span == u64::MAX {
            return self.next_u64();
        }
        lo + self.next_u64() % (span + 1)
    }

    /// Roughly log-uniform in `lo..=hi`.
    pub fn log_range(&mut self, lo: u64, hi: u64) -> u64 {
        let lo = lo.max(1);
        let bits_lo = 64 - lo.leading_zeros();
        let bits_hi = 64 - hi.leading_zeros();
        let k = self.range(bits_lo as u64, bits_hi as u64) as u32;
        let cap = if k >= 64 {
            u64::MAX
        } else {
            (1u64 << k).min(hi)
        };
        self.range(lo, cap.max(lo))
    }

    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next_u64() % den < num
    }
}

/// `ceil(amount × bps / 10_000)`: the fee rule of the handler contracts.
pub fn fee(amount: u64, bps: u16) -> u64 {
    let num = amount as u128 * bps as u128;
    num.div_ceil(10_000) as u64
}

/// The Markets error an LMSR error maps to.
///
/// **Assumption (spec gap):** the handler contracts do not say which
/// program error `LmsrError::TradeTooSmall` becomes; this model uses
/// `TradeBelowMinimum`. The property tests never send such a trade, so no
/// test depends on the assumption except where noted.
pub fn map_lmsr(e: LmsrError) -> MarketsError {
    match e {
        LmsrError::PriceBoundExceeded => MarketsError::PriceBoundExceeded,
        LmsrError::Overflow => MarketsError::MathOverflow,
        LmsrError::InsufficientShares => MarketsError::InsufficientShares,
        LmsrError::ZeroAmount => MarketsError::ZeroAmount,
        LmsrError::TradeTooSmall => MarketsError::TradeBelowMinimum,
        LmsrError::InvalidOutcome => MarketsError::InvalidOutcome,
        LmsrError::InvalidOutcomeCount => MarketsError::InvalidOutcomeCount,
        LmsrError::SolvencyCheckFailed
        | LmsrError::ChargeCheckFailed
        | LmsrError::ReserveMismatch
        | LmsrError::InvalidLiquidity
        | LmsrError::InvalidPriceBounds => MarketsError::SolvencyCheckFailed,
    }
}

/// One holder in the model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimPosition {
    pub shares: Vec<u64>,
    pub cost_basis: Vec<u64>,
}

/// Result of a modelled buy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimBuy {
    pub shares: u64,
    pub fee: u64,
    /// `amount − fee`: credited to the reserve (plus rounding dust).
    pub net: u64,
}

/// Result of a modelled sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimSell {
    /// Proceeds out of the reserve before the fee.
    pub gross: u64,
    pub fee: u64,
    /// Paid to the seller.
    pub net: u64,
    /// Cost basis released (`basis_after_sale`).
    pub removed_basis: u64,
}

/// Off-chain model of one market under the Stage 2 handler contracts.
#[derive(Clone, Debug)]
pub struct SimMarket {
    pub n: usize,
    pub b: u64,
    pub q: Vec<u64>,
    pub reserve: u64,
    pub accrued_fees: u64,
    pub total_cost_basis: u64,
    /// Vault token balance.
    pub vault: u64,
    pub fee_bps: u16,
    pub min_trade: u64,
    pub bounds: PriceBounds,
    pub positions: BTreeMap<usize, SimPosition>,
}

impl SimMarket {
    /// The state `fund_market` creates.
    pub fn funded(
        n: usize,
        funding: u64,
        fee_bps: u16,
        min_trade: u64,
        bounds: PriceBounds,
    ) -> Self {
        let b = trayse_lmsr::liquidity_for_funding(funding, n).expect("funding");
        let q = vec![0; n];
        let reserve = trayse_lmsr::reserve(&q, b).expect("reserve");
        SimMarket {
            n,
            b,
            q,
            reserve,
            accrued_fees: 0,
            total_cost_basis: 0,
            vault: funding,
            fee_bps,
            min_trade,
            bounds,
            positions: BTreeMap::new(),
        }
    }

    /// `buy` per its handler contract (steps 3-5 of the `Buy` doc comment).
    pub fn buy(
        &mut self,
        who: usize,
        outcome: usize,
        amount: u64,
        min_shares: u64,
    ) -> Result<SimBuy, MarketsError> {
        if amount < self.min_trade {
            return Err(MarketsError::TradeBelowMinimum);
        }
        let fee = fee(amount, self.fee_bps);
        let net = amount - fee;
        let quote =
            trayse_lmsr::quote_buy(&self.q, self.b, self.reserve, outcome, net, &self.bounds)
                .map_err(map_lmsr)?;
        if quote.shares < min_shares {
            return Err(MarketsError::SlippageExceeded);
        }
        self.q[outcome] += quote.shares;
        self.reserve = quote.new_reserve;
        self.accrued_fees += fee;
        self.total_cost_basis += amount;
        self.vault += amount;
        let n = self.n;
        let p = self.positions.entry(who).or_insert_with(|| SimPosition {
            shares: vec![0; n],
            cost_basis: vec![0; n],
        });
        p.shares[outcome] += quote.shares;
        p.cost_basis[outcome] += amount;
        Ok(SimBuy {
            shares: quote.shares,
            fee,
            net,
        })
    }

    /// `sell` per its handler contract.
    pub fn sell(
        &mut self,
        who: usize,
        outcome: usize,
        shares: u64,
        min_proceeds: u64,
    ) -> Result<SimSell, MarketsError> {
        let held = self
            .positions
            .get(&who)
            .map(|p| p.shares[outcome])
            .unwrap_or(0);
        if shares > held {
            return Err(MarketsError::InsufficientShares);
        }
        let quote = trayse_lmsr::quote_sell(&self.q, self.b, self.reserve, outcome, shares)
            .map_err(map_lmsr)?;
        let gross = quote.amount;
        let fee = fee(gross, self.fee_bps);
        let net = gross - fee;
        if net < min_proceeds {
            return Err(MarketsError::SlippageExceeded);
        }
        let p = self.positions.get_mut(&who).expect("position");
        let (new_basis, removed) =
            trayse_lmsr::basis_after_sale(p.cost_basis[outcome], held, shares).expect("basis");
        p.shares[outcome] -= shares;
        p.cost_basis[outcome] = new_basis;
        self.q[outcome] -= shares;
        self.reserve = quote.new_reserve;
        self.accrued_fees += fee;
        self.total_cost_basis -= removed;
        self.vault -= net;
        Ok(SimSell {
            gross,
            fee,
            net,
            removed_basis: removed,
        })
    }

    /// Void refund of one holder (`claim_refund` contract): `void_refund(Σ
    /// basis, pool, total)` with `pool = reserve + accrued_fees` and the total
    /// fixed at settlement.
    pub fn refund(&self, who: usize) -> u64 {
        let basis: u64 = self
            .positions
            .get(&who)
            .map(|p| p.cost_basis.iter().sum())
            .unwrap_or(0);
        trayse_lmsr::void_refund(
            basis,
            self.reserve + self.accrued_fees,
            self.total_cost_basis,
        )
        .expect("refund")
    }

    /// `min(1, pool/total)` in ppm.
    pub fn refund_factor_ppm(&self) -> u32 {
        trayse_lmsr::refund_factor_ppm(self.reserve + self.accrued_fees, self.total_cost_basis)
    }
}

// ===========================================================================
// Certified bounds (the "exact maths" side of INV-1 and INV-11)
// ===========================================================================

const ONE: u128 = 1 << 64;

/// Certified `r >= C(q)` using exponentials only: `exp((r − m)/b) >=
/// Σ exp((q_j − m)/b)`, with each exponential rounded against the claim.
/// Independent of the logarithm `trayse-lmsr` uses (task 1.2.5).
pub fn certify_reserve(q: &[u64], b: u64, r: u64) -> bool {
    let m = *q.iter().max().unwrap();
    if r < m {
        return false;
    }
    let s_hi: u128 = q
        .iter()
        .map(|&x| {
            let x_lo = (((m - x) as u128) << 64) / b as u128;
            exp_neg_up(x_lo)
        })
        .sum();
    let y_lo = (((r - m) as u128) << 64) / b as u128;
    match exp_pos_down(y_lo) {
        Some(v) => v >= s_hi,
        None => true, // exp overflows Q64.64: far above any sum of <= 8 terms
    }
}

/// `(lo, hi)` bounds of `C(q)` in Q64.64 (`lo <= C(q) × 2^64 <= hi`), from
/// `trayse_lmsr::cost_bounds_q64` (validated against a 100-digit reference
/// in Phase 1.2: 0 wrong-side results over 521,664 points).
pub fn cost_bounds(q: &[u64], b: u64) -> (i128, i128) {
    let (m, lo, hi) = trayse_lmsr::cost_bounds_q64(q, b).expect("cost bounds");
    let base = (m as i128) * ONE as i128;
    (base + lo as i128, base + hi as i128)
}

/// True if `charged` provably covers the exact cost `C(after) − C(before)`.
pub fn charge_covers_exact_cost(before: &[u64], after: &[u64], b: u64, charged: u64) -> bool {
    let (lo_before, _) = cost_bounds(before, b);
    let (_, hi_after) = cost_bounds(after, b);
    (charged as i128) * ONE as i128 >= hi_after - lo_before
}

/// True if `paid` is provably at most the exact proceeds `C(before) −
/// C(after)`.
pub fn payment_within_exact_proceeds(before: &[u64], after: &[u64], b: u64, paid: u64) -> bool {
    let (lo_before, _) = cost_bounds(before, b);
    let (_, hi_after) = cost_bounds(after, b);
    (paid as i128) * ONE as i128 <= lo_before - hi_after
}

/// True if `refund <= basis × pool / total` exactly (and `<= basis`).
pub fn refund_within_exact(refund: u64, basis: u64, pool: u64, total: u64) -> bool {
    if refund > basis {
        return false;
    }
    if total <= pool {
        return true;
    }
    refund as u128 * total as u128 <= basis as u128 * pool as u128
}
