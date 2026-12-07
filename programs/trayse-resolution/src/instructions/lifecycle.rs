//! Permissionless finalisation and expiry (spec §11.2, §21.2, R20).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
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
/// The Disputed branch (maximum ruling period, R20) is Phase 3.1 and
/// returns `NotImplemented` until then.
pub fn expire_handler(ctx: Context<Expire>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let resolution = &mut ctx.accounts.resolution;
    match resolution.state {
        ResolutionState::Registered => {
            require!(
                now > resolution.resolve_deadline,
                ResolutionError::ResolveDeadlineNotPassed
            );
        }
        // TODO(phase 3.1): Disputed and the maximum ruling period elapsed
        // → Final as void with VOID_REASON_RULING_TIMEOUT.
        ResolutionState::Disputed => return err!(ResolutionError::NotImplemented),
        _ => return err!(ResolutionError::InvalidState),
    }
    resolution.outcome = 0;
    resolution.void = true;
    resolution.void_reason = VOID_REASON_EXPIRED;
    resolution.final_at = now;
    resolution.state = ResolutionState::Final;
    emit_cpi!(Expired {
        resolution: resolution_key,
        void_reason: VOID_REASON_EXPIRED,
        final_at: now,
    });
    Ok(())
}
