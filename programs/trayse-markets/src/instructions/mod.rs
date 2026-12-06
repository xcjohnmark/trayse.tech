//! Instruction account structs and argument types. Handlers live in
//! `lib.rs`; in Phase 1.5 each one returns `NotImplemented`.
//!
//! The `*_cpi` methods on `RegisterIntegrator`, `CreateMarket` and
//! `CancelMarket` are the Resolution program calls, wired through
//! `declare_program!(trayse_resolution)`. They compile against the committed
//! IDL now; handlers call them from Stage 2.

pub mod admin;
pub mod channels;
pub mod creators;
pub mod markets;
pub mod settlement;
pub mod trading;

pub use admin::*;
pub use channels::*;
pub use creators::*;
pub use markets::*;
pub use settlement::*;
pub use trading::*;
