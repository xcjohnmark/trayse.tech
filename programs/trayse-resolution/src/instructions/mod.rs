//! Instruction account structs, argument types and handlers. `lib.rs`
//! dispatches to the `*_handler` functions here; instructions of later
//! phases still return `NotImplemented` there.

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
