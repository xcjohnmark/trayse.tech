//! Market creation, funding, private-market approvals and cancellation
//! (spec §15, §16.3, §21.4, §21.6).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::MarketsError;
use crate::state::*;
use crate::trayse_resolution::{self as resolution, program::TrayseResolution};

/// Clear price parameters for on-chain-verified templates, forwarded to the
/// Resolution program unchanged; all zero for other templates. Same layout
/// as `trayse_resolution::PriceParams` (44 bytes).
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, Default, InitSpace,
)]
pub struct ResolutionPriceParams {
    pub feed_id: [u8; FEED_ID_LEN],
    pub strike_price: i64,
    pub strike_expo: i32,
}

/// Arguments of `create_market`.
///
/// `market_ref` and `declared_creator` are **not** arguments: the program
/// sets them to the new `Market` address and the signer (spec §21.6), so a
/// creator cannot register a market under another name.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct CreateMarketArgs {
    /// Fixed for the life of the market (spec §10.5).
    pub visibility: Visibility,
    /// Salted commitment to the question text (spec §24.1); non-zero.
    pub question_commitment: [u8; HASH_LEN],
    /// Custom-rule commitment; zero unless a custom-rule market (R21).
    pub rule_commitment: [u8; HASH_LEN],

    // Forwarded to `trayse_resolution::register_resolution`.
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    /// Salted commitment to the market parameters (`trayse-commit`).
    pub parameter_commitment: [u8; HASH_LEN],
    /// `MIN_OUTCOMES..=MAX_OUTCOMES`; the Resolution program checks it
    /// against the template.
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    /// Restricted evidence disclosure (spec §13.4). Must be true for a
    /// private market: its evidence is readable only by those who can see
    /// the market, so the protocol API must not publish it (§13.4, INV-17).
    pub restricted: bool,
    pub price: ResolutionPriceParams,
}

/// `create_market`: an active creator creates a market and its Resolution
/// record in one instruction (spec §21.6: a market cannot exist without a
/// record).
///
/// Account constraints enforce: signer is an active creator; not paused; if
/// a channel is named, the signer owns it, it is active, and visibility is
/// private; the Integrator is this application's; the Resolution record
/// address is the Resolution program's PDA
/// `["resolution", integrator, market]`.
///
/// Stage 2 handler: check `args.outcome_count` in range and the commitments
/// non-zero; CPI `register_resolution` (`register_resolution_cpi`); then
/// write the Market in phase Unfunded, copying the cut-off and outcome count
/// from the args just registered (identical to the new record), snapshotting
/// the fee rate, fee split and price band from `config`, and increment
/// `creator_account.market_count`. The Resolution program checks the
/// template, the timing order, the outcome bounds and the registrar.
#[event_cpi]
#[derive(Accounts)]
#[instruction(args: CreateMarketArgs)]
pub struct CreateMarket<'info> {
    /// The creator; pays rent for the Market and the Resolution record.
    #[account(
        mut,
        constraint = args.visibility == Visibility::Public || args.restricted
            @ MarketsError::PrivateMustBeRestricted,
    )]
    pub creator: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ MarketsError::Paused,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        mut,
        seeds = [CREATOR_SEED, creator.key().as_ref()],
        bump = creator_account.bump,
        constraint = creator_account.status == CreatorStatus::Active
            @ MarketsError::CreatorNotActive,
    )]
    pub creator_account: Box<Account<'info, Creator>>,

    /// Optional channel. Only the channel's owner opens markets in it, and
    /// only private ones (spec §10.4, §10.5).
    #[account(
        seeds = [CHANNEL_SEED, channel.creator.as_ref(), &channel.channel_number.to_le_bytes()],
        bump = channel.bump,
        has_one = creator @ MarketsError::NotChannelOwner,
        constraint = channel.status == ChannelStatus::Active @ MarketsError::ChannelNotActive,
        constraint = args.visibility == Visibility::Private @ MarketsError::ChannelRequiresPrivate,
    )]
    pub channel: Option<Account<'info, Channel>>,

    #[account(
        init,
        payer = creator,
        space = 8 + Market::INIT_SPACE,
        seeds = [
            MARKET_SEED,
            creator.key().as_ref(),
            &creator_account.market_count.to_le_bytes(),
        ],
        bump,
    )]
    pub market: Box<Account<'info, Market>>,

    /// CHECK: this program's integrator-authority PDA; signs the CPI.
    #[account(seeds = [INTEGRATOR_AUTHORITY_SEED], bump = config.integrator_authority_bump)]
    pub integrator_authority: UncheckedAccount<'info>,

    /// CHECK: the Resolution program's `ProtocolConfig`; it checks its seeds.
    pub resolution_config: UncheckedAccount<'info>,

    /// CHECK: this application's `Integrator` in the Resolution program,
    /// pinned to the configured address. The Resolution program checks it
    /// is active and that `integrator_authority` is its authority.
    #[account(address = config.integrator @ MarketsError::InvalidIntegrator)]
    pub integrator: UncheckedAccount<'info>,

    /// CHECK: the template version; the Resolution program derives it from
    /// the template identifier and version and checks it is active.
    pub template: UncheckedAccount<'info>,

    /// Registrar co-signer for approval-mode templates (spec §11.3). The
    /// signature passes through the CPI; the Resolution program checks the
    /// address.
    pub registrar: Option<Signer<'info>>,

    /// CHECK: the new Resolution record, created by the Resolution program
    /// in the CPI. Address constrained to its PDA for this market.
    #[account(
        mut,
        seeds = [
            resolution::constants::RESOLUTION_SEED,
            integrator.key().as_ref(),
            market.key().as_ref(),
        ],
        bump,
        seeds::program = resolution_program.key(),
    )]
    pub resolution: UncheckedAccount<'info>,

    /// CHECK: the Resolution program's event authority; the Resolution
    /// program checks it (`event-cpi`).
    pub resolution_event_authority: UncheckedAccount<'info>,

    pub resolution_program: Program<'info, TrayseResolution>,
    pub system_program: Program<'info, System>,
}

impl<'info> CreateMarket<'info> {
    /// CPI into `trayse_resolution::register_resolution`, signed by the
    /// integrator-authority PDA, with `market_ref` = the new Market address
    /// and `declared_creator` = the signer (spec §21.6). Phase 1.5 wiring
    /// through `declare_program!`; the handler calls it from Stage 2.
    pub fn register_resolution_cpi(&self, args: &CreateMarketArgs) -> Result<()> {
        let bump = [self.config.integrator_authority_bump];
        let seeds: &[&[u8]] = &[INTEGRATOR_AUTHORITY_SEED, &bump];
        let signer_seeds = &[seeds];
        let accounts = resolution::cpi::accounts::RegisterResolution {
            authority: self.integrator_authority.to_account_info(),
            payer: self.creator.to_account_info(),
            config: self.resolution_config.to_account_info(),
            integrator: self.integrator.to_account_info(),
            template: self.template.to_account_info(),
            registrar: self.registrar.as_ref().map(|r| r.to_account_info()),
            resolution: self.resolution.to_account_info(),
            system_program: self.system_program.to_account_info(),
            event_authority: self.resolution_event_authority.to_account_info(),
            program: self.resolution_program.to_account_info(),
        };
        let register_args = resolution::types::RegisterResolutionArgs {
            market_ref: self.market.key().to_bytes(),
            template_id: args.template_id,
            template_version: args.template_version,
            parameter_commitment: args.parameter_commitment,
            declared_creator: self.creator.key(),
            outcome_count: args.outcome_count,
            trading_cutoff: args.trading_cutoff,
            earliest_resolution: args.earliest_resolution,
            resolve_deadline: args.resolve_deadline,
            restricted: args.restricted,
            price: resolution::types::PriceParams {
                feed_id: args.price.feed_id,
                strike_price: args.price.strike_price,
                strike_expo: args.price.strike_expo,
            },
        };
        resolution::cpi::register_resolution(
            CpiContext::new_with_signer(resolution::ID, accounts, signer_seeds),
            register_args,
        )
    }
}

/// `fund_market`: the creator funds the vault and opens trading.
///
/// Constraints: signer is the market's creator; phase Unfunded; not paused.
/// The vault is created here (only funded markets have one) as an SPL token
/// account of the collateral mint whose authority is the `Market` PDA.
/// Stage 2 handler: `amount >= config.min_funding`; clock before
/// `market.trading_cutoff`; `b = liquidity_for_funding(amount, n)`;
/// `reserve = ceil(C_up(0))`; transfer `amount`; phase Open.
#[event_cpi]
#[derive(Accounts)]
pub struct FundMarket<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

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
        has_one = creator @ MarketsError::NotMarketCreator,
        constraint = market.phase == MarketPhase::Unfunded @ MarketsError::InvalidPhase,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(address = config.collateral_mint @ MarketsError::InvalidCollateralMint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = creator_token_account.mint == config.collateral_mint
            @ MarketsError::InvalidCollateralMint,
        constraint = creator_token_account.owner == creator.key()
            @ MarketsError::InvalidTokenOwner,
    )]
    pub creator_token_account: Account<'info, TokenAccount>,

    /// The market's vault. Authority: the `Market` PDA; no other key.
    #[account(
        init,
        payer = creator,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump,
        token::mint = collateral_mint,
        token::authority = market,
        token::token_program = token_program,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

/// `approve_trader`: the creator of a private market approves `wallet` for
/// that market. Creates the record (creator pays rent, spec §24.1) or
/// re-approves a revoked one.
#[event_cpi]
#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct ApproveTrader<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

    #[account(
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = creator @ MarketsError::NotMarketCreator,
        constraint = market.visibility == Visibility::Private @ MarketsError::MarketNotPrivate,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(
        init_if_needed,
        payer = creator,
        space = 8 + MarketAccess::INIT_SPACE,
        seeds = [MARKET_ACCESS_SEED, market.key().as_ref(), wallet.as_ref()],
        bump,
    )]
    pub access: Account<'info, MarketAccess>,

    pub system_program: Program<'info, System>,
}

/// `revoke_trader`: the creator of a private market revokes an approval.
/// Positions are untouched; exit is never blocked (P9).
#[event_cpi]
#[derive(Accounts)]
pub struct RevokeTrader<'info> {
    pub creator: Signer<'info>,

    #[account(
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = creator @ MarketsError::NotMarketCreator,
        constraint = market.visibility == Visibility::Private @ MarketsError::MarketNotPrivate,
    )]
    pub market: Box<Account<'info, Market>>,

    #[account(
        mut,
        seeds = [MARKET_ACCESS_SEED, market.key().as_ref(), access.wallet.as_ref()],
        bump = access.bump,
        has_one = market @ MarketsError::MarketMismatch,
    )]
    pub access: Account<'info, MarketAccess>,
}

/// `cancel_market`: the creator cancels a market with no shares outstanding.
///
/// Constraints: signer is the creator; phase Unfunded or Open; every share
/// count zero; the Resolution record is the market's own and owned by the
/// Resolution program. The Resolution program itself requires state
/// Registered and the clock before the trading cut-off.
/// Stage 2 handler: CPI `cancel_resolution` (`cancel_resolution_cpi`); if
/// the market is Open, the vault and creator token account are required and
/// the vault balance **minus `accrued_fees`** returns to the creator; phase
/// Cancelled. A market that traded and was sold back to zero shares has
/// fees: they stay in the vault and are split by `claim_fees`, so the app's
/// share is never paid to the creator.
/// Not affected by the pause (spec §21.4).
#[event_cpi]
#[derive(Accounts)]
pub struct CancelMarket<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = integrator @ MarketsError::InvalidIntegrator,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_number.to_le_bytes()],
        bump = market.bump,
        has_one = creator @ MarketsError::NotMarketCreator,
        has_one = resolution @ MarketsError::ResolutionMismatch,
        constraint = matches!(market.phase, MarketPhase::Unfunded | MarketPhase::Open)
            @ MarketsError::InvalidPhase,
        constraint = market.q.iter().all(|shares| *shares == 0) @ MarketsError::SharesOutstanding,
    )]
    pub market: Box<Account<'info, Market>>,

    /// Required when the market is Open (an Unfunded market has no vault).
    #[account(
        mut,
        seeds = [VAULT_SEED, market.key().as_ref()],
        bump = market.vault_bump,
    )]
    pub vault: Option<Account<'info, TokenAccount>>,

    /// Required when the market is Open; receives the funding.
    #[account(
        mut,
        constraint = creator_token_account.mint == config.collateral_mint
            @ MarketsError::InvalidCollateralMint,
        constraint = creator_token_account.owner == creator.key()
            @ MarketsError::InvalidTokenOwner,
    )]
    pub creator_token_account: Option<Account<'info, TokenAccount>>,

    /// CHECK: this program's integrator-authority PDA; signs the CPI.
    #[account(seeds = [INTEGRATOR_AUTHORITY_SEED], bump = config.integrator_authority_bump)]
    pub integrator_authority: UncheckedAccount<'info>,

    /// CHECK: this application's `Integrator`; pinned by `config.has_one`.
    pub integrator: UncheckedAccount<'info>,

    /// CHECK: the market's Resolution record (`market.has_one`), owned by the
    /// Resolution program. Written only by that program, in the CPI.
    #[account(mut, owner = resolution_program.key() @ MarketsError::ResolutionMismatch)]
    pub resolution: UncheckedAccount<'info>,

    /// CHECK: the Resolution program's event authority; it checks it.
    pub resolution_event_authority: UncheckedAccount<'info>,

    pub resolution_program: Program<'info, TrayseResolution>,
    pub token_program: Program<'info, Token>,
}

impl<'info> CancelMarket<'info> {
    /// CPI into `trayse_resolution::cancel_resolution`, signed by the
    /// integrator-authority PDA. Phase 1.5 wiring through `declare_program!`;
    /// the handler calls it from Stage 2.
    pub fn cancel_resolution_cpi(&self) -> Result<()> {
        let bump = [self.config.integrator_authority_bump];
        let seeds: &[&[u8]] = &[INTEGRATOR_AUTHORITY_SEED, &bump];
        let signer_seeds = &[seeds];
        let accounts = resolution::cpi::accounts::CancelResolution {
            authority: self.integrator_authority.to_account_info(),
            integrator: self.integrator.to_account_info(),
            resolution: self.resolution.to_account_info(),
            event_authority: self.resolution_event_authority.to_account_info(),
            program: self.resolution_program.to_account_info(),
        };
        resolution::cpi::cancel_resolution(CpiContext::new_with_signer(
            resolution::ID,
            accounts,
            signer_seeds,
        ))
    }
}
