//! Protocol configuration and the resolver set (spec §21.2, governance).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::ResolutionError;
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
