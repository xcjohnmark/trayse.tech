//! Buying and selling (spec §16.5, §16.6, §21.4, §21.5).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::*;
use crate::logic::*;
use crate::state::*;

/// Arguments of `buy`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuyArgs {
    /// Outcome index, `< market.outcome_count`.
    pub outcome: u8,
    /// USDC to spend, fee included, base units; `>= config.min_trade`.
    pub amount: u64,
    /// Slippage limit: fail if fewer shares would be received (§16.5 step 3).
    pub min_shares: u64,
}

/// `buy`: a trader spends a fixed USDC amount on one outcome.
///
/// Constraints: not paused; phase Open; outcome in range; the vault is the
/// market's; the optional approval records derive from **this market (or
/// its channel) and the signer**, so a caller cannot substitute another
/// wallet's or another market's approval (spec §21.5).
///
/// Stage 2 handler, in order (§16.5 step 4, §21.5):
/// 1. clock before `market.trading_cutoff`;
/// 2. access check, proceeding on the first that holds: visibility Public;
///    signer is `market.creator`; `market_access` supplied with status
///    Approved; `market.channel` is set and `channel_member` supplied with
///    status Approved. Otherwise `AccessDenied`;
/// 3. `amount >= config.min_trade`;
/// 4. fee `= ceil(amount * market.fee_rate_bps / 10_000)`; quote the rest
///    with `trayse_lmsr::quote_buy` and the market's snapshotted price band;
///    shares `>= min_shares`;
/// 5. transfer `amount` to the vault; `accrued_fees += fee`; update `q`,
///    `reserve`; add `amount` to the position's and the market's cost basis
///    (same value to both); assert `reserve >= max q`.
///
/// `position` is created on the first buy (`init_if_needed`); the handler
/// sets `market`, `owner` and `bump` only when `layout_version == 0`.
#[event_cpi]
#[derive(Accounts)]
#[instruction(args: BuyArgs)]
pub struct Buy<'info> {
    #[account(mut)]
    pub trader: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ MarketsError::Paused,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        constraint = market.phase == MarketPhase::Open @ MarketsError::InvalidPhase,
        constraint = args.outcome < market.outcome_count @ MarketsError::InvalidOutcome,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(
        init_if_needed,
        payer = trader,
        space = 8 + Position::INIT_SPACE,
        seeds = [POSITION_SEED, market.key().as_ref(), trader.key().as_ref()],
        bump,
    )]
    pub position: Box<Account<'info, Position>>,

    /// Market-level approval for the signer (route 3 of §21.5).
    #[account(
        seeds = [MARKET_ACCESS_SEED, market.key().as_ref(), trader.key().as_ref()],
        bump = market_access.bump,
    )]
    pub market_access: Option<Account<'info, MarketAccess>>,

    /// Channel membership for the signer in the market's channel (route 4
    /// of §21.5). A market with no channel stores the default key, under
    /// which no membership can exist.
    #[account(
        seeds = [CHANNEL_MEMBER_SEED, market.channel.as_ref(), trader.key().as_ref()],
        bump = channel_member.bump,
    )]
    pub channel_member: Option<Account<'info, ChannelMember>>,

    #[account(address = config.collateral_mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = trader_token_account.mint == config.collateral_mint
            @ MarketsError::InvalidCollateralMint,
        constraint = trader_token_account.owner == trader.key()
            @ MarketsError::InvalidTokenOwner,
    )]
    pub trader_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

/// Arguments of `sell`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SellArgs {
    /// Outcome index, `< market.outcome_count`.
    pub outcome: u8,
    /// Shares to sell; `<= position.shares[outcome]`.
    pub shares: u64,
    /// Slippage limit on net proceeds (§16.6 step 3).
    pub min_proceeds: u64,
}

/// `sell`: a position holder sells shares back to the AMM.
///
/// **P9 (Decided): restrictions never block exit.** This instruction takes
/// no configuration account (so it cannot read the pause flag) and no access
/// accounts: only the position, derived from the market and the signer.
/// Removed members and revoked traders can always sell while trading is
/// open (spec §16.6 step 4, §21.5, §24.2).
///
/// Stage 2 handler: clock before the cut-off; `shares <= position.shares`;
/// `trayse_lmsr::quote_sell` (never blocked by the price band); fee
/// `= ceil(gross * fee_rate_bps / 10_000)`; net `>= min_proceeds`;
/// `(new_basis, removed) = basis_after_sale(...)` and subtract exactly
/// `removed` from both the position and `market.total_cost_basis`; pay net
/// from the vault signed by the Market PDA; assert `reserve >= max q`.
#[event_cpi]
#[derive(Accounts)]
#[instruction(args: SellArgs)]
pub struct Sell<'info> {
    pub trader: Signer<'info>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        constraint = market.phase == MarketPhase::Open @ MarketsError::InvalidPhase,
        constraint = args.outcome < market.outcome_count @ MarketsError::InvalidOutcome,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(
        mut,
        seeds = [POSITION_SEED, market.key().as_ref(), trader.key().as_ref()],
        bump = position.bump,
    )]
    pub position: Box<Account<'info, Position>>,

    #[account(address = vault.mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = trader_token_account.mint == vault.mint @ MarketsError::InvalidCollateralMint,
        constraint = trader_token_account.owner == trader.key() @ MarketsError::InvalidTokenOwner,
    )]
    pub trader_token_account: Account<'info, TokenAccount>,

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

/// Access check of `buy` (spec §21.5), first route that holds.
fn may_buy(ctx: &Context<Buy>) -> bool {
    let market = &ctx.accounts.market;
    let trader = ctx.accounts.trader.key();
    market.visibility == Visibility::Public
        || trader == market.creator
        || ctx
            .accounts
            .market_access
            .as_ref()
            .is_some_and(|a| a.status == AccessStatus::Approved)
        || (market.channel != Pubkey::default()
            && ctx
                .accounts
                .channel_member
                .as_ref()
                .is_some_and(|m| m.status == MemberStatus::Approved))
}

pub fn buy_handler(ctx: Context<Buy>, args: BuyArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    // 1. Cut-off.
    require!(
        now < ctx.accounts.market.trading_cutoff,
        MarketsError::TradingCutoffPassed
    );
    // 2. Access.
    require!(may_buy(&ctx), MarketsError::AccessDenied);
    // 3. Minimum size.
    require!(
        args.amount >= ctx.accounts.config.min_trade,
        MarketsError::TradeBelowMinimum
    );
    // 4. Fee and quote.
    let market = &ctx.accounts.market;
    let n = market.outcome_count as usize;
    let outcome = args.outcome as usize;
    let fee = fee(args.amount, market.fee_rate_bps)?;
    let net = args
        .amount
        .checked_sub(fee)
        .ok_or(MarketsError::MathOverflow)?;
    let quote = trayse_lmsr::quote_buy(
        &market.q[..n],
        market.b,
        market.reserve,
        outcome,
        net,
        &bounds(market),
    )
    .map_err(lmsr_error)?;
    require!(
        quote.shares >= args.min_shares,
        MarketsError::SlippageExceeded
    );

    // 5. Transfer, then state.
    pay_into_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_token_account,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.vault,
        &ctx.accounts.trader,
        args.amount,
    )?;

    let market_key = ctx.accounts.market.key();
    let market = &mut ctx.accounts.market;
    market.q[outcome] = market.q[outcome]
        .checked_add(quote.shares)
        .ok_or(MarketsError::MathOverflow)?;
    market.reserve = quote.new_reserve;
    market.accrued_fees = market
        .accrued_fees
        .checked_add(fee)
        .ok_or(MarketsError::MathOverflow)?;
    market.total_cost_basis = market
        .total_cost_basis
        .checked_add(args.amount)
        .ok_or(MarketsError::MathOverflow)?;
    assert_solvent(market)?;
    let (q, reserve) = (market.q, market.reserve);

    let trader = ctx.accounts.trader.key();
    let position = &mut ctx.accounts.position;
    if position.layout_version == 0 {
        position.layout_version = LAYOUT_VERSION;
        position.bump = ctx.bumps.position;
        position.market = market_key;
        position.owner = trader;
        position.created_at = now;
    }
    position.shares[outcome] = position.shares[outcome]
        .checked_add(quote.shares)
        .ok_or(MarketsError::MathOverflow)?;
    position.cost_basis[outcome] = position.cost_basis[outcome]
        .checked_add(args.amount)
        .ok_or(MarketsError::MathOverflow)?;
    position.updated_at = now;

    emit_cpi!(Bought {
        market: market_key,
        position: position.key(),
        trader,
        outcome: args.outcome,
        amount: args.amount,
        fee,
        shares: quote.shares,
        q,
        reserve,
        traded_at: now,
    });
    Ok(())
}

pub fn sell_handler(ctx: Context<Sell>, args: SellArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        now < ctx.accounts.market.trading_cutoff,
        MarketsError::TradingCutoffPassed
    );
    let outcome = args.outcome as usize;
    let held = ctx.accounts.position.shares[outcome];
    require!(args.shares <= held, MarketsError::InsufficientShares);

    let market = &ctx.accounts.market;
    let n = market.outcome_count as usize;
    let quote = trayse_lmsr::quote_sell(
        &market.q[..n],
        market.b,
        market.reserve,
        outcome,
        args.shares,
    )
    .map_err(lmsr_error)?;
    let gross = quote.amount;
    let fee = fee(gross, market.fee_rate_bps)?;
    let proceeds = gross.checked_sub(fee).ok_or(MarketsError::MathOverflow)?;
    require!(
        proceeds >= args.min_proceeds,
        MarketsError::SlippageExceeded
    );
    let (new_basis, removed) =
        trayse_lmsr::basis_after_sale(ctx.accounts.position.cost_basis[outcome], held, args.shares)
            .ok_or(MarketsError::MathOverflow)?;

    let market = &mut ctx.accounts.market;
    market.q[outcome] = market.q[outcome]
        .checked_sub(args.shares)
        .ok_or(MarketsError::MathOverflow)?;
    market.reserve = quote.new_reserve;
    market.accrued_fees = market
        .accrued_fees
        .checked_add(fee)
        .ok_or(MarketsError::MathOverflow)?;
    market.total_cost_basis = market
        .total_cost_basis
        .checked_sub(removed)
        .ok_or(MarketsError::MathOverflow)?;
    assert_solvent(market)?;
    let (q, reserve) = (market.q, market.reserve);

    let position = &mut ctx.accounts.position;
    position.shares[outcome] = held - args.shares;
    position.cost_basis[outcome] = new_basis;
    position.realised_result = realised(position.realised_result, proceeds, removed)?;
    position.updated_at = now;

    pay_from_vault(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.collateral_mint,
        &ctx.accounts.trader_token_account,
        &ctx.accounts.market,
        proceeds,
    )?;

    emit_cpi!(Sold {
        market: ctx.accounts.market.key(),
        position: ctx.accounts.position.key(),
        trader: ctx.accounts.trader.key(),
        outcome: args.outcome,
        shares: args.shares,
        proceeds,
        fee,
        basis_removed: removed,
        q,
        reserve,
        traded_at: now,
    });
    Ok(())
}
