//! Disputes, arbiter review and rulings, and bond settlement (spec §13.5).

use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

use crate::constants::*;
use crate::errors::ResolutionError;
use crate::events::*;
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

// ---------------------------------------------------------------------------
// Handlers (Phase 3.1)
// ---------------------------------------------------------------------------

/// The last second the arbiter may rule, and after which `expire` voids a
/// Disputed record (R20).
///
/// **[Proposed]** The maximum ruling period starts when the dispute window
/// ends, not at the first dispute: further disputers may join the case until
/// then (§13.5 step 3), so the arbiter is never asked to rule on a case that
/// can still grow. A ruling before the window ends is allowed and closes it.
pub fn ruling_deadline(resolution: &Resolution, config: &ProtocolConfig) -> Result<i64> {
    resolution
        .dispute_deadline
        .checked_add(config.max_ruling_period)
        .ok_or_else(|| error!(ResolutionError::MathOverflow))
}

/// Moves a record into the dispute case if it is not there yet. The caller
/// has checked the state (OutcomePosted or Disputed) and the window.
fn open_case(resolution: &mut Resolution, now: i64) {
    if resolution.state == ResolutionState::OutcomePosted {
        resolution.state = ResolutionState::Disputed;
        resolution.disputed_at = now;
    }
}

/// Checks shared by `dispute` and `open_review`: the record is posted or
/// already disputed, and the dispute window (deadline second included) is
/// open.
fn require_window_open(resolution: &Resolution, now: i64) -> Result<()> {
    require!(
        resolution.state == ResolutionState::OutcomePosted
            || resolution.state == ResolutionState::Disputed,
        ResolutionError::InvalidState
    );
    require!(
        now <= resolution.dispute_deadline,
        ResolutionError::DisputeWindowClosed
    );
    Ok(())
}

/// `dispute`: OutcomePosted or Disputed, within the window, non-zero
/// evidence hash. Moves exactly `config.dispute_bond_amount` from the
/// disputer into the bond vault and attaches a `Dispute` to the case. The
/// first dispute moves the record to Disputed, which blocks `finalize`.
/// One dispute per disputer per record (the PDA is `init`).
pub fn dispute_handler(ctx: Context<DisputeOutcome>, args: DisputeArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        args.evidence_hash != [0u8; HASH_LEN],
        ResolutionError::ZeroHash
    );
    require_window_open(&ctx.accounts.resolution, now)?;

    let bond_amount = ctx.accounts.config.dispute_bond_amount;
    token::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            TransferChecked {
                from: ctx.accounts.disputer_token_account.to_account_info(),
                mint: ctx.accounts.bond_mint.to_account_info(),
                to: ctx.accounts.bond_vault.to_account_info(),
                authority: ctx.accounts.disputer.to_account_info(),
            },
        ),
        bond_amount,
        ctx.accounts.bond_mint.decimals,
    )?;

    let resolution_key = ctx.accounts.resolution.key();
    let dispute_key = ctx.accounts.dispute.key();
    let disputer = ctx.accounts.disputer.key();
    let resolution = &mut ctx.accounts.resolution;
    open_case(resolution, now);
    resolution.dispute_count = resolution
        .dispute_count
        .checked_add(1)
        .ok_or(ResolutionError::MathOverflow)?;
    let dispute_count = resolution.dispute_count;

    ctx.accounts.dispute.set_inner(Dispute {
        layout_version: LAYOUT_VERSION,
        bump: ctx.bumps.dispute,
        resolution: resolution_key,
        disputer,
        bond_amount,
        evidence_hash: args.evidence_hash,
        filed_at: now,
        state: DisputeState::Open,
        settled_at: 0,
    });

    emit_cpi!(Disputed {
        resolution: resolution_key,
        dispute: dispute_key,
        disputer,
        bond_amount,
        evidence_hash: args.evidence_hash,
        dispute_count,
        filed_at: now,
    });
    Ok(())
}

/// `open_review`: the arbiter opens the case without a bond, within the
/// window, on a posted (or already disputed) record; once per record.
pub fn open_review_handler(ctx: Context<OpenReview>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let resolution_key = ctx.accounts.resolution.key();
    let arbiter = ctx.accounts.arbiter.key();
    let resolution = &mut ctx.accounts.resolution;
    require_window_open(resolution, now)?;
    require!(
        !resolution.arbiter_review,
        ResolutionError::ReviewAlreadyOpen
    );
    open_case(resolution, now);
    resolution.arbiter_review = true;
    emit_cpi!(ReviewOpened {
        resolution: resolution_key,
        arbiter,
        opened_at: now,
    });
    Ok(())
}

/// `rule_dispute`: the arbiter's single ruling on a Disputed record, within
/// the maximum ruling period; the record becomes Final.
///
/// - Confirm: the posted result (outcome or void) stands.
/// - Correct: a different valid outcome (or any valid outcome when a void
///   was posted); never a void.
/// - Void: a template reason (`1..=void_reason_count`) or
///   `VOID_REASON_ARBITER`.
///
/// No funds move here; bonds follow with `settle_bond`.
pub fn rule_dispute_handler(ctx: Context<RuleDispute>, args: RuleDisputeArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        args.reasons_hash != [0u8; HASH_LEN],
        ResolutionError::ZeroHash
    );
    let deadline = ruling_deadline(&ctx.accounts.resolution, &ctx.accounts.config)?;
    let void_reason_count = ctx.accounts.template.void_reason_count;
    let resolution_key = ctx.accounts.resolution.key();
    let arbiter = ctx.accounts.arbiter.key();
    let resolution = &mut ctx.accounts.resolution;
    require!(
        resolution.state == ResolutionState::Disputed,
        ResolutionError::InvalidState
    );
    require!(now <= deadline, ResolutionError::RulingPeriodElapsed);

    let (kind, outcome, void, void_reason) = match args.ruling {
        RulingArg::Confirm => (
            RulingKind::Confirm,
            resolution.posted_outcome,
            resolution.posted_void,
            resolution.posted_void_reason,
        ),
        RulingArg::Correct { index } => {
            require!(
                index < resolution.outcome_count
                    && (resolution.posted_void || index != resolution.posted_outcome),
                ResolutionError::InvalidRuling
            );
            (RulingKind::Correct, index, false, VOID_REASON_NONE)
        }
        RulingArg::Void { reason } => {
            require!(
                reason == VOID_REASON_ARBITER
                    || (1..=u16::from(void_reason_count)).contains(&reason),
                ResolutionError::VoidReasonNotAllowed
            );
            (RulingKind::Void, 0, true, reason)
        }
    };

    resolution.ruling = kind;
    resolution.ruling_reasons_hash = args.reasons_hash;
    resolution.outcome = outcome;
    resolution.void = void;
    resolution.void_reason = void_reason;
    resolution.final_at = now;
    resolution.state = ResolutionState::Final;

    emit_cpi!(Ruled {
        resolution: resolution_key,
        arbiter,
        ruling: kind,
        outcome,
        void,
        void_reason,
        reasons_hash: args.reasons_hash,
        ruled_at: now,
    });
    Ok(())
}

/// `settle_bond`: once the record is Final, anyone moves one bond to the
/// destination the program decides: the treasury when the arbiter
/// confirmed the posted result, otherwise (Correct, Void, or a ruling
/// timeout) back to the disputer. Each bond settles once.
pub fn settle_bond_handler(ctx: Context<SettleBond>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        ctx.accounts.resolution.state == ResolutionState::Final,
        ResolutionError::InvalidState
    );
    require!(
        ctx.accounts.dispute.state == DisputeState::Open,
        ResolutionError::BondAlreadySettled
    );
    let forfeit = ctx.accounts.resolution.ruling == RulingKind::Confirm;
    let amount = ctx.accounts.dispute.bond_amount;
    let to = if forfeit {
        ctx.accounts.treasury.to_account_info()
    } else {
        ctx.accounts.disputer_token_account.to_account_info()
    };
    let bump = [ctx.accounts.config.bump];
    let seeds: &[&[u8]] = &[CONFIG_SEED, &bump];
    let signer_seeds = &[seeds];
    if amount > 0 {
        token::transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.key(),
                TransferChecked {
                    from: ctx.accounts.bond_vault.to_account_info(),
                    mint: ctx.accounts.bond_mint.to_account_info(),
                    to,
                    authority: ctx.accounts.config.to_account_info(),
                },
                signer_seeds,
            ),
            amount,
            ctx.accounts.bond_mint.decimals,
        )?;
    }

    let state = if forfeit {
        DisputeState::BondForfeited
    } else {
        DisputeState::BondReturned
    };
    let resolution_key = ctx.accounts.resolution.key();
    let dispute_key = ctx.accounts.dispute.key();
    let dispute = &mut ctx.accounts.dispute;
    dispute.state = state;
    dispute.settled_at = now;
    let disputer = dispute.disputer;
    emit_cpi!(BondSettled {
        resolution: resolution_key,
        dispute: dispute_key,
        disputer,
        amount,
        state,
        settled_at: now,
    });
    Ok(())
}
