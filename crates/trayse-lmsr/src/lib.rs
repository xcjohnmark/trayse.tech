//! LMSR market-maker mathematics for Trayse (spec §16.3–16.11).
//!
//! * `no_std`, no allocation, no floating point (enforced by
//!   `clippy::float_arithmetic` outside tests), no `unsafe`.
//! * Fixed point is unsigned Q64.64 in a `u128` ([`fixed`]); `exp` and `ln`
//!   ([`math`]) each return a guaranteed lower or upper bound.
//! * Every trade quote rounds in the vault's favour and is re-verified with an
//!   independent, exponential-only certificate before it is returned
//!   ([`lmsr`]). Overflow is an error, never a wrap.
//!
//! See `README.md` for precision, error bounds and compute figures.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::float_arithmetic))]
#![deny(missing_docs)]

mod constants;
pub mod fixed;
pub mod lmsr;
pub mod math;
pub mod refund;

pub use lmsr::{
    cost_bounds_q64, cost_floor, funding_for_liquidity, liquidity_for_funding, price_bounds_ppm,
    quote_buy, quote_buy_shares, quote_sell, reserve, LmsrError, PriceBounds, Quote, MAX_LIQUIDITY,
    MAX_OUTCOMES, MIN_LIQUIDITY, MIN_OUTCOMES, PPM,
};
pub use refund::{basis_after_sale, refund_factor_ppm, void_refund};
