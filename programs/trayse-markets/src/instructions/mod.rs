//! Instruction account structs, argument types and handlers (`*_handler`,
//! dispatched from `lib.rs`). Channel and private-market approval handlers
//! are not written yet (Phase 4.3); their `lib.rs` entries return
//! `NotImplemented`.
//!
//! The `*_cpi` methods on `RegisterIntegrator`, `CreateMarket` and
//! `CancelMarket` are the Resolution program calls, wired through
//! `declare_program!(trayse_resolution)`.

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
