//! Trayse Resolution program: the protocol.
//!
//! Template registry, market registrations bound to a template version,
//! outcome submission by an independent resolver, disputes, finalisation
//! and expiry. See product-detail.md sections 11-13 and 21.1-21.2.
//!
//! Phase 0 scaffold: no instructions yet. Interfaces arrive in Phase 1.

use anchor_lang::prelude::*;

declare_id!("8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC");

#[program]
pub mod trayse_resolution {}
