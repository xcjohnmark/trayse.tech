//! Trayse Resolution program: the protocol.
//!
//! Template registry, market registrations bound to a template version,
//! outcome submission by an independent resolver, disputes, finalisation
//! and expiry. See product-detail.md sections 11-13 and 21.1-21.2.
//!
//! Phase 2.1 implements the core: configuration, resolver set, template
//! registration, integrators, registration, cancellation, `post_outcome`,
//! `finalize` and the deadline half of `expire`; Phase 2.2 adds
//! `resolve_with_pyth`; Phase 3.1 the dispute instructions and the
//! ruling-timeout half of `expire`; Phase 3.2 `set_template_status`.
//! Handler logic lives next to each instruction's accounts in
//! `instructions/`.
//!
//! No instruction of this program can move or withdraw an integrator's
//! market funds. The only token movements are dispute bonds, between a
//! disputer, the program's bond vault and the protocol treasury.

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod pyth;
pub mod state;

pub use constants::*;
pub use errors::ResolutionError;
pub use events::*;
pub use instructions::*;
pub use state::*;

declare_id!("8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC");

#[program]
pub mod trayse_resolution {
    use super::*;

    /// Create the protocol configuration and the bond vault.
    /// Signer: the program's upgrade authority.
    pub fn initialize(ctx: Context<Initialize>, _params: ConfigParams) -> Result<()> {
        instructions::admin::initialize_handler(ctx, _params)
    }

    /// Replace the mutable configuration. Signer: governance.
    pub fn set_config(ctx: Context<SetConfig>, _params: ConfigParams) -> Result<()> {
        instructions::admin::set_config_handler(ctx, _params)
    }

    /// Add a key to the resolver set. Signer: governance.
    pub fn add_resolver(ctx: Context<AddResolver>, _resolver_authority: Pubkey) -> Result<()> {
        instructions::admin::add_resolver_handler(ctx, _resolver_authority)
    }

    /// Mark a resolver removed. Signer: governance.
    pub fn remove_resolver(ctx: Context<RemoveResolver>) -> Result<()> {
        instructions::admin::remove_resolver_handler(ctx)
    }

    /// Create an active template version. Signer: governance.
    pub fn register_template(
        ctx: Context<RegisterTemplate>,
        _args: RegisterTemplateArgs,
    ) -> Result<()> {
        instructions::templates::register_template_handler(ctx, _args)
    }

    /// Deprecate a template version; never deletes. Signer: governance.
    pub fn set_template_status(
        ctx: Context<SetTemplateStatus>,
        _status: TemplateStatus,
    ) -> Result<()> {
        instructions::templates::set_template_status_handler(ctx, _status)
    }

    /// Create an integrator identity. Signer: integrator authority, plus
    /// governance while registration is closed (R23).
    pub fn register_integrator(ctx: Context<RegisterIntegrator>) -> Result<()> {
        instructions::registration::register_integrator_handler(ctx)
    }

    /// Bind a market to a template version and parameters. Signer:
    /// integrator authority, plus the registrar for approval-mode templates.
    pub fn register_resolution(
        ctx: Context<RegisterResolution>,
        _args: RegisterResolutionArgs,
    ) -> Result<()> {
        instructions::registration::register_resolution_handler(ctx, _args)
    }

    /// Withdraw a registration before the trading cut-off. Signer:
    /// integrator authority.
    pub fn cancel_resolution(ctx: Context<CancelResolution>) -> Result<()> {
        instructions::registration::cancel_resolution_handler(ctx)
    }

    /// Post an outcome or void with an evidence hash. Signer: an active
    /// resolver that is not the declared creator.
    pub fn post_outcome(ctx: Context<PostOutcome>, _args: PostOutcomeArgs) -> Result<()> {
        instructions::outcomes::post_outcome_handler(ctx, _args)
    }

    /// Derive the outcome of an on-chain-verified price template from a
    /// Pyth price update. Anyone.
    pub fn resolve_with_pyth(ctx: Context<ResolveWithPyth>) -> Result<()> {
        instructions::outcomes::resolve_with_pyth_handler(ctx)
    }

    /// File a bonded dispute within the window. Anyone.
    pub fn dispute(ctx: Context<DisputeOutcome>, _args: DisputeArgs) -> Result<()> {
        instructions::disputes::dispute_handler(ctx, _args)
    }

    /// Open a review without a bond within the window. Signer: arbiter.
    pub fn open_review(ctx: Context<OpenReview>) -> Result<()> {
        instructions::disputes::open_review_handler(ctx)
    }

    /// Confirm, correct or void a disputed record; state Final.
    /// Signer: arbiter.
    pub fn rule_dispute(ctx: Context<RuleDispute>, _args: RuleDisputeArgs) -> Result<()> {
        instructions::disputes::rule_dispute_handler(ctx, _args)
    }

    /// Final after the dispute window with no dispute. Anyone.
    pub fn finalize(ctx: Context<Finalize>) -> Result<()> {
        instructions::lifecycle::finalize_handler(ctx)
    }

    /// Final as void after the resolve deadline or the maximum ruling
    /// period. Anyone.
    pub fn expire(ctx: Context<Expire>) -> Result<()> {
        instructions::lifecycle::expire_handler(ctx)
    }

    /// Return or forfeit one dispute bond once the record is Final.
    /// Anyone. **[Proposed]** addition to spec §21.2.
    pub fn settle_bond(ctx: Context<SettleBond>) -> Result<()> {
        instructions::disputes::settle_bond_handler(ctx)
    }
}
