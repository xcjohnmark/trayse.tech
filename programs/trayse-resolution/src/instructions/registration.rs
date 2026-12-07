//! Integrators and resolution records (spec §11.3, §21.2, §21.6).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::pyth::PYTH_MIN_RESOLVE_PERIOD_SECS;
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

// ---------------------------------------------------------------------------
// Handlers (Phase 2.1)
// ---------------------------------------------------------------------------

/// R23 is a decision gate: while `config.integrator_registration_open` is
/// false, governance must co-sign (the account constraint already checks
/// the key whenever it is supplied). While open, a governance signature is
/// accepted but not needed.
pub fn register_integrator_handler(ctx: Context<RegisterIntegrator>) -> Result<()> {
    if !ctx.accounts.config.integrator_registration_open {
        require!(
            ctx.accounts.governance.is_some(),
            ResolutionError::IntegratorRegistrationClosed
        );
    }
    let now = Clock::get()?.unix_timestamp;
    let authority = ctx.accounts.authority.key();
    let integrator_key = ctx.accounts.integrator.key();
    ctx.accounts.integrator.set_inner(Integrator {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.integrator,
        authority,
        status: IntegratorStatus::Active,
        registered_at: now,
    });
    emit_cpi!(IntegratorRegistered {
        integrator: integrator_key,
        authority,
        registered_at: now,
    });
    Ok(())
}

/// Checks of `register_resolution` against the template and the clock
/// (spec §11.3, §12.10, §21.2). The template account is the one derived
/// from `args.template_id` and `args.template_version` (seeds constraint),
/// so the record's template reference cannot disagree with the account.
fn validate_registration(
    template: &Template,
    args: &RegisterResolutionArgs,
    registrar_signed: bool,
    now: i64,
) -> Result<()> {
    require!(
        template.status == TemplateStatus::Active,
        ResolutionError::TemplateNotActive
    );
    if template.registration_mode == RegistrationMode::Approval {
        // [Proposed] approval = registrar co-signature (Phase 1.4). The
        // account constraint has already checked the key.
        require!(registrar_signed, ResolutionError::RegistrarApprovalRequired);
    }
    require!(
        (template.min_outcomes..=template.max_outcomes).contains(&args.outcome_count),
        ResolutionError::InvalidOutcomeCount
    );
    // §21.2: cut-off <= earliest resolution < deadline. **[Proposed]** The
    // cut-off must also be in the future: a market registered at or after
    // its own cut-off could never trade or be cancelled.
    require!(
        now < args.trading_cutoff
            && args.trading_cutoff <= args.earliest_resolution
            && args.earliest_resolution < args.resolve_deadline,
        ResolutionError::InvalidTiming
    );
    // **[Proposed]** (Phase 2.2) An on-chain-verified record keeps at least
    // the price templates' resolution period (expiry + 24 h) after its
    // expiry, so the price can be fetched and posted, and a void path
    // exists; a shorter deadline would only let it expire to a void.
    if template.resolver_mode == ResolverMode::OnChainVerified {
        let min_deadline = args
            .earliest_resolution
            .checked_add(PYTH_MIN_RESOLVE_PERIOD_SECS)
            .ok_or_else(|| error!(ResolutionError::MathOverflow))?;
        require!(
            args.resolve_deadline >= min_deadline,
            ResolutionError::InvalidTiming
        );
    }
    require!(
        args.parameter_commitment != [0u8; HASH_LEN],
        ResolutionError::ZeroHash
    );
    require_keys_neq!(
        args.declared_creator,
        Pubkey::default(),
        ResolutionError::InvalidDeclaredCreator
    );
    if template.price_rule == PriceRule::None {
        require!(
            args.price == PriceParams::default(),
            ResolutionError::UnexpectedPriceParams
        );
    } else {
        // §12.10: the feed must be on the template's on-chain allowlist.
        // `register_template` guarantees `feed_count <= MAX_TEMPLATE_FEEDS`;
        // `min` keeps the slice in bounds regardless.
        let count = usize::from(template.feed_count).min(MAX_TEMPLATE_FEEDS);
        require!(
            template.feed_allowlist[..count].contains(&args.price.feed_id),
            ResolutionError::FeedNotAllowlisted
        );
    }
    Ok(())
}

pub fn register_resolution_handler(
    ctx: Context<RegisterResolution>,
    args: RegisterResolutionArgs,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let registrar_signed = ctx.accounts.registrar.is_some();
    validate_registration(&ctx.accounts.template, &args, registrar_signed, now)?;

    let resolution_key = ctx.accounts.resolution.key();
    let integrator = ctx.accounts.integrator.key();
    let template = ctx.accounts.template.key();
    ctx.accounts.resolution.set_inner(Resolution {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.resolution,
        integrator,
        market_ref: args.market_ref,
        template,
        template_id: args.template_id,
        template_version: args.template_version,
        parameter_commitment: args.parameter_commitment,
        declared_creator: args.declared_creator,
        outcome_count: args.outcome_count,
        trading_cutoff: args.trading_cutoff,
        earliest_resolution: args.earliest_resolution,
        resolve_deadline: args.resolve_deadline,
        restricted: args.restricted,
        price: args.price,
        registered_at: now,
        state: ResolutionState::Registered,
        posted_outcome: 0,
        posted_void: false,
        posted_void_reason: VOID_REASON_NONE,
        evidence_hash: [0u8; HASH_LEN],
        posted_by: Pubkey::default(),
        posted_at: 0,
        dispute_deadline: 0,
        disputed_at: 0,
        dispute_count: 0,
        arbiter_review: false,
        ruling: RulingKind::None,
        ruling_reasons_hash: [0u8; HASH_LEN],
        outcome: 0,
        void: false,
        void_reason: VOID_REASON_NONE,
        final_at: 0,
    });
    emit_cpi!(ResolutionRegistered {
        resolution: resolution_key,
        integrator,
        market_ref: args.market_ref,
        template,
        template_id: args.template_id,
        template_version: args.template_version,
        parameter_commitment: args.parameter_commitment,
        declared_creator: args.declared_creator,
        outcome_count: args.outcome_count,
        trading_cutoff: args.trading_cutoff,
        earliest_resolution: args.earliest_resolution,
        resolve_deadline: args.resolve_deadline,
        restricted: args.restricted,
        approved_by_registrar: registrar_signed,
    });
    Ok(())
}

/// State Registered and strictly before the trading cut-off (trading is
/// closed from the cut-off on, INV-5) → Cancelled. A suspended integrator
/// may still cancel its own registrations.
pub fn cancel_resolution_handler(ctx: Context<CancelResolution>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let integrator = ctx.accounts.integrator.key();
    let resolution = &mut ctx.accounts.resolution;
    require!(
        resolution.state == ResolutionState::Registered,
        ResolutionError::InvalidState
    );
    require!(
        now < resolution.trading_cutoff,
        ResolutionError::TradingCutoffPassed
    );
    resolution.state = ResolutionState::Cancelled;
    emit_cpi!(ResolutionCancelled {
        resolution: resolution_key,
        integrator,
        cancelled_at: now,
    });
    Ok(())
}
