//! Shared handler logic: fees, LMSR error mapping, vault payments signed by
//! the `Market` PDA, the configuration range checks and settlement.

use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer, TransferChecked};
use trayse_lmsr::{LmsrError, PriceBounds};

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::MarketSettled;
use crate::instructions::admin::ConfigParams;
use crate::state::*;
use crate::trayse_resolution::accounts::Resolution as ResolutionRecord;
use crate::trayse_resolution::types::ResolutionState;

/// `ceil(amount × bps / 10_000)`: every fee rounds toward the vault.
pub fn fee(amount: u64, bps: u16) -> Result<u64> {
    let num = (amount as u128)
        .checked_mul(bps as u128)
        .ok_or(MarketsError::MathOverflow)?;
    u64::try_from(num.div_ceil(BPS_DENOMINATOR as u128))
        .map_err(|_| error!(MarketsError::MathOverflow))
}

/// The Markets error an LMSR error maps to. **[Proposed]**
/// `TradeTooSmall` (the net amount buys no whole base unit of shares) maps
/// to `TradeBelowMinimum`; every internal consistency failure maps to
/// `SolvencyCheckFailed`.
pub fn lmsr_error(e: LmsrError) -> Error {
    match e {
        LmsrError::PriceBoundExceeded => error!(MarketsError::PriceBoundExceeded),
        LmsrError::Overflow => error!(MarketsError::MathOverflow),
        LmsrError::InsufficientShares => error!(MarketsError::InsufficientShares),
        LmsrError::ZeroAmount => error!(MarketsError::ZeroAmount),
        LmsrError::TradeTooSmall => error!(MarketsError::TradeBelowMinimum),
        LmsrError::InvalidOutcome => error!(MarketsError::InvalidOutcome),
        LmsrError::InvalidOutcomeCount => error!(MarketsError::InvalidOutcomeCount),
        LmsrError::SolvencyCheckFailed
        | LmsrError::ChargeCheckFailed
        | LmsrError::ReserveMismatch
        | LmsrError::InvalidLiquidity
        | LmsrError::InvalidPriceBounds => error!(MarketsError::SolvencyCheckFailed),
    }
}

/// Range checks of `ConfigParams` (see its doc comment).
pub fn validate_config(params: &ConfigParams) -> Result<()> {
    require!(
        params.fee_rate_bps <= BPS_DENOMINATOR
            && params.creator_fee_share_bps <= BPS_DENOMINATOR
            && params.min_trade > 0
            && params.min_funding > 0,
        MarketsError::InvalidConfig
    );
    let bounds = PriceBounds {
        min_ppm: params.price_min_ppm,
        max_ppm: params.price_max_ppm,
    };
    for n in MIN_OUTCOMES..=MAX_OUTCOMES {
        bounds
            .validate(n as usize)
            .map_err(|_| error!(MarketsError::InvalidConfig))?;
    }
    Ok(())
}

/// The market's price band.
pub fn bounds(market: &Market) -> PriceBounds {
    PriceBounds {
        min_ppm: market.price_min_ppm,
        max_ppm: market.price_max_ppm,
    }
}

/// Solvency after every trade: the reserve covers the largest payout.
pub fn assert_solvent(market: &Market) -> Result<()> {
    let n = market.outcome_count as usize;
    let max_q = market.q[..n].iter().copied().max().unwrap_or(0);
    require!(market.reserve >= max_q, MarketsError::SolvencyCheckFailed);
    Ok(())
}

/// Pays `amount` out of the market's vault, signed by the `Market` PDA (the
/// vault's only authority). A zero amount moves nothing.
pub fn pay_from_vault<'info>(
    token_program: &Program<'info, Token>,
    vault: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    to: &Account<'info, TokenAccount>,
    market: &Account<'info, Market>,
    amount: u64,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let number = market.market_number.to_le_bytes();
    let bump = [market.bump];
    let seeds: &[&[u8]] = &[MARKET_SEED, market.creator.as_ref(), &number, &bump];
    let signer_seeds = &[seeds];
    token::transfer_checked(
        CpiContext::new_with_signer(
            token_program.key(),
            TransferChecked {
                from: vault.to_account_info(),
                mint: mint.to_account_info(),
                to: to.to_account_info(),
                authority: market.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
        mint.decimals,
    )
}

/// [`pay_from_vault`] for instructions that take no mint account
/// (`cancel_market`). Classic SPL Token `transfer`; the vault's mint is the
/// collateral mint by construction and the destination's mint is checked by
/// the account constraints.
pub fn pay_from_vault_unchecked_mint<'info>(
    token_program: &Program<'info, Token>,
    vault: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    market: &Account<'info, Market>,
    amount: u64,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let number = market.market_number.to_le_bytes();
    let bump = [market.bump];
    let seeds: &[&[u8]] = &[MARKET_SEED, market.creator.as_ref(), &number, &bump];
    let signer_seeds = &[seeds];
    token::transfer(
        CpiContext::new_with_signer(
            token_program.key(),
            Transfer {
                from: vault.to_account_info(),
                to: to.to_account_info(),
                authority: market.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
    )
}

/// Pays `amount` into the vault from a token account the signer owns.
pub fn pay_into_vault<'info>(
    token_program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    vault: &Account<'info, TokenAccount>,
    authority: &Signer<'info>,
    amount: u64,
) -> Result<()> {
    token::transfer_checked(
        CpiContext::new(
            token_program.key(),
            TransferChecked {
                from: from.to_account_info(),
                mint: mint.to_account_info(),
                to: vault.to_account_info(),
                authority: authority.to_account_info(),
            },
        ),
        amount,
        mint.decimals,
    )
}

/// Settles an Open or Unfunded market from its Final Resolution record
/// (`settle_market` handler contract) and returns the event to emit. The
/// caller has checked the record is the market's own (`has_one`) and owned
/// by the Resolution program (`Account`).
pub fn settle(
    market: &mut Market,
    market_key: Pubkey,
    record: &ResolutionRecord,
    now: i64,
) -> Result<MarketSettled> {
    require!(
        matches!(market.phase, MarketPhase::Open | MarketPhase::Unfunded),
        MarketsError::InvalidPhase
    );
    require!(
        matches!(record.state, ResolutionState::Final),
        MarketsError::ResolutionNotFinal
    );
    if record.void {
        let pool = market
            .reserve
            .checked_add(market.accrued_fees)
            .ok_or(MarketsError::MathOverflow)?;
        market.phase = MarketPhase::SettledVoided;
        market.void_reason = record.void_reason;
        market.refund_pool = pool;
        market.void_total_cost_basis = market.total_cost_basis;
        market.refund_factor_ppm = trayse_lmsr::refund_factor_ppm(pool, market.total_cost_basis);
        market.creator_leftover = pool.saturating_sub(market.total_cost_basis);
    } else {
        let w = record.outcome;
        require!(w < market.outcome_count, MarketsError::InvalidOutcome);
        market.creator_leftover = market
            .reserve
            .checked_sub(market.q[w as usize])
            .ok_or(MarketsError::SolvencyCheckFailed)?;
        market.phase = MarketPhase::SettledResolved;
        market.winning_outcome = w;
    }
    market.settled_at = now;
    Ok(MarketSettled {
        market: market_key,
        resolution: market.resolution,
        phase: market.phase,
        winning_outcome: market.winning_outcome,
        void_reason: market.void_reason,
        refund_pool: market.refund_pool,
        void_total_cost_basis: market.void_total_cost_basis,
        refund_factor_ppm: market.refund_factor_ppm,
        creator_leftover: market.creator_leftover,
        settled_at: now,
    })
}

/// `realised + received − released`, in `i64`.
pub fn realised(current: i64, received: u64, released: u64) -> Result<i64> {
    let delta = (received as i128) - (released as i128);
    i64::try_from((current as i128) + delta).map_err(|_| error!(MarketsError::MathOverflow))
}
