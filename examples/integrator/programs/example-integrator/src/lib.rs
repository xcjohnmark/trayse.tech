//! A minimal external program that uses the Trayse resolution protocol
//! through its public interfaces only (product-detail.md §23.4–23.6, Flows
//! 20 and 21):
//!
//! * the Resolution program's published IDL (`idls/trayse_resolution.json`),
//!   called through `declare_program!`;
//! * the `trayse-resolution-reader` crate, to read the record before
//!   settling.
//!
//! The program is its own integrator: a PDA of this program
//! (`[AUTHORITY_SEED]`) is the integrator authority, so only this program
//! can register or cancel its markets' records.
//!
//! * `initialize` registers that integrator identity (CPI
//!   `register_integrator`).
//! * `create_market` creates a market and, in the same instruction,
//!   registers its resolution record (CPI `register_resolution`), so the
//!   market never exists unregistered (spec §23.6, "not opening trading
//!   before registration"). The market account's address is the market
//!   reference.
//! * `settle` reads the record with `trayse_resolution_reader::read_final`
//!   (owner, address derived from our integrator and the market, state
//!   Final) and stores the outcome or void.
//!
//! Trading, pricing and custody are the integrator's own (spec §23.6) and are
//! left out of this example.

use anchor_lang::prelude::*;
use trayse_resolution_reader::{integrator_address, read_final, FinalResult};

declare_id!("4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE");

declare_program!(trayse_resolution);
use trayse_resolution::program::TrayseResolution;

pub const AUTHORITY_SEED: &[u8] = b"authority";
pub const MARKET_SEED: &[u8] = b"market";

#[program]
pub mod example_integrator {
    use super::*;

    /// Registers this program's integrator identity with the Resolution
    /// program. While integrator registration is closed, Trayse governance
    /// co-signs (pass it as `governance`).
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let bump = [ctx.bumps.authority];
        let seeds: &[&[u8]] = &[AUTHORITY_SEED, &bump];
        let accounts = trayse_resolution::cpi::accounts::RegisterIntegrator {
            authority: ctx.accounts.authority.to_account_info(),
            payer: ctx.accounts.payer.to_account_info(),
            config: ctx.accounts.resolution_config.to_account_info(),
            governance: ctx.accounts.governance.as_ref().map(|g| g.to_account_info()),
            integrator: ctx.accounts.integrator.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            event_authority: ctx.accounts.resolution_event_authority.to_account_info(),
            program: ctx.accounts.resolution_program.to_account_info(),
        };
        trayse_resolution::cpi::register_integrator(CpiContext::new_with_signer(
            trayse_resolution::ID,
            accounts,
            &[seeds],
        ))
    }

    /// Creates market `market_id` and registers its resolution record in the
    /// same instruction. The parameters were validated (and, for approval
    /// templates, co-signed) through the protocol API beforehand.
    pub fn create_market(
        ctx: Context<CreateMarket>,
        market_id: u64,
        args: RegistrationArgs,
    ) -> Result<()> {
        let market_key = ctx.accounts.market.key();
        let market = &mut ctx.accounts.market;
        market.creator = ctx.accounts.creator.key();
        market.market_id = market_id;
        market.resolution = ctx.accounts.resolution.key();
        market.outcome_count = args.outcome_count;
        market.trading_cutoff = args.trading_cutoff;
        market.settled = false;
        market.void = false;
        market.winning_outcome = 0;
        market.bump = ctx.bumps.market;

        let bump = [ctx.bumps.authority];
        let seeds: &[&[u8]] = &[AUTHORITY_SEED, &bump];
        let accounts = trayse_resolution::cpi::accounts::RegisterResolution {
            authority: ctx.accounts.authority.to_account_info(),
            payer: ctx.accounts.creator.to_account_info(),
            config: ctx.accounts.resolution_config.to_account_info(),
            integrator: ctx.accounts.integrator.to_account_info(),
            template: ctx.accounts.template.to_account_info(),
            registrar: ctx.accounts.registrar.as_ref().map(|r| r.to_account_info()),
            resolution: ctx.accounts.resolution.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            event_authority: ctx.accounts.resolution_event_authority.to_account_info(),
            program: ctx.accounts.resolution_program.to_account_info(),
        };
        let register = trayse_resolution::types::RegisterResolutionArgs {
            market_ref: market_key.to_bytes(),
            template_id: args.template_id,
            template_version: args.template_version,
            parameter_commitment: args.parameter_commitment,
            declared_creator: ctx.accounts.creator.key(),
            outcome_count: args.outcome_count,
            trading_cutoff: args.trading_cutoff,
            earliest_resolution: args.earliest_resolution,
            resolve_deadline: args.resolve_deadline,
            restricted: args.restricted,
            price: trayse_resolution::types::PriceParams {
                feed_id: args.feed_id,
                strike_price: args.strike_price,
                strike_expo: args.strike_expo,
            },
        };
        trayse_resolution::cpi::register_resolution(
            CpiContext::new_with_signer(trayse_resolution::ID, accounts, &[seeds]),
            register,
        )
    }

    /// Settles the market on its Final resolution record. Anyone may call
    /// it; the record is checked, not trusted.
    pub fn settle(ctx: Context<Settle>) -> Result<()> {
        let market = &mut ctx.accounts.market;
        require!(!market.settled, ExampleError::AlreadySettled);
        let integrator = integrator_address(&ctx.accounts.authority.key());
        let result = read_final(
            &ctx.accounts.resolution,
            &integrator,
            &market.key().to_bytes(),
        )?;
        match result {
            FinalResult::Outcome(i) => {
                require!(i < market.outcome_count, ExampleError::OutcomeOutOfRange);
                market.winning_outcome = i;
            }
            FinalResult::Void { .. } => market.void = true,
        }
        market.settled = true;
        emit!(MarketSettled {
            market: market.key(),
            void: market.void,
            winning_outcome: market.winning_outcome,
        });
        Ok(())
    }
}

/// What `create_market` forwards to `register_resolution`, minus the market
/// reference and the declared creator, which this program fixes itself.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct RegistrationArgs {
    pub template_id: [u8; 48],
    pub template_version: u16,
    pub parameter_commitment: [u8; 32],
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub restricted: bool,
    pub feed_id: [u8; 32],
    pub strike_price: i64,
    pub strike_expo: i32,
}

#[account]
#[derive(InitSpace)]
pub struct Market {
    pub creator: Pubkey,
    pub market_id: u64,
    /// The resolution record registered for this market.
    pub resolution: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub settled: bool,
    pub void: bool,
    pub winning_outcome: u8,
    pub bump: u8,
}

#[event]
pub struct MarketSettled {
    pub market: Pubkey,
    pub void: bool,
    pub winning_outcome: u8,
}

#[error_code]
pub enum ExampleError {
    #[msg("The market is already settled")]
    AlreadySettled,
    #[msg("The record's outcome is outside the market's outcome set")]
    OutcomeOutOfRange,
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    /// CHECK: this program's integrator authority; signs by seeds only.
    #[account(seeds = [AUTHORITY_SEED], bump)]
    pub authority: UncheckedAccount<'info>,
    /// CHECK: the Resolution program's config; checked by that program.
    pub resolution_config: UncheckedAccount<'info>,
    pub governance: Option<Signer<'info>>,
    /// CHECK: created by the Resolution program at its derived address.
    #[account(mut)]
    pub integrator: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    /// CHECK: the Resolution program's event authority; checked by it.
    pub resolution_event_authority: UncheckedAccount<'info>,
    pub resolution_program: Program<'info, TrayseResolution>,
}

#[derive(Accounts)]
#[instruction(market_id: u64)]
pub struct CreateMarket<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,
    #[account(
        init,
        payer = creator,
        space = 8 + Market::INIT_SPACE,
        seeds = [MARKET_SEED, creator.key().as_ref(), &market_id.to_le_bytes()],
        bump,
    )]
    pub market: Account<'info, Market>,
    /// CHECK: this program's integrator authority; signs by seeds only.
    #[account(seeds = [AUTHORITY_SEED], bump)]
    pub authority: UncheckedAccount<'info>,
    /// CHECK: checked by the Resolution program (seeds, has_one authority).
    pub integrator: UncheckedAccount<'info>,
    /// CHECK: checked by the Resolution program.
    pub resolution_config: UncheckedAccount<'info>,
    /// CHECK: the Template account; checked by the Resolution program.
    pub template: UncheckedAccount<'info>,
    /// Approval-mode templates: the registrar's co-signature passes through.
    pub registrar: Option<Signer<'info>>,
    /// CHECK: created by the Resolution program at
    /// `[resolution, integrator, market]`.
    #[account(mut)]
    pub resolution: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    /// CHECK: the Resolution program's event authority; checked by it.
    pub resolution_event_authority: UncheckedAccount<'info>,
    pub resolution_program: Program<'info, TrayseResolution>,
}

#[derive(Accounts)]
pub struct Settle<'info> {
    #[account(
        mut,
        seeds = [MARKET_SEED, market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
    )]
    pub market: Account<'info, Market>,
    /// CHECK: this program's integrator authority (address only).
    #[account(seeds = [AUTHORITY_SEED], bump)]
    pub authority: UncheckedAccount<'info>,
    /// CHECK: fully checked by `read_final`: owner, discriminator, address
    /// derived from our integrator and this market, state Final.
    pub resolution: UncheckedAccount<'info>,
}
