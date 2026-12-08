//! Trayse resolver worker (phase 3.4, spec §13.3, §13.4, §14.3–14.5,
//! Flow 13).
//!
//! - [`providers`]: football-data.org (primary) and API-Football
//!   (secondary) adapters producing provider-neutral [`report::MatchReport`]s.
//! - [`matching`]: the same fixture at both providers.
//! - [`modules`]: one resolver module per template version.
//! - [`job`]: the resolution procedure for one registration.
//!
//! Off-chain only. Nothing here can move market funds: the only on-chain
//! action the worker ever requests is one `post_outcome`.

pub mod admission;
pub mod arweave;
pub mod chain;
pub mod config;
pub mod db;
pub mod evidence;
pub mod job;
pub mod matching;
pub mod modules;
pub mod providers;
pub mod report;
pub mod signer;
pub mod worker;
