//! Every derived address of both programs (`docs/protocol/accounts.md`,
//! "PDA seeds"), from the programs' own seed constants.

use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::bpf_loader_upgradeable;
use trayse_markets as mkt;
use trayse_resolution as res;

fn find(seeds: &[&[u8]], program: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(seeds, program).0
}

/// Bump of a PDA.
pub fn bump(seeds: &[&[u8]], program: &Pubkey) -> u8 {
    Pubkey::find_program_address(seeds, program).1
}

/// A program's ProgramData account (upgradeable loader).
pub fn programdata(program: &Pubkey) -> Pubkey {
    find(&[program.as_ref()], &bpf_loader_upgradeable::ID)
}

/// Anchor `event-cpi` authority of a program.
pub fn event_authority(program: &Pubkey) -> Pubkey {
    find(&[b"__event_authority"], program)
}

// ---------------------------------------------------------------------------
// Resolution program
// ---------------------------------------------------------------------------

pub fn res_config() -> Pubkey {
    find(&[res::CONFIG_SEED], &res::ID)
}

pub fn bond_vault() -> Pubkey {
    find(&[res::BOND_VAULT_SEED], &res::ID)
}

pub fn resolver(authority: &Pubkey) -> Pubkey {
    find(&[res::RESOLVER_SEED, authority.as_ref()], &res::ID)
}

/// Template version: `["template", id[0..32], id[32..48], version LE]`.
pub fn template(id: &[u8; res::TEMPLATE_ID_LEN], version: u16) -> Pubkey {
    find(&template_seeds(id, &version.to_le_bytes()), &res::ID)
}

pub fn template_bump(id: &[u8; res::TEMPLATE_ID_LEN], version: u16) -> u8 {
    bump(&template_seeds(id, &version.to_le_bytes()), &res::ID)
}

fn template_seeds<'a>(id: &'a [u8; res::TEMPLATE_ID_LEN], version: &'a [u8; 2]) -> [&'a [u8]; 4] {
    [
        res::TEMPLATE_SEED,
        &id[..res::TEMPLATE_ID_SEED_SPLIT],
        &id[res::TEMPLATE_ID_SEED_SPLIT..],
        version,
    ]
}

/// `Integrator` PDA of an integrator authority.
pub fn integrator(authority: &Pubkey) -> Pubkey {
    find(&[res::INTEGRATOR_SEED, authority.as_ref()], &res::ID)
}

/// `Resolution` record: `["resolution", Integrator PDA, market_ref]`.
pub fn resolution(integrator: &Pubkey, market_ref: &[u8; 32]) -> Pubkey {
    find(
        &[res::RESOLUTION_SEED, integrator.as_ref(), market_ref],
        &res::ID,
    )
}

pub fn dispute(resolution: &Pubkey, disputer: &Pubkey) -> Pubkey {
    find(
        &[res::DISPUTE_SEED, resolution.as_ref(), disputer.as_ref()],
        &res::ID,
    )
}

// ---------------------------------------------------------------------------
// Markets program
// ---------------------------------------------------------------------------

pub fn app_config() -> Pubkey {
    find(&[mkt::APP_CONFIG_SEED], &mkt::ID)
}

pub fn creator(wallet: &Pubkey) -> Pubkey {
    find(&[mkt::CREATOR_SEED, wallet.as_ref()], &mkt::ID)
}

pub fn channel(creator: &Pubkey, number: u64) -> Pubkey {
    find(
        &[mkt::CHANNEL_SEED, creator.as_ref(), &number.to_le_bytes()],
        &mkt::ID,
    )
}

pub fn channel_member(channel: &Pubkey, wallet: &Pubkey) -> Pubkey {
    find(
        &[mkt::CHANNEL_MEMBER_SEED, channel.as_ref(), wallet.as_ref()],
        &mkt::ID,
    )
}

pub fn market(creator: &Pubkey, number: u64) -> Pubkey {
    find(
        &[mkt::MARKET_SEED, creator.as_ref(), &number.to_le_bytes()],
        &mkt::ID,
    )
}

pub fn market_access(market: &Pubkey, wallet: &Pubkey) -> Pubkey {
    find(
        &[mkt::MARKET_ACCESS_SEED, market.as_ref(), wallet.as_ref()],
        &mkt::ID,
    )
}

pub fn position(market: &Pubkey, wallet: &Pubkey) -> Pubkey {
    find(
        &[mkt::POSITION_SEED, market.as_ref(), wallet.as_ref()],
        &mkt::ID,
    )
}

pub fn vault(market: &Pubkey) -> Pubkey {
    find(&[mkt::VAULT_SEED, market.as_ref()], &mkt::ID)
}

/// The Markets program's data-less integrator-authority PDA.
pub fn integrator_authority() -> Pubkey {
    find(&[mkt::INTEGRATOR_AUTHORITY_SEED], &mkt::ID)
}

/// This application's `Integrator` in the Resolution program.
pub fn app_integrator() -> Pubkey {
    integrator(&integrator_authority())
}

/// The Resolution record a Markets market registers.
pub fn market_resolution(market: &Pubkey) -> Pubkey {
    resolution(&app_integrator(), &market.to_bytes())
}
