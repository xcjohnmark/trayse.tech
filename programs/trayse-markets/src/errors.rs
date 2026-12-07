//! Error codes. Anchor numbers custom errors from 6000 in declaration
//! order, so new variants go at the end (before `NotImplemented`, which
//! is removed once every handler exists).

use anchor_lang::prelude::*;

#[error_code]
pub enum MarketsError {
    // Authorities.
    #[msg("Signer is not the program's upgrade authority")]
    NotUpgradeAuthority,
    #[msg("Program data account does not belong to this program")]
    InvalidProgramData,
    #[msg("Signer is not the application admin")]
    NotAdmin,
    #[msg("Signer is not the creator-admin key")]
    NotCreatorAdmin,
    #[msg("Signer is not the market's creator")]
    NotMarketCreator,
    #[msg("Signer is not the channel's owner")]
    NotChannelOwner,
    #[msg("Signer may not claim this fee share")]
    NotFeeClaimant,
    #[msg("Signer does not own this record")]
    NotRecordOwner,

    // Configuration.
    #[msg("Configuration value is out of range")]
    InvalidConfig,
    #[msg("New activity is paused")]
    Paused,
    #[msg("Token mint is not the collateral mint")]
    InvalidCollateralMint,
    #[msg("Token account owner does not match")]
    InvalidTokenOwner,
    #[msg("Account is not the configured fee destination")]
    InvalidFeeDestination,
    #[msg("Account is not this application's integrator")]
    InvalidIntegrator,

    // Creators and channels.
    #[msg("Creator is not active")]
    CreatorNotActive,
    #[msg("Channel is not active")]
    ChannelNotActive,
    #[msg("Only a private market can belong to a channel")]
    ChannelRequiresPrivate,
    #[msg("Record does not belong to this channel")]
    ChannelMismatch,

    // Markets.
    #[msg("Market is not private")]
    MarketNotPrivate,
    #[msg("Record does not belong to this market")]
    MarketMismatch,
    #[msg("Market is not in the required phase")]
    InvalidPhase,
    #[msg("Shares are outstanding")]
    SharesOutstanding,
    #[msg("Outcome count is out of range")]
    InvalidOutcomeCount,
    #[msg("Outcome index is out of range")]
    InvalidOutcome,
    #[msg("A required commitment is zero")]
    ZeroCommitment,
    #[msg("The trading cut-off has passed")]
    TradingCutoffPassed,
    #[msg("Funding is below the minimum")]
    FundingBelowMinimum,
    #[msg("The vault account is required in this phase")]
    VaultRequired,

    // Resolution record.
    #[msg("Resolution record does not match the market")]
    ResolutionMismatch,
    #[msg("Resolution record is not Final")]
    ResolutionNotFinal,

    // Trading.
    #[msg("Amount is zero")]
    ZeroAmount,
    #[msg("Trade is below the minimum size")]
    TradeBelowMinimum,
    #[msg("Fewer shares or proceeds than the caller's minimum")]
    SlippageExceeded,
    #[msg("Not enough shares")]
    InsufficientShares,
    #[msg("Signer is not approved to buy in this private market")]
    AccessDenied,
    #[msg("Trade would move a price outside the allowed band")]
    PriceBoundExceeded,
    #[msg("Reserve does not cover the largest possible payout")]
    SolvencyCheckFailed,

    // Settlement and claims.
    #[msg("Position has already been redeemed or refunded")]
    AlreadyClaimed,
    #[msg("Creator has already withdrawn")]
    AlreadyWithdrawn,
    #[msg("This fee share has already been claimed")]
    FeesAlreadyClaimed,
    #[msg("A private market's resolution evidence must be restricted")]
    PrivateMustBeRestricted,

    // Arithmetic.
    #[msg("Arithmetic overflow")]
    MathOverflow,

    // Phase 2.3 additions.
    #[msg("Funding is above the largest supported liquidity")]
    FundingAboveMaximum,

    /// Phase 1.5 handler stub. Removed when the handler is implemented.
    #[msg("Instruction not implemented yet")]
    NotImplemented,
}
