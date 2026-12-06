//! Disputes, arbiter review and rulings, and bond settlement (spec §13.5).

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::state::*;

/// Arguments of `dispute`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct DisputeArgs {
    /// Hash of the disputer's evidence, uploaded through the API. Non-zero.
    pub evidence_hash: [u8; HASH_LEN],
}

/// `dispute`: anyone files a bonded dispute within the window. The bond
/// moves from the disputer's token account into the bond vault, signed by
/// the disputer.
#[event_cpi]
#[derive(Accounts)]
pub struct DisputeOutcome<'info> {
    #[account(mut)]
    pub disputer: Signer<'info>,

    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
    )]
    pub resolution: Account<'info, Resolution>,

    #[account(
        init,
        payer = disputer,
        space = 8 + Dispute::INIT_SPACE,
        seeds = [DISPUTE_SEED, resolution.key().as_ref(), disputer.key().as_ref()],
        bump,
    )]
    pub dispute: Account<'info, Dispute>,

    #[account(address = config.bond_mint @ ResolutionError::InvalidBondMint)]
    pub bond_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = disputer_token_account.mint == config.bond_mint
            @ ResolutionError::InvalidBondMint,
        constraint = disputer_token_account.owner == disputer.key()
            @ ResolutionError::InvalidTokenOwner,
    )]
    pub disputer_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [BOND_VAULT_SEED],
        bump = config.bond_vault_bump,
    )]
    pub bond_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

/// `open_review`: the arbiter disputes a posted outcome within the window,
/// without a bond.
#[event_cpi]
#[derive(Accounts)]
pub struct OpenReview<'info> {
    pub arbiter: Signer<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = arbiter @ ResolutionError::NotArbiter,
    )]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
    )]
    pub resolution: Account<'info, Resolution>,
}

/// The arbiter's ruling (spec §13.5).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulingArg {
    /// The posted result stands; bonds are forfeited.
    Confirm,
    /// Replace with a different valid outcome; bonds are returned.
    Correct { index: u8 },
    /// Void with a template reason or `VOID_REASON_ARBITER`; bonds are
    /// returned.
    Void { reason: u16 },
}

/// Arguments of `rule_dispute`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct RuleDisputeArgs {
    pub ruling: RulingArg,
    /// Hash of the arbiter's written reasons. Non-zero.
    pub reasons_hash: [u8; HASH_LEN],
}

/// `rule_dispute`: the arbiter rules once on a Disputed record; state Final.
/// Bonds are then settled one by one with `settle_bond`.
#[event_cpi]
#[derive(Accounts)]
pub struct RuleDispute<'info> {
    pub arbiter: Signer<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = arbiter @ ResolutionError::NotArbiter,
    )]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
        has_one = template @ ResolutionError::TemplateMismatch,
    )]
    pub resolution: Account<'info, Resolution>,

    pub template: Account<'info, Template>,
}

/// `settle_bond` **[Proposed addition to §21.2]**: after the record is
/// Final, anyone returns a bond to its disputer (ruling Correct or Void, or
/// expiry) or forfeits it to the treasury (ruling Confirm). Program logic
/// alone decides the destination; no key can redirect a bond.
#[event_cpi]
#[derive(Accounts)]
pub struct SettleBond<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, ProtocolConfig>,

    #[account(
        seeds = [RESOLUTION_SEED, resolution.integrator.as_ref(), resolution.market_ref.as_ref()],
        bump = resolution.bump,
    )]
    pub resolution: Account<'info, Resolution>,

    #[account(
        mut,
        seeds = [DISPUTE_SEED, resolution.key().as_ref(), dispute.disputer.as_ref()],
        bump = dispute.bump,
        has_one = resolution @ ResolutionError::DisputeMismatch,
    )]
    pub dispute: Account<'info, Dispute>,

    #[account(address = config.bond_mint @ ResolutionError::InvalidBondMint)]
    pub bond_mint: Account<'info, Mint>,

    #[account(
        mut,
        seeds = [BOND_VAULT_SEED],
        bump = config.bond_vault_bump,
    )]
    pub bond_vault: Account<'info, TokenAccount>,

    /// Destination when the bond is returned.
    #[account(
        mut,
        constraint = disputer_token_account.mint == config.bond_mint
            @ ResolutionError::InvalidBondMint,
        constraint = disputer_token_account.owner == dispute.disputer
            @ ResolutionError::InvalidTokenOwner,
    )]
    pub disputer_token_account: Account<'info, TokenAccount>,

    /// Destination when the bond is forfeited.
    #[account(mut, address = config.treasury @ ResolutionError::InvalidTreasury)]
    pub treasury: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}
