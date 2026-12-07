//! Protocol configuration and the resolver set (spec §21.2, governance).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::program::TrayseResolution;
use crate::state::*;

/// Mutable protocol configuration, used by `initialize` and `set_config`.
/// The bond mint is fixed at `initialize` and the treasury is passed as an
/// account, so neither appears here.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConfigParams {
    pub governance: Pubkey,
    pub registrar: Pubkey,
    pub arbiter: Pubkey,
    /// Seconds; > 0.
    pub default_dispute_window: i64,
    /// Seconds; > 0.
    pub max_ruling_period: i64,
    /// Bond mint base units; > 0.
    pub dispute_bond_amount: u64,
    pub integrator_registration_open: bool,
}

/// `initialize`: create the configuration and the bond vault.
///
/// **[Proposed]** Only the program's upgrade authority can call it, so the
/// first caller after deployment cannot seize governance.
#[event_cpi]
#[derive(Accounts)]
pub struct Initialize<'info> {
    /// Upgrade authority of this program; pays rent.
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        constraint = resolution_program.programdata_address()? == Some(program_data.key())
            @ ResolutionError::InvalidProgramData,
    )]
    pub resolution_program: Program<'info, TrayseResolution>,

    #[account(
        constraint = program_data.upgrade_authority_address == Some(authority.key())
            @ ResolutionError::NotUpgradeAuthority,
    )]
    pub program_data: Account<'info, ProgramData>,

    #[account(
        init,
        payer = authority,
        space = 8 + ProtocolConfig::INIT_SPACE,
        seeds = [CONFIG_SEED],
        bump,
    )]
    pub config: Account<'info, ProtocolConfig>,

    /// Bond collateral mint (USDC, D28). Classic SPL Token only.
    pub bond_mint: Account<'info, Mint>,

    /// Holds dispute bonds. Authority: the `config` PDA.
    #[account(
        init,
        payer = authority,
        seeds = [BOND_VAULT_SEED],
        bump,
        token::mint = bond_mint,
        token::authority = config,
        token::token_program = token_program,
    )]
    pub bond_vault: Account<'info, TokenAccount>,

    /// Receives forfeited bonds.
    #[account(constraint = treasury.mint == bond_mint.key() @ ResolutionError::InvalidBondMint)]
    pub treasury: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

/// `set_config`: governance replaces the mutable configuration.
#[event_cpi]
#[derive(Accounts)]
pub struct SetConfig<'info> {
    pub governance: Signer<'info>,

    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = governance @ ResolutionError::NotGovernance,
    )]
    pub config: Account<'info, ProtocolConfig>,

    /// New (or unchanged) treasury.
    #[account(constraint = treasury.mint == config.bond_mint @ ResolutionError::InvalidBondMint)]
    pub treasury: Account<'info, TokenAccount>,
}

/// `add_resolver`: governance adds a key to the resolver set.
///
/// **[Proposed]** A removed key cannot be re-added (its record already
/// exists); rotation uses a new key.
#[event_cpi]
#[derive(Accounts)]
#[instruction(resolver_authority: Pubkey)]
pub struct AddResolver<'info> {
    pub governance: Signer<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = governance @ ResolutionError::NotGovernance,
    )]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        init,
        payer = payer,
        space = 8 + Resolver::INIT_SPACE,
        seeds = [RESOLVER_SEED, resolver_authority.as_ref()],
        bump,
    )]
    pub resolver: Account<'info, Resolver>,

    pub system_program: Program<'info, System>,
}

/// `remove_resolver`: governance marks a resolver removed. The record is
/// kept as history.
#[event_cpi]
#[derive(Accounts)]
pub struct RemoveResolver<'info> {
    pub governance: Signer<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = governance @ ResolutionError::NotGovernance,
    )]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [RESOLVER_SEED, resolver.authority.as_ref()],
        bump = resolver.bump,
    )]
    pub resolver: Account<'info, Resolver>,
}

// ---------------------------------------------------------------------------
// Handlers (Phase 2.1)
// ---------------------------------------------------------------------------

/// Checks shared by `initialize` and `set_config`.
///
/// **[Proposed]** Every authority must be a real key (not the default
/// all-zero key, which nobody can sign for), and every duration and the bond
/// must be positive. The spec sets no values (O4, R20); upper bounds are not
/// enforced because every use of these values is checked arithmetic.
fn validate_config(params: &ConfigParams) -> Result<()> {
    for key in [params.governance, params.registrar, params.arbiter] {
        require_keys_neq!(key, Pubkey::default(), ResolutionError::InvalidConfig);
    }
    require!(
        params.default_dispute_window > 0,
        ResolutionError::InvalidConfig
    );
    require!(params.max_ruling_period > 0, ResolutionError::InvalidConfig);
    require!(
        params.dispute_bond_amount > 0,
        ResolutionError::InvalidConfig
    );
    Ok(())
}

pub fn initialize_handler(ctx: Context<Initialize>, params: ConfigParams) -> Result<()> {
    validate_config(&params)?;
    let config_key = ctx.accounts.config.key();
    let bond_mint = ctx.accounts.bond_mint.key();
    let treasury = ctx.accounts.treasury.key();
    ctx.accounts.config.set_inner(ProtocolConfig {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.config,
        bond_vault_bump: ctx.bumps.bond_vault,
        governance: params.governance,
        registrar: params.registrar,
        arbiter: params.arbiter,
        bond_mint,
        treasury,
        default_dispute_window: params.default_dispute_window,
        max_ruling_period: params.max_ruling_period,
        dispute_bond_amount: params.dispute_bond_amount,
        integrator_registration_open: params.integrator_registration_open,
    });
    emit_cpi!(ProtocolInitialized {
        config: config_key,
        governance: params.governance,
        registrar: params.registrar,
        arbiter: params.arbiter,
        bond_mint,
        treasury,
        default_dispute_window: params.default_dispute_window,
        max_ruling_period: params.max_ruling_period,
        dispute_bond_amount: params.dispute_bond_amount,
        integrator_registration_open: params.integrator_registration_open,
    });
    Ok(())
}

pub fn set_config_handler(ctx: Context<SetConfig>, params: ConfigParams) -> Result<()> {
    validate_config(&params)?;
    let treasury = ctx.accounts.treasury.key();
    // **[Proposed]** The treasury may not be the bond vault: forfeited bonds
    // would never leave the vault.
    let bond_vault = Pubkey::create_program_address(
        &[BOND_VAULT_SEED, &[ctx.accounts.config.bond_vault_bump]],
        &crate::ID,
    )
    .map_err(|_| error!(ResolutionError::InvalidTreasury))?;
    require_keys_neq!(treasury, bond_vault, ResolutionError::InvalidTreasury);

    let config_key = ctx.accounts.config.key();
    let config = &mut ctx.accounts.config;
    config.governance = params.governance;
    config.registrar = params.registrar;
    config.arbiter = params.arbiter;
    config.treasury = treasury;
    config.default_dispute_window = params.default_dispute_window;
    config.max_ruling_period = params.max_ruling_period;
    config.dispute_bond_amount = params.dispute_bond_amount;
    config.integrator_registration_open = params.integrator_registration_open;
    emit_cpi!(ConfigUpdated {
        config: config_key,
        governance: params.governance,
        registrar: params.registrar,
        arbiter: params.arbiter,
        treasury,
        default_dispute_window: params.default_dispute_window,
        max_ruling_period: params.max_ruling_period,
        dispute_bond_amount: params.dispute_bond_amount,
        integrator_registration_open: params.integrator_registration_open,
    });
    Ok(())
}

pub fn add_resolver_handler(ctx: Context<AddResolver>, resolver_authority: Pubkey) -> Result<()> {
    require_keys_neq!(
        resolver_authority,
        Pubkey::default(),
        ResolutionError::InvalidConfig
    );
    let now = Clock::get()?.unix_timestamp;
    let resolver_key = ctx.accounts.resolver.key();
    ctx.accounts.resolver.set_inner(Resolver {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.resolver,
        authority: resolver_authority,
        status: ResolverStatus::Active,
        added_at: now,
        removed_at: 0,
    });
    emit_cpi!(ResolverAdded {
        resolver: resolver_key,
        authority: resolver_authority,
        added_at: now,
    });
    Ok(())
}

pub fn remove_resolver_handler(ctx: Context<RemoveResolver>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolver_key = ctx.accounts.resolver.key();
    let resolver = &mut ctx.accounts.resolver;
    require!(
        resolver.status == ResolverStatus::Active,
        ResolutionError::ResolverNotActive
    );
    resolver.status = ResolverStatus::Removed;
    resolver.removed_at = now;
    let authority = resolver.authority;
    emit_cpi!(ResolverRemoved {
        resolver: resolver_key,
        authority,
        removed_at: now,
    });
    Ok(())
}
