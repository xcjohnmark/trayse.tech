//! Permissionless finalisation and expiry (spec §11.2, §21.2, R20).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::instructions::disputes::ruling_deadline;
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

// ---------------------------------------------------------------------------
// Handlers (Phase 2.1)
// ---------------------------------------------------------------------------

/// OutcomePosted and the dispute deadline passed → Final with the posted
/// result.
///
/// **[Proposed]** "Passed" means strictly after `dispute_deadline`: the
/// deadline second itself still belongs to the dispute window.
pub fn finalize_handler(ctx: Context<Finalize>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let resolution = &mut ctx.accounts.resolution;
    require!(
        resolution.state == ResolutionState::OutcomePosted,
        ResolutionError::InvalidState
    );
    require!(
        now > resolution.dispute_deadline,
        ResolutionError::DisputeWindowOpen
    );
    resolution.outcome = resolution.posted_outcome;
    resolution.void = resolution.posted_void;
    resolution.void_reason = resolution.posted_void_reason;
    resolution.final_at = now;
    resolution.state = ResolutionState::Final;
    let (outcome, void, void_reason) =
        (resolution.outcome, resolution.void, resolution.void_reason);
    emit_cpi!(Finalized {
        resolution: resolution_key,
        outcome,
        void,
        void_reason,
        final_at: now,
    });
    Ok(())
}

/// Registered and the resolve deadline passed → Final as void with
/// `VOID_REASON_EXPIRED` (spec §11.2, the liveness safeguard).
///
/// **[Proposed]** "Passed" means strictly after `resolve_deadline`;
/// `post_outcome` is accepted up to and including it.
///
/// Disputed and the maximum ruling period passed (strictly after
/// [`ruling_deadline`], R20) → Final as void with
/// `VOID_REASON_RULING_TIMEOUT`; the ruling stays `None`, so every bond is
/// returned by `settle_bond`.
pub fn expire_handler(ctx: Context<Expire>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let void_reason = match ctx.accounts.resolution.state {
        ResolutionState::Registered => {
            require!(
                now > ctx.accounts.resolution.resolve_deadline,
                ResolutionError::ResolveDeadlineNotPassed
            );
            VOID_REASON_EXPIRED
        }
        ResolutionState::Disputed => {
            let deadline = ruling_deadline(&ctx.accounts.resolution, &ctx.accounts.config)?;
            require!(now > deadline, ResolutionError::RulingPeriodNotElapsed);
            VOID_REASON_RULING_TIMEOUT
        }
        _ => return err!(ResolutionError::InvalidState),
    };
    let resolution = &mut ctx.accounts.resolution;
    resolution.outcome = 0;
    resolution.void = true;
    resolution.void_reason = void_reason;
    resolution.final_at = now;
    resolution.state = ResolutionState::Final;
    emit_cpi!(Expired {
        resolution: resolution_key,
        void_reason,
        final_at: now,
    });
    Ok(())
}
