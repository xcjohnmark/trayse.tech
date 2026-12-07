//! The LiteSVM environment: programs, keys, clock, token accounts,
//! transactions and error assertions.

use std::path::Path;

use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::bpf_loader_upgradeable;
use anchor_lang::solana_program::clock::Clock;
use anchor_lang::solana_program::instruction::error::InstructionError;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{AccountDeserialize, AccountSerialize};
use litesvm::types::{FailedTransactionMetadata, TransactionMetadata};
use litesvm::LiteSVM;
use solana_account::Account;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;
use solana_transaction_error::TransactionError;

use crate::pda;

/// Start of the harness clock: 2027-01-15T08:00:00Z. Fixed so every run is
/// reproducible.
pub const GENESIS_UNIX: i64 = 1_800_000_000;

/// USDC-like collateral: classic SPL Token, 6 decimals (D28).
pub const USDC_DECIMALS: u8 = 6;
/// One whole USDC in base units.
pub const USDC: u64 = 1_000_000;

/// Lamports given to every funded keypair.
pub const FUNDED_LAMPORTS: u64 = 1_000 * 1_000_000_000;

/// SPL Token program (classic).
pub const TOKEN_PROGRAM_ID: Pubkey =
    anchor_lang::pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

/// Classic SPL Token account and mint sizes.
pub const TOKEN_ACCOUNT_LEN: usize = 165;
pub const MINT_LEN: usize = 82;

/// Result of one transaction.
pub type TxResult = Result<TransactionMetadata, TxFailure>;

/// A failed transaction: the runtime error and the logs.
#[derive(Debug, Clone)]
pub struct TxFailure(pub Box<FailedTransactionMetadata>);

impl TxFailure {
    /// `(instruction index, custom code)` if an instruction failed with a
    /// custom program error.
    pub fn custom(&self) -> Option<(u8, u32)> {
        match &self.0.err {
            TransactionError::InstructionError(i, InstructionError::Custom(c)) => Some((*i, *c)),
            _ => None,
        }
    }

    /// The runtime error.
    pub fn error(&self) -> &TransactionError {
        &self.0.err
    }

    /// The program logs, for failure messages.
    pub fn logs(&self) -> String {
        self.0.meta.logs.join("\n")
    }
}

/// Custom error code of a Resolution program error (`6000 + index`).
pub fn resolution_code(e: trayse_resolution::ResolutionError) -> u32 {
    anchor_lang::error::ERROR_CODE_OFFSET + e as u32
}

/// Custom error code of a Markets program error (`6000 + index`).
pub fn markets_code(e: trayse_markets::MarketsError) -> u32 {
    anchor_lang::error::ERROR_CODE_OFFSET + e as u32
}

/// Code of an Anchor framework error (constraint and account errors).
pub fn anchor_code(e: anchor_lang::error::ErrorCode) -> u32 {
    e as u32
}

/// Both programs number their custom errors from 6000, so a code alone
/// cannot tell a Markets error from a Resolution error raised inside a CPI.
/// Program errors are therefore matched on the code **and** Anchor's log line
/// `Error Code: <Name>. Error Number: <code>.`, which names the error.
fn expect_named(r: TxResult, code: u32, name: &str, what: &str) {
    let needle = format!("Error Code: {name}. Error Number: {code}.");
    match r {
        Ok(_) => panic!("{what}: expected custom error {code}, but the transaction succeeded"),
        Err(f) => match f.custom() {
            Some((_, c)) if c == code && f.0.meta.logs.iter().any(|l| l.contains(&needle)) => {}
            _ => panic!(
                "{what}: expected custom error {code} logged as `{needle}`, got {:?}\nlogs:\n{}",
                f.error(),
                f.logs()
            ),
        },
    }
}

/// An expected failure, typed by its source so that program errors are
/// matched by name as well as number (see [`expect_named`]).
#[derive(Clone, Copy, Debug)]
pub enum Expected {
    Res(trayse_resolution::ResolutionError),
    Mkt(trayse_markets::MarketsError),
    Anchor(anchor_lang::error::ErrorCode),
}

impl Expected {
    /// Asserts that `r` failed with this error.
    pub fn assert(self, r: TxResult, what: &str) {
        match self {
            Expected::Res(e) => r.expect_res(e, what),
            Expected::Mkt(e) => r.expect_mkt(e, what),
            Expected::Anchor(e) => r.expect_anchor(e, what),
        }
    }
}

/// Assertions on a [`TxResult`]. Each failure message includes the logs.
pub trait TxAssert {
    /// The transaction failed with exactly `code` at any instruction.
    fn expect_code(self, code: u32, what: &str);
    /// The transaction failed with exactly `code` at instruction `index`.
    fn expect_code_at(self, index: u8, code: u32, what: &str);
    /// The transaction failed with a Resolution program error.
    fn expect_res(self, e: trayse_resolution::ResolutionError, what: &str);
    /// The transaction failed with a Markets program error.
    fn expect_mkt(self, e: trayse_markets::MarketsError, what: &str);
    /// The transaction failed with an Anchor framework error.
    fn expect_anchor(self, e: anchor_lang::error::ErrorCode, what: &str);
    /// The transaction failed with exactly this runtime error.
    fn expect_tx_error(self, e: TransactionError, what: &str);
    /// The transaction succeeded.
    fn expect_ok(self, what: &str) -> TransactionMetadata;
}

impl TxAssert for TxResult {
    fn expect_code(self, code: u32, what: &str) {
        match self {
            Ok(_) => panic!("{what}: expected custom error {code}, but the transaction succeeded"),
            Err(f) => match f.custom() {
                Some((_, c)) if c == code => {}
                _ => panic!(
                    "{what}: expected custom error {code}, got {:?}\nlogs:\n{}",
                    f.error(),
                    f.logs()
                ),
            },
        }
    }

    fn expect_code_at(self, index: u8, code: u32, what: &str) {
        match self {
            Ok(_) => panic!("{what}: expected custom error {code} at instruction {index}, but the transaction succeeded"),
            Err(f) => match f.custom() {
                Some((i, c)) if c == code && i == index => {}
                _ => panic!(
                    "{what}: expected custom error {code} at instruction {index}, got {:?}\nlogs:\n{}",
                    f.error(),
                    f.logs()
                ),
            },
        }
    }

    fn expect_res(self, e: trayse_resolution::ResolutionError, what: &str) {
        let label = format!("{what} (ResolutionError::{e:?})");
        expect_named(self, resolution_code(e), &format!("{e:?}"), &label)
    }

    fn expect_mkt(self, e: trayse_markets::MarketsError, what: &str) {
        let label = format!("{what} (MarketsError::{e:?})");
        expect_named(self, markets_code(e), &format!("{e:?}"), &label)
    }

    fn expect_anchor(self, e: anchor_lang::error::ErrorCode, what: &str) {
        let label = format!("{what} (anchor ErrorCode::{e:?})");
        self.expect_code(anchor_code(e), &label)
    }

    fn expect_tx_error(self, e: TransactionError, what: &str) {
        match self {
            Ok(_) => panic!("{what}: expected {e:?}, but the transaction succeeded"),
            Err(f) if *f.error() == e => {}
            Err(f) => panic!(
                "{what}: expected {e:?}, got {:?}\nlogs:\n{}",
                f.error(),
                f.logs()
            ),
        }
    }

    fn expect_ok(self, what: &str) -> TransactionMetadata {
        match self {
            Ok(m) => m,
            Err(f) => panic!(
                "{what}: transaction failed: {:?}\nlogs:\n{}",
                f.error(),
                f.logs()
            ),
        }
    }
}

/// Program binaries, read once per test process.
fn program_bytes(dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.so"));
    std::fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {} ({e}); run `anchor build` before the invariant tests",
            path.display()
        )
    })
}

/// The test environment.
///
/// Keys are fixed roles of §21.7: the upgrade authority of both programs,
/// Resolution governance, the registrar, the arbiter, the Markets admin and
/// the creator-admin. Other wallets come from [`Harness::funded`].
pub struct Harness {
    pub svm: LiteSVM,
    /// Upgrade authority of both programs (multisig in production).
    pub upgrade_authority: Keypair,
    pub governance: Keypair,
    pub registrar: Keypair,
    pub arbiter: Keypair,
    pub admin: Keypair,
    pub creator_admin: Keypair,
    /// Mint authority of the USDC-like collateral.
    pub mint_authority: Keypair,
    /// The USDC-like collateral mint (6 decimals, classic SPL Token).
    pub mint: Pubkey,
    /// Protocol treasury token account (forfeited bonds), owned by governance.
    pub treasury: Pubkey,
    /// Application fee destination token account, owned by the admin.
    pub fee_destination: Pubkey,
}

impl Harness {
    /// Loads both programs from `deploy_dir`, gives their ProgramData
    /// accounts the harness's upgrade authority, creates the collateral mint
    /// and sets the clock to [`GENESIS_UNIX`]. Prefer the [`crate::harness!`]
    /// macro, which passes Cargo's deploy directory.
    pub fn new(deploy_dir: &Path) -> Self {
        let mut svm = LiteSVM::new();
        let resolution = program_bytes(deploy_dir, "trayse_resolution");
        let markets = program_bytes(deploy_dir, "trayse_markets");
        svm.add_program(trayse_resolution::ID, &resolution)
            .expect("load trayse_resolution");
        svm.add_program(trayse_markets::ID, &markets)
            .expect("load trayse_markets");

        let mut h = Harness {
            svm,
            upgrade_authority: Keypair::new(),
            governance: Keypair::new(),
            registrar: Keypair::new(),
            arbiter: Keypair::new(),
            admin: Keypair::new(),
            creator_admin: Keypair::new(),
            mint_authority: Keypair::new(),
            mint: Pubkey::default(),
            treasury: Pubkey::default(),
            fee_destination: Pubkey::default(),
        };
        for kp in [
            &h.upgrade_authority,
            &h.governance,
            &h.registrar,
            &h.arbiter,
            &h.admin,
            &h.creator_admin,
            &h.mint_authority,
        ] {
            let pk = kp.pubkey();
            h.svm.airdrop(&pk, FUNDED_LAMPORTS).expect("airdrop");
        }
        let authority = h.upgrade_authority.pubkey();
        h.set_upgrade_authority(&trayse_resolution::ID, Some(authority));
        h.set_upgrade_authority(&trayse_markets::ID, Some(authority));

        h.mint = Pubkey::new_unique();
        let mint_authority = h.mint_authority.pubkey();
        h.write_mint(h.mint, mint_authority, 0);
        let gov = h.governance.pubkey();
        h.treasury = h.token_account(&gov, 0);
        let admin = h.admin.pubkey();
        h.fee_destination = h.token_account(&admin, 0);
        h.set_time(GENESIS_UNIX);
        h
    }

    // ---------------------------------------------------------------------
    // Programs
    // ---------------------------------------------------------------------

    /// Rewrites a program's ProgramData header so its upgrade authority is
    /// `authority` (LiteSVM's `add_program` writes `None`). Both programs'
    /// `initialize` require `program_data.upgrade_authority_address ==
    /// signer`, so this is the fixture that lets `initialize` pass.
    ///
    /// Layout (bincode of `UpgradeableLoaderState::ProgramData`): u32 tag 3,
    /// u64 slot, `Option<Pubkey>` (1-byte tag + 32 bytes); 45 bytes, then the
    /// ELF. The header size is checked against the loader-v3 interface.
    pub fn set_upgrade_authority(&mut self, program: &Pubkey, authority: Option<Pubkey>) {
        use bpf_loader_upgradeable::UpgradeableLoaderState;
        let address = pda::programdata(program);
        let mut account = self.svm.get_account(&address).expect("programdata exists");
        let slot = match bincode_programdata_slot(&account.data) {
            Some(s) => s,
            None => panic!("not a ProgramData account"),
        };
        // The loader interface's own constant for the header size (45).
        let len = UpgradeableLoaderState::size_of_programdata_metadata();
        assert_eq!(len, 45, "unexpected ProgramData header size");
        let mut bytes = vec![0u8; len];
        // Manual bincode: enum tag (u32 LE) = 3, slot (u64 LE), Option tag, key.
        bytes[0..4].copy_from_slice(&3u32.to_le_bytes());
        bytes[4..12].copy_from_slice(&slot.to_le_bytes());
        if let Some(pk) = authority {
            bytes[12] = 1;
            bytes[13..45].copy_from_slice(pk.as_ref());
        }
        account.data[..len].copy_from_slice(&bytes);
        self.svm
            .set_account(address, account)
            .expect("write programdata");
    }

    // ---------------------------------------------------------------------
    // Keys
    // ---------------------------------------------------------------------

    /// A new keypair with [`FUNDED_LAMPORTS`].
    pub fn funded(&mut self) -> Keypair {
        let kp = Keypair::new();
        self.svm
            .airdrop(&kp.pubkey(), FUNDED_LAMPORTS)
            .expect("airdrop");
        kp
    }

    // ---------------------------------------------------------------------
    // Clock
    // ---------------------------------------------------------------------

    /// Current `Clock::unix_timestamp`.
    pub fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    /// Current slot.
    pub fn slot(&self) -> u64 {
        self.svm.get_sysvar::<Clock>().slot
    }

    /// Sets the clock to `unix` and advances the slot by one (a new block).
    pub fn set_time(&mut self, unix: i64) {
        let mut clock = self.svm.get_sysvar::<Clock>();
        clock.unix_timestamp = unix;
        clock.slot += 1;
        self.svm.set_sysvar::<Clock>(&clock);
    }

    /// Moves the clock forward by `seconds` (new block).
    pub fn warp(&mut self, seconds: i64) {
        let t = self.now() + seconds;
        self.set_time(t);
    }

    // ---------------------------------------------------------------------
    // Raw accounts
    // ---------------------------------------------------------------------

    /// Writes an account with any owner and data (rent-exempt lamports).
    pub fn set_raw(&mut self, address: Pubkey, owner: Pubkey, data: Vec<u8>) {
        let lamports = self
            .svm
            .minimum_balance_for_rent_exemption(data.len())
            .max(1);
        self.svm
            .set_account(
                address,
                Account {
                    lamports,
                    data,
                    owner,
                    executable: false,
                    rent_epoch: 0,
                },
            )
            .expect("set account");
    }

    /// Writes a serialised Anchor account (8-byte discriminator + Borsh),
    /// zero-padded to `space`, owned by `owner`. Used for fixtures written
    /// exactly as a handler would write them, and for adversarial look-alike
    /// accounts (any owner, any address).
    pub fn seed_account<T: AccountSerialize>(
        &mut self,
        address: Pubkey,
        owner: Pubkey,
        value: &T,
        space: usize,
    ) {
        let mut data = Vec::with_capacity(space);
        value.try_serialize(&mut data).expect("serialise account");
        assert!(data.len() <= space, "account larger than its space");
        data.resize(space, 0);
        self.set_raw(address, owner, data);
    }

    /// Reads an Anchor account, if it exists and decodes.
    pub fn fetch<T: AccountDeserialize>(&self, address: &Pubkey) -> Option<T> {
        let account = self.svm.get_account(address)?;
        if account.data.is_empty() {
            return None;
        }
        T::try_deserialize(&mut account.data.as_slice()).ok()
    }

    /// Reads an Anchor account; panics with a message if it is missing.
    pub fn get<T: AccountDeserialize>(&self, address: &Pubkey) -> T {
        self.fetch(address)
            .unwrap_or_else(|| panic!("account {address} missing or not decodable"))
    }

    /// Raw account data, or empty if the account does not exist.
    pub fn data(&self, address: &Pubkey) -> Vec<u8> {
        self.svm
            .get_account(address)
            .map(|a| a.data)
            .unwrap_or_default()
    }

    /// Whether an account exists (non-zero lamports).
    pub fn exists(&self, address: &Pubkey) -> bool {
        self.svm
            .get_account(address)
            .is_some_and(|a| a.lamports > 0)
    }

    /// Owner of an account.
    pub fn owner(&self, address: &Pubkey) -> Option<Pubkey> {
        self.svm.get_account(address).map(|a| a.owner)
    }

    // ---------------------------------------------------------------------
    // SPL Token (classic), written byte-for-byte
    // ---------------------------------------------------------------------

    /// Writes a classic SPL Token mint (82 bytes): COption<Pubkey> mint
    /// authority, u64 supply, u8 decimals, bool initialised, COption<Pubkey>
    /// freeze authority.
    pub fn write_mint(&mut self, address: Pubkey, authority: Pubkey, supply: u64) {
        let mut d = vec![0u8; MINT_LEN];
        d[0..4].copy_from_slice(&1u32.to_le_bytes());
        d[4..36].copy_from_slice(authority.as_ref());
        d[36..44].copy_from_slice(&supply.to_le_bytes());
        d[44] = USDC_DECIMALS;
        d[45] = 1;
        self.set_raw(address, TOKEN_PROGRAM_ID, d);
    }

    /// Writes a classic SPL Token account (165 bytes) of `mint` at `address`.
    pub fn write_token_account(
        &mut self,
        address: Pubkey,
        mint: Pubkey,
        owner: &Pubkey,
        amount: u64,
    ) {
        let mut d = vec![0u8; TOKEN_ACCOUNT_LEN];
        d[0..32].copy_from_slice(mint.as_ref());
        d[32..64].copy_from_slice(owner.as_ref());
        d[64..72].copy_from_slice(&amount.to_le_bytes());
        // delegate: COption None (72..108); state Initialized at 108.
        d[108] = 1;
        // is_native None (109..121), delegated_amount 0 (121..129),
        // close_authority None (129..165).
        self.set_raw(address, TOKEN_PROGRAM_ID, d);
        // Keep the mint supply consistent with balances minted here.
        if let Some(mut m) = self.svm.get_account(&mint) {
            if m.data.len() == MINT_LEN {
                let supply = u64::from_le_bytes(m.data[36..44].try_into().unwrap());
                m.data[36..44].copy_from_slice(&supply.saturating_add(amount).to_le_bytes());
                self.svm.set_account(mint, m).expect("update mint supply");
            }
        }
    }

    /// A new token account of the collateral mint owned by `owner`, holding
    /// `amount` base units.
    pub fn token_account(&mut self, owner: &Pubkey, amount: u64) -> Pubkey {
        let address = Pubkey::new_unique();
        let mint = self.mint;
        self.write_token_account(address, mint, owner, amount);
        address
    }

    /// Token amount of a classic SPL Token account (0 if absent).
    pub fn balance(&self, token_account: &Pubkey) -> u64 {
        let d = self.data(token_account);
        if d.len() < 72 {
            return 0;
        }
        u64::from_le_bytes(d[64..72].try_into().unwrap())
    }

    // ---------------------------------------------------------------------
    // Transactions
    // ---------------------------------------------------------------------

    /// Signs and sends `ixs`; the first signer pays the fee. A fresh
    /// blockhash is used for every transaction, so two identical
    /// instructions sent one after the other are distinct transactions.
    pub fn send(&mut self, ixs: &[Instruction], signers: &[&Keypair]) -> TxResult {
        self.svm.expire_blockhash();
        let tx = self.build_tx(ixs, signers);
        self.send_tx(tx)
    }

    /// Builds a signed transaction with the current blockhash.
    pub fn build_tx(&self, ixs: &[Instruction], signers: &[&Keypair]) -> Transaction {
        assert!(!signers.is_empty(), "a transaction needs a fee payer");
        let mut unique: Vec<&Keypair> = Vec::new();
        for s in signers {
            if !unique.iter().any(|u| u.pubkey() == s.pubkey()) {
                unique.push(s);
            }
        }
        let payer = unique[0].pubkey();
        Transaction::new_signed_with_payer(ixs, Some(&payer), &unique, self.svm.latest_blockhash())
    }

    /// Sends an already signed transaction.
    pub fn send_tx(&mut self, tx: Transaction) -> TxResult {
        self.svm
            .send_transaction(tx)
            .map_err(|f| TxFailure(Box::new(f)))
    }
}

/// Reads the slot from a ProgramData header (bincode: u32 tag 3, u64 slot).
fn bincode_programdata_slot(data: &[u8]) -> Option<u64> {
    if data.len() < 45 || data[0..4] != 3u32.to_le_bytes() {
        return None;
    }
    Some(u64::from_le_bytes(data[4..12].try_into().ok()?))
}
