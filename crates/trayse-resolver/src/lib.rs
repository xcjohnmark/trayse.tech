//! Trayse resolver worker (phase 3.4, spec §13.3, §13.4, §14.3–14.5,
//! Flow 13).
//!
//! - [`providers`]: football-data.org (primary) and API-Football
//!   (secondary) adapters producing provider-neutral [`report::MatchReport`]s.
//! - [`matching`]: the same fixture at both providers.
//!
//! Off-chain only. Nothing here can move market funds: the only on-chain
//! action the worker ever requests is one `post_outcome`.

pub mod admission;
pub mod config;
pub mod matching;
pub mod modules;
pub mod providers;
pub mod report;
