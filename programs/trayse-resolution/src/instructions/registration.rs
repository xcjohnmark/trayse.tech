//! Integrators and resolution records (spec §11.3, §21.2, §21.6).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::state::*;

/// `register_integrator`: create an integrator identity.
///
/// R23 (open self-registration) is a decision gate: when
/// `config.integrator_registration_open` is false, governance must co-sign.
/// Rate limiting is the rent the payer spends plus off-chain limits.
#[event_cpi]
#[derive(Accounts)]
pub struct RegisterIntegrator<'info> {
    /// The integrator's authority (for the Markets program: its PDA).
    pub authority: Signer<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, ProtocolConfig>,

    /// Required only while registration is closed.
    #[account(address = config.governance @ ResolutionError::NotGovernance)]
    pub governance: Option<Signer<'info>>,

    #[account(
        init,
        payer = payer,
        space = 8 + Integrator::INIT_SPACE,
        seeds = [INTEGRATOR_SEED, authority.key().as_ref()],
        bump,
    )]
    pub integrator: Account<'info, Integrator>,

    pub system_program: Program<'info, System>,
}

/// Arguments of `register_resolution`: exactly the binding fields of
/// spec §11.3 step 4 and §21.1.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct RegisterResolutionArgs {
    /// Integrator's market reference (Markets program: the `Market` address).
    pub market_ref: [u8; MARKET_REF_LEN],
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    /// Salted commitment to the parameters (`trayse-commit`); non-zero.
    pub parameter_commitment: [u8; HASH_LEN],
    /// The market's creator; may never post its outcome (D10).
    pub declared_creator: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    /// Restricted evidence disclosure (§13.4).
    pub restricted: bool,
    /// **[Proposed]** Clear parameters for on-chain-verified templates; all
    /// zero otherwise. The feed must be on the template's allowlist.
    pub price: PriceParams,
}

/// `register_resolution`: create an immutable resolution record in state
/// Registered.
///
/// **[Proposed] registrar approval = co-signature.** For templates with
/// `RegistrationMode::Approval` the registrar key must sign this
/// transaction. Its signature covers every argument above, so an approval
/// cannot be reused for a different payload, and it reaches this program
/// unchanged through the Markets program's CPI. Permissionless templates
/// omit the account.
#[event_cpi]
#[derive(Accounts)]
#[instruction(args: RegisterResolutionArgs)]
pub struct RegisterResolution<'info> {
    pub authority: Signer<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        seeds = [INTEGRATOR_SEED, authority.key().as_ref()],
        bump = integrator.bump,
        has_one = authority @ ResolutionError::NotIntegratorAuthority,
        constraint = integrator.status == IntegratorStatus::Active
            @ ResolutionError::IntegratorNotActive,
    )]
    pub integrator: Account<'info, Integrator>,

    #[account(
        seeds = [
            TEMPLATE_SEED,
            &args.template_id[..TEMPLATE_ID_SEED_SPLIT],
            &args.template_id[TEMPLATE_ID_SEED_SPLIT..],
            &args.template_version.to_le_bytes(),
        ],
        bump = template.bump,
    )]
    pub template: Account<'info, Template>,

    /// Registrar co-signer; required for approval-mode templates.
    #[account(address = config.registrar @ ResolutionError::InvalidRegistrar)]
    pub registrar: Option<Signer<'info>>,

    #[account(
        init,
        payer = payer,
        space = 8 + Resolution::INIT_SPACE,
        seeds = [RESOLUTION_SEED, integrator.key().as_ref(), args.market_ref.as_ref()],
        bump,
    )]
    pub resolution: Account<'info, Resolution>,

    pub system_program: Program<'info, System>,
}

/// `cancel_resolution`: state Registered and before the trading cut-off →
/// Cancelled. The Markets program calls it only with no shares outstanding.
#[event_cpi]
#[derive(Accounts)]
pub struct CancelResolution<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [INTEGRATOR_SEED, authority.key().as_ref()],
        bump = integrator.bump,
        has_one = authority @ ResolutionError::NotIntegratorAuthority,
    )]
    pub integrator: Account<'info, Integrator>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, integrator.key().as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
        has_one = integrator @ ResolutionError::NotIntegratorAuthority,
    )]
    pub resolution: Account<'info, Resolution>,
}
