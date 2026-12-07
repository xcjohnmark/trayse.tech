//! Rust client for both Trayse programs (phaseplan 2.4.2).
//!
//! Generated at compile time from the committed IDLs (`idls/*.json`) with
//! Anchor's `declare_program!`, so off-chain services (the resolver, the
//! indexer, operations scripts) build instructions and decode accounts and
//! events from the published interface without linking the program crates.
//!
//! Each program module provides:
//! - `ID`, the program address;
//! - `client::accounts::*` (instruction account lists, `ToAccountMetas`);
//! - `client::args::*` (instruction data, `InstructionData`);
//! - `accounts::*` (account types, `AccountDeserialize`);
//! - `events::*` and `types::*`.
//!
//! [`instruction`] joins an account list and its arguments, and [`pda`]
//! derives every address from the seeds in `docs/protocol/accounts.md`.
use anchor_lang::prelude::*;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};

declare_program!(trayse_resolution);
declare_program!(trayse_markets);

/// Builds an instruction for `program` from a generated account list and
/// its generated arguments.
pub fn instruction(
    program: Pubkey,
    accounts: impl ToAccountMetas,
    args: impl InstructionData,
) -> Instruction {
    Instruction {
        program_id: program,
        accounts: accounts.to_account_metas(None),
        data: args.data(),
    }
}

/// Decodes an Anchor account (discriminator checked) from raw account data.
pub fn decode<T: AccountDeserialize>(data: &[u8]) -> Result<T> {
    let mut slice = data;
    T::try_deserialize(&mut slice)
}

/// Derived addresses of both programs (`docs/protocol/accounts.md`, "PDA
/// seeds"). Mirrors `packages/clients/src/pdas.ts`.
pub mod pda {
    use super::{trayse_markets, trayse_resolution};
    use anchor_lang::prelude::Pubkey;

    /// The upgradeable loader (`BPFLoaderUpgradeab1e11111111111111111111111`).
    pub const BPF_LOADER_UPGRADEABLE: Pubkey =
        Pubkey::from_str_const("BPFLoaderUpgradeab1e11111111111111111111111");
    const TEMPLATE_ID_LEN: usize = 48;
    const TEMPLATE_ID_SEED_SPLIT: usize = 32;

    fn find(seeds: &[&[u8]], program: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(seeds, program).0
    }

    pub fn program_data(program: &Pubkey) -> Pubkey {
        find(&[program.as_ref()], &BPF_LOADER_UPGRADEABLE)
    }
    pub fn event_authority(program: &Pubkey) -> Pubkey {
        find(&[b"__event_authority"], program)
    }

    // Resolution program.
    pub fn resolution_config() -> Pubkey {
        find(&[b"config"], &trayse_resolution::ID)
    }
    pub fn bond_vault() -> Pubkey {
        find(&[b"bond_vault"], &trayse_resolution::ID)
    }
    pub fn resolver(authority: &Pubkey) -> Pubkey {
        find(&[b"resolver", authority.as_ref()], &trayse_resolution::ID)
    }
    pub fn template(id: &[u8; TEMPLATE_ID_LEN], version: u16) -> Pubkey {
        find(
            &[
                b"template",
                &id[..TEMPLATE_ID_SEED_SPLIT],
                &id[TEMPLATE_ID_SEED_SPLIT..],
                &version.to_le_bytes(),
            ],
            &trayse_resolution::ID,
        )
    }
    pub fn integrator(authority: &Pubkey) -> Pubkey {
        find(&[b"integrator", authority.as_ref()], &trayse_resolution::ID)
    }
    pub fn resolution(integrator: &Pubkey, market_ref: &[u8; 32]) -> Pubkey {
        find(
            &[b"resolution", integrator.as_ref(), market_ref],
            &trayse_resolution::ID,
        )
    }

    // Markets program.
    pub fn app_config() -> Pubkey {
        find(&[b"app_config"], &trayse_markets::ID)
    }
    pub fn creator(wallet: &Pubkey) -> Pubkey {
        find(&[b"creator", wallet.as_ref()], &trayse_markets::ID)
    }
    pub fn market(creator_wallet: &Pubkey, number: u64) -> Pubkey {
        find(
            &[b"market", creator_wallet.as_ref(), &number.to_le_bytes()],
            &trayse_markets::ID,
        )
    }
    pub fn market_access(market: &Pubkey, wallet: &Pubkey) -> Pubkey {
        find(
            &[b"market_access", market.as_ref(), wallet.as_ref()],
            &trayse_markets::ID,
        )
    }
    pub fn position(market: &Pubkey, wallet: &Pubkey) -> Pubkey {
        find(
            &[b"position", market.as_ref(), wallet.as_ref()],
            &trayse_markets::ID,
        )
    }
    pub fn vault(market: &Pubkey) -> Pubkey {
        find(&[b"vault", market.as_ref()], &trayse_markets::ID)
    }
    pub fn integrator_authority() -> Pubkey {
        find(&[b"integrator_authority"], &trayse_markets::ID)
    }
    /// The Markets program's integrator record in the Resolution program.
    pub fn app_integrator() -> Pubkey {
        integrator(&integrator_authority())
    }
    /// The Resolution record a Markets market registers (`market_ref` is the
    /// market address).
    pub fn market_resolution(market: &Pubkey) -> Pubkey {
        resolution(&app_integrator(), &market.to_bytes())
    }
}
