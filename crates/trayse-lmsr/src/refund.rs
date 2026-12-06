//! Void refunds: cost-basis refunds, scaled down pro rata when the pool cannot
//! cover them in full (spec §16.9, recommended rule):
//!
//! ```text
//! pool    = R + accrued fees
//! factor  = min(1, pool / total cost basis of all open positions)
//! refund  = floor(position cost basis × factor)
//! creator = pool − Σ refunds
//! ```
//!
//! `pool` and `total_cost_basis` are fixed when the market is voided; each
//! holder then claims independently. Because every refund rounds down,
//! `Σ refunds <= pool` whatever the claim order, so the last claimant can
//! always be paid (INV-11 boundary).
//!
//! **Invariant the Markets program must keep:** the market's stored total
//! cost basis equals the sum of its open positions' cost bases at all times
//! (`market total == Σ open position bases`). Buys add exactly the amount
//! added to the position; sales subtract exactly the `removed` value returned
//! by [`basis_after_sale`], never a separately rounded figure. If the total
//! drifted below the sum, `void_refund` could use factor 1 and over-refund.

/// Refund for one position. `cost_basis` must be part of `total_cost_basis`.
///
/// * `total_cost_basis <= pool`: factor 1, the full cost basis is refunded.
/// * otherwise: `floor(cost_basis * pool / total_cost_basis)`.
///
/// Returns `None` if `cost_basis > total_cost_basis` (caller bug).
pub fn void_refund(cost_basis: u64, pool: u64, total_cost_basis: u64) -> Option<u64> {
    if cost_basis > total_cost_basis {
        return None;
    }
    if total_cost_basis <= pool {
        return Some(cost_basis);
    }
    // pool < total, so the quotient is < cost_basis and fits in u64.
    let r = crate::fixed::mul64(cost_basis, pool) / total_cost_basis as u128;
    u64::try_from(r).ok()
}

/// The refund factor `min(1, pool / total)` in parts per million, rounded down.
/// For display only; refunds use the exact ratio in [`void_refund`].
pub fn refund_factor_ppm(pool: u64, total_cost_basis: u64) -> u32 {
    if total_cost_basis <= pool {
        return crate::lmsr::PPM;
    }
    (crate::fixed::mul64(pool, crate::lmsr::PPM as u64) / total_cost_basis as u128) as u32
}

/// Cost basis after selling `sold` of `held` shares, average-cost method
/// (spec §16.6 step 5 and §16.9). Returns `(new_basis, removed)` with
/// `new_basis + removed == basis` exactly. The basis is reduced in proportion
/// and the remaining basis is rounded **down**, so refunds can only shrink.
/// Subtract exactly `removed` from the market's total cost basis to keep
/// `market total == Σ open position bases`.
pub fn basis_after_sale(basis: u64, held: u64, sold: u64) -> Option<(u64, u64)> {
    if sold > held || held == 0 {
        return None;
    }
    let remaining = held - sold;
    let r = crate::fixed::mul64(basis, remaining) / held as u128;
    // remaining <= held, so r <= basis and the subtraction cannot underflow.
    let new_basis = u64::try_from(r).ok()?;
    Some((new_basis, basis - new_basis))
}
