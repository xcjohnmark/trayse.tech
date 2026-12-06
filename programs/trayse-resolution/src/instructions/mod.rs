//! Instruction account structs and argument types. Handlers live in
//! `lib.rs`; in Phase 1.4 each one returns `NotImplemented`.

pub mod admin;
pub mod disputes;
pub mod lifecycle;
pub mod outcomes;
pub mod registration;
pub mod templates;

pub use admin::*;
pub use disputes::*;
pub use lifecycle::*;
pub use outcomes::*;
pub use registration::*;
pub use templates::*;
