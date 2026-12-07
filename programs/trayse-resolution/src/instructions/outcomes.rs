//! Outcome submission (spec §11.4, §13.2, §14.2, §21.2).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::pyth::{self, ParseError, PYTH_EVIDENCE_TAG, PYTH_PRICE_WINDOW_SECS};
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
/// **[Proposed]** boundaries (docs/protocol/accounts.md, Phases 2.1, 2.2):
/// - On an `OnChainVerified` template a resolver can never post an outcome;
///   the outcome is derived by `resolve_with_pyth` (§13.2 tier 0). It may
///   post only a **void** with a template reason, and only after the price
///   window (`earliest_resolution + PYTH_PRICE_WINDOW_SECS`) has closed:
///   the `crypto.price_at_time.*@1` specifications have the resolver post
///   `NO_PRICE_IN_WINDOW` when no provably first update exists (Phase
///   2.2.3). Such a void is disputable with a valid update as evidence.
///   If nothing is posted, the record still expires to a void.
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
    let on_chain_verified = template.resolver_mode == ResolverMode::OnChainVerified;
    require!(
        !on_chain_verified || matches!(args.result, PostedResult::Void { .. }),
        ResolutionError::OnChainVerifiedTemplate
    );
    require!(
        now >= resolution.earliest_resolution,
        ResolutionError::TooEarlyToResolve
    );
    if on_chain_verified {
        // The void path opens only once no update can still settle.
        let window_end = resolution
            .earliest_resolution
            .checked_add(PYTH_PRICE_WINDOW_SECS)
            .ok_or_else(|| error!(ResolutionError::MathOverflow))?;
        require!(now > window_end, ResolutionError::TooEarlyToResolve);
    }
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

    /// CHECK: Pyth `PriceUpdateV2` account. The handler checks the owner (a
    /// Pyth receiver program), the discriminator, the verification level
    /// (Full only), the feed id and the publish times (`pyth.rs`).
    pub price_update: UncheckedAccount<'info>,
}

/// `resolve_with_pyth` handler (spec §12.4, §14.2; Phase 2.2).
///
/// Accepts only the first fully verified update of the record's feed at or
/// after the expiry (`earliest_resolution`), within the price window:
/// `prev_publish_time < expiry <= publish_time <= expiry + window`. Pyth's
/// historical endpoint returns exactly this update (observed in
/// docs/research/pyth-timestamp-proof.md). The outcome is derived by exact
/// comparison of `price × 10^exponent` with the stored strike; no key
/// chooses it. A rejected submission changes nothing.
///
/// **[Proposed]** (Phase 2.2) A valid update also **overturns a resolver's
/// void** while that void's dispute window is open: the templates name
/// such an update as the evidence against a `NO_PRICE_IN_WINDOW` void, and
/// applying it here keeps a tier-0 outcome independent of any key. The new
/// outcome starts a new dispute window. A Pyth-derived outcome is never
/// replaced this way (single submission, INV-12).
pub fn resolve_with_pyth_handler(ctx: Context<ResolveWithPyth>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let price_update_key = ctx.accounts.price_update.key();
    let template = &ctx.accounts.template;
    let resolution = &mut ctx.accounts.resolution;

    // Single submission (INV-12), except that a posted void (only a
    // resolver posts voids) can be overturned inside its dispute window.
    let overturns_void =
        resolution.state == ResolutionState::OutcomePosted && resolution.posted_void;
    require!(
        resolution.state == ResolutionState::Registered || overturns_void,
        ResolutionError::InvalidState
    );
    require!(
        now >= resolution.earliest_resolution,
        ResolutionError::TooEarlyToResolve
    );
    if overturns_void {
        require!(
            now <= resolution.dispute_deadline,
            ResolutionError::DisputeWindowClosed
        );
    } else {
        require!(
            now <= resolution.resolve_deadline,
            ResolutionError::ResolveDeadlinePassed
        );
    }
    let overturned_void_reason = if overturns_void {
        resolution.posted_void_reason
    } else {
        VOID_REASON_NONE
    };

    let update = {
        let info = ctx.accounts.price_update.to_account_info();
        let data = info.try_borrow_data()?;
        pyth::parse_full_update(info.owner, &data).map_err(|e| match e {
            ParseError::WrongOwner | ParseError::NotPriceUpdate | ParseError::NotFullyVerified => {
                error!(ResolutionError::InvalidPriceUpdate)
            }
        })?
    };
    require!(
        update.feed_id == resolution.price.feed_id,
        ResolutionError::PriceFeedMismatch
    );
    let expiry = resolution.earliest_resolution;
    require!(
        update.publish_time >= expiry,
        ResolutionError::PriceUpdateTooEarly
    );
    let window_end = expiry
        .checked_add(PYTH_PRICE_WINDOW_SECS)
        .ok_or_else(|| error!(ResolutionError::MathOverflow))?;
    require!(
        update.publish_time <= window_end,
        ResolutionError::PriceUpdateOutsideWindow
    );
    // The first update at or after the expiry, not a later one.
    require!(
        update.prev_publish_time < expiry,
        ResolutionError::InvalidPriceUpdate
    );

    let ord = pyth::cmp_scaled(
        update.price,
        update.exponent,
        resolution.price.strike_price,
        resolution.price.strike_expo,
    );
    let yes = match template.price_rule {
        PriceRule::AtOrAbove => ord.is_ge(),
        PriceRule::Below => ord.is_lt(),
        // `register_template` pairs OnChainVerified with a price rule.
        PriceRule::None => return err!(ResolutionError::NotOnChainVerified),
    };
    let outcome: u8 = if yes { 0 } else { 1 };

    let evidence_hash =
        solana_sha256_hasher::hashv(&[PYTH_EVIDENCE_TAG, &update.message]).to_bytes();
    let dispute_deadline = now
        .checked_add(template.dispute_window)
        .ok_or_else(|| error!(ResolutionError::MathOverflow))?;

    resolution.state = ResolutionState::OutcomePosted;
    resolution.posted_outcome = outcome;
    resolution.posted_void = false;
    resolution.posted_void_reason = VOID_REASON_NONE;
    resolution.evidence_hash = evidence_hash;
    resolution.posted_by = Pubkey::default();
    resolution.posted_at = now;
    resolution.dispute_deadline = dispute_deadline;

    emit_cpi!(PriceSettled {
        resolution: resolution_key,
        price_update: price_update_key,
        feed_id: update.feed_id,
        price: update.price,
        conf: update.conf,
        exponent: update.exponent,
        publish_time: update.publish_time,
        prev_publish_time: update.prev_publish_time,
        strike_price: resolution.price.strike_price,
        strike_expo: resolution.price.strike_expo,
        outcome,
        overturned_void_reason,
    });
    emit_cpi!(OutcomePosted {
        resolution: resolution_key,
        posted_by: Pubkey::default(),
        outcome,
        void: false,
        void_reason: VOID_REASON_NONE,
        evidence_hash,
        posted_at: now,
        dispute_deadline,
    });
    Ok(())
}
