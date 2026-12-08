//! Error codes. Anchor numbers custom errors from 6000 in declaration
//! order, so new variants go at the end (before `NotImplemented`, which
//! is removed once every handler exists).

use anchor_lang::prelude::*;

#[error_code]
pub enum ResolutionError {
    // Authorities.
    #[msg("Signer is not the program's upgrade authority")]
    NotUpgradeAuthority,
    #[msg("Program data account does not belong to this program")]
    InvalidProgramData,
    #[msg("Signer is not protocol governance")]
    NotGovernance,
    #[msg("Signer is not the arbiter")]
    NotArbiter,
    #[msg("Registrar account does not match the configured registrar")]
    InvalidRegistrar,
    #[msg("This template requires a registrar approval")]
    RegistrarApprovalRequired,
    #[msg("Integrator registration is closed; governance must co-sign")]
    IntegratorRegistrationClosed,
    #[msg("Signer is not the integrator's authority")]
    NotIntegratorAuthority,
    #[msg("Integrator is not active")]
    IntegratorNotActive,
    #[msg("Resolver is not in the active resolver set")]
    ResolverNotActive,
    #[msg("The market's declared creator cannot post or determine its outcome")]
    CreatorCannotResolve,

    // Configuration.
    #[msg("Configuration value is out of range")]
    InvalidConfig,
    #[msg("Token account mint is not the bond mint")]
    InvalidBondMint,
    #[msg("Account is not the configured treasury")]
    InvalidTreasury,
    #[msg("Token account owner does not match")]
    InvalidTokenOwner,

    // Templates.
    #[msg("Template identifier is empty, not ASCII, or not zero-padded")]
    InvalidTemplateId,
    #[msg("Template version must be at least 1")]
    InvalidTemplateVersion,
    #[msg("Template field is empty or malformed")]
    InvalidTemplateField,
    #[msg("Outcome bounds are invalid")]
    InvalidOutcomeBounds,
    #[msg("Too many feeds on the template allowlist")]
    TooManyFeeds,
    #[msg("Template is not active")]
    TemplateNotActive,
    #[msg("Template status change is not allowed")]
    InvalidTemplateStatusTransition,
    #[msg("Template does not match the resolution record")]
    TemplateMismatch,

    // Registration.
    #[msg("Outcome count is outside the template's bounds")]
    InvalidOutcomeCount,
    #[msg("Timing must satisfy now < cut-off <= earliest resolution < resolve deadline")]
    InvalidTiming,
    #[msg("A required hash or commitment is zero")]
    ZeroHash,
    #[msg("Declared creator is invalid")]
    InvalidDeclaredCreator,
    #[msg("Price feed is not on the template's allowlist")]
    FeedNotAllowlisted,
    #[msg("Price parameters must be zero for this template")]
    UnexpectedPriceParams,

    // Lifecycle.
    #[msg("Resolution record is not in the required state")]
    InvalidState,
    #[msg("The trading cut-off has passed")]
    TradingCutoffPassed,
    #[msg("The earliest resolution time has not been reached")]
    TooEarlyToResolve,
    #[msg("The resolve deadline has passed")]
    ResolveDeadlinePassed,
    #[msg("The resolve deadline has not passed")]
    ResolveDeadlineNotPassed,
    #[msg("Outcome index is out of range")]
    InvalidOutcomeIndex,
    #[msg("Void reason is not allowed by the template")]
    VoidReasonNotAllowed,
    #[msg("The dispute window has closed")]
    DisputeWindowClosed,
    #[msg("The dispute window is still open")]
    DisputeWindowOpen,
    #[msg("The maximum ruling period has not passed")]
    RulingPeriodNotElapsed,
    #[msg("A correction must name a different valid outcome")]
    InvalidRuling,

    // Pyth.
    #[msg("Template is not on-chain verified")]
    NotOnChainVerified,
    #[msg("Price update account is invalid")]
    InvalidPriceUpdate,
    #[msg("Price update is for a different feed")]
    PriceFeedMismatch,
    #[msg("Price update was published before the expiry")]
    PriceUpdateTooEarly,

    // Bonds.
    #[msg("Bond has already been settled")]
    BondAlreadySettled,
    #[msg("Dispute does not belong to this resolution record")]
    DisputeMismatch,

    // Arithmetic.
    #[msg("Arithmetic overflow")]
    MathOverflow,

    // Added in Phase 2.1 (appended so earlier codes keep their numbers).
    #[msg("On-chain-verified outcomes are derived by the program, not posted by a resolver")]
    OnChainVerifiedTemplate,

    // Added in Phase 2.2 (appended so earlier codes keep their numbers).
    #[msg("Price update was published after the price window following the expiry")]
    PriceUpdateOutsideWindow,

    /// Handler stub for instructions of later phases (2.2, 3.1, 3.2).
    /// Removed when the last handler is implemented.
    #[msg("Instruction not implemented yet")]
    NotImplemented,

    // Added in Phase 3.1 (appended so earlier codes keep their numbers).
    #[msg("The maximum ruling period has passed; only expiry can finalise this record")]
    RulingPeriodElapsed,
    #[msg("The arbiter has already opened a review of this record")]
    ReviewAlreadyOpen,
}
