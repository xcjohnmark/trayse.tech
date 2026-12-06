//! Unsigned Q64.64 fixed point with explicit rounding direction.
//!
//! A value `v` is stored as the `u128` integer `round(v * 2^64)`. Every helper
//! states which way it rounds, and every helper that can overflow returns
//! `None` instead of wrapping. There is no floating point anywhere in this file.

/// Number of fractional bits.
pub const FRAC_BITS: u32 = 64;
/// 1.0 in Q64.64.
pub const ONE: u128 = 1 << FRAC_BITS;
const MASK64: u128 = (1 << 64) - 1;

/// Full 64 x 64 -> 128 bit product. Cannot overflow.
#[inline(always)]
pub fn mul64(a: u64, b: u64) -> u128 {
    (a as u128) * (b as u128)
}

/// `a * b / 2^64` as (floor, remainder-was-non-zero). `None` if the floor does
/// not fit in a `u128`.
#[inline]
fn mul_parts(a: u128, b: u128) -> Option<(u128, bool)> {
    let a1 = (a >> 64) as u64;
    let a0 = (a & MASK64) as u64;
    let b1 = (b >> 64) as u64;
    let b0 = (b & MASK64) as u64;
    let lo = mul64(a0, b0);
    let hi = mul64(a1, b1);
    if hi >> 64 != 0 {
        return None;
    }
    let r = (hi << 64)
        .checked_add(mul64(a1, b0))?
        .checked_add(mul64(a0, b1))?
        .checked_add(lo >> 64)?;
    Some((r, lo & MASK64 != 0))
}

/// `floor(a * b)` in Q64.64.
#[inline]
pub fn mul_down(a: u128, b: u128) -> Option<u128> {
    mul_parts(a, b).map(|(r, _)| r)
}

/// `ceil(a * b)` in Q64.64.
#[inline]
pub fn mul_up(a: u128, b: u128) -> Option<u128> {
    let (r, rem) = mul_parts(a, b)?;
    r.checked_add(rem as u128)
}

/// `ceil(v / 2^k)` for a raw integer `v`.
#[inline]
pub fn shr_ceil(v: u128, k: u32) -> u128 {
    if k >= 128 {
        return (v != 0) as u128;
    }
    let q = v >> k;
    let rem = v & ((1u128 << k) - 1);
    q + (rem != 0) as u128
}

/// `floor(v / 2^k)` for a raw integer `v`.
#[inline]
pub fn shr_floor(v: u128, k: u32) -> u128 {
    if k >= 128 {
        0
    } else {
        v >> k
    }
}

/// `v * 2^k`, `None` on overflow.
#[inline]
pub fn shl_checked(v: u128, k: u32) -> Option<u128> {
    if v == 0 {
        return Some(0);
    }
    if k >= 128 || v.leading_zeros() < k {
        return None;
    }
    Some(v << k)
}

/// Lower bound of `2^128 / b`, used to replace divisions by `b` with
/// multiplications. `b` must be non-zero.
#[inline]
pub fn recip_down(b: u64) -> u128 {
    debug_assert!(b != 0);
    u128::MAX / (b as u128)
}

/// Bounds `(lo, hi)` of `d / b` in Q64.64, given `inv = recip_down(b)`.
///
/// `lo <= d / b <= hi` and `hi - lo == 2` raw units. Proof: `inv` lies in
/// `(2^128/b - 1, 2^128/b]`, so `d * inv / 2^64` lies in `(x - d/2^64, x]`
/// with `x = d * 2^64 / b`; since `d < 2^64` the floor of that is in
/// `(x - 2, x]`.
#[inline]
pub fn ratio_bounds(d: u64, inv: u128) -> (u128, u128) {
    let inv1 = (inv >> 64) as u64;
    let inv0 = (inv & MASK64) as u64;
    // d * inv / 2^64 = d * inv1 + (d * inv0) / 2^64; the result is
    // < d * 2^64 / b <= 2^128 - 2^64, so these additions cannot overflow.
    let lo = mul64(d, inv1) + (mul64(d, inv0) >> 64);
    (lo, lo + 2)
}

/// `floor(b * l)` where `b` is an integer amount and `l` is Q64.64.
#[inline]
pub fn amount_mul_down(b: u64, l: u128) -> Option<u64> {
    let r = mul_down(b as u128, l)?;
    u64::try_from(r).ok()
}

/// `ceil(b * l)` where `b` is an integer amount and `l` is Q64.64.
#[inline]
pub fn amount_mul_up(b: u64, l: u128) -> Option<u64> {
    let r = mul_up(b as u128, l)?;
    u64::try_from(r).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_directions() {
        // 1/3 * 3 with 1/3 rounded down and up.
        let third_lo = ONE / 3;
        let third_hi = third_lo + 1;
        let three = 3 * ONE;
        assert!(mul_down(third_lo, three).unwrap() < ONE);
        assert!(mul_up(third_hi, three).unwrap() > ONE);
        assert_eq!(mul_down(ONE, ONE), Some(ONE));
        assert_eq!(mul_up(ONE, ONE), Some(ONE));
        // Large operands: 2^63 * 2^63 (values) overflows.
        assert_eq!(mul_down(1 << 127, 1 << 127), None);
        // 2^32 * 2^31 (values) = 2^63 fits.
        assert_eq!(mul_down(1 << 96, 1 << 95), Some(1 << 127));
    }

    #[test]
    fn ratio_bounds_bracket() {
        for &(d, b) in &[
            (1u64, 1u64),
            (5, 3),
            (u64::MAX, 1),
            (u64::MAX, u64::MAX),
            (123_456_789, 100_000_000),
            (0, 7),
        ] {
            let inv = recip_down(b);
            let (lo, hi) = ratio_bounds(d, inv);
            // Exact: floor(d * 2^64 / b) via u128 long division by parts.
            let exact_floor = ((d as u128) << 64) / (b as u128);
            let exact_has_frac = ((d as u128) << 64) % (b as u128) != 0;
            assert!(lo <= exact_floor, "lo {lo} > {exact_floor}");
            let exact_ceil = exact_floor + exact_has_frac as u128;
            assert!(hi >= exact_ceil, "hi {hi} < {exact_ceil}");
        }
    }

    #[test]
    fn shifts() {
        assert_eq!(shr_ceil(5, 1), 3);
        assert_eq!(shr_floor(5, 1), 2);
        assert_eq!(shr_ceil(4, 1), 2);
        assert_eq!(shr_ceil(1, 200), 1);
        assert_eq!(shr_ceil(0, 200), 0);
        assert_eq!(shl_checked(1, 127), Some(1 << 127));
        assert_eq!(shl_checked(2, 127), None);
    }
}
