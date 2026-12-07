//! Application configuration, pause, and the integrator registration
//! (spec §21.4, admin).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, TokenAccount};

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::*;
use crate::logic::validate_config;
use crate::program::TrayseMarkets;
use crate::state::*;
use crate::trayse_resolution::{self as resolution, program::TrayseResolution};

/// Mutable application configuration, used by `initialize` and
/// `set_config`. The collateral mint is fixed at `initialize` and the fee
/// destination is passed as an account, so neither appears here. The pause
/// flag has its own instruction.
///
/// Range checks for Stage 2: `fee_rate_bps <= BPS_DENOMINATOR`,
/// `creator_fee_share_bps <= BPS_DENOMINATOR`, `min_trade > 0` (so a fee
/// cannot round to zero, §16.11), `min_funding > 0`, and the price band must
/// satisfy `trayse_lmsr::PriceBounds::validate` for every outcome count
/// 2..=8 (`1 <= min < max < PPM`, `min * 8 <= PPM`, `max * 2 >= PPM`).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConfigParams {
    pub admin: Pubkey,
    pub creator_admin: Pubkey,
    /// Basis points (O2: not set).
    pub fee_rate_bps: u16,
    /// Creator's share of resolved-market fees, basis points (§16.7: not set).
    pub creator_fee_share_bps: u16,
    /// Base units.
    pub min_funding: u64,
    /// Base units.
    pub min_trade: u64,
    /// **[Proposed]** default 10_000 (1%).
    pub price_min_ppm: u32,
    /// **[Proposed]** default 990_000 (99%).
    pub price_max_ppm: u32,
}

/// `initialize`: create the application configuration.
///
/// **[Proposed]** Only the program's upgrade authority can call it, so the
/// first caller after deployment cannot seize the admin role (same rule as
/// the Resolution program).
///
/// Also derives, and records, the integrator-authority PDA bump and this
/// application's `Integrator` address in the Resolution program. The
/// Integrator account need not exist yet: `register_integrator` creates it.
#[event_cpi]
#[derive(Accounts)]
pub struct Initialize<'info> {
    /// Upgrade authority of this program; pays rent.
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        constraint = markets_program.programdata_address()? == Some(program_data.key())
            @ MarketsError::InvalidProgramData,
    )]
    pub markets_program: Program<'info, TrayseMarkets>,

    #[account(
        constraint = program_data.upgrade_authority_address == Some(authority.key())
            @ MarketsError::NotUpgradeAuthority,
    )]
    pub program_data: Account<'info, ProgramData>,

    #[account(
        init,
        payer = authority,
        space = 8 + AppConfig::INIT_SPACE,
        seeds = [APP_CONFIG_SEED],
        bump,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    /// Collateral mint (USDC, D28). Classic SPL Token only.
    pub collateral_mint: Account<'info, Mint>,

    /// Receives the application's fee share.
    #[account(
        constraint = fee_destination.mint == collateral_mint.key()
            @ MarketsError::InvalidCollateralMint,
    )]
    pub fee_destination: Account<'info, TokenAccount>,

    /// CHECK: data-less PDA of this program; only its address and bump are
    /// recorded. It signs CPIs into the Resolution program.
    #[account(seeds = [INTEGRATOR_AUTHORITY_SEED], bump)]
    pub integrator_authority: UncheckedAccount<'info>,

    /// CHECK: address only. The Resolution program's `Integrator` PDA for
    /// `integrator_authority`; it may not exist yet.
    #[account(
        seeds = [resolution::constants::INTEGRATOR_SEED, integrator_authority.key().as_ref()],
        bump,
        seeds::program = resolution_program.key(),
    )]
    pub integrator: UncheckedAccount<'info>,

    pub resolution_program: Program<'info, TrayseResolution>,
    pub system_program: Program<'info, System>,
}

/// `set_config`: the admin replaces the mutable configuration. Live markets
/// keep the fee and price-band terms they snapshotted at creation.
#[event_cpi]
#[derive(Accounts)]
pub struct SetConfig<'info> {
    pub admin: Signer<'info>,

    #[account(
        mut,
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ MarketsError::NotAdmin,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    /// New (or unchanged) application fee destination.
    #[account(
        constraint = fee_destination.mint == config.collateral_mint
            @ MarketsError::InvalidCollateralMint,
    )]
    pub fee_destination: Account<'info, TokenAccount>,
}

/// `set_pause`: the admin sets the pause flag. The flag blocks only
/// `create_market`, `fund_market` and `buy` (spec §21.4). `sell`, `redeem`
/// and `claim_refund` do not take the configuration account at all (P9).
#[event_cpi]
#[derive(Accounts)]
pub struct SetPause<'info> {
    pub admin: Signer<'info>,

    #[account(
        mut,
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ MarketsError::NotAdmin,
    )]
    pub config: Box<Account<'info, AppConfig>>,
}

/// `register_integrator` **[Proposed addition to spec §21.4]**: create this
/// application's `Integrator` identity in the Resolution program.
///
/// The Markets program's integrator authority is the PDA
/// `[INTEGRATOR_AUTHORITY_SEED]` of this program, and only this program can
/// sign for it. `trayse_resolution::register_integrator` requires that
/// authority as a signer, so the registration must be a CPI from here.
/// Admin only. While the Resolution program's integrator registration is
/// closed (R23), its governance key co-signs and the signature passes
/// through. Changes no Markets state, so it has no Markets event; the
/// Resolution program emits `IntegratorRegistered`.
#[derive(Accounts)]
pub struct RegisterIntegrator<'info> {
    pub admin: Signer<'info>,

    /// Pays the Integrator account's rent.
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ MarketsError::NotAdmin,
        has_one = integrator @ MarketsError::InvalidIntegrator,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    /// CHECK: this program's integrator-authority PDA; signs the CPI.
    #[account(seeds = [INTEGRATOR_AUTHORITY_SEED], bump = config.integrator_authority_bump)]
    pub integrator_authority: UncheckedAccount<'info>,

    /// CHECK: the Resolution program's `ProtocolConfig`; the Resolution
    /// program checks its seeds.
    pub resolution_config: UncheckedAccount<'info>,

    /// Resolution governance co-signer, required by the Resolution program
    /// while integrator registration is closed (R23). It checks the address.
    pub resolution_governance: Option<Signer<'info>>,

    /// CHECK: created by the Resolution program in the CPI; address pinned
    /// to `config.integrator` by `has_one`.
    #[account(mut)]
    pub integrator: UncheckedAccount<'info>,

    /// CHECK: the Resolution program's event authority; the Resolution
    /// program checks it (`event-cpi`).
    pub resolution_event_authority: UncheckedAccount<'info>,

    pub resolution_program: Program<'info, TrayseResolution>,
    pub system_program: Program<'info, System>,
}

impl<'info> RegisterIntegrator<'info> {
    /// CPI into `trayse_resolution::register_integrator`, signed by the
    /// integrator-authority PDA. Phase 1.5 wiring through `declare_program!`;
    /// the handler calls it from Stage 2.
    pub fn register_integrator_cpi(&self) -> Result<()> {
        let bump = [self.config.integrator_authority_bump];
        let seeds: &[&[u8]] = &[INTEGRATOR_AUTHORITY_SEED, &bump];
        let signer_seeds = &[seeds];
        let accounts = resolution::cpi::accounts::RegisterIntegrator {
            authority: self.integrator_authority.to_account_info(),
            payer: self.payer.to_account_info(),
            config: self.resolution_config.to_account_info(),
            governance: self
                .resolution_governance
                .as_ref()
                .map(|g| g.to_account_info()),
            integrator: self.integrator.to_account_info(),
            system_program: self.system_program.to_account_info(),
            event_authority: self.resolution_event_authority.to_account_info(),
            program: self.resolution_program.to_account_info(),
        };
        resolution::cpi::register_integrator(CpiContext::new_with_signer(
            resolution::ID,
            accounts,
            signer_seeds,
        ))
    }
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub fn initialize_handler(ctx: Context<Initialize>, params: ConfigParams) -> Result<()> {
    validate_config(&params)?;
    let config = &mut ctx.accounts.config;
    config.layout_version = LAYOUT_VERSION;
    config.bump = ctx.bumps.config;
    config.integrator_authority_bump = ctx.bumps.integrator_authority;
    config.admin = params.admin;
    config.creator_admin = params.creator_admin;
    config.collateral_mint = ctx.accounts.collateral_mint.key();
    config.resolution_program = resolution::ID;
    config.integrator = ctx.accounts.integrator.key();
    config.fee_destination = ctx.accounts.fee_destination.key();
    config.fee_rate_bps = params.fee_rate_bps;
    config.creator_fee_share_bps = params.creator_fee_share_bps;
    config.min_funding = params.min_funding;
    config.min_trade = params.min_trade;
    config.price_min_ppm = params.price_min_ppm;
    config.price_max_ppm = params.price_max_ppm;
    config.paused = false;
    emit_cpi!(AppInitialized {
        config: config.key(),
        admin: config.admin,
        creator_admin: config.creator_admin,
        collateral_mint: config.collateral_mint,
        resolution_program: config.resolution_program,
        integrator: config.integrator,
        fee_destination: config.fee_destination,
        fee_rate_bps: config.fee_rate_bps,
        creator_fee_share_bps: config.creator_fee_share_bps,
        min_funding: config.min_funding,
        min_trade: config.min_trade,
        price_min_ppm: config.price_min_ppm,
        price_max_ppm: config.price_max_ppm,
    });
    Ok(())
}

pub fn set_config_handler(ctx: Context<SetConfig>, params: ConfigParams) -> Result<()> {
    validate_config(&params)?;
    let config = &mut ctx.accounts.config;
    config.admin = params.admin;
    config.creator_admin = params.creator_admin;
    config.fee_destination = ctx.accounts.fee_destination.key();
    config.fee_rate_bps = params.fee_rate_bps;
    config.creator_fee_share_bps = params.creator_fee_share_bps;
    config.min_funding = params.min_funding;
    config.min_trade = params.min_trade;
    config.price_min_ppm = params.price_min_ppm;
    config.price_max_ppm = params.price_max_ppm;
    emit_cpi!(AppConfigUpdated {
        config: config.key(),
        admin: config.admin,
        creator_admin: config.creator_admin,
        fee_destination: config.fee_destination,
        fee_rate_bps: config.fee_rate_bps,
        creator_fee_share_bps: config.creator_fee_share_bps,
        min_funding: config.min_funding,
        min_trade: config.min_trade,
        price_min_ppm: config.price_min_ppm,
        price_max_ppm: config.price_max_ppm,
    });
    Ok(())
}

pub fn set_pause_handler(ctx: Context<SetPause>, paused: bool) -> Result<()> {
    let config = &mut ctx.accounts.config;
    config.paused = paused;
    emit_cpi!(PauseSet {
        config: config.key(),
        paused,
        set_at: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

pub fn register_integrator_handler(ctx: Context<RegisterIntegrator>) -> Result<()> {
    ctx.accounts.register_integrator_cpi()
}
