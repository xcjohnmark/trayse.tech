//! Permissionless finalisation and expiry (spec §11.2, §21.2, R20).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::state::*;

/// `finalize`: anyone; state OutcomePosted and the dispute deadline passed
/// → Final with the posted result.
#[event_cpi]
#[derive(Accounts)]
pub struct Finalize<'info> {
    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
    )]
    pub resolution: Account<'info, Resolution>,
}

/// `expire`: anyone; state Registered after the resolve deadline, or
/// Disputed after the maximum ruling period → Final as void.
#[event_cpi]
#[derive(Accounts)]
pub struct Expire<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
    )]
    pub resolution: Account<'info, Resolution>,
}
