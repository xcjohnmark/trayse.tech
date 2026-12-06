//! Outcome submission (spec §11.4, §13.2, §14.2, §21.2).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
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
