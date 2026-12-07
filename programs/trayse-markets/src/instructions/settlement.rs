//! Settlement, redemption, refunds, liquidity withdrawal and fees
//! (spec §16.7, §16.9, §21.4, §21.6).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::*;
use crate::logic::*;
use crate::state::*;
use crate::trayse_resolution::accounts::Resolution as ResolutionRecord;
use crate::trayse_resolution::types::ResolutionState;

/// `settle_market`: anyone settles an Open or Unfunded market once its
/// Resolution record is Final (spec §21.4).
///
/// **[Proposed]** An Unfunded market (never funded; its cut-off passed, so it
/// can no longer be funded or cancelled) settles to SettledVoided with an
/// empty pool once its record expires, so its state always closes.
///
/// The record is read with the type `declare_program!` generates from the
/// Resolution program's IDL. Constraints (spec §21.6): owned by the
/// Resolution program (`Account` checks the owner and discriminator); address
/// equal to `market.resolution` (`has_one`); state Final.
///
/// Stage 2 handler: if `record.void` → SettledVoided with `void_reason`,
/// `refund_pool = reserve + accrued_fees`, `void_total_cost_basis =
/// total_cost_basis`, `refund_factor_ppm` (display), `creator_leftover =
/// pool - total` floored at 0. Otherwise → SettledResolved with
/// `winning_outcome = record.outcome` and `creator_leftover = reserve -
/// q[w]` (never negative by solvency). This instruction never writes to the
/// record.
#[event_cpi]
#[derive(Accounts)]
pub struct SettleMarket<'info> {
    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = resolution @ MarketsError::ResolutionMismatch,
        constraint = matches!(market.phase, MarketPhase::Open | MarketPhase::Unfunded)
            @ MarketsError::InvalidPhase,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(
        constraint = matches!(resolution.state, ResolutionState::Final)
            @ MarketsError::ResolutionNotFinal,
    )]
    pub resolution: Box<Account<'info, ResolutionRecord>>,
}

/// `redeem`: a position holder takes 1 USDC per winning share.
///
/// **P9:** no configuration account (no pause check) and no access accounts.
/// Constraints: the position derives from the market and the signer and has
/// not been claimed; phase Open or SettledResolved; the record is the
/// market's own.
/// Stage 2 handler: if phase is Open, settle first from the record (it must
/// be Final, else `ResolutionNotFinal`); then require SettledResolved, pay
/// `shares[winning_outcome]` from the vault signed by the Market PDA, set
/// `claimed`.
#[event_cpi]
#[derive(Accounts)]
pub struct Redeem<'info> {
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = resolution @ MarketsError::ResolutionMismatch,
        constraint = matches!(market.phase, MarketPhase::Open | MarketPhase::SettledResolved)
            @ MarketsError::InvalidPhase,
    )]
    pub market: Box<Account<'info, Market>>,

    /// Read only if the market still has to be settled.
    pub resolution: Box<Account<'info, ResolutionRecord>>,

    #[account(
        mut,
        seeds = [POSITION_SEED, market.key().as_ref(), owner.key().as_ref()],
        bump = position.bump,
        constraint = !position.claimed @ MarketsError::AlreadyClaimed,
    )]
    pub position: Box<Account<'info, Position>>,

    #[account(address = vault.mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = owner_token_account.mint == vault.mint @ MarketsError::InvalidCollateralMint,
        constraint = owner_token_account.owner == owner.key() @ MarketsError::InvalidTokenOwner,
    )]
    pub owner_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

/// `claim_refund`: a position holder of a voided market takes its refund.
///
/// **P9:** no configuration account and no access accounts.
/// Constraints as `redeem`, with phase Open or SettledVoided.
/// Stage 2 handler: settle first if Open; then require SettledVoided and pay
/// `trayse_lmsr::void_refund(Σ position.cost_basis, market.refund_pool,
/// market.void_total_cost_basis)` (the snapshot, never the live totals);
/// set `claimed`.
#[event_cpi]
#[derive(Accounts)]
pub struct ClaimRefund<'info> {
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = resolution @ MarketsError::ResolutionMismatch,
        constraint = matches!(market.phase, MarketPhase::Open | MarketPhase::SettledVoided)
            @ MarketsError::InvalidPhase,
    )]
    pub market: Box<Account<'info, Market>>,

    /// Read only if the market still has to be settled.
    pub resolution: Box<Account<'info, ResolutionRecord>>,

    #[account(
        mut,
        seeds = [POSITION_SEED, market.key().as_ref(), owner.key().as_ref()],
        bump = position.bump,
        constraint = !position.claimed @ MarketsError::AlreadyClaimed,
    )]
    pub position: Box<Account<'info, Position>>,

    #[account(address = vault.mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = owner_token_account.mint == vault.mint @ MarketsError::InvalidCollateralMint,
        constraint = owner_token_account.owner == owner.key() @ MarketsError::InvalidTokenOwner,
    )]
    pub owner_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

/// `withdraw_liquidity`: the creator takes `market.creator_leftover` once.
///
/// Constraints: signer is the creator; phase SettledResolved, SettledVoided
/// or Cancelled; not yet withdrawn. A cancelled market's funding is already
/// returned by `cancel_market`, and an unfunded market has no vault, so
/// for Cancelled this pays at most rounding dust.
#[event_cpi]
#[derive(Accounts)]
pub struct WithdrawLiquidity<'info> {
    pub creator: Signer<'info>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = creator @ MarketsError::NotMarketCreator,
        constraint = matches!(
            market.phase,
            MarketPhase::SettledResolved | MarketPhase::SettledVoided | MarketPhase::Cancelled
        ) @ MarketsError::InvalidPhase,
        constraint = !market.creator_withdrawn @ MarketsError::AlreadyWithdrawn,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(address = vault.mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = creator_token_account.mint == vault.mint @ MarketsError::InvalidCollateralMint,
        constraint = creator_token_account.owner == creator.key() @ MarketsError::InvalidTokenOwner,
    )]
    pub creator_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

/// `claim_fees`: pay one share of a resolved or cancelled market's fees
/// (spec §16.7). **[Proposed]** Cancelled is included because a market sold
/// back to zero shares can be cancelled with fees accrued (`cancel_market`
/// leaves them in the vault).
///
/// `FeeShare::Creator`: signer must be the market creator; destination must
/// be a token account the creator owns. `FeeShare::App`: signer must be the
/// application admin; destination must be `config.fee_destination`. Each
/// share pays once. Voided markets have no fee claim: their fees joined the
/// refund pool (§16.9).
/// Stage 2 handler: creator part `= floor(accrued_fees *
/// market.creator_fee_share_bps / 10_000)`, app part = the remainder.
#[event_cpi]
#[derive(Accounts)]
#[instruction(share: FeeShare)]
pub struct ClaimFees<'info> {
    #[account(
        constraint = match share {
            FeeShare::Creator => claimant.key() == market.creator,
            FeeShare::App => claimant.key() == config.admin,
        } @ MarketsError::NotFeeClaimant,
    )]
    pub claimant: Signer<'info>,

    #[account(seeds = [APP_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        constraint = matches!(market.phase, MarketPhase::SettledResolved | MarketPhase::Cancelled)
            @ MarketsError::InvalidPhase,
        constraint = match share {
            FeeShare::Creator => !market.creator_fees_claimed,
            FeeShare::App => !market.app_fees_claimed,
        } @ MarketsError::FeesAlreadyClaimed,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(address = vault.mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = destination.mint == vault.mint @ MarketsError::InvalidCollateralMint,
        constraint = match share {
            FeeShare::Creator => destination.owner == market.creator,
            FeeShare::App => destination.key() == config.fee_destination,
        } @ MarketsError::InvalidFeeDestination,
    )]
    pub destination: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub fn settle_market_handler(ctx: Context<SettleMarket>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let key = ctx.accounts.market.key();
    let event = settle(&mut ctx.accounts.market, key, &ctx.accounts.resolution, now)?;
    emit_cpi!(event);
    Ok(())
}

pub fn redeem_handler(ctx: Context<Redeem>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    if ctx.accounts.market.phase == MarketPhase::Open {
        let key = ctx.accounts.market.key();
        let event = settle(&mut ctx.accounts.market, key, &ctx.accounts.resolution, now)?;
        emit_cpi!(event);
    }
    require!(
        ctx.accounts.market.phase == MarketPhase::SettledResolved,
        MarketsError::InvalidPhase
    );
    let w = ctx.accounts.market.winning_outcome as usize;
    let position = &mut ctx.accounts.position;
    let shares = position.shares[w];
    let basis = total_basis(position)?;
    position.claimed = true;
    position.realised_result = realised(position.realised_result, shares, basis)?;
    position.updated_at = now;

    pay_from_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.owner_token_account,
        &ctx.accounts.market,
        shares,
    )?;
    emit_cpi!(Redeemed {
        market: ctx.accounts.market.key(),
        position: ctx.accounts.position.key(),
        owner: ctx.accounts.owner.key(),
        shares,
        amount: shares,
        redeemed_at: now,
    });
    Ok(())
}

pub fn claim_refund_handler(ctx: Context<ClaimRefund>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    if ctx.accounts.market.phase == MarketPhase::Open {
        let key = ctx.accounts.market.key();
        let event = settle(&mut ctx.accounts.market, key, &ctx.accounts.resolution, now)?;
        emit_cpi!(event);
    }
    require!(
        ctx.accounts.market.phase == MarketPhase::SettledVoided,
        MarketsError::InvalidPhase
    );
    let (pool, total) = (
        ctx.accounts.market.refund_pool,
        ctx.accounts.market.void_total_cost_basis,
    );
    let position = &mut ctx.accounts.position;
    let basis = total_basis(position)?;
    let amount = trayse_lmsr::void_refund(basis, pool, total).ok_or(MarketsError::MathOverflow)?;
    position.claimed = true;
    position.realised_result = realised(position.realised_result, amount, basis)?;
    position.updated_at = now;

    pay_from_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.owner_token_account,
        &ctx.accounts.market,
        amount,
    )?;
    emit_cpi!(RefundClaimed {
        market: ctx.accounts.market.key(),
        position: ctx.accounts.position.key(),
        owner: ctx.accounts.owner.key(),
        cost_basis: basis,
        amount,
        claimed_at: now,
    });
    Ok(())
}

pub fn withdraw_liquidity_handler(ctx: Context<WithdrawLiquidity>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let amount = ctx.accounts.market.creator_leftover;
    ctx.accounts.market.creator_withdrawn = true;
    pay_from_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.creator_token_account,
        &ctx.accounts.market,
        amount,
    )?;
    emit_cpi!(LiquidityWithdrawn {
        market: ctx.accounts.market.key(),
        creator: ctx.accounts.creator.key(),
        amount,
        withdrawn_at: now,
    });
    Ok(())
}

pub fn claim_fees_handler(ctx: Context<ClaimFees>, share: FeeShare) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let market = &mut ctx.accounts.market;
    let fees = market.accrued_fees;
    // Floor of the creator's share; the application takes the remainder.
    let creator_part = (fees as u128)
        .checked_mul(market.creator_fee_share_bps as u128)
        .map(|v| v / BPS_DENOMINATOR as u128)
        .and_then(|v| u64::try_from(v).ok())
        .ok_or(MarketsError::MathOverflow)?;
    let app_part = fees
        .checked_sub(creator_part)
        .ok_or(MarketsError::MathOverflow)?;
    let amount = match share {
        FeeShare::Creator => {
            market.creator_fees_claimed = true;
            creator_part
        }
        FeeShare::App => {
            market.app_fees_claimed = true;
            app_part
        }
    };
    pay_from_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.destination,
        &ctx.accounts.market,
        amount,
    )?;
    emit_cpi!(FeesClaimed {
        market: ctx.accounts.market.key(),
        share,
        destination: ctx.accounts.destination.key(),
        amount,
        claimed_at: now,
    });
    Ok(())
}

/// Σ of a position's cost basis over every outcome.
fn total_basis(position: &Position) -> Result<u64> {
    position
        .cost_basis
        .iter()
        .try_fold(0u64, |acc, b| acc.checked_add(*b))
        .ok_or_else(|| error!(MarketsError::MathOverflow))
}
