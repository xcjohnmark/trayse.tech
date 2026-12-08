//! Trayse Markets program: the application's trading layer.
//!
//! Creator status, channels, private-market approvals, markets bound to a
//! protocol registration, the LMSR AMM, per-market USDC vaults, positions,
//! settlement, redemption and refunds. See product-detail.md sections 10, 16
//! and 21.3-21.6.
//!
//! Phase 2.3: configuration, creators, market creation and funding, buying,
//! selling, settlement, redemption, refunds, liquidity withdrawal, fees and
//! cancellation are implemented. Phase 4.3: channels and private-market
//! approvals (`create_channel`, `approve_member`, `remove_member`,
//! `leave_channel`, `approve_trader`, `revoke_trader`). Approving, removing
//! or revoking again is a no-op, not an error **[Proposed]**.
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
pub mod logic;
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
    pub fn initialize(ctx: Context<Initialize>, _params: ConfigParams) -> Result<()> {
        instructions::admin::initialize_handler(ctx, _params)
    }

    /// Replace the mutable configuration. Signer: admin.
    pub fn set_config(ctx: Context<SetConfig>, _params: ConfigParams) -> Result<()> {
        instructions::admin::set_config_handler(ctx, _params)
    }

    /// Set the pause flag for new activity (creation, funding, buying).
    /// Signer: admin.
    pub fn set_pause(ctx: Context<SetPause>, _paused: bool) -> Result<()> {
        instructions::admin::set_pause_handler(ctx, _paused)
    }

    /// Register this application as an integrator in the Resolution program,
    /// by CPI signed with the integrator-authority PDA. Signer: admin.
    /// **[Proposed]** addition to spec §21.4.
    pub fn register_integrator(ctx: Context<RegisterIntegrator>) -> Result<()> {
        instructions::admin::register_integrator_handler(ctx)
    }

    /// Make a wallet an active creator. Signer: creator-admin.
    pub fn grant_creator(ctx: Context<GrantCreator>, _wallet: Pubkey) -> Result<()> {
        instructions::creators::grant_creator_handler(ctx, _wallet)
    }

    /// Revoke a creator. Signer: creator-admin.
    pub fn revoke_creator(ctx: Context<RevokeCreator>) -> Result<()> {
        instructions::creators::revoke_creator_handler(ctx)
    }

    /// Open a channel. Signer: an active creator.
    pub fn create_channel(ctx: Context<CreateChannel>) -> Result<()> {
        instructions::channels::create_channel_handler(ctx)
    }

    /// Approve a wallet into a channel. Signer: the channel owner (pays rent).
    pub fn approve_member(ctx: Context<ApproveMember>, _wallet: Pubkey) -> Result<()> {
        instructions::channels::approve_member_handler(ctx, _wallet)
    }

    /// Remove a channel member. Signer: the channel owner.
    pub fn remove_member(ctx: Context<RemoveMember>) -> Result<()> {
        instructions::channels::remove_member_handler(ctx)
    }

    /// Leave a channel. Signer: the member.
    pub fn leave_channel(ctx: Context<LeaveChannel>) -> Result<()> {
        instructions::channels::leave_channel_handler(ctx)
    }

    /// Create a market and its Resolution record (CPI `register_resolution`).
    /// Signer: an active creator.
    pub fn create_market(ctx: Context<CreateMarket>, _args: CreateMarketArgs) -> Result<()> {
        instructions::markets::create_market_handler(ctx, _args)
    }

    /// Fund the vault and open trading. Signer: the market creator.
    pub fn fund_market(ctx: Context<FundMarket>, _amount: u64) -> Result<()> {
        instructions::markets::fund_market_handler(ctx, _amount)
    }

    /// Approve a wallet for a private market. Signer: the market creator
    /// (pays rent).
    pub fn approve_trader(ctx: Context<ApproveTrader>, _wallet: Pubkey) -> Result<()> {
        instructions::markets::approve_trader_handler(ctx, _wallet)
    }

    /// Revoke a private-market approval. Signer: the market creator.
    pub fn revoke_trader(ctx: Context<RevokeTrader>) -> Result<()> {
        instructions::markets::revoke_trader_handler(ctx)
    }

    /// Cancel a market with no shares outstanding (CPI `cancel_resolution`)
    /// and return its funding. Signer: the market creator.
    pub fn cancel_market(ctx: Context<CancelMarket>) -> Result<()> {
        instructions::markets::cancel_market_handler(ctx)
    }

    /// Spend a USDC amount on one outcome. Signer: the trader.
    pub fn buy(ctx: Context<Buy>, _args: BuyArgs) -> Result<()> {
        instructions::trading::buy_handler(ctx, _args)
    }

    /// Sell shares of one outcome. Signer: the position holder. No pause or
    /// access check (P9).
    pub fn sell(ctx: Context<Sell>, _args: SellArgs) -> Result<()> {
        instructions::trading::sell_handler(ctx, _args)
    }

    /// Settle from a Final Resolution record. Anyone.
    pub fn settle_market(ctx: Context<SettleMarket>) -> Result<()> {
        instructions::settlement::settle_market_handler(ctx)
    }

    /// Redeem winning shares, settling first if needed. Signer: the position
    /// holder. No pause or access check (P9).
    pub fn redeem(ctx: Context<Redeem>) -> Result<()> {
        instructions::settlement::redeem_handler(ctx)
    }

    /// Claim a void refund, settling first if needed. Signer: the position
    /// holder. No pause or access check (P9).
    pub fn claim_refund(ctx: Context<ClaimRefund>) -> Result<()> {
        instructions::settlement::claim_refund_handler(ctx)
    }

    /// Withdraw the creator's leftover. Signer: the market creator.
    pub fn withdraw_liquidity(ctx: Context<WithdrawLiquidity>) -> Result<()> {
        instructions::settlement::withdraw_liquidity_handler(ctx)
    }

    /// Pay the creator's or the application's fee share of a resolved
    /// market. Signer: the market creator, or the admin for the app share.
    pub fn claim_fees(ctx: Context<ClaimFees>, _share: FeeShare) -> Result<()> {
        instructions::settlement::claim_fees_handler(ctx, _share)
    }
}
