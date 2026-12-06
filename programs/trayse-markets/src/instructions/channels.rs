//! Private channels and their membership (spec §10.3, §10.4, §21.4).

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::MarketsError;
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
/// one. Stage 2: set `status = Approved`; increment `member_count` only on a
/// change from not-approved.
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
