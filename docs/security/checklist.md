# Security checklist review

The program-side and client-side checklist from the official Solana skill (`.claude/skills/solana-dev/references/security.md`), item by item, for `programs/trayse-resolution`, `programs/trayse-markets` and the web app. Reviewed on 8 Dec 2026 by reading the code (no fuzzing, no audit). **Pass** means the item is handled and the evidence is named; **Open** means it is not done.

## Program side

| Item | Status | Evidence |
|---|---|---|
| Account owners match the expected program | Pass | Typed `Account<'info, T>` everywhere state is read (Anchor checks owner and discriminator). `settle_market` reads the record as `Account<'info, ResolutionRecord>` with `has_one = resolution` and `state == Final`. The 17 `UncheckedAccount`s are CPI pass-throughs pinned by `seeds::program`, `address = config.…` or validated by the Resolution program, plus `price_update`, whose owner (a Pyth receiver), discriminator, verification level, feed id and publish times are checked in `pyth.rs`. |
| Signer requirements | Pass | Every role is a `Signer` checked with `has_one` or `address = config.…` (see [authorities.md](authorities.md)). `settle_bond`, `finalize`, `expire` and `resolve_with_pyth` are deliberately permissionless. |
| Writable and read-only | Pass | Anchor `mut` is explicit on each account that changes. |
| PDAs with canonical bumps | Pass | Created with `init` (canonical bump), then re-derived with the stored `bump = x.bump`. |
| Mint and token-account relationships | Pass | e.g. `buy`: `trader_token_account.mint == config.collateral_mint` and `.owner == trader`; `claim_fees`: `collateral_mint` is `vault.mint` and the destination's mint and owner are checked. |
| Initialisation status, reinitialisation | Pass | `init` for single-creation accounts. The four `init_if_needed` accounts (position, creator, channel member, market access) set identity fields only when `layout_version == 0` (`trading.rs:273`, `creators.rs:77`, `channels.rs:168`, `markets.rs:624`). |
| Duplicate mutable accounts | Pass | Vaults are program PDAs owned by the market PDA; user token accounts must be owned by the signer, so the two cannot be the same account. |
| Sysvars | Pass | The clock is read with `Clock::get()`, not passed in. |
| Pre-funded PDA (lamport griefing) | Pass | Anchor's `init` handles accounts that already hold lamports. |
| No arbitrary CPI | Pass | CPIs go to the classic Token program (`Program<'info, Token>`) and the Resolution program (`Program<'info, TrayseResolution>`, `CpiContext::new_with_signer(resolution::ID, …)`). |
| No extra privileges to callees; correct signer seeds | Pass | The Markets program signs only as its data-less integrator-authority PDA (`seeds = [INTEGRATOR_AUTHORITY_SEED]`) and its market PDAs for vault payouts. |
| Checked maths | Pass | `overflow-checks = true` in the release profile (`Cargo.toml`); fee and payout maths use `checked_*` (28 calls) returning `MathOverflow`. The only `unwrap` is in a `#[cfg(test)]` module. The exponent casts in `pyth.rs` are bounded by Pyth exponents; an overflow aborts the transaction instead of wrapping. |
| Re-validate state after CPIs | Pass | `create_market` stores only the record's address after `register_resolution`; nothing reads CPI-modified data afterwards. |
| Closing accounts | Pass (none closed) | No `close =` anywhere: positions, records and disputes stay as the public history. |
| Upgrades and ownership transfers | **Open** | Both programs' upgrade authority is one deployer key on devnet. Squads multisig before mainnet (phase 7.2.3). |

## Token-2022

Not applicable: both programs accept only the classic Token program (`Program<'info, Token>`, 14 uses; no `TokenInterface` or `InterfaceAccount`). A Token-2022 mint is refused, so transfer fees, permanent delegates and closable mints cannot reach a vault.

## Client side (web app)

| Item | Status | Evidence |
|---|---|---|
| Cluster awareness | Pass | `NEXT_PUBLIC_SOLANA_CLUSTER` defaults to devnet; no mainnet endpoint in the code (`src/lib/config.ts`). |
| Simulate; validate simulation before signing | Partly | The RPC runs preflight simulation on send, and failures are explained as "Nothing moved". The app does not simulate before the wallet prompt; wallets show their own simulation. |
| Blockhash expiry | Partly | An expiry is reported ("The network took too long. Try again."); there is no automatic retry. |
| Signature received is not final | Pass | `@solana/kit-plugin-rpc` sends with `sendAndConfirmTransaction` at `confirmed` commitment; the status reaches "Confirmed" only then, with an Explorer link (`TxStatus`). |
| Token program variant | Pass | The app uses the classic Token program, matching the programs. |
| Clear error messages | Pass | `explainError` (`src/lib/chain.ts`) maps rejections, balance, expiry, simulation and program errors to plain text next to the action. |

## Automated scan

`program_autofixer` (Solana MCP) over all 24 program source files (the two `instructions/mod.rs` files hold only module lines): no issue at any severity, and no file needed a second pass. The tool is a pattern linter (unchecked arithmetic, raw accounts without `/// CHECK`); in a control run it flagged a deliberately unsafe snippet's arithmetic but rated a missing signer only as low, so a clean result is not an audit.

Two minor points found while reading, neither exploitable by a third party:

- `initialize` checks only the treasury's mint; `set_config` also refuses a treasury equal to the bond vault (`trayse-resolution/src/instructions/admin.rs:220`). A one-time misconfiguration by the deployer would leave forfeited bonds in the vault until governance corrects it. On devnet the treasury is a separate token account.
- `settle_bond` always requires a token account of the disputer's for the bond mint (`disputes.rs:171`), even when the bond goes to the treasury. If the disputer has none, anyone can create one; only the timing is affected.
