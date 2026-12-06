//! WebAssembly bindings for `trayse-lmsr` (task 1.2.10).
//!
//! Thin wrappers only: every number is computed by the same integer code the
//! on-chain program runs, so quotes match it exactly. Amounts and share counts
//! are `u64` (JavaScript `BigInt`); share vectors are `BigUint64Array`.
//!
//! Errors are thrown as `Error("LmsrError:<code>:<name>")` with the stable code
//! from [`trayse_lmsr::LmsrError::code`].

use trayse_lmsr::{LmsrError, PriceBounds, Quote};
use wasm_bindgen::prelude::*;

fn err(e: LmsrError) -> JsError {
    JsError::new(&format!("LmsrError:{}:{:?}", e.code(), e))
}

fn quote_vec(x: Quote) -> Vec<u64> {
    vec![x.shares, x.amount, x.new_reserve, x.dust]
}

fn bounds(min_ppm: u32, max_ppm: u32) -> PriceBounds {
    PriceBounds { min_ppm, max_ppm }
}

/// The reserve a state must hold, `ceil(C_up(q))`.
#[wasm_bindgen]
pub fn reserve(q: &[u64], b: u64) -> Result<u64, JsError> {
    trayse_lmsr::reserve(q, b).map_err(err)
}

/// `floor(C_down(q))`, a lower bound of the cost function.
#[wasm_bindgen(js_name = costFloor)]
pub fn cost_floor(q: &[u64], b: u64) -> Result<u64, JsError> {
    trayse_lmsr::cost_floor(q, b).map_err(err)
}

/// Funding needed for liquidity `b` with `n` outcomes, rounded up.
#[wasm_bindgen(js_name = fundingForLiquidity)]
pub fn funding_for_liquidity(b: u64, n: u32) -> Result<u64, JsError> {
    trayse_lmsr::funding_for_liquidity(b, n as usize).map_err(err)
}

/// Largest `b` that `funding` pays for with `n` outcomes.
#[wasm_bindgen(js_name = liquidityForFunding)]
pub fn liquidity_for_funding(funding: u64, n: u32) -> Result<u64, JsError> {
    trayse_lmsr::liquidity_for_funding(funding, n as usize).map_err(err)
}

/// `[lo, hi]` bounds of the price of `outcome`, in parts per million.
#[wasm_bindgen(js_name = priceBoundsPpm)]
pub fn price_bounds_ppm(q: &[u64], b: u64, outcome: u32) -> Result<Vec<u32>, JsError> {
    let (lo, hi) = trayse_lmsr::price_bounds_ppm(q, b, outcome as usize).map_err(err)?;
    Ok(vec![lo, hi])
}

/// Buy by amount. Returns `[shares, amount, newReserve, dust]`.
#[wasm_bindgen(js_name = quoteBuy)]
pub fn quote_buy(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: u32,
    amount: u64,
    min_ppm: u32,
    max_ppm: u32,
) -> Result<Vec<u64>, JsError> {
    trayse_lmsr::quote_buy(
        q,
        b,
        reserve,
        outcome as usize,
        amount,
        &bounds(min_ppm, max_ppm),
    )
    .map(quote_vec)
    .map_err(err)
}

/// Buy a number of shares. Returns `[shares, amount, newReserve, dust]`.
#[wasm_bindgen(js_name = quoteBuyShares)]
pub fn quote_buy_shares(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: u32,
    shares: u64,
    min_ppm: u32,
    max_ppm: u32,
) -> Result<Vec<u64>, JsError> {
    trayse_lmsr::quote_buy_shares(
        q,
        b,
        reserve,
        outcome as usize,
        shares,
        &bounds(min_ppm, max_ppm),
    )
    .map(quote_vec)
    .map_err(err)
}

/// Sell shares. Returns `[shares, amount, newReserve, dust]`. No price band:
/// sales are never blocked by it (P9). `amount` may be 0 for a tiny sale.
#[wasm_bindgen(js_name = quoteSell)]
pub fn quote_sell(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: u32,
    shares: u64,
) -> Result<Vec<u64>, JsError> {
    trayse_lmsr::quote_sell(q, b, reserve, outcome as usize, shares)
        .map(quote_vec)
        .map_err(err)
}

/// Void refund for one position (§16.9), rounded down.
#[wasm_bindgen(js_name = voidRefund)]
pub fn void_refund(cost_basis: u64, pool: u64, total_cost_basis: u64) -> Result<u64, JsError> {
    trayse_lmsr::void_refund(cost_basis, pool, total_cost_basis)
        .ok_or_else(|| JsError::new("cost basis exceeds total"))
}
