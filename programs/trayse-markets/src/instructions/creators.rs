//! Creator status (spec §8.4, §21.4). The creator-admin key sets it; it
//! cannot move funds, change markets or grant trading access (spec §24.2).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::*;
use crate::state::*;

/// `grant_creator`: the creator-admin makes `wallet` an active creator.
///
/// Creates the `Creator` record, or reactivates a revoked one (hence
/// `init_if_needed`). Stage 2 handler: on first creation set
/// `layout_version`, `bump`, `wallet`, counters 0 and `bond_amount` 0; on
/// reactivation keep the counters (market and channel numbers are never
/// reused), set `status = Active`, `granted_at`, `revoked_at = 0`.
#[event_cpi]
#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct GrantCreator<'info> {
    pub creator_admin: Signer<'info>,

    /// Pays rent for a new record (the application's fee payer).
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = creator_admin @ MarketsError::NotCreatorAdmin,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Creator::INIT_SPACE,
        seeds = [CREATOR_SEED, wallet.as_ref()],
        bump,
    )]
    pub creator: Account<'info, Creator>,

    pub system_program: Program<'info, System>,
}

/// `revoke_creator`: the creator-admin revokes a creator. Existing markets
/// and channels are unaffected; the wallet can no longer create channels or
/// markets.
#[event_cpi]
#[derive(Accounts)]
pub struct RevokeCreator<'info> {
    pub creator_admin: Signer<'info>,

    #[account(
        seeds = [APP_CONFIG_SEED],
        bump = config.bump,
        has_one = creator_admin @ MarketsError::NotCreatorAdmin,
    )]
    pub config: Box<Account<'info, AppConfig>>,

    #[account(
        mut,
        seeds = [CREATOR_SEED, creator.wallet.as_ref()],
        bump = creator.bump,
    )]
    pub creator: Account<'info, Creator>,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub fn grant_creator_handler(ctx: Context<GrantCreator>, wallet: Pubkey) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let creator = &mut ctx.accounts.creator;
    if creator.layout_version == 0 {
        creator.layout_version = LAYOUT_VERSION;
        creator.bump = ctx.bumps.creator;
        creator.wallet = wallet;
        creator.bond_amount = 0;
        creator.market_count = 0;
        creator.channel_count = 0;
    }
    creator.status = CreatorStatus::Active;
    creator.granted_at = now;
    creator.revoked_at = 0;
    emit_cpi!(CreatorGranted {
        creator: creator.key(),
        wallet,
        granted_at: now,
    });
    Ok(())
}

pub fn revoke_creator_handler(ctx: Context<RevokeCreator>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let creator = &mut ctx.accounts.creator;
    require!(
        creator.status == CreatorStatus::Active,
        MarketsError::CreatorNotActive
    );
    creator.status = CreatorStatus::Revoked;
    creator.revoked_at = now;
    emit_cpi!(CreatorRevoked {
        creator: creator.key(),
        wallet: creator.wallet,
        revoked_at: now,
    });
    Ok(())
}
