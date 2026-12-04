//! Trayse Markets program: the application's trading layer.
//!
//! Creator status, channels, private-market approvals, markets bound to a
//! protocol registration, the LMSR AMM, per-market USDC vaults, positions,
//! settlement, redemption and refunds. See product-detail.md sections 16
//! and 21.3-21.6.
//!
//! Phase 0 scaffold: no instructions yet. Interfaces arrive in Phase 1.

use anchor_lang::prelude::*;

declare_id!("i9peEgj1KkjXARB9y7uZLuFpg8sgvyqrJcm1kTCupUc");

#[program]
pub mod trayse_markets {}
