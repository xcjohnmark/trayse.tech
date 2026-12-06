//! Trayse Markets program: the application's trading layer.
//!
//! Creator status, channels, private-market approvals, markets bound to a
//! protocol registration, the LMSR AMM, per-market USDC vaults, positions,
//! settlement, redemption and refunds. See product-detail.md sections 10, 16
//! and 21.3-21.6.
//!
//! Phase 1.5: the interface only. Accounts, instruction signatures with
//! their account constraints, errors, events and seeds are defined; every
//! handler returns `NotImplemented`. Logic arrives in Stage 2 and later.
//!
//! Funds: each market's USDC sits in a vault whose authority is the
//! `Market` PDA, so only this program's logic can move it. No admin,
//! creator-admin, resolver or backend key can withdraw from a vault
//! (spec §24.2). `sell`, `redeem` and `claim_refund` read neither the pause
//! flag nor any access record (P9).
//!
//! The Resolution program is called through `declare_program!`, generated
//! from `idls/trayse_resolution.json`; it is not a Cargo dependency.

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

pub use constants::*;
pub use errors::MarketsError;
pub use events::*;
pub use instructions::*;
pub use state::*;

declare_id!("i9peEgj1KkjXARB9y7uZLuFpg8sgvyqrJcm1kTCupUc");

// Generates `crate::trayse_resolution::{ID, program::TrayseResolution,
// accounts, types, constants, cpi, ...}` from `idls/trayse_resolution.json`.
declare_program!(trayse_resolution);

#[program]
pub mod trayse_markets {
    use super::*;

    /// Create the application configuration. Signer: the program's upgrade
    /// authority.
    pub fn initialize(_ctx: Context<Initialize>, _params: ConfigParams) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Replace the mutable configuration. Signer: admin.
    pub fn set_config(_ctx: Context<SetConfig>, _params: ConfigParams) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Set the pause flag for new activity (creation, funding, buying).
    /// Signer: admin.
    pub fn set_pause(_ctx: Context<SetPause>, _paused: bool) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Register this application as an integrator in the Resolution program,
    /// by CPI signed with the integrator-authority PDA. Signer: admin.
    /// **[Proposed]** addition to spec §21.4.
    pub fn register_integrator(_ctx: Context<RegisterIntegrator>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Make a wallet an active creator. Signer: creator-admin.
    pub fn grant_creator(_ctx: Context<GrantCreator>, _wallet: Pubkey) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Revoke a creator. Signer: creator-admin.
    pub fn revoke_creator(_ctx: Context<RevokeCreator>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Open a channel. Signer: an active creator.
    pub fn create_channel(_ctx: Context<CreateChannel>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Approve a wallet into a channel. Signer: the channel owner (pays rent).
    pub fn approve_member(_ctx: Context<ApproveMember>, _wallet: Pubkey) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Remove a channel member. Signer: the channel owner.
    pub fn remove_member(_ctx: Context<RemoveMember>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Leave a channel. Signer: the member.
    pub fn leave_channel(_ctx: Context<LeaveChannel>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Create a market and its Resolution record (CPI `register_resolution`).
    /// Signer: an active creator.
    pub fn create_market(_ctx: Context<CreateMarket>, _args: CreateMarketArgs) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Fund the vault and open trading. Signer: the market creator.
    pub fn fund_market(_ctx: Context<FundMarket>, _amount: u64) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Approve a wallet for a private market. Signer: the market creator
    /// (pays rent).
    pub fn approve_trader(_ctx: Context<ApproveTrader>, _wallet: Pubkey) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Revoke a private-market approval. Signer: the market creator.
    pub fn revoke_trader(_ctx: Context<RevokeTrader>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Cancel a market with no shares outstanding (CPI `cancel_resolution`)
    /// and return its funding. Signer: the market creator.
    pub fn cancel_market(_ctx: Context<CancelMarket>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Spend a USDC amount on one outcome. Signer: the trader.
    pub fn buy(_ctx: Context<Buy>, _args: BuyArgs) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Sell shares of one outcome. Signer: the position holder. No pause or
    /// access check (P9).
    pub fn sell(_ctx: Context<Sell>, _args: SellArgs) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Settle from a Final Resolution record. Anyone.
    pub fn settle_market(_ctx: Context<SettleMarket>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Redeem winning shares, settling first if needed. Signer: the position
    /// holder. No pause or access check (P9).
    pub fn redeem(_ctx: Context<Redeem>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Claim a void refund, settling first if needed. Signer: the position
    /// holder. No pause or access check (P9).
    pub fn claim_refund(_ctx: Context<ClaimRefund>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Withdraw the creator's leftover. Signer: the market creator.
    pub fn withdraw_liquidity(_ctx: Context<WithdrawLiquidity>) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }

    /// Pay the creator's or the application's fee share of a resolved
    /// market. Signer: the market creator, or the admin for the app share.
    pub fn claim_fees(_ctx: Context<ClaimFees>, _share: FeeShare) -> Result<()> {
        err!(MarketsError::NotImplemented)
    }
}
