//! Private channels and their membership (spec §10.3, §10.4, §21.4).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::MarketsError;
use crate::events::*;
use crate::state::*;

/// `create_channel`: an active creator opens a channel. The channel number
/// is the creator's `channel_count`, which the handler then increments.
#[event_cpi]
#[derive(Accounts)]
pub struct CreateChannel<'info> {
    /// The creator; owns the channel and pays its rent.
    #[account(mut)]
    pub creator: Signer<'info>,

    #[account(
        mut,
        seeds = [CREATOR_SEED, creator.key().as_ref()],
        bump = creator_account.bump,
        constraint = creator_account.status == CreatorStatus::Active
            @ MarketsError::CreatorNotActive,
    )]
    pub creator_account: Account<'info, Creator>,

    #[account(
        init,
        payer = creator,
        space = 8 + Channel::INIT_SPACE,
        seeds = [
            CHANNEL_SEED,
            creator.key().as_ref(),
            &creator_account.channel_count.to_le_bytes(),
        ],
        bump,
    )]
    pub channel: Account<'info, Channel>,

    pub system_program: Program<'info, System>,
}

/// `approve_member`: the channel owner approves `wallet`. Creates the
/// membership record (owner pays rent, spec §24.1) or re-approves a removed
/// one. Sets `status = Approved`; increments `member_count` only on a change
/// from not-approved.
#[event_cpi]
#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct ApproveMember<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

    #[account(
        mut,
        seeds = [CHANNEL_SEED, channel.creator.as_ref(), &channel.channel_number.to_le_bytes()],
        bump = channel.bump,
        has_one = creator @ MarketsError::NotChannelOwner,
        constraint = channel.status == ChannelStatus::Active @ MarketsError::ChannelNotActive,
    )]
    pub channel: Account<'info, Channel>,

    #[account(
        init_if_needed,
        payer = creator,
        space = 8 + ChannelMember::INIT_SPACE,
        seeds = [CHANNEL_MEMBER_SEED, channel.key().as_ref(), wallet.as_ref()],
        bump,
    )]
    pub member: Account<'info, ChannelMember>,

    pub system_program: Program<'info, System>,
}

/// `remove_member`: the channel owner sets a membership to Removed. The
/// wallet's positions are untouched; it can still sell, redeem and claim
/// refunds (spec §10.3 item 13, P9).
#[event_cpi]
#[derive(Accounts)]
pub struct RemoveMember<'info> {
    pub creator: Signer<'info>,

    #[account(
        mut,
        seeds = [CHANNEL_SEED, channel.creator.as_ref(), &channel.channel_number.to_le_bytes()],
        bump = channel.bump,
        has_one = creator @ MarketsError::NotChannelOwner,
    )]
    pub channel: Account<'info, Channel>,

    #[account(
        mut,
        seeds = [CHANNEL_MEMBER_SEED, channel.key().as_ref(), member.wallet.as_ref()],
        bump = member.bump,
        has_one = channel @ MarketsError::ChannelMismatch,
    )]
    pub member: Account<'info, ChannelMember>,
}

/// `leave_channel`: a member sets its own record to Removed. The seeds
/// derive the record from the signer, so a wallet can only leave for itself.
#[event_cpi]
#[derive(Accounts)]
pub struct LeaveChannel<'info> {
    pub wallet: Signer<'info>,

    #[account(
        mut,
        seeds = [CHANNEL_SEED, channel.creator.as_ref(), &channel.channel_number.to_le_bytes()],
        bump = channel.bump,
    )]
    pub channel: Account<'info, Channel>,

    #[account(
        mut,
        seeds = [CHANNEL_MEMBER_SEED, channel.key().as_ref(), wallet.key().as_ref()],
        bump = member.bump,
        has_one = channel @ MarketsError::ChannelMismatch,
        has_one = wallet @ MarketsError::NotRecordOwner,
    )]
    pub member: Account<'info, ChannelMember>,
}

// ---------------------------------------------------------------------------
// Handlers (Phase 4.3)
// ---------------------------------------------------------------------------

/// Opens channel number `creator_account.channel_count`, then increments it.
pub fn create_channel_handler(ctx: Context<CreateChannel>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let creator_account = &mut ctx.accounts.creator_account;
    let channel_number = creator_account.channel_count;
    creator_account.channel_count = channel_number
        .checked_add(1)
        .ok_or(MarketsError::MathOverflow)?;

    let channel_key = ctx.accounts.channel.key();
    let creator = ctx.accounts.creator.key();
    ctx.accounts.channel.set_inner(Channel {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.channel,
        creator,
        channel_number,
        status: ChannelStatus::Active,
        member_count: 0,
        created_at: now,
        updated_at: now,
    });
    emit_cpi!(ChannelCreated {
        channel: channel_key,
        creator,
        channel_number,
        created_at: now,
    });
    Ok(())
}

/// Approves `wallet`. A new record (layout version 0; its zeroed status
/// would read as Approved) and a Removed one both count as a change and
/// increment `member_count`; re-approving an approved member changes nothing.
pub fn approve_member_handler(ctx: Context<ApproveMember>, wallet: Pubkey) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let channel_key = ctx.accounts.channel.key();
    let member_key = ctx.accounts.member.key();
    let member = &mut ctx.accounts.member;
    let was_approved = member.layout_version != 0 && member.status == MemberStatus::Approved;
    if member.layout_version == 0 {
        member.layout_version = LAYOUT_VERSION;
        member.bump = ctx.bumps.member;
        member.channel = channel_key;
        member.wallet = wallet;
    }
    if was_approved {
        return Ok(());
    }
    member.status = MemberStatus::Approved;
    member.updated_at = now;
    let channel = &mut ctx.accounts.channel;
    channel.member_count = channel
        .member_count
        .checked_add(1)
        .ok_or(MarketsError::MathOverflow)?;
    channel.updated_at = now;
    emit_cpi!(MemberApproved {
        channel: channel_key,
        member: member_key,
        wallet,
        member_count: channel.member_count,
        approved_at: now,
    });
    Ok(())
}

/// Sets an approved membership to Removed. Positions are untouched (P9).
/// Removing a member already removed changes nothing.
fn remove(
    channel: &mut Account<Channel>,
    member: &mut Account<ChannelMember>,
    now: i64,
) -> Result<bool> {
    if member.status != MemberStatus::Approved {
        return Ok(false);
    }
    member.status = MemberStatus::Removed;
    member.updated_at = now;
    channel.member_count = channel
        .member_count
        .checked_sub(1)
        .ok_or(MarketsError::MathOverflow)?;
    channel.updated_at = now;
    Ok(true)
}

pub fn remove_member_handler(ctx: Context<RemoveMember>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    if !remove(&mut ctx.accounts.channel, &mut ctx.accounts.member, now)? {
        return Ok(());
    }
    let event = removed_event(&ctx.accounts.channel, &ctx.accounts.member, false, now);
    emit_cpi!(event);
    Ok(())
}

pub fn leave_channel_handler(ctx: Context<LeaveChannel>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    if !remove(&mut ctx.accounts.channel, &mut ctx.accounts.member, now)? {
        return Ok(());
    }
    let event = removed_event(&ctx.accounts.channel, &ctx.accounts.member, true, now);
    emit_cpi!(event);
    Ok(())
}

fn removed_event(
    channel: &Account<Channel>,
    member: &Account<ChannelMember>,
    left: bool,
    now: i64,
) -> MemberRemoved {
    MemberRemoved {
        channel: channel.key(),
        member: member.key(),
        wallet: member.wallet,
        left,
        member_count: channel.member_count,
        removed_at: now,
    }
}
