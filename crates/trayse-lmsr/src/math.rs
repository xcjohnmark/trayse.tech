//! Exponential and natural logarithm in Q64.64 with directed rounding.
//!
//! Every function returns a value on a guaranteed side of the true result:
//! `*_down` never exceeds it and `*_up` is never below it. The guarantee comes
//! from the construction, not from testing:
//!
//! * all constants are stored as a floor and a ceiling (`constants.rs`),
//! * every intermediate step rounds in the direction that keeps the bound,
//! * every polynomial is evaluated with non-negative terms only, so rounding
//!   each term down (or up) rounds the whole sum down (or up),
//! * series truncation error is added to upper bounds as an explicit constant.
//!
//! The dense-grid comparison against a 100-digit reference (see
//! `scripts/check_reference.py`) confirms the sides and measures the error.

use crate::constants::{
    ATANH_COEFF_HI, ATANH_COEFF_LO, EXP_TABLE_HI, EXP_TABLE_LO, EXP_TAYLOR_HI, EXP_TAYLOR_LO,
    LN2_HI, LN2_LO, LN_RECIP, LN_RECIP_LOG_HI, LN_RECIP_LOG_LO,
};
use crate::fixed::{mul64, mul_down, mul_up, shl_checked, shr_ceil, shr_floor, ONE};

/// Above this argument `exp(-x) < 2^-64`: `exp_neg_down` returns 0 and
/// `exp_neg_up` returns the smallest positive value (one raw unit).
pub const EXP_NEG_UNDERFLOW: u128 = 46 << 64;
/// Largest argument accepted by `exp_pos_*` (`e^43 < 2^63`).
pub const EXP_POS_MAX: u128 = 43 << 64;

/// Width of a range-reduction step: 1/32 in Q64.64 is `2^59`.
const STEP_BITS: u32 = 59;
const STEP_MASK: u128 = (1 << STEP_BITS) - 1;
/// Truncation bound of the degree-8 Taylor polynomial for `e^s`, `0 <= s < 1/32`,
/// in raw units: `s^9/9! * 1/(1 - s/10) < 1.45 * 2^-64`, rounded up to 2.
const EXP_TAYLOR_TAIL: u128 = 2;
/// Truncation bound of the atanh series for `ln w` after the `t^9/9` term,
/// `t < 1/64`: `2 t^11 / 11 / (1 - t^2) < 2^-68`, rounded up to 1 raw unit.
const ATANH_TAIL: u128 = 1;
/// `floor(2^32 / ln 2)`. Only used for an initial estimate that is then
/// corrected exactly, so it needs no directed rounding.
const INV_LN2_Q32: u128 = 6_196_328_018;

/// `e^r` for `0 <= r < 0.75`, as a floor (`up = false`) or ceiling (`up = true`).
///
/// `r = j/32 + s` with `0 <= s < 1/32`; `e^r = e^(j/32) * e^s`, the first factor
/// from a table, the second from a degree-8 Taylor polynomial.
#[inline]
fn exp_small(r: u128, up: bool) -> Option<u128> {
    let j = (r >> STEP_BITS) as usize;
    if j >= EXP_TABLE_LO.len() {
        return None;
    }
    let s = r & STEP_MASK;
    let (coeff, table) = if up {
        (&EXP_TAYLOR_HI, EXP_TABLE_HI[j])
    } else {
        (&EXP_TAYLOR_LO, EXP_TABLE_LO[j])
    };
    let mut h = coeff[8];
    let mut n = 8;
    while n > 0 {
        n -= 1;
        let p = if up { mul_up(s, h)? } else { mul_down(s, h)? };
        h = coeff[n].checked_add(p)?;
    }
    if up {
        if s != 0 {
            h = h.checked_add(EXP_TAYLOR_TAIL)?;
        }
        mul_up(table, h)
    } else {
        mul_down(table, h)
    }
}

/// Smallest `k` with `k * LN2_LO >= x` (so `k * ln 2 >= x` as well).
#[inline]
fn ceil_div_ln2(x: u128) -> u32 {
    let mut k = (((x >> 32) * INV_LN2_Q32) >> 64) as u64;
    while mul64(k, LN2_LO as u64) < x {
        k += 1;
    }
    while k > 0 && mul64(k - 1, LN2_LO as u64) >= x {
        k -= 1;
    }
    k as u32
}

/// Largest `k` with `k * LN2_HI <= x` (so `k * ln 2 <= x` as well).
#[inline]
fn floor_div_ln2(x: u128) -> u32 {
    let mut k = (((x >> 32) * INV_LN2_Q32) >> 64) as u64;
    while mul64(k + 1, LN2_HI as u64) <= x {
        k += 1;
    }
    while k > 0 && mul64(k, LN2_HI as u64) > x {
        k -= 1;
    }
    k as u32
}

/// Lower bound of `e^(-x)` for `x >= 0` (Q64.64).
///
/// Uses `e^(-x) = e^(k ln2 - x) * 2^-k` with `k = ceil(x / ln 2)`, so the
/// reduced argument is non-negative and the Taylor series has only positive
/// terms.
pub fn exp_neg_down(x: u128) -> u128 {
    if x == 0 {
        return ONE;
    }
    if x >= EXP_NEG_UNDERFLOW {
        return 0;
    }
    let k = ceil_div_ln2(x);
    // k * ln2 - x >= k * LN2_LO - x >= 0: a lower bound of the reduced argument.
    let r = mul64(k as u64, LN2_LO as u64) - x;
    match exp_small(r, false) {
        Some(v) => shr_floor(v, k),
        // Unreachable for x < EXP_NEG_UNDERFLOW; 0 is always a valid lower bound.
        None => 0,
    }
}

/// Upper bound of `e^(-x)` for `x >= 0` (Q64.64). Never returns 0.
pub fn exp_neg_up(x: u128) -> u128 {
    if x == 0 {
        return ONE;
    }
    if x >= EXP_NEG_UNDERFLOW {
        return 1;
    }
    let k = ceil_div_ln2(x);
    // k * LN2_HI - x >= k * ln2 - x: an upper bound of the reduced argument.
    let r = mul64(k as u64, LN2_HI as u64) - x;
    match exp_small(r, true) {
        Some(v) => shr_ceil(v, k).max(1),
        // Unreachable for x < EXP_NEG_UNDERFLOW; 1.0 bounds e^(-x) for x >= 0.
        None => ONE,
    }
}

/// Lower bound of `e^x` for `0 <= x <= EXP_POS_MAX`. `None` above the range.
pub fn exp_pos_down(x: u128) -> Option<u128> {
    if x == 0 {
        return Some(ONE);
    }
    if x > EXP_POS_MAX {
        return None;
    }
    let k = floor_div_ln2(x);
    // x - k * LN2_HI <= x - k * ln2: a lower bound, and >= 0 by the choice of k.
    let r = x - mul64(k as u64, LN2_HI as u64);
    shl_checked(exp_small(r, false)?, k)
}

/// Upper bound of `e^x` for `0 <= x <= EXP_POS_MAX`. `None` above the range.
pub fn exp_pos_up(x: u128) -> Option<u128> {
    if x == 0 {
        return Some(ONE);
    }
    if x > EXP_POS_MAX {
        return None;
    }
    let k = floor_div_ln2(x);
    // x - k * LN2_LO >= x - k * ln2: an upper bound.
    let r = x - mul64(k as u64, LN2_LO as u64);
    shl_checked(exp_small(r, true)?, k)
}

/// Bound of `ln y` for `y >= 1` (Q64.64). `None` if `y < 1`.
///
/// `y = 2^k * z`, `1 <= z < 2`; `z = w / R_j` with a table reciprocal `R_j`
/// chosen so `1 <= w < 1 + 1/32 + 2^-60`; `ln w = 2 atanh((w-1)/(w+1))`, a
/// series with only positive terms.
fn ln_impl(y: u128, up: bool) -> Option<u128> {
    if y < ONE {
        return None;
    }
    if y == ONE {
        return Some(0);
    }
    let k = 63 - y.leading_zeros(); // msb index - 64, in 0..=63
    let z_lo = y >> k;
    let lost = y & ((1u128 << k) - 1);
    let z = if up { z_lo + (lost != 0) as u128 } else { z_lo };
    let j = ((z_lo - ONE) >> STEP_BITS) as usize; // 0..=31
    let recip = LN_RECIP[j];
    // w >= 1 exactly: z >= 1 + j/32 and recip >= 32/(32+j).
    let w = if up {
        mul_up(z, recip)?
    } else {
        mul_down(z, recip)?
    };
    let v = w.checked_sub(ONE)?;
    if v >> 64 != 0 {
        return None;
    }
    // t = v / (2 + v) is increasing in v, so rounding v and the division in
    // the same direction keeps the bound.
    let num = v << 64;
    let den = 2 * ONE + v;
    let t = if up {
        num / den + (num % den != 0) as u128
    } else {
        num / den
    };
    let u = if up { mul_up(t, t)? } else { mul_down(t, t)? };
    let c = if up { &ATANH_COEFF_HI } else { &ATANH_COEFF_LO };
    let mut h = c[4];
    let mut n = 4;
    while n > 0 {
        n -= 1;
        let p = if up { mul_up(u, h)? } else { mul_down(u, h)? };
        h = c[n].checked_add(p)?;
    }
    let ln_w = if up {
        mul_up(t, h)?.checked_mul(2)?.checked_add(ATANH_TAIL)?
    } else {
        mul_down(t, h)?.checked_mul(2)?
    };
    let (ln2, recip_log) = if up {
        (LN2_HI, LN_RECIP_LOG_HI[j])
    } else {
        (LN2_LO, LN_RECIP_LOG_LO[j])
    };
    mul64(k as u64, ln2 as u64)
        .checked_add(recip_log)?
        .checked_add(ln_w)
}

/// Lower bound of `ln y` for `y >= 1`. `None` if `y < 1`.
pub fn ln_down(y: u128) -> Option<u128> {
    ln_impl(y, false)
}

/// Upper bound of `ln y` for `y >= 1`. `None` if `y < 1`.
pub fn ln_up(y: u128) -> Option<u128> {
    ln_impl(y, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_points() {
        assert_eq!(exp_neg_down(0), ONE);
        assert_eq!(exp_neg_up(0), ONE);
        assert_eq!(exp_pos_down(0), Some(ONE));
        assert_eq!(exp_pos_up(0), Some(ONE));
        assert_eq!(ln_down(ONE), Some(0));
        assert_eq!(ln_up(ONE), Some(0));
        assert_eq!(ln_down(ONE - 1), None);
        assert_eq!(exp_pos_up(EXP_POS_MAX + 1), None);
        assert_eq!(exp_neg_down(u128::MAX), 0);
        assert_eq!(exp_neg_up(u128::MAX), 1);
    }

    #[test]
    fn bounds_are_ordered_and_tight() {
        let mut x: u128 = 1;
        while x < EXP_POS_MAX {
            let lo = exp_neg_down(x);
            let hi = exp_neg_up(x);
            assert!(lo <= hi && hi - lo <= 64, "exp_neg {x}: {lo} {hi}");
            let lo = exp_pos_down(x).unwrap();
            let hi = exp_pos_up(x).unwrap();
            assert!(lo <= hi, "exp_pos {x}");
            // Relative width below 2^-56.
            assert!((hi - lo) <= (lo >> 56) + 64, "exp_pos {x}: {lo} {hi}");
            x = x * 3 / 2 + 7;
        }
        let mut y: u128 = ONE + 1;
        while y < u128::MAX / 2 {
            let lo = ln_down(y).unwrap();
            let hi = ln_up(y).unwrap();
            assert!(lo <= hi && hi - lo <= 256, "ln {y}: {lo} {hi}");
            y = y + y / 4 + 3;
        }
    }

    #[test]
    fn exp_ln_roundtrip() {
        // ln(e^x) brackets x.
        let mut x: u128 = 1 << 40;
        while x < (40u128 << 64) {
            let e_lo = exp_pos_down(x).unwrap();
            let e_hi = exp_pos_up(x).unwrap();
            assert!(ln_down(e_lo).unwrap() <= x + 1);
            assert!(ln_up(e_hi).unwrap() + 1 >= x);
            x = x * 7 / 5;
        }
    }
}
