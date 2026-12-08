//! Template registry (spec §12.5, §12.6, §21.2, governance).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
use crate::state::*;

/// Arguments of `register_template`. Text fields are ASCII, zero-padded.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct RegisterTemplateArgs {
    pub template_id: [u8; TEMPLATE_ID_LEN],
    /// >= 1. A new version for any change to the specification (§12.6).
    pub template_version: u16,
    pub category: [u8; CATEGORY_LEN],
    pub market_type: [u8; MARKET_TYPE_LEN],
    pub min_outcomes: u8,
    pub max_outcomes: u8,
    pub spec_hash: [u8; HASH_LEN],
    pub spec_uri: [u8; SPEC_URI_LEN],
    pub resolver_mode: ResolverMode,
    pub registration_mode: RegistrationMode,
    pub tier: Tier,
    /// Seconds; 0 means the configuration default, copied now.
    pub dispute_window: i64,
    /// Template void reasons; valid codes are `1..=void_reason_count`.
    pub void_reason_count: u8,
    /// `None` unless `resolver_mode` is `OnChainVerified`.
    pub price_rule: PriceRule,
    /// At most `MAX_TEMPLATE_FEEDS`; empty unless the template is
    /// permissionless or on-chain verified.
    pub feed_allowlist: Vec<[u8; FEED_ID_LEN]>,
}

/// `register_template`: create an active template version.
/// Precondition (enforced by `init`): the version does not exist.
#[event_cpi]
#[derive(Accounts)]
#[instruction(args: RegisterTemplateArgs)]
pub struct RegisterTemplate<'info> {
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
        space = 8 + Template::INIT_SPACE,
        seeds = [
            TEMPLATE_SEED,
            &args.template_id[..TEMPLATE_ID_SEED_SPLIT],
            &args.template_id[TEMPLATE_ID_SEED_SPLIT..],
            &args.template_version.to_le_bytes(),
        ],
        bump,
    )]
    pub template: Account<'info, Template>,

    pub system_program: Program<'info, System>,
}

/// `set_template_status`: deprecate a version. Never deletes.
#[event_cpi]
#[derive(Accounts)]
pub struct SetTemplateStatus<'info> {
    pub governance: Signer<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = governance @ ResolutionError::NotGovernance,
    )]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [
            TEMPLATE_SEED,
            &template.template_id[..TEMPLATE_ID_SEED_SPLIT],
            &template.template_id[TEMPLATE_ID_SEED_SPLIT..],
            &template.template_version.to_le_bytes(),
        ],
        bump = template.bump,
    )]
    pub template: Account<'info, Template>,
}

// ---------------------------------------------------------------------------
// Handlers (Phase 2.1)
// ---------------------------------------------------------------------------

/// A zero-padded ASCII text field: at least one printable, non-space ASCII
/// byte, then only zero bytes.
fn is_padded_ascii(field: &[u8]) -> bool {
    let len = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    len > 0 && field[..len].iter().all(u8::is_ascii_graphic) && field[len..].iter().all(|b| *b == 0)
}

/// Validates `register_template` arguments and returns the feed count.
///
/// **[Proposed]** consistency rules (spec §11.3, §12.4, §12.10, §13.2):
/// - `OnChainVerified` if and only if a price rule is set. Such a template
///   has exactly two outcomes (Yes, No) and at least one allowlisted feed.
/// - A template without a price rule has an empty allowlist.
/// - `Permissionless` registration only for `OnChainVerified` templates:
///   §11.3 allows it only where the program can check the parameters
///   itself, and the only parameters it can check are the clear price
///   parameters against the allowlist.
/// - Allowlisted feeds are non-zero and distinct.
fn validate_template(args: &RegisterTemplateArgs) -> Result<u8> {
    require!(
        is_padded_ascii(&args.template_id),
        ResolutionError::InvalidTemplateId
    );
    require!(
        args.template_version >= 1,
        ResolutionError::InvalidTemplateVersion
    );
    for field in [
        &args.category[..],
        &args.market_type[..],
        &args.spec_uri[..],
    ] {
        require!(
            is_padded_ascii(field),
            ResolutionError::InvalidTemplateField
        );
    }
    require!(args.spec_hash != [0u8; HASH_LEN], ResolutionError::ZeroHash);
    require!(
        (MIN_OUTCOMES..=MAX_OUTCOMES).contains(&args.min_outcomes)
            && (args.min_outcomes..=MAX_OUTCOMES).contains(&args.max_outcomes),
        ResolutionError::InvalidOutcomeBounds
    );
    require!(
        args.dispute_window >= 0,
        ResolutionError::InvalidTemplateField
    );

    require!(
        args.feed_allowlist.len() <= MAX_TEMPLATE_FEEDS,
        ResolutionError::TooManyFeeds
    );
    for (i, feed) in args.feed_allowlist.iter().enumerate() {
        require!(*feed != [0u8; FEED_ID_LEN], ResolutionError::ZeroHash);
        require!(
            !args.feed_allowlist[..i].contains(feed),
            ResolutionError::InvalidTemplateField
        );
    }

    let on_chain = args.resolver_mode == ResolverMode::OnChainVerified;
    let has_price_rule = args.price_rule != PriceRule::None;
    require!(
        on_chain == has_price_rule,
        ResolutionError::InvalidTemplateField
    );
    if has_price_rule {
        require!(
            args.min_outcomes == 2 && args.max_outcomes == 2,
            ResolutionError::InvalidOutcomeBounds
        );
        require!(
            !args.feed_allowlist.is_empty(),
            ResolutionError::InvalidTemplateField
        );
    } else {
        require!(
            args.feed_allowlist.is_empty(),
            ResolutionError::InvalidTemplateField
        );
    }
    if args.registration_mode == RegistrationMode::Permissionless {
        require!(on_chain, ResolutionError::InvalidTemplateField);
    }
    // At most MAX_TEMPLATE_FEEDS (8), checked above.
    u8::try_from(args.feed_allowlist.len()).map_err(|_| error!(ResolutionError::TooManyFeeds))
}

pub fn register_template_handler(
    ctx: Context<RegisterTemplate>,
    args: RegisterTemplateArgs,
) -> Result<()> {
    let feed_count = validate_template(&args)?;
    let now = Clock::get()?.unix_timestamp;
    // 0 means the configuration default, copied now: a version is
    // immutable, so a later `set_config` does not change it.
    let dispute_window = if args.dispute_window == 0 {
        ctx.accounts.config.default_dispute_window
    } else {
        args.dispute_window
    };
    let mut feed_allowlist = [[0u8; FEED_ID_LEN]; MAX_TEMPLATE_FEEDS];
    for (slot, feed) in feed_allowlist.iter_mut().zip(args.feed_allowlist.iter()) {
        *slot = *feed;
    }
    let template_key = ctx.accounts.template.key();
    ctx.accounts.template.set_inner(Template {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.template,
        template_id: args.template_id,
        template_version: args.template_version,
        category: args.category,
        market_type: args.market_type,
        min_outcomes: args.min_outcomes,
        max_outcomes: args.max_outcomes,
        spec_hash: args.spec_hash,
        spec_uri: args.spec_uri,
        resolver_mode: args.resolver_mode,
        registration_mode: args.registration_mode,
        tier: args.tier,
        status: TemplateStatus::Active,
        dispute_window,
        void_reason_count: args.void_reason_count,
        price_rule: args.price_rule,
        feed_count,
        feed_allowlist,
        registered_at: now,
        // 0 until the first status change.
        status_changed_at: 0,
    });
    emit_cpi!(TemplateRegistered {
        template: template_key,
        template_id: args.template_id,
        template_version: args.template_version,
        spec_hash: args.spec_hash,
        resolver_mode: args.resolver_mode,
        registration_mode: args.registration_mode,
        tier: args.tier,
        registered_at: now,
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// Handlers (Phase 3.2)
// ---------------------------------------------------------------------------

/// Active → Deprecated (spec §12.4, §21.2: "Deprecate; never deletes").
/// New registrations on a Deprecated version fail in `register_resolution`
/// (`TemplateNotActive`); records already registered on it keep resolving
/// under it, since no lifecycle handler reads the template status.
///
/// **[Proposed]** The only allowed change is Active → Deprecated. Setting
/// the current status again, or reactivating, fails with
/// `InvalidTemplateStatusTransition`: a corrected template is a new version.
pub fn set_template_status_handler(
    ctx: Context<SetTemplateStatus>,
    status: TemplateStatus,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let template_key = ctx.accounts.template.key();
    let template = &mut ctx.accounts.template;
    require!(
        template.status == TemplateStatus::Active && status == TemplateStatus::Deprecated,
        ResolutionError::InvalidTemplateStatusTransition
    );
    template.status = status;
    template.status_changed_at = now;
    let (template_id, template_version) = (template.template_id, template.template_version);
    emit_cpi!(TemplateStatusChanged {
        template: template_key,
        template_id,
        template_version,
        status,
        changed_at: now,
    });
    Ok(())
}
