//! Read a Trayse resolution record from an integrator's program.
//!
//! An integrating program settles its own market on the record the Trayse
//! Resolution program keeps for it (product-detail.md §23.5). Before paying
//! out it must:
//!
//! 1. derive the record's address from its own integrator identity and the
//!    market reference, never trusting an address a user supplies;
//! 2. confirm the account is owned by the Resolution program;
//! 3. require state `Final`;
//! 4. read the outcome index or the void flag.
//!
//! [`read_final`] does all four on a raw `AccountInfo`. With Anchor's typed
//! accounts, `Account<'info, Resolution>` checks the owner and the
//! discriminator, and [`Resolution::settle_on`] does the rest:
//!
//! ```ignore
//! #[derive(Accounts)]
//! pub struct Settle<'info> {
//!     pub market: Account<'info, MyMarket>,
//!     pub resolution: Account<'info, trayse_resolution_reader::Resolution>,
//! }
//!
//! let result = ctx.accounts.resolution.settle_on(
//!     &ctx.accounts.resolution.key(),
//!     // The Integrator account of the authority that registered the market
//!     // (a constant, or a PDA of this program; never a user's input).
//!     &trayse_resolution_reader::integrator_address(&INTEGRATOR_AUTHORITY),
//!     &ctx.accounts.market.key().to_bytes(),
//! )?;
//! match result {
//!     FinalResult::Outcome(i) => { /* pay holders of outcome i */ }
//!     FinalResult::Void { .. } => { /* the integrator's own refund policy */ }
//! }
//! ```
//!
//! The account layout below mirrors the program's `Resolution` (layout
//! version 1); `tests/reader.rs` holds the two together. Names and layout
//! are **[Proposed]** (spec §23.4).

use anchor_lang::prelude::*;

// The Resolution program. `#[account]` below takes its owner from this, so
// `Account<'info, Resolution>` refuses an account owned by any other program.
declare_id!("8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC");

/// The Resolution program's address.
pub const RESOLUTION_PROGRAM_ID: Pubkey = ID;

/// Seed of an `Integrator` account: `[INTEGRATOR_SEED, authority]`.
pub const INTEGRATOR_SEED: &[u8] = b"integrator";
/// Seed of a `Resolution` account: `[RESOLUTION_SEED, integrator, market_ref]`.
pub const RESOLUTION_SEED: &[u8] = b"resolution";

/// The record layout this crate reads.
pub const LAYOUT_VERSION: u8 = 1;

/// Errors start at 7100 so they cannot be mistaken for the integrator's own
/// (Anchor's default range starts at 6000).
#[error_code(offset = 7100)]
pub enum ReaderError {
    #[msg("Resolution record is not owned by the Trayse Resolution program")]
    WrongOwner,
    #[msg(
        "Resolution record is not at the address derived from the integrator and market reference"
    )]
    WrongAddress,
    #[msg("Account is not a Trayse resolution record")]
    NotAResolution,
    #[msg("Resolution record layout version is not supported by this reader")]
    UnsupportedLayout,
    #[msg("Resolution record is bound to another integrator or market reference")]
    WrongBinding,
    #[msg("Resolution record is not final")]
    NotFinal,
}

/// Where a record is in its lifecycle (spec §11.3). Only `Final` may be
/// settled on.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResolutionState {
    Registered,
    OutcomePosted,
    Disputed,
    Final,
    Cancelled,
}

/// The arbiter's ruling on a disputed record.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RulingKind {
    None,
    Confirm,
    Correct,
    Void,
}

/// Clear parameters of an on-chain-verified price template; zero otherwise.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct PriceParams {
    pub feed_id: [u8; 32],
    pub strike_price: i64,
    pub strike_expo: i32,
}

/// One market's resolution record, as the Resolution program stores it.
/// Seeds: `[RESOLUTION_SEED, integrator, market_ref]`.
#[account]
#[derive(Debug)]
pub struct Resolution {
    pub layout_version: u8,
    pub bump: u8,
    /// The `Integrator` account (PDA), not its authority.
    pub integrator: Pubkey,
    pub market_ref: [u8; 32],
    pub template: Pubkey,
    pub template_id: [u8; 48],
    pub template_version: u16,
    pub parameter_commitment: [u8; 32],
    pub declared_creator: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub restricted: bool,
    pub price: PriceParams,
    pub registered_at: i64,
    pub state: ResolutionState,
    pub posted_outcome: u8,
    pub posted_void: bool,
    pub posted_void_reason: u16,
    pub evidence_hash: [u8; 32],
    pub posted_by: Pubkey,
    pub posted_at: i64,
    pub dispute_deadline: i64,
    pub disputed_at: i64,
    pub dispute_count: u32,
    pub arbiter_review: bool,
    pub ruling: RulingKind,
    pub ruling_reasons_hash: [u8; 32],
    /// Final result: read only when `state == Final`.
    pub outcome: u8,
    pub void: bool,
    pub void_reason: u16,
    pub final_at: i64,
}

/// What a final record says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FinalResult {
    /// The winning outcome's index, `0..outcome_count`.
    Outcome(u8),
    /// The market is void; the refund policy is the integrator's own.
    /// `reason` is the template's void reason code.
    Void { reason: u16 },
}

impl FinalResult {
    /// The winning outcome, or `None` when void.
    pub fn outcome(&self) -> Option<u8> {
        match self {
            FinalResult::Outcome(i) => Some(*i),
            FinalResult::Void { .. } => None,
        }
    }
    pub fn is_void(&self) -> bool {
        matches!(self, FinalResult::Void { .. })
    }
    /// The void reason code, or `None` when an outcome won.
    pub fn void_reason(&self) -> Option<u16> {
        match self {
            FinalResult::Void { reason } => Some(*reason),
            FinalResult::Outcome(_) => None,
        }
    }
}

/// The `Integrator` account of an integrator authority (for a program that
/// registers through a PDA of its own, pass that PDA).
pub fn integrator_address(authority: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[INTEGRATOR_SEED, authority.as_ref()], &ID).0
}

/// The resolution record's address and bump for an integrator and market
/// reference.
pub fn resolution_address(integrator: &Pubkey, market_ref: &[u8; 32]) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[RESOLUTION_SEED, integrator.as_ref(), market_ref], &ID)
}

impl Resolution {
    pub fn is_final(&self) -> bool {
        self.state == ResolutionState::Final
    }

    /// The final result; `NotFinal` in any other state.
    pub fn final_result(&self) -> Result<FinalResult> {
        require!(self.is_final(), ReaderError::NotFinal);
        Ok(if self.void {
            FinalResult::Void {
                reason: self.void_reason,
            }
        } else {
            FinalResult::Outcome(self.outcome)
        })
    }

    /// Checks a record already deserialised (by `Account<'info, Resolution>`,
    /// which checked owner and discriminator) is the one for this integrator
    /// and market, then returns its final result.
    ///
    /// `key` is the record's address; `integrator` the `Integrator` account.
    pub fn settle_on(
        &self,
        key: &Pubkey,
        integrator: &Pubkey,
        market_ref: &[u8; 32],
    ) -> Result<FinalResult> {
        require!(
            self.layout_version == LAYOUT_VERSION,
            ReaderError::UnsupportedLayout
        );
        require!(
            self.integrator == *integrator && self.market_ref == *market_ref,
            ReaderError::WrongBinding
        );
        // The program creates the record at its canonical bump, so the
        // stored bump re-derives the address without a bump search.
        let derived = Pubkey::create_program_address(
            &[
                RESOLUTION_SEED,
                integrator.as_ref(),
                market_ref,
                &[self.bump],
            ],
            &ID,
        )
        .map_err(|_| error!(ReaderError::WrongAddress))?;
        require_keys_eq!(derived, *key, ReaderError::WrongAddress);
        self.final_result()
    }
}

/// Every check an integrator's program makes before settling, on a raw
/// account: owner, discriminator, layout, binding, address derivation and
/// state `Final`. Returns the final result.
pub fn read_final(
    account: &AccountInfo,
    integrator: &Pubkey,
    market_ref: &[u8; 32],
) -> Result<FinalResult> {
    require_keys_eq!(*account.owner, ID, ReaderError::WrongOwner);
    let record = {
        let data = account.try_borrow_data()?;
        require!(
            data.len() >= 8 && data[..8] == *Resolution::DISCRIMINATOR,
            ReaderError::NotAResolution
        );
        Resolution::try_deserialize(&mut &data[..])
            .map_err(|_| error!(ReaderError::NotAResolution))?
    };
    record.settle_on(account.key, integrator, market_ref)
}
