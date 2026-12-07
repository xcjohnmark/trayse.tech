//! Outcome submission (spec §11.4, §13.2, §14.2, §21.2).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::state::*;

/// An outcome index or a void with a reason code.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostedResult {
    /// `index < resolution.outcome_count`.
    Outcome { index: u8 },
    /// `1 <= reason <= template.void_reason_count`.
    Void { reason: u16 },
}

/// Arguments of `post_outcome`. The template identifier and version must
/// equal the record's (§11.4); the evidence hash must be non-zero.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct PostOutcomeArgs {
    pub template_id: [u8; TEMPLATE_ID_LEN],
    pub template_version: u16,
    pub result: PostedResult,
    pub evidence_hash: [u8; HASH_LEN],
}

/// `post_outcome`: an active resolver, who is not the declared creator,
/// posts an outcome or void once. The resolver touches no token account.
#[event_cpi]
#[derive(Accounts)]
pub struct PostOutcome<'info> {
    pub resolver_authority: Signer<'info>,

    #[account(
        seeds = [RESOLVER_SEED, resolver_authority.key().as_ref()],
        bump = resolver.bump,
        constraint = resolver.status == ResolverStatus::Active
            @ ResolutionError::ResolverNotActive,
    )]
    pub resolver: Account<'info, Resolver>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
        has_one = template @ ResolutionError::TemplateMismatch,
        constraint = resolution.declared_creator != resolver_authority.key()
            @ ResolutionError::CreatorCannotResolve,
    )]
    pub resolution: Account<'info, Resolution>,

    pub template: Account<'info, Template>,
}

/// `post_outcome` handler: the remaining §11.4 conditions (the resolver-set
/// and creator checks are account constraints above).
///
/// Order: state, template reference, resolver mode, time window, result,
/// evidence. A rejected submission changes nothing.
///
/// **[Proposed]** boundaries (docs/protocol/accounts.md, Phase 2.1):
/// - A resolver cannot post on an `OnChainVerified` template; its outcome is
///   derived by `resolve_with_pyth` (§13.2 tier 0), and without one the
///   record expires to a void after the deadline.
/// - Posting is allowed up to and including `resolve_deadline`; `expire`
///   only after it, so the two never overlap and leave no gap.
/// - The dispute window is the template's (`register_template` copies the
///   configuration default into a template registered with 0).
pub fn post_outcome_handler(ctx: Context<PostOutcome>, args: PostOutcomeArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let posted_by = ctx.accounts.resolver_authority.key();
    let template = &ctx.accounts.template;
    let resolution = &mut ctx.accounts.resolution;

    // Single submission (INV-12).
    require!(
        resolution.state == ResolutionState::Registered,
        ResolutionError::InvalidState
    );
    // The submission names the record's template version (INV-10).
    require!(
        args.template_id == resolution.template_id
            && args.template_version == resolution.template_version,
        ResolutionError::TemplateMismatch
    );
    require!(
        template.resolver_mode != ResolverMode::OnChainVerified,
        ResolutionError::OnChainVerifiedTemplate
    );
    require!(
        now >= resolution.earliest_resolution,
        ResolutionError::TooEarlyToResolve
    );
    require!(
        now <= resolution.resolve_deadline,
        ResolutionError::ResolveDeadlinePassed
    );
    let (outcome, void, void_reason) = match args.result {
        PostedResult::Outcome { index } => {
            require!(
                index < resolution.outcome_count,
                ResolutionError::InvalidOutcomeIndex
            );
            (index, false, VOID_REASON_NONE)
        }
        PostedResult::Void { reason } => {
            // Template codes only: 1..=void_reason_count. The count is a u8,
            // so the protocol-reserved codes (from 0xFF00) never qualify.
            require!(
                (1..=u16::from(template.void_reason_count)).contains(&reason),
                ResolutionError::VoidReasonNotAllowed
            );
            (0, true, reason)
        }
    };
    require!(
        args.evidence_hash != [0u8; HASH_LEN],
        ResolutionError::ZeroHash
    );
    let dispute_deadline = now
        .checked_add(template.dispute_window)
        .ok_or_else(|| error!(ResolutionError::MathOverflow))?;

    resolution.state = ResolutionState::OutcomePosted;
    resolution.posted_outcome = outcome;
    resolution.posted_void = void;
    resolution.posted_void_reason = void_reason;
    resolution.evidence_hash = args.evidence_hash;
    resolution.posted_by = posted_by;
    resolution.posted_at = now;
    resolution.dispute_deadline = dispute_deadline;

    emit_cpi!(OutcomePosted {
        resolution: resolution_key,
        posted_by,
        outcome,
        void,
        void_reason,
        evidence_hash: args.evidence_hash,
        posted_at: now,
        dispute_deadline,
    });
    Ok(())
}

/// `resolve_with_pyth`: anyone submits a Pyth price update; the program
/// derives the outcome of an on-chain-verified price template itself.
///
/// No signer is needed beyond the fee payer: the outcome depends only on the
/// verified update and the record's stored parameters.
#[event_cpi]
#[derive(Accounts)]
pub struct ResolveWithPyth<'info> {
    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
        has_one = template @ ResolutionError::TemplateMismatch,
    )]
    pub resolution: Account<'info, Resolution>,

    #[account(
        constraint = template.resolver_mode == ResolverMode::OnChainVerified
            @ ResolutionError::NotOnChainVerified,
    )]
    pub template: Account<'info, Template>,

    /// CHECK: Pyth `PriceUpdateV2` account. TODO(phase 2.2): require owner =
    /// Pyth Solana Receiver program, full verification level, matching feed
    /// id and publish time at or after expiry, by deserialising it with the
    /// Pyth receiver SDK (or an equivalent audited layout). Unused until then:
    /// the handler is a stub.
    pub price_update: UncheckedAccount<'info>,
}
