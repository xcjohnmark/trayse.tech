//! LMSR cost function, trades, reserve accounting and safety checks.
//!
//! Notation (spec §16.4): `q_j` shares outstanding per outcome, `b` the
//! liquidity parameter, `C(q) = b ln Σ_j exp(q_j / b)`. All amounts are `u64`
//! in the token's smallest unit (6 decimals); shares use the same scale.
//!
//! Every sum of exponentials is evaluated relative to a reference `m >= q_j`
//! ("frame"), so each term is `exp(-(m - q_j)/b)` in `(0, 1]` and nothing can
//! overflow however large `q` gets: `C(q) = m + b ln Σ_j exp((q_j - m)/b)`.

use crate::fixed::{amount_mul_down, amount_mul_up, mul64, ratio_bounds, recip_down, ONE};
use crate::math::{exp_neg_down, exp_neg_up, exp_pos_down, exp_pos_up, EXP_POS_MAX};

/// Fewest outcomes a market can have.
pub const MIN_OUTCOMES: usize = 2;
/// Most outcomes a market can have.
pub const MAX_OUTCOMES: usize = 8;
/// Smallest accepted liquidity parameter `b`, in base units. **Proposed.**
/// The specification leaves the minimum funding unset; this is only the
/// numerical floor. Product rules can (and should) require more.
pub const MIN_LIQUIDITY: u64 = 1;
/// Largest accepted liquidity parameter `b`: 10^15 base units (10^9 USDC).
/// **Proposed.** Keeps `b x` rounding error far below one base unit.
pub const MAX_LIQUIDITY: u64 = 1_000_000_000_000_000;
/// Parts per million.
pub const PPM: u32 = 1_000_000;
/// A buy whose amount exceeds `14 b` is always rejected: afterwards the price
/// of the bought outcome is at least `1 - e^-14 > 1 - 10^-6`, above any valid
/// `max_ppm`.
const BUY_ARG_MAX: u128 = 14 << 64;

/// Errors. The numeric codes are stable so programs and WebAssembly callers can
/// map them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum LmsrError {
    /// Outcome count outside `MIN_OUTCOMES..=MAX_OUTCOMES`.
    InvalidOutcomeCount = 1,
    /// Outcome index out of range.
    InvalidOutcome = 2,
    /// `b` outside `MIN_LIQUIDITY..=MAX_LIQUIDITY`.
    InvalidLiquidity = 3,
    /// Price bounds malformed or exclude the starting price `1/N`.
    InvalidPriceBounds = 4,
    /// Zero amount or zero shares requested.
    ZeroAmount = 5,
    /// A buy is too small to produce a share. Sales never return this: a sale
    /// whose proceeds round to 0 succeeds with amount 0.
    TradeTooSmall = 6,
    /// After a buy some price would be outside `[min_ppm, max_ppm]` (buys only;
    /// sales are never blocked by the band, P9).
    PriceBoundExceeded = 7,
    /// Selling more shares than are outstanding.
    InsufficientShares = 8,
    /// Arithmetic overflow (rejected, never wrapped).
    Overflow = 9,
    /// The new reserve does not provably cover `C(q')` or `max q'`.
    SolvencyCheckFailed = 10,
    /// The charged amount does not provably cover the exact cost (or the paid
    /// proceeds provably exceed the exact proceeds).
    ChargeCheckFailed = 11,
    /// The stored reserve and the amounts do not reconcile.
    ReserveMismatch = 12,
}

impl LmsrError {
    /// Stable numeric code.
    pub fn code(self) -> u32 {
        self as u32
    }
}

/// Shorthand result type.
pub type Result<T> = core::result::Result<T, LmsrError>;

/// Price band every post-trade price must stay inside, in parts per million.
///
/// **Proposed:** the default `[1%, 99%]` is the plan's placeholder; the
/// specification has not set the bound (§16.4 Limitations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceBounds {
    /// Lowest allowed price, ppm.
    pub min_ppm: u32,
    /// Highest allowed price, ppm.
    pub max_ppm: u32,
}

impl PriceBounds {
    /// The placeholder `[1%, 99%]`.
    pub const DEFAULT: Self = Self {
        min_ppm: 10_000,
        max_ppm: 990_000,
    };

    /// Checks `1 <= min < max <= 999_999` and `min <= 1/n <= max`.
    pub fn validate(&self, n: usize) -> Result<()> {
        let n = n as u64;
        let ok = self.min_ppm >= 1
            && self.min_ppm < self.max_ppm
            && self.max_ppm < PPM
            && (self.min_ppm as u64) * n <= PPM as u64
            && (self.max_ppm as u64) * n >= PPM as u64;
        if ok {
            Ok(())
        } else {
            Err(LmsrError::InvalidPriceBounds)
        }
    }
}

impl Default for PriceBounds {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Result of a trade quote. The caller applies it: `q[outcome] += shares` (buy)
/// or `-= shares` (sell), `reserve = new_reserve`, and moves `amount`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    /// Shares bought or sold.
    pub shares: u64,
    /// Amount the trader pays (buy) or receives (sell), before fees.
    pub amount: u64,
    /// Reserve after the trade: always `ceil(C_up(q'))`.
    pub new_reserve: u64,
    /// Rounding surplus left in the vault outside the reserve (creator's at
    /// the end). Conservation: `reserve + paid_in - paid_out = new_reserve + dust`.
    pub dust: u64,
}

/// Source of logarithm bounds. Production code uses [`ExactLn`]; tests inject
/// deliberately faulty logarithms to prove the exponential-only checks catch
/// them (task 1.2.5).
pub(crate) trait LnBounds {
    fn ln_down(x: u128) -> Option<u128>;
    fn ln_up(x: u128) -> Option<u128>;
}

pub(crate) struct ExactLn;

impl LnBounds for ExactLn {
    #[inline]
    fn ln_down(x: u128) -> Option<u128> {
        crate::math::ln_down(x)
    }
    #[inline]
    fn ln_up(x: u128) -> Option<u128> {
        crate::math::ln_up(x)
    }
}

/// Exponential terms of a state relative to a reference `m`.
struct Frame {
    m: u64,
    lo: [u128; MAX_OUTCOMES],
    hi: [u128; MAX_OUTCOMES],
    s_lo: u128,
    s_hi: u128,
}

fn validate(q: &[u64], b: u64) -> Result<u128> {
    if q.len() < MIN_OUTCOMES || q.len() > MAX_OUTCOMES {
        return Err(LmsrError::InvalidOutcomeCount);
    }
    if !(MIN_LIQUIDITY..=MAX_LIQUIDITY).contains(&b) {
        return Err(LmsrError::InvalidLiquidity);
    }
    Ok(recip_down(b))
}

fn max_of(q: &[u64]) -> u64 {
    q.iter().copied().max().unwrap_or(0)
}

/// `[lo, hi]` bounds of `exp(-(m - qj)/b)`; requires `qj <= m`.
#[inline]
fn term_bounds(m: u64, qj: u64, inv: u128) -> (u128, u128) {
    let (x_lo, x_hi) = ratio_bounds(m - qj, inv);
    (exp_neg_down(x_hi), exp_neg_up(x_lo))
}

/// Lower bound of `exp(-(m - qj)/b)`.
#[inline]
fn term_lo(m: u64, qj: u64, inv: u128) -> u128 {
    exp_neg_down(ratio_bounds(m - qj, inv).1)
}

/// Upper bound of `exp(-(m - qj)/b)`.
#[inline]
fn term_hi(m: u64, qj: u64, inv: u128) -> u128 {
    exp_neg_up(ratio_bounds(m - qj, inv).0)
}

fn frame(q: &[u64], m: u64, inv: u128) -> Result<Frame> {
    let mut f = Frame {
        m,
        lo: [0; MAX_OUTCOMES],
        hi: [0; MAX_OUTCOMES],
        s_lo: 0,
        s_hi: 0,
    };
    for (j, &qj) in q.iter().enumerate() {
        let (lo, hi) = term_bounds(m, qj, inv);
        f.lo[j] = lo;
        f.hi[j] = hi;
        f.s_lo = f.s_lo.checked_add(lo).ok_or(LmsrError::Overflow)?;
        f.s_hi = f.s_hi.checked_add(hi).ok_or(LmsrError::Overflow)?;
    }
    Ok(f)
}

fn sum_hi(q: &[u64], m: u64, inv: u128) -> Result<u128> {
    q.iter().try_fold(0u128, |s, &qj| {
        s.checked_add(term_hi(m, qj, inv))
            .ok_or(LmsrError::Overflow)
    })
}

fn sum_lo(q: &[u64], m: u64, inv: u128) -> Result<u128> {
    q.iter().try_fold(0u128, |s, &qj| {
        s.checked_add(term_lo(m, qj, inv))
            .ok_or(LmsrError::Overflow)
    })
}

/// `m + ceil(b * l)`.
fn add_amount_up(m: u64, b: u64, l: u128) -> Result<u64> {
    let x = amount_mul_up(b, l).ok_or(LmsrError::Overflow)?;
    m.checked_add(x).ok_or(LmsrError::Overflow)
}

fn reserve_with<L: LnBounds>(q: &[u64], b: u64) -> Result<u64> {
    let inv = validate(q, b)?;
    let m = max_of(q);
    let s_hi = sum_hi(q, m, inv)?;
    let l = L::ln_up(s_hi).ok_or(LmsrError::Overflow)?;
    add_amount_up(m, b, l)
}

/// The reserve a state must hold: `ceil(C_up(q))`, an integer upper bound of
/// the LMSR cost `C(q)`. It is a function of `q` alone, so it cannot drift
/// with trade order (task 1.2.4). Always `>= max q`.
pub fn reserve(q: &[u64], b: u64) -> Result<u64> {
    reserve_with::<ExactLn>(q, b)
}

/// `floor(C_down(q))`, an integer lower bound of `C(q)`. Always `>= max q`.
pub fn cost_floor(q: &[u64], b: u64) -> Result<u64> {
    let inv = validate(q, b)?;
    let m = max_of(q);
    let s_lo = sum_lo(q, m, inv)?;
    let l = crate::math::ln_down(s_lo).ok_or(LmsrError::Overflow)?;
    let x = amount_mul_down(b, l).ok_or(LmsrError::Overflow)?;
    m.checked_add(x).ok_or(LmsrError::Overflow)
}

/// Bounds of the cost function at full precision: returns `(m, lo, hi)` with
/// `m = max q` and `lo <= (C(q) - m) * 2^64 <= hi`. Used by the reference
/// checks (`C_up(q) >= C(q) >= max q`, task 1.2.2).
pub fn cost_bounds_q64(q: &[u64], b: u64) -> Result<(u64, u128, u128)> {
    let inv = validate(q, b)?;
    let m = max_of(q);
    let f = frame(q, m, inv)?;
    let l_lo = crate::math::ln_down(f.s_lo).ok_or(LmsrError::Overflow)?;
    let l_hi = crate::math::ln_up(f.s_hi).ok_or(LmsrError::Overflow)?;
    // b is an integer, l is Q64.64, so b * l is (C - m) in Q64.64: exact.
    let lo = (b as u128).checked_mul(l_lo).ok_or(LmsrError::Overflow)?;
    let hi = (b as u128).checked_mul(l_hi).ok_or(LmsrError::Overflow)?;
    Ok((m, lo, hi))
}

/// Funding needed for liquidity `b` with `n` outcomes: `ceil(b ln n)` (an upper
/// bound, so the vault always covers `C(0)`). Spec §16.3: `F = b ln N`.
pub fn funding_for_liquidity(b: u64, n: usize) -> Result<u64> {
    if !(MIN_OUTCOMES..=MAX_OUTCOMES).contains(&n) {
        return Err(LmsrError::InvalidOutcomeCount);
    }
    let zeros = [0u64; MAX_OUTCOMES];
    reserve(&zeros[..n], b)
}

/// Largest `b` whose funding requirement fits in `funding`: `b ≈ F / ln n`,
/// rounded down so that `funding_for_liquidity(b, n) <= funding`.
pub fn liquidity_for_funding(funding: u64, n: usize) -> Result<u64> {
    if !(MIN_OUTCOMES..=MAX_OUTCOMES).contains(&n) {
        return Err(LmsrError::InvalidOutcomeCount);
    }
    let ln_n = crate::math::ln_up((n as u128) << 64).ok_or(LmsrError::Overflow)?;
    let raw = ((funding as u128) << 64) / ln_n;
    let mut b = u64::try_from(raw).unwrap_or(u64::MAX).min(MAX_LIQUIDITY);
    // b * ln_up(n) <= funding by construction; the bounded loop only guards
    // the invariant `funding_for_liquidity(b, n) <= funding`.
    for _ in 0..4 {
        if b < MIN_LIQUIDITY {
            break;
        }
        if funding_for_liquidity(b, n)? <= funding {
            return Ok(b);
        }
        b -= 1;
    }
    Err(LmsrError::InvalidLiquidity)
}

/// Bounds of the price of `outcome`, in ppm: `lo <= p <= hi`.
pub fn price_bounds_ppm(q: &[u64], b: u64, outcome: usize) -> Result<(u32, u32)> {
    let inv = validate(q, b)?;
    if outcome >= q.len() {
        return Err(LmsrError::InvalidOutcome);
    }
    let f = frame(q, max_of(q), inv)?;
    let ppm = PPM as u128;
    let lo = f.lo[outcome] * ppm / f.s_hi;
    let num = f.hi[outcome] * ppm;
    let hi = (num / f.s_lo + (num % f.s_lo != 0) as u128).min(ppm);
    Ok((lo as u32, hi as u32))
}

/// Post-trade state checks shared by every trade: price band (buys only),
/// new reserve, and the exponential-only solvency certificate.
struct Post {
    f: Frame,
    reserve: u64,
    ln_s_hi: u128,
}

/// Solvency (spec §16.8) for a candidate reserve `r` of the state in frame `f`:
/// `r >= max q'`, asserted directly, and `r >= C(q')`, certified with
/// exponentials only: `C(q') <= r  <=>  Σ exp((q'_j - m')/b) <= exp((r - m')/b)`.
fn certify_solvent(f: &Frame, r: u64, inv: u128) -> Result<()> {
    if r < f.m {
        return Err(LmsrError::SolvencyCheckFailed);
    }
    let (y_lo, _) = ratio_bounds(r - f.m, inv);
    let e = exp_pos_down(y_lo).ok_or(LmsrError::SolvencyCheckFailed)?;
    if e < f.s_hi {
        return Err(LmsrError::SolvencyCheckFailed);
    }
    Ok(())
}

/// `band = Some((bounds, i))` for a buy of outcome `i`: the trade may not push
/// any price further outside `[min, max]`. A buy raises `p_i` and lowers every
/// other price, so it must provably keep `p_i <= max` and `p_j >= min` for
/// `j != i`. Prices already outside the band from earlier sells do not block a
/// buy that moves them back towards it. Sells pass `None`: the band never
/// blocks exit (principle P9).
fn post_trade<L: LnBounds>(
    q2: &[u64],
    b: u64,
    inv: u128,
    band: Option<(&PriceBounds, usize)>,
) -> Result<Post> {
    let m2 = max_of(q2);
    let f = frame(q2, m2, inv)?;
    if let Some((bounds, bought)) = band {
        let ppm = PPM as u128;
        if f.hi[bought] * ppm > f.s_lo * bounds.max_ppm as u128 {
            return Err(LmsrError::PriceBoundExceeded);
        }
        let min_rhs = f.s_hi * bounds.min_ppm as u128;
        for j in 0..q2.len() {
            if j != bought && f.lo[j] * ppm < min_rhs {
                return Err(LmsrError::PriceBoundExceeded);
            }
        }
    }
    let ln_s_hi = L::ln_up(f.s_hi).ok_or(LmsrError::Overflow)?;
    let reserve = add_amount_up(m2, b, ln_s_hi)?;
    certify_solvent(&f, reserve, inv)?;
    Ok(Post {
        f,
        reserve,
        ln_s_hi,
    })
}

fn check_outcome(q: &[u64], outcome: usize) -> Result<()> {
    if outcome >= q.len() {
        Err(LmsrError::InvalidOutcome)
    } else {
        Ok(())
    }
}

fn copy_state(q: &[u64]) -> [u64; MAX_OUTCOMES] {
    let mut out = [0u64; MAX_OUTCOMES];
    out[..q.len()].copy_from_slice(q);
    out
}

/// Exponential-only check that paying `amount` covers the exact cost of moving
/// from `S` to `S'` (both in the same frame): `S_lo * exp_down(amount/b) >= S'_hi`.
fn charge_covers(s_lo: u128, s2_hi: u128, amount: u64, inv: u128) -> Result<()> {
    let (a_lo, _) = ratio_bounds(amount, inv);
    let e = exp_pos_down(a_lo).ok_or(LmsrError::Overflow)?;
    let lhs = crate::fixed::mul_down(s_lo, e).ok_or(LmsrError::Overflow)?;
    if lhs >= s2_hi {
        Ok(())
    } else {
        Err(LmsrError::ChargeCheckFailed)
    }
}

/// Exponential-only check that sale proceeds `amount` do not exceed
/// `C(q) - C(q')`, in the old frame `m = m' + d`:
/// `S'_hi(m') * exp_up((amount - d)/b) <= S_lo(m)`.
fn sale_within_proceeds(s2_hi: u128, s_old_lo: u128, amount: u64, d: u64, inv: u128) -> bool {
    let lhs = if amount >= d {
        let (_, a_hi) = ratio_bounds(amount - d, inv);
        exp_pos_up(a_hi).and_then(|e| crate::fixed::mul_up(s2_hi, e))
    } else {
        let (a_lo, _) = ratio_bounds(d - amount, inv);
        crate::fixed::mul_up(s2_hi, exp_neg_up(a_lo))
    };
    matches!(lhs, Some(v) if v <= s_old_lo)
}

pub(crate) fn quote_buy_with<L: LnBounds>(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: usize,
    amount: u64,
    bounds: &PriceBounds,
) -> Result<Quote> {
    let inv = validate(q, b)?;
    check_outcome(q, outcome)?;
    bounds.validate(q.len())?;
    if amount == 0 {
        return Err(LmsrError::ZeroAmount);
    }
    // One base unit is held back so the integer reserve step (ceil) can never
    // exceed what the trader pays; see the crate README.
    let budget = amount.checked_sub(1).ok_or(LmsrError::ZeroAmount)?;
    if budget == 0 {
        return Err(LmsrError::TradeTooSmall);
    }
    let (u_lo, _) = ratio_bounds(budget, inv);
    if u_lo > BUY_ARG_MAX {
        return Err(LmsrError::PriceBoundExceeded);
    }
    // Spec §16.4 closed form: Δ = b ln(1 + Y e^x) with Y = (e^(A/b) - 1) S and
    // x = (m - q_i)/b, in the frame m = max q (S / S_i = S e^x). Every factor
    // is rounded down, so Δ is a lower bound of the exact share count.
    let m = max_of(q);
    let s_lo = sum_lo(q, m, inv)?;
    let e = exp_pos_down(u_lo).ok_or(LmsrError::Overflow)?;
    let y = e
        .checked_sub(ONE)
        .and_then(|v| crate::fixed::mul_down(v, s_lo))
        .ok_or(LmsrError::Overflow)?;
    if y == 0 {
        return Err(LmsrError::TradeTooSmall);
    }
    let (x_i_lo, _) = ratio_bounds(m - q[outcome], inv);
    let growth = if x_i_lo <= EXP_POS_MAX {
        exp_pos_down(x_i_lo)
            .and_then(|g| crate::fixed::mul_down(y, g))
            .and_then(|v| v.checked_add(ONE))
    } else {
        None
    };
    let l = match growth {
        Some(growth) => L::ln_down(growth).ok_or(LmsrError::Overflow)?,
        None => {
            // Outcome i is far below the leader (only reachable after large
            // sells): use ln(1 + Y e^x) >= x + ln Y. When Y e^x overflowed
            // the dropped 1 is below 2^-64 relative; see README for x > 43.
            // ln Y may be negative: ln Y = ln(Y 2^k) - k ln 2 with Y 2^k >= 1.
            let k = if y < ONE { y.leading_zeros() - 63 } else { 0 };
            let ln_scaled = L::ln_down(y << k).ok_or(LmsrError::Overflow)?;
            x_i_lo
                .checked_add(ln_scaled)
                .ok_or(LmsrError::Overflow)?
                .saturating_sub(mul64(k as u64, crate::constants::LN2_HI as u64))
        }
    };
    let shares = amount_mul_down(b, l).ok_or(LmsrError::Overflow)?;
    if shares == 0 {
        return Err(LmsrError::TradeTooSmall);
    }
    let mut q2 = copy_state(q);
    q2[outcome] = q2[outcome].checked_add(shares).ok_or(LmsrError::Overflow)?;
    let q2 = &q2[..q.len()];
    let post = post_trade::<L>(q2, b, inv, Some((bounds, outcome)))?;
    let dust = reserve
        .checked_add(amount)
        .ok_or(LmsrError::Overflow)?
        .checked_sub(post.reserve)
        .ok_or(LmsrError::ReserveMismatch)?;
    // Independent check: amount >= C(q') - C(q), using exponentials only.
    let f = &post.f;
    let s_old_lo = f.s_lo - f.lo[outcome] + term_lo(f.m, q[outcome], inv);
    charge_covers(s_old_lo, f.s_hi, amount, inv)?;
    Ok(Quote {
        shares,
        amount,
        new_reserve: post.reserve,
        dust,
    })
}

pub(crate) fn quote_buy_shares_with<L: LnBounds>(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: usize,
    shares: u64,
    bounds: &PriceBounds,
) -> Result<Quote> {
    let inv = validate(q, b)?;
    check_outcome(q, outcome)?;
    bounds.validate(q.len())?;
    if shares == 0 {
        return Err(LmsrError::ZeroAmount);
    }
    let mut q2 = copy_state(q);
    q2[outcome] = q2[outcome].checked_add(shares).ok_or(LmsrError::Overflow)?;
    let q2 = &q2[..q.len()];
    let post = post_trade::<L>(q2, b, inv, Some((bounds, outcome)))?;
    let f = &post.f;
    // Cost = C(q') - C(q) = (m' - m) + b ln S'(m') - b ln S(m), each sum in
    // its own frame so both are >= 1 (in the new frame the old sum can be
    // below 1 when the bought outcome becomes the maximum). Upper bound:
    // ln_up(S'_hi) and ln_down(S_lo), combined in Q64.64 before one ceil.
    let m = max_of(q);
    let s_prev_lo = sum_lo(q, m, inv)?;
    let ln_prev = L::ln_down(s_prev_lo).ok_or(LmsrError::Overflow)?;
    let shift = (((f.m - m) as u128) << 64)
        .checked_add(
            (b as u128)
                .checked_mul(post.ln_s_hi)
                .ok_or(LmsrError::Overflow)?,
        )
        .ok_or(LmsrError::Overflow)?;
    let cost_raw = shift.saturating_sub(
        (b as u128)
            .checked_mul(ln_prev)
            .ok_or(LmsrError::Overflow)?,
    );
    let cost_up =
        u64::try_from(crate::fixed::shr_ceil(cost_raw, 64)).map_err(|_| LmsrError::Overflow)?;
    // Old sum in the new frame, for the exponential-only charge check.
    let s_old_lo = f.s_lo - f.lo[outcome] + term_lo(f.m, q[outcome], inv);
    // The reserve step must also be covered so the vault reconciles.
    let need = post.reserve.saturating_sub(reserve);
    let amount = cost_up.max(need).max(1);
    let dust = reserve
        .checked_add(amount)
        .ok_or(LmsrError::Overflow)?
        .checked_sub(post.reserve)
        .ok_or(LmsrError::ReserveMismatch)?;
    charge_covers(s_old_lo, f.s_hi, amount, inv)?;
    Ok(Quote {
        shares,
        amount,
        new_reserve: post.reserve,
        dust,
    })
}

pub(crate) fn quote_sell_with<L: LnBounds>(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: usize,
    shares: u64,
) -> Result<Quote> {
    let inv = validate(q, b)?;
    check_outcome(q, outcome)?;
    if shares == 0 {
        return Err(LmsrError::ZeroAmount);
    }
    if shares > q[outcome] {
        return Err(LmsrError::InsufficientShares);
    }
    let mut q2 = copy_state(q);
    q2[outcome] -= shares;
    let q2 = &q2[..q.len()];
    // No price band: selling is never blocked by it (principle P9).
    let post = post_trade::<L>(q2, b, inv, None)?;
    let f = &post.f;
    // Proceeds = C(q) - C(q') = (m - m') + b ln S(m) - b ln S'(m'), each sum
    // in its own frame (both >= 1, every exponent <= 0, so nothing overflows
    // however far the sale moves the price). Lower bound, floored once.
    let m = max_of(q);
    let d = m - f.m;
    let s_old_lo = sum_lo(q, m, inv)?;
    let ln_old = L::ln_down(s_old_lo).ok_or(LmsrError::Overflow)?;
    let gain = ((d as u128) << 64)
        .checked_add((b as u128).checked_mul(ln_old).ok_or(LmsrError::Overflow)?)
        .ok_or(LmsrError::Overflow)?;
    let loss = (b as u128)
        .checked_mul(post.ln_s_hi)
        .ok_or(LmsrError::Overflow)?;
    let p_down = u64::try_from(gain.saturating_sub(loss) >> 64).map_err(|_| LmsrError::Overflow)?;
    // The reserve only moves down on a sale. In the rare case where rounding
    // would raise it, keep the stored reserve (it already covers C(q) >= C(q'))
    // after certifying it, so a sale can never fail on rounding.
    let new_reserve = if post.reserve <= reserve {
        post.reserve
    } else {
        certify_solvent(f, reserve, inv)?;
        reserve
    };
    let available = reserve - new_reserve;
    // Zero proceeds are allowed: tiny positions can always exit (P9); the
    // freed reserve then goes to dust.
    let mut amount = p_down.min(available);
    // Independent check: amount <= C(q) - C(q'), with exponentials only.
    // Paying 0 needs no check (C never decreases in q). If the check is
    // inconclusive (at large b one base unit is only ~2^14 ulps of C/b, so
    // the true margin can be below the check's own rounding), pay one base
    // unit less: that margin of 1/b always clears it. A wrong logarithm that
    // overstates the proceeds by more than one unit is still rejected.
    if amount > 0 && !sale_within_proceeds(f.s_hi, s_old_lo, amount, d, inv) {
        amount -= 1;
        if amount > 0 && !sale_within_proceeds(f.s_hi, s_old_lo, amount, d, inv) {
            return Err(LmsrError::ChargeCheckFailed);
        }
    }
    let dust = available - amount;
    Ok(Quote {
        shares,
        amount,
        new_reserve,
        dust,
    })
}

/// Buy outcome `outcome` by spending exactly `amount` (after fees) into the
/// reserve. Shares are the closed form of §16.4 rounded down (one base unit is
/// held back, see README). `reserve` is the market's stored reserve, which
/// must equal [`reserve`]`(q, b)`.
pub fn quote_buy(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: usize,
    amount: u64,
    bounds: &PriceBounds,
) -> Result<Quote> {
    quote_buy_with::<ExactLn>(q, b, reserve, outcome, amount, bounds)
}

/// Buy exactly `shares` of `outcome`; the cost is rounded up.
pub fn quote_buy_shares(
    q: &[u64],
    b: u64,
    reserve: u64,
    outcome: usize,
    shares: u64,
    bounds: &PriceBounds,
) -> Result<Quote> {
    quote_buy_shares_with::<ExactLn>(q, b, reserve, outcome, shares, bounds)
}

/// Sell `shares` of `outcome`; the proceeds are rounded down (possibly to 0).
///
/// There is no price band on sales and no minimum size: selling is never
/// blocked by a market restriction (principle P9). It fails only for invalid
/// input (`ZeroAmount`, `InsufficientShares`, ...) or if the stored reserve is
/// provably insolvent, which no valid trade history can produce.
pub fn quote_sell(q: &[u64], b: u64, reserve: u64, outcome: usize, shares: u64) -> Result<Quote> {
    quote_sell_with::<ExactLn>(q, b, reserve, outcome, shares)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A logarithm that under-reports by about 10^-6 (relative to 1.0).
    struct LowLn;
    impl LnBounds for LowLn {
        fn ln_down(x: u128) -> Option<u128> {
            crate::math::ln_down(x).map(|v| v.saturating_sub(ONE >> 20))
        }
        fn ln_up(x: u128) -> Option<u128> {
            crate::math::ln_up(x).map(|v| v.saturating_sub(ONE >> 20))
        }
    }

    /// A logarithm that over-reports by about 10^-6.
    struct HighLn;
    impl LnBounds for HighLn {
        fn ln_down(x: u128) -> Option<u128> {
            crate::math::ln_down(x).map(|v| v + (ONE >> 20))
        }
        fn ln_up(x: u128) -> Option<u128> {
            crate::math::ln_up(x).map(|v| v + (ONE >> 20))
        }
    }

    /// A subtly wrong logarithm: returns the lower bound where an upper bound
    /// is required, then subtracts 2^-24 (about 6e-8).
    struct SwappedLn;
    impl LnBounds for SwappedLn {
        fn ln_down(x: u128) -> Option<u128> {
            crate::math::ln_down(x)
        }
        fn ln_up(x: u128) -> Option<u128> {
            crate::math::ln_down(x).map(|v| v.saturating_sub(1 << 40))
        }
    }

    const B: u64 = 100_000_000; // 100 USDC

    fn state() -> ([u64; 3], u64) {
        let q = [150_000_000, 40_000_000, 0];
        let r = reserve(&q, B).unwrap();
        (q, r)
    }

    #[test]
    fn exact_ln_passes() {
        let (q, r) = state();
        let bounds = PriceBounds::DEFAULT;
        quote_buy_with::<ExactLn>(&q, B, r, 1, 25_000_000, &bounds).unwrap();
        quote_sell_with::<ExactLn>(&q, B, r, 0, 25_000_000).unwrap();
        quote_buy_shares_with::<ExactLn>(&q, B, r, 2, 25_000_000, &bounds).unwrap();
    }

    #[test]
    fn low_ln_is_caught_by_solvency_check() {
        let (q, r) = state();
        let bounds = PriceBounds::DEFAULT;
        // The reserve computed from a too-small ln does not cover C(q').
        assert_eq!(
            quote_buy_with::<LowLn>(&q, B, r, 1, 25_000_000, &bounds),
            Err(LmsrError::SolvencyCheckFailed)
        );
        assert_eq!(
            quote_buy_shares_with::<LowLn>(&q, B, r, 1, 25_000_000, &bounds),
            Err(LmsrError::SolvencyCheckFailed)
        );
        assert_eq!(
            quote_sell_with::<LowLn>(&q, B, r, 0, 25_000_000),
            Err(LmsrError::SolvencyCheckFailed)
        );
        assert_eq!(reserve_with::<LowLn>(&q, B).map(|v| v < r), Ok(true));
    }

    #[test]
    fn high_ln_is_caught_by_charge_check() {
        let (q, _) = state();
        let bounds = PriceBounds::DEFAULT;
        // Over-reported ln: too many shares for the money. With the matching
        // (inflated) stored reserve the vault no longer reconciles ...
        let r_high = reserve_with::<HighLn>(&q, B).unwrap();
        assert_eq!(
            quote_buy_with::<HighLn>(&q, B, r_high, 1, 25_000_000, &bounds),
            Err(LmsrError::ReserveMismatch)
        );
        // ... and even with surplus in the stored reserve (so reconciliation
        // passes), the exponential-only charge check rejects the trade.
        assert_eq!(
            quote_buy_with::<HighLn>(&q, B, r_high + 1_000_000, 1, 25_000_000, &bounds),
            Err(LmsrError::ChargeCheckFailed)
        );
    }

    /// Lower bound over-reported by about 10^-6; upper bound exact. Inflates
    /// sale proceeds (b ln S_old) by about 95 base units at b = 100 USDC.
    struct HighDownLn;
    impl LnBounds for HighDownLn {
        fn ln_down(x: u128) -> Option<u128> {
            crate::math::ln_down(x).map(|v| v + (ONE >> 20))
        }
        fn ln_up(x: u128) -> Option<u128> {
            crate::math::ln_up(x)
        }
    }

    #[test]
    fn overstated_sale_proceeds_are_caught() {
        let (q, r) = state();
        // Surplus in the stored reserve so the cap does not hide the fault;
        // the one-unit retry must not hide it either.
        assert_eq!(
            quote_sell_with::<HighDownLn>(&q, B, r + 1_000_000, 0, 25_000_000),
            Err(LmsrError::ChargeCheckFailed)
        );
        assert!(quote_sell_with::<ExactLn>(&q, B, r + 1_000_000, 0, 25_000_000).is_ok());
    }

    #[test]
    fn subtle_ln_fault_is_caught() {
        let (q, r) = state();
        let bounds = PriceBounds::DEFAULT;
        assert_eq!(
            quote_buy_with::<SwappedLn>(&q, B, r, 1, 25_000_000, &bounds),
            Err(LmsrError::SolvencyCheckFailed)
        );
    }
}
