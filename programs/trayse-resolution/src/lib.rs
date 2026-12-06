//! Trayse Resolution program: the protocol.
//!
//! Template registry, market registrations bound to a template version,
//! outcome submission by an independent resolver, disputes, finalisation
//! and expiry. See product-detail.md sections 11-13 and 21.1-21.2.
//!
//! Phase 1.4: the interface only. Accounts, instruction signatures with
//! their account constraints, errors, events and seeds are defined; every
//! handler returns `NotImplemented`. Logic arrives in Stage 2 and 3.
//!
//! No instruction of this program can move or withdraw an integrator's
//! market funds. The only token movements are dispute bonds, between a
//! disputer, the program's bond vault and the protocol treasury.

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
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
    pub fn initialize(_ctx: Context<Initialize>, _params: ConfigParams) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Replace the mutable configuration. Signer: governance.
    pub fn set_config(_ctx: Context<SetConfig>, _params: ConfigParams) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Add a key to the resolver set. Signer: governance.
    pub fn add_resolver(_ctx: Context<AddResolver>, _resolver_authority: Pubkey) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Mark a resolver removed. Signer: governance.
    pub fn remove_resolver(_ctx: Context<RemoveResolver>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Create an active template version. Signer: governance.
    pub fn register_template(
        _ctx: Context<RegisterTemplate>,
        _args: RegisterTemplateArgs,
    ) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Deprecate a template version; never deletes. Signer: governance.
    pub fn set_template_status(
        _ctx: Context<SetTemplateStatus>,
        _status: TemplateStatus,
    ) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Create an integrator identity. Signer: integrator authority, plus
    /// governance while registration is closed (R23).
    pub fn register_integrator(_ctx: Context<RegisterIntegrator>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Bind a market to a template version and parameters. Signer:
    /// integrator authority, plus the registrar for approval-mode templates.
    pub fn register_resolution(
        _ctx: Context<RegisterResolution>,
        _args: RegisterResolutionArgs,
    ) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Withdraw a registration before the trading cut-off. Signer:
    /// integrator authority.
    pub fn cancel_resolution(_ctx: Context<CancelResolution>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Post an outcome or void with an evidence hash. Signer: an active
    /// resolver that is not the declared creator.
    pub fn post_outcome(_ctx: Context<PostOutcome>, _args: PostOutcomeArgs) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Derive the outcome of an on-chain-verified price template from a
    /// Pyth price update. Anyone.
    pub fn resolve_with_pyth(_ctx: Context<ResolveWithPyth>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// File a bonded dispute within the window. Anyone.
    pub fn dispute(_ctx: Context<DisputeOutcome>, _args: DisputeArgs) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Open a review without a bond within the window. Signer: arbiter.
    pub fn open_review(_ctx: Context<OpenReview>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Confirm, correct or void a disputed record; state Final.
    /// Signer: arbiter.
    pub fn rule_dispute(_ctx: Context<RuleDispute>, _args: RuleDisputeArgs) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Final after the dispute window with no dispute. Anyone.
    pub fn finalize(_ctx: Context<Finalize>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Final as void after the resolve deadline or the maximum ruling
    /// period. Anyone.
    pub fn expire(_ctx: Context<Expire>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }

    /// Return or forfeit one dispute bond once the record is Final.
    /// Anyone. **[Proposed]** addition to spec §21.2.
    pub fn settle_bond(_ctx: Context<SettleBond>) -> Result<()> {
        err!(ResolutionError::NotImplemented)
    }
}
