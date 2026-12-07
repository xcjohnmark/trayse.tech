//! Instruction builders from Anchor's generated client types.
//!
//! Each `*_accounts` function returns the program crate's generated
//! `accounts::X` struct filled with the standard addresses, so an adversarial
//! test can replace one field (struct update syntax) before building the
//! instruction with [`res_ix`] or [`mkt_ix`]. Instruction data uses the
//! generated `instruction::X` structs (their fields carry the handlers'
//! parameter names, e.g. `_args`, see `docs/protocol/accounts.md` open
//! point 12).

use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::solana_program::system_program;
use anchor_lang::{InstructionData, ToAccountMetas};
use trayse_markets as mkt;
use trayse_resolution as res;

use crate::harness::TOKEN_PROGRAM_ID;
use crate::pda;

/// A Resolution program instruction.
pub fn res_ix(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction {
        program_id: res::ID,
        accounts: accounts.to_account_metas(None),
        data: data.data(),
    }
}

/// A Markets program instruction.
pub fn mkt_ix(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction {
        program_id: mkt::ID,
        accounts: accounts.to_account_metas(None),
        data: data.data(),
    }
}

fn res_ev() -> Pubkey {
    pda::event_authority(&res::ID)
}

fn mkt_ev() -> Pubkey {
    pda::event_authority(&mkt::ID)
}

// ===========================================================================
// Resolution program
// ===========================================================================

pub mod r {
    use super::*;
    use res::accounts as a;

    pub fn initialize(authority: Pubkey, bond_mint: Pubkey, treasury: Pubkey) -> a::Initialize {
        a::Initialize {
            authority,
            resolution_program: res::ID,
            program_data: pda::programdata(&res::ID),
            config: pda::res_config(),
            bond_mint,
            bond_vault: pda::bond_vault(),
            treasury,
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn set_config(governance: Pubkey, treasury: Pubkey) -> a::SetConfig {
        a::SetConfig {
            governance,
            config: pda::res_config(),
            treasury,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn add_resolver(
        governance: Pubkey,
        payer: Pubkey,
        resolver_authority: &Pubkey,
    ) -> a::AddResolver {
        a::AddResolver {
            governance,
            payer,
            config: pda::res_config(),
            resolver: pda::resolver(resolver_authority),
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn remove_resolver(governance: Pubkey, resolver_authority: &Pubkey) -> a::RemoveResolver {
        a::RemoveResolver {
            governance,
            config: pda::res_config(),
            resolver: pda::resolver(resolver_authority),
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn register_template(
        governance: Pubkey,
        payer: Pubkey,
        template: Pubkey,
    ) -> a::RegisterTemplate {
        a::RegisterTemplate {
            governance,
            payer,
            config: pda::res_config(),
            template,
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn set_template_status(governance: Pubkey, template: Pubkey) -> a::SetTemplateStatus {
        a::SetTemplateStatus {
            governance,
            config: pda::res_config(),
            template,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn register_integrator(
        authority: Pubkey,
        payer: Pubkey,
        governance: Option<Pubkey>,
    ) -> a::RegisterIntegrator {
        a::RegisterIntegrator {
            authority,
            payer,
            config: pda::res_config(),
            governance,
            integrator: pda::integrator(&authority),
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn register_resolution(
        authority: Pubkey,
        payer: Pubkey,
        template: Pubkey,
        registrar: Option<Pubkey>,
        market_ref: &[u8; 32],
    ) -> a::RegisterResolution {
        let integrator = pda::integrator(&authority);
        a::RegisterResolution {
            authority,
            payer,
            config: pda::res_config(),
            integrator,
            template,
            registrar,
            resolution: pda::resolution(&integrator, market_ref),
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn cancel_resolution(authority: Pubkey, resolution: Pubkey) -> a::CancelResolution {
        a::CancelResolution {
            authority,
            integrator: pda::integrator(&authority),
            resolution,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn post_outcome(
        resolver_authority: Pubkey,
        resolution: Pubkey,
        template: Pubkey,
    ) -> a::PostOutcome {
        a::PostOutcome {
            resolver_authority,
            resolver: pda::resolver(&resolver_authority),
            resolution,
            template,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn resolve_with_pyth(
        resolution: Pubkey,
        template: Pubkey,
        price_update: Pubkey,
    ) -> a::ResolveWithPyth {
        a::ResolveWithPyth {
            resolution,
            template,
            price_update,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn dispute(
        disputer: Pubkey,
        resolution: Pubkey,
        bond_mint: Pubkey,
        disputer_token_account: Pubkey,
    ) -> a::DisputeOutcome {
        a::DisputeOutcome {
            disputer,
            config: pda::res_config(),
            resolution,
            dispute: pda::dispute(&resolution, &disputer),
            bond_mint,
            disputer_token_account,
            bond_vault: pda::bond_vault(),
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn open_review(arbiter: Pubkey, resolution: Pubkey) -> a::OpenReview {
        a::OpenReview {
            arbiter,
            config: pda::res_config(),
            resolution,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn rule_dispute(arbiter: Pubkey, resolution: Pubkey, template: Pubkey) -> a::RuleDispute {
        a::RuleDispute {
            arbiter,
            config: pda::res_config(),
            resolution,
            template,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn finalize(resolution: Pubkey) -> a::Finalize {
        a::Finalize {
            resolution,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn expire(resolution: Pubkey) -> a::Expire {
        a::Expire {
            config: pda::res_config(),
            resolution,
            event_authority: res_ev(),
            program: res::ID,
        }
    }

    pub fn settle_bond(
        resolution: Pubkey,
        disputer: &Pubkey,
        bond_mint: Pubkey,
        disputer_token_account: Pubkey,
        treasury: Pubkey,
    ) -> a::SettleBond {
        a::SettleBond {
            config: pda::res_config(),
            resolution,
            dispute: pda::dispute(&resolution, disputer),
            bond_mint,
            bond_vault: pda::bond_vault(),
            disputer_token_account,
            treasury,
            token_program: TOKEN_PROGRAM_ID,
            event_authority: res_ev(),
            program: res::ID,
        }
    }
}

// ===========================================================================
// Markets program
// ===========================================================================

pub mod m {
    use super::*;
    use mkt::accounts as a;

    pub fn initialize(
        authority: Pubkey,
        collateral_mint: Pubkey,
        fee_destination: Pubkey,
    ) -> a::Initialize {
        a::Initialize {
            authority,
            markets_program: mkt::ID,
            program_data: pda::programdata(&mkt::ID),
            config: pda::app_config(),
            collateral_mint,
            fee_destination,
            integrator_authority: pda::integrator_authority(),
            integrator: pda::app_integrator(),
            resolution_program: res::ID,
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn set_config(admin: Pubkey, fee_destination: Pubkey) -> a::SetConfig {
        a::SetConfig {
            admin,
            config: pda::app_config(),
            fee_destination,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn set_pause(admin: Pubkey) -> a::SetPause {
        a::SetPause {
            admin,
            config: pda::app_config(),
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn register_integrator(
        admin: Pubkey,
        payer: Pubkey,
        resolution_governance: Option<Pubkey>,
    ) -> a::RegisterIntegrator {
        a::RegisterIntegrator {
            admin,
            payer,
            config: pda::app_config(),
            integrator_authority: pda::integrator_authority(),
            resolution_config: pda::res_config(),
            resolution_governance,
            integrator: pda::app_integrator(),
            resolution_event_authority: res_ev(),
            resolution_program: res::ID,
            system_program: system_program::ID,
        }
    }

    pub fn grant_creator(creator_admin: Pubkey, payer: Pubkey, wallet: &Pubkey) -> a::GrantCreator {
        a::GrantCreator {
            creator_admin,
            payer,
            config: pda::app_config(),
            creator: pda::creator(wallet),
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn revoke_creator(creator_admin: Pubkey, wallet: &Pubkey) -> a::RevokeCreator {
        a::RevokeCreator {
            creator_admin,
            config: pda::app_config(),
            creator: pda::creator(wallet),
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn create_channel(creator: Pubkey, channel_number: u64) -> a::CreateChannel {
        a::CreateChannel {
            creator,
            creator_account: pda::creator(&creator),
            channel: pda::channel(&creator, channel_number),
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn approve_member(creator: Pubkey, channel: Pubkey, wallet: &Pubkey) -> a::ApproveMember {
        a::ApproveMember {
            creator,
            channel,
            member: pda::channel_member(&channel, wallet),
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn remove_member(creator: Pubkey, channel: Pubkey, wallet: &Pubkey) -> a::RemoveMember {
        a::RemoveMember {
            creator,
            channel,
            member: pda::channel_member(&channel, wallet),
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn leave_channel(wallet: Pubkey, channel: Pubkey) -> a::LeaveChannel {
        a::LeaveChannel {
            wallet,
            channel,
            member: pda::channel_member(&channel, &wallet),
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    /// `create_market` for the creator's market number `market_number`.
    pub fn create_market(
        creator: Pubkey,
        market_number: u64,
        channel: Option<Pubkey>,
        template: Pubkey,
        registrar: Option<Pubkey>,
    ) -> a::CreateMarket {
        let market = pda::market(&creator, market_number);
        a::CreateMarket {
            creator,
            config: pda::app_config(),
            creator_account: pda::creator(&creator),
            channel,
            market,
            integrator_authority: pda::integrator_authority(),
            resolution_config: pda::res_config(),
            integrator: pda::app_integrator(),
            template,
            registrar,
            resolution: pda::market_resolution(&market),
            resolution_event_authority: res_ev(),
            resolution_program: res::ID,
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn fund_market(
        creator: Pubkey,
        market: Pubkey,
        collateral_mint: Pubkey,
        creator_token_account: Pubkey,
    ) -> a::FundMarket {
        a::FundMarket {
            creator,
            config: pda::app_config(),
            market,
            collateral_mint,
            creator_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn approve_trader(creator: Pubkey, market: Pubkey, wallet: &Pubkey) -> a::ApproveTrader {
        a::ApproveTrader {
            creator,
            market,
            access: pda::market_access(&market, wallet),
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn revoke_trader(creator: Pubkey, market: Pubkey, wallet: &Pubkey) -> a::RevokeTrader {
        a::RevokeTrader {
            creator,
            market,
            access: pda::market_access(&market, wallet),
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn cancel_market(
        creator: Pubkey,
        market: Pubkey,
        vault: Option<Pubkey>,
        creator_token_account: Option<Pubkey>,
    ) -> a::CancelMarket {
        a::CancelMarket {
            creator,
            config: pda::app_config(),
            market,
            vault,
            creator_token_account,
            integrator_authority: pda::integrator_authority(),
            integrator: pda::app_integrator(),
            resolution: pda::market_resolution(&market),
            resolution_event_authority: res_ev(),
            resolution_program: res::ID,
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    /// `buy` with no approval accounts (public route).
    pub fn buy(
        trader: Pubkey,
        market: Pubkey,
        collateral_mint: Pubkey,
        trader_token_account: Pubkey,
    ) -> a::Buy {
        a::Buy {
            trader,
            config: pda::app_config(),
            market,
            position: pda::position(&market, &trader),
            market_access: None,
            channel_member: None,
            collateral_mint,
            trader_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn sell(
        trader: Pubkey,
        market: Pubkey,
        collateral_mint: Pubkey,
        trader_token_account: Pubkey,
    ) -> a::Sell {
        a::Sell {
            trader,
            market,
            position: pda::position(&market, &trader),
            collateral_mint,
            trader_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn settle_market(market: Pubkey, resolution: Pubkey) -> a::SettleMarket {
        a::SettleMarket {
            market,
            resolution,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn redeem(
        owner: Pubkey,
        market: Pubkey,
        resolution: Pubkey,
        collateral_mint: Pubkey,
        owner_token_account: Pubkey,
    ) -> a::Redeem {
        a::Redeem {
            owner,
            market,
            resolution,
            position: pda::position(&market, &owner),
            collateral_mint,
            owner_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn claim_refund(
        owner: Pubkey,
        market: Pubkey,
        resolution: Pubkey,
        collateral_mint: Pubkey,
        owner_token_account: Pubkey,
    ) -> a::ClaimRefund {
        a::ClaimRefund {
            owner,
            market,
            resolution,
            position: pda::position(&market, &owner),
            collateral_mint,
            owner_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn withdraw_liquidity(
        creator: Pubkey,
        market: Pubkey,
        collateral_mint: Pubkey,
        creator_token_account: Pubkey,
    ) -> a::WithdrawLiquidity {
        a::WithdrawLiquidity {
            creator,
            market,
            collateral_mint,
            creator_token_account,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }

    pub fn claim_fees(
        claimant: Pubkey,
        market: Pubkey,
        collateral_mint: Pubkey,
        destination: Pubkey,
    ) -> a::ClaimFees {
        a::ClaimFees {
            claimant,
            config: pda::app_config(),
            market,
            collateral_mint,
            destination,
            vault: pda::vault(&market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: mkt_ev(),
            program: mkt::ID,
        }
    }
}
