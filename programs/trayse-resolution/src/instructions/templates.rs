//! Template registry (spec §12.5, §12.6, §21.2, governance).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ResolutionError;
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
