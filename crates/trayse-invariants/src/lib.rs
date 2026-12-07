//! Trayse invariant test suite: a LiteSVM harness for both programs.
//!
//! Phase 1.6 of `phaseplan.md`. Every invariant of `product-detail.md` §27
//! (INV-1 to INV-17) is written as tests in `tests/inv_*.rs`; this library is
//! the shared harness they use. The coverage matrix is
//! `docs/testing/invariants.md`.
//!
//! * [`harness`]: the LiteSVM environment. Both programs are loaded from
//!   `target/deploy/*.so` at their declared IDs (build them first with
//!   `anchor build`), with ProgramData accounts whose upgrade authority is the
//!   harness's key, so `initialize` of either program can pass. Transactions
//!   return [`harness::TxResult`] so tests assert **specific** error codes.
//! * [`pda`]: every derived address of both programs.
//! * [`ix`]: instruction builders from Anchor's generated `instruction::*`
//!   and `accounts::*` types of the program crates.
//! * [`fixtures`]: the real templates (from `templates/`), configuration
//!   values, and `seed_*` helpers that write a serialised Anchor account
//!   (discriminator + Borsh) with any owner, for fixtures and adversarial
//!   look-alike accounts.
//! * [`flows`]: the real instruction paths (initialise, register, create,
//!   fund, trade, resolve, settle, claim).
//! * [`pyth`]: a mock Pyth `PriceUpdateV2` account.
//! * [`sim`]: a deterministic RNG, an off-chain model of the Markets handler
//!   contract built on `trayse-lmsr`, and certified cost bounds for INV-1 and
//!   INV-11.
//! * [`trading`]: sends real `buy`/`sell` instructions and checks the
//!   program state against the [`sim`] model after each one.
//! * [`matrix`]: for INV-8 and INV-9, every privileged instruction built
//!   with one key, each with the exact error it must return.
//! * [`idl`]: scans of the committed IDLs for interface-level properties.
//!
//! **Status (Phase 2.1).** The Resolution program's core handlers are
//! implemented; its remaining handlers and every Markets handler return
//! `NotImplemented`. Tests that need one of those are `#[ignore]`d with the
//! phase that implements it; tests that an account constraint or an
//! implemented handler decides run now.

pub mod fixtures;
pub mod flows;
pub mod harness;
pub mod idl;
pub mod ix;
pub mod matrix;
pub mod pda;
pub mod pyth;
pub mod sim;
pub mod trading;

pub use harness::{anchor_code, markets_code, resolution_code, Harness, TxFailure, TxResult};

pub use trayse_markets as markets;
pub use trayse_resolution as resolution;

/// Creates a [`Harness`] with both programs loaded from the deploy directory
/// Cargo uses for this build (`$CARGO_TARGET_TMPDIR/../deploy`, the same path
/// `programs/*/tests/test_deploy.rs` uses). Call it from an integration test:
/// `CARGO_TARGET_TMPDIR` is only set for those.
#[macro_export]
macro_rules! harness {
    () => {
        $crate::Harness::new(::std::path::Path::new(concat!(
            env!("CARGO_TARGET_TMPDIR"),
            "/../deploy"
        )))
    };
}
