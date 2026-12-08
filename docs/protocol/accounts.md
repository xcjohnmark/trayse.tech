# Resolution program: accounts, seeds and interface

Phase 1.4 of `phaseplan.md`. Spec: `product-detail.md` §11, §13, §21.1, §21.2,
§21.6, §21.7. Program: `programs/trayse-resolution`. IDL:
`idls/trayse_resolution.json` (the folder Anchor's `declare_program!` reads).

Everything here implements a spec section marked **[Proposed]** (§21). Where
the spec leaves a detail open (sizes, maximum lengths, field types, the
registrar approval mechanism, bond settlement), the choice below is
**[Proposed]** by engineering and is not an agreed decision.

Status (Phase 3.2, 8 Dec 2026): every handler is implemented (see "Phase
2.1 implementation", "Phase 2.2 implementation" and "Phase 3.1
implementation" below; `set_template_status` came in 3.2). `NotImplemented`
(error 6049) is no longer returned but stays in the enum so later codes keep
their numbers (Phase 2.1 appended `OnChainVerifiedTemplate` as 6047, Phase
2.2 `PriceUpdateOutsideWindow` as 6048, and Phase 3.1 `RulingPeriodElapsed`
6050 and `ReviewAlreadyOpen` 6051). Account constraints (signers, seeds,
`has_one`, owners, `init`) are enforced by Anchor before the handler runs.

## Layout rules [Proposed]

- **Fixed size only.** No `Vec` or `String` on-chain. Text fields are ASCII,
  zero-padded on the right.
- **Unit-only enums** (one byte each). Borsh writes only the active variant of a
  data-carrying enum, which would shift every later field; with unit enums
  every field sits at a fixed offset, so integrators without Anchor can read
  records directly (§23.5).
- **Every account starts with `layout_version` (u8, currently 1) and `bump`.**
- **Hashes are 32-byte SHA-256 digests computed off-chain** with
  `crates/trayse-commit`: template specification hash, evidence hashes, the
  salted parameter commitment, ruling reasons. The program stores them and
  never recomputes them.
- **Times** are `i64` Unix seconds from the `Clock` sysvar. 0 means "not set".
- Sizes include the 8-byte Anchor discriminator and are asserted in
  `programs/trayse-resolution/tests/account_sizes.rs`. Rent is the
  rent-exempt minimum at the current rate, `(128 + size) × 6,960` lamports.

## Fixed lengths and limits [Proposed]

| Constant | Value | Reason |
|---|---|---|
| `TEMPLATE_ID_LEN` | 48 bytes | Ids like `football.match_result.ft` (24) or `football.total_goals_over_under.ft` (34) fit with room. Version is a separate `u16`. |
| `CATEGORY_LEN` | 32 bytes | `sports/football`, `crypto/price` |
| `MARKET_TYPE_LEN` | 32 bytes | `price_threshold_at_time` (23) |
| `SPEC_URI_LEN` | 128 bytes | An `ipfs://` CID or `https://` path. Storage location is open (O11). |
| `MARKET_REF_LEN` | 32 bytes | Markets program uses its `Market` address |
| `MIN_OUTCOMES` / `MAX_OUTCOMES` | 2 / 8 | §21.8 starting assumption |
| `MAX_TEMPLATE_FEEDS` | 8 | Bounded by the `register_template` transaction size (1,232 bytes) |

Void reason codes (`u16`): 0 = none; `1..=template.void_reason_count` = the
template's own reasons in the order its specification lists them; from
`0xFF00` reserved for the protocol: `0xFF01` expired (no outcome by the
deadline), `0xFF02` ruling timeout (R20), `0xFF03` arbiter void for an
unmapped case (§12.10 completeness rule).

## PDA seeds

Seed constants are `pub const` in `programs/trayse-resolution/src/constants.rs`
and exported to the IDL, so clients reuse them. No seed component exceeds
32 bytes.

| Account | Seeds |
|---|---|
| `ProtocolConfig` | `["config"]` |
| `Resolver` | `["resolver", resolver_authority]` |
| `Template` | `["template", template_id[0..32], template_id[32..48], template_version as u16 LE]` |
| `Integrator` | `["integrator", integrator_authority]` |
| `Resolution` | `["resolution", integrator, market_ref]`, where `integrator` is the **Integrator PDA**, not its authority |
| `Dispute` | `["dispute", resolution, disputer]` |
| Bond vault | `["bond_vault"]` |
| Event authority (Anchor `event-cpi`) | `["__event_authority"]` |

The template identifier is split over two seeds because one seed is limited
to 32 bytes.

The IDL describes every PDA except `Template`: Anchor's IDL generator does not
record slice seeds (`template_id[0..32]`), so clients derive the template
address from this table. The event authority address is fixed per program.

## Accounts

### ProtocolConfig: 196 bytes, rent 0.00225504 SOL

Seeds `["config"]`. One per program.

| Field | Type | Notes |
|---|---|---|
| `layout_version`, `bump`, `bond_vault_bump` | u8 ×3 | |
| `governance` | Pubkey | Multisig (§21.7) |
| `registrar` | Pubkey | Online key in the protocol API; co-signs approvals |
| `arbiter` | Pubkey | Multisig |
| `bond_mint` | Pubkey | USDC (D28). Fixed at `initialize`: the vault is bound to it |
| `treasury` | Pubkey | Token account of `bond_mint` receiving forfeited bonds |
| `default_dispute_window` | i64 | Seconds; used when a template sets 0 |
| `max_ruling_period` | i64 | Seconds (R20) |
| `dispute_bond_amount` | u64 | Base units (O4, value not set) |
| `integrator_registration_open` | bool | R23 decision gate |

Written by: `initialize` (program upgrade authority, once), `set_config`
(governance).

### Resolver: 59 bytes, rent 0.00130152 SOL

Seeds `["resolver", authority]`.

| Field | Type |
|---|---|
| `layout_version`, `bump` | u8 ×2 |
| `authority` | Pubkey |
| `status` | `ResolverStatus` (Active, Removed) |
| `added_at`, `removed_at` | i64 ×2 |

Written by: governance (`add_resolver`, `remove_resolver`). **[Proposed]** A
removed key is never re-activated (its record exists, so `init` fails); key
rotation uses a new key.

### Template: 573 bytes, rent 0.00487896 SOL

Seeds `["template", id[0..32], id[32..48], version LE]`. One per version.

| Field | Type | Notes |
|---|---|---|
| `layout_version`, `bump` | u8 ×2 | |
| `template_id` | [u8; 48] | |
| `template_version` | u16 | ≥ 1 |
| `category`, `market_type` | [u8; 32] ×2 | |
| `min_outcomes`, `max_outcomes` | u8 ×2 | "Outcome count or bounds" (§21.1) |
| `spec_hash` | [u8; 32] | SHA-256 of the RFC 8785 canonical specification |
| `spec_uri` | [u8; 128] | Specification location |
| `resolver_mode` | `ResolverMode` | OnChainVerified, AutomaticWithEscalation, Manual (§13.2) |
| `registration_mode` | `RegistrationMode` | Approval, Permissionless (R22) |
| `tier` | `Tier` | 0–3 (§12.10). R34 not approved; informational only |
| `status` | `TemplateStatus` | Active, Deprecated |
| `dispute_window` | i64 | Seconds; copied from config if registered as 0 |
| `void_reason_count` | u8 | Valid template void codes are `1..=count` |
| `price_rule` | `PriceRule` | None, AtOrAbove, Below (on-chain-verified price templates) |
| `feed_count` | u8 | Used entries of the allowlist |
| `feed_allowlist` | [[u8; 32]; 8] | Pyth feed ids a registration may name (§12.4, §12.10) |
| `registered_at`, `status_changed_at` | i64 ×2 | |

Written by: governance (`register_template`, `set_template_status`). A version
is immutable except `status` (§12.6). Draft and In review are off-chain
(R24); Retired is derived off-chain once every market on the version is final.

### Integrator: 51 bytes, rent 0.00124584 SOL

Seeds `["integrator", authority]`.

| Field | Type |
|---|---|
| `layout_version`, `bump` | u8 ×2 |
| `authority` | Pubkey (for the Markets program: its PDA) |
| `status` | `IntegratorStatus` (Active, Suspended) |
| `registered_at` | i64 |

Written by: `register_integrator` (the authority; governance co-signs while
registration is closed). No instruction suspends an integrator yet; the
variant exists so the layout does not change if one is added.

### Resolution: 441 bytes, rent 0.00396024 SOL

Seeds `["resolution", integrator PDA, market_ref]`. One per market; never
deleted (§11.6). Byte offsets include the discriminator, for integrators
reading the account without Anchor (§23.5).

| Offset | Field | Type | Set by |
|---|---|---|---|
| 8 | `layout_version`, `bump` | u8 ×2 | register |
| 10 | `integrator` | Pubkey (Integrator PDA) | register |
| 42 | `market_ref` | [u8; 32] | register |
| 74 | `template` | Pubkey (Template PDA) | register |
| 106 | `template_id` | [u8; 48] | register |
| 154 | `template_version` | u16 | register |
| 156 | `parameter_commitment` | [u8; 32] | register |
| 188 | `declared_creator` | Pubkey | register |
| 220 | `outcome_count` | u8 | register |
| 221 | `trading_cutoff` | i64 | register |
| 229 | `earliest_resolution` | i64 | register |
| 237 | `resolve_deadline` | i64 | register |
| 245 | `restricted` | bool | register |
| 246 | `price` (`feed_id` [u8; 32], `strike_price` i64, `strike_expo` i32) | 44 bytes | register |
| 290 | `registered_at` | i64 | register |
| 298 | `state` | `ResolutionState` (Registered, OutcomePosted, Disputed, Final, Cancelled) | every transition |
| 299 | `posted_outcome`, `posted_void`, `posted_void_reason` | u8, bool, u16 | post_outcome / resolve_with_pyth |
| 303 | `evidence_hash` | [u8; 32] | post_outcome / resolve_with_pyth |
| 335 | `posted_by` | Pubkey (default for resolve_with_pyth) | post_outcome |
| 367 | `posted_at` | i64 | post_outcome |
| 375 | `dispute_deadline` | i64 | post_outcome |
| 383 | `disputed_at` | i64 | dispute / open_review |
| 391 | `dispute_count` | u32 | dispute |
| 395 | `arbiter_review` | bool | open_review |
| 396 | `ruling` | `RulingKind` (None, Confirm, Correct, Void) | rule_dispute |
| 397 | `ruling_reasons_hash` | [u8; 32] | rule_dispute |
| 429 | `outcome` | u8 | finalize / rule_dispute / expire |
| 430 | `void` | bool | finalize / rule_dispute / expire |
| 431 | `void_reason` | u16 | finalize / rule_dispute / expire |
| 433 | `final_at` | i64 | finalize / rule_dispute / expire |

**Integrators settle on `state == Final` (offset 298, value 3) and read
`outcome`/`void`/`void_reason` (429–432).** Expiry is not a stored state:
`expire` writes Final with `void = true` and a reserved reason code (§21.2),
so there is one state to check. The posted result is kept separately from the
final result so a corrected ruling leaves the record of what was posted.

Written by: the integrator authority (`register_resolution`,
`cancel_resolution`), an active resolver (`post_outcome`), anyone
(`resolve_with_pyth`, `dispute` count, `finalize`, `expire`), the arbiter
(`open_review`, `rule_dispute`). The binding fields are never written after
registration.

### Dispute: 131 bytes, rent 0.00180264 SOL

Seeds `["dispute", resolution, disputer]`. One per disputer per record.

| Field | Type |
|---|---|
| `layout_version`, `bump` | u8 ×2 |
| `resolution`, `disputer` | Pubkey ×2 |
| `bond_amount` | u64 (copied from config when filed) |
| `evidence_hash` | [u8; 32] |
| `filed_at` | i64 |
| `state` | `DisputeState` (Open, BondReturned, BondForfeited) |
| `settled_at` | i64 |

Written by: `dispute` (the disputer), `settle_bond` (anyone; destination fixed
by program logic). The ruling and its reasons hash are stored once on the
`Resolution` (one case per record, §13.5), not per dispute.

### Bond vault: 165 bytes (SPL token account), rent 0.00203928 SOL

Seeds `["bond_vault"]`. Classic SPL Token account of `bond_mint`, authority
the `ProtocolConfig` PDA. Created by `initialize`. Tokens leave it only in
`settle_bond`, to the disputer's own token account or to the configured
treasury. No key can withdraw from it.

There is **no `Source` account**: it belongs to R34 (§12.10), which is not
approved.

## Instructions

`event-cpi` is enabled; every instruction's accounts end with
`event_authority` and `program`, and its events are emitted with `emit_cpi!`
so log truncation cannot drop them.

| Instruction | Signer(s) | Key account constraints | Args | Event |
|---|---|---|---|---|
| `initialize` | Program upgrade authority | `program_data.upgrade_authority_address == signer`; config and bond vault `init` | `ConfigParams` | `ProtocolInitialized` |
| `set_config` | Governance | `config.has_one(governance)`; treasury mint = bond mint | `ConfigParams` | `ConfigUpdated` |
| `add_resolver` | Governance, payer | `has_one(governance)`; resolver `init` | `resolver_authority` | `ResolverAdded` |
| `remove_resolver` | Governance | `has_one(governance)`; resolver seeds | — | `ResolverRemoved` |
| `register_template` | Governance, payer | `has_one(governance)`; template `init` (version must not exist) | `RegisterTemplateArgs` | `TemplateRegistered` |
| `set_template_status` | Governance | `has_one(governance)`; template seeds | `TemplateStatus` | `TemplateStatusChanged` |
| `register_integrator` | Integrator authority, payer; governance while closed | integrator `init`; optional governance `address == config.governance` | — | `IntegratorRegistered` |
| `register_resolution` | Integrator authority, payer; registrar for approval templates | integrator seeds + `has_one(authority)` + Active; template seeds from args; optional registrar `address == config.registrar`; resolution `init` | `RegisterResolutionArgs` | `ResolutionRegistered` |
| `cancel_resolution` | Integrator authority | integrator `has_one(authority)`; resolution seeds + `has_one(integrator)` | — | `ResolutionCancelled` |
| `post_outcome` | Resolver | resolver seeds from signer + Active; `resolution.declared_creator != signer`; `has_one(template)` | `PostOutcomeArgs` | `OutcomePosted` |
| `resolve_with_pyth` | None (fee payer only) | template mode OnChainVerified; `has_one(template)`; Pyth account checked in the handler (2.2) | — | `PriceSettled`, `OutcomePosted` |
| `dispute` | Disputer | dispute `init`; disputer token account mint/owner; bond vault seeds | `DisputeArgs` | `Disputed` |
| `open_review` | Arbiter | `config.has_one(arbiter)` | — | `ReviewOpened` |
| `rule_dispute` | Arbiter | `config.has_one(arbiter)`; `has_one(template)` | `RuleDisputeArgs` | `Ruled` |
| `finalize` | None | resolution seeds | — | `Finalized` |
| `expire` | None | resolution seeds | — | `Expired` |
| `settle_bond` *(Proposed addition)* | None | dispute seeds + `has_one(resolution)`; disputer token account owner = `dispute.disputer`; treasury `address == config.treasury` | — | `BondSettled` |

State, time and value checks (template active, timing order, outcome index,
void reason, evidence hash non-zero, dispute window, deadlines) are handler
logic; Phase 2.1 added them for the implemented handlers (below). The
identity checks that §21.6 calls out (resolver set membership, creator ≠
resolver) are account constraints.

### Registrar approval: co-signature (decided, U7, 8 Dec 2026)

§21.2 leaves two options. Chosen: **the registrar co-signs the
`register_resolution` transaction** (optional `registrar: Signer` whose address
must equal `config.registrar`; required when the template's registration
mode is `Approval`).

- The registrar's signature covers the whole transaction message, so it
  binds every argument (template, version, commitment, creator, timing). No
  separate message format, replay protection or expiry field is needed.
- Signer privilege passes through the Markets program's `create_market` CPI
  unchanged.
- No Ed25519 instruction introspection, which has a record of offset and
  instruction-index mistakes.
- Cost: the approval lives only as long as the transaction's blockhash
  (about a minute), so the creator must sign soon after the API approves.
  That is the trade-off §21.2 names. If it proves too short in the UI, a
  durable nonce or a switch to signed approval messages can be revisited
  before mainnet; the account list would gain the instructions sysvar.

### Bond settlement: `settle_bond` [Proposed addition]

§21.2 says `rule_dispute` "returns or forfeits bonds". Any number of
disputers may attach to one case (§13.5), and one transaction cannot carry an
unbounded number of token accounts. So `rule_dispute` records the ruling and
makes the record Final, and `settle_bond` then moves each bond: forfeit to the
treasury on Confirm, return to the disputer on Correct, Void or expiry.
Anyone can call it; the destination is decided by the program, not the
caller.

### Pyth account in `resolve_with_pyth`

*Phase 1.4:* the `PriceUpdateV2` account was an `UncheckedAccount` with a
TODO, and the choice between `pyth-solana-receiver-sdk` and a hand-written
layout was left to Phase 2.2. *Phase 2.2:* hand-written layout; see below.

## Phase 2.1 implementation

Handlers live next to their account structs in
`programs/trayse-resolution/src/instructions/*.rs` (`*_handler`); `lib.rs`
dispatches. Every state change emits its event with `emit_cpi!`. Arithmetic
is checked (`checked_add` for the dispute deadline); no handler unwraps.
No handler moves tokens.

| Instruction | Status | Handler checks (in order), beyond the account constraints |
|---|---|---|
| `initialize` | Implemented | Config params valid (Proposed choice 1); writes config, bumps, bond mint, treasury |
| `set_config` | Implemented | Config params valid; treasury ≠ bond vault (`InvalidTreasury`) |
| `add_resolver` | Implemented | Key ≠ default (`InvalidConfig`) |
| `remove_resolver` | Implemented | Resolver Active (`ResolverNotActive`); sets Removed and `removed_at` |
| `register_template` | Implemented | Template validation (Proposed choice 2); window 0 → config default, copied |
| `set_template_status` | Implemented (3.2) | Governance (`NotGovernance`). Only Active → Deprecated (`InvalidTemplateStatusTransition` otherwise, including reactivation; **[Proposed]**: a corrected template is a new version). Sets `status_changed_at`; the account is never deleted. `register_resolution` refuses a Deprecated version (`TemplateNotActive`); existing records keep resolving, since no lifecycle handler reads the status |
| `register_integrator` | Implemented | R23: if `integrator_registration_open` is false, governance must co-sign (`IntegratorRegistrationClosed`) |
| `register_resolution` | Implemented | Template Active (`TemplateNotActive`); approval template ⇒ registrar co-signed (`RegistrarApprovalRequired`); outcome count within the template's bounds (`InvalidOutcomeCount`); `now < cut-off ≤ earliest < deadline` (`InvalidTiming`); commitment ≠ 0 (`ZeroHash`); declared creator ≠ default (`InvalidDeclaredCreator`); price template ⇒ feed on the allowlist (`FeedNotAllowlisted`), otherwise price params all zero (`UnexpectedPriceParams`) |
| `cancel_resolution` | Implemented (needed by 2.3.5 `cancel_market`) | State Registered (`InvalidState`); `now < trading_cutoff` (`TradingCutoffPassed`) |
| `post_outcome` | Implemented | State Registered (`InvalidState`); args template id and version = record's (`TemplateMismatch`); template not OnChainVerified (`OnChainVerifiedTemplate`); `now ≥ earliest_resolution` (`TooEarlyToResolve`); `now ≤ resolve_deadline` (`ResolveDeadlinePassed`); outcome index < outcome count (`InvalidOutcomeIndex`) or void reason in `1..=void_reason_count` (`VoidReasonNotAllowed`); evidence hash ≠ 0 (`ZeroHash`). Sets `dispute_deadline = now + template.dispute_window` |
| `resolve_with_pyth` | Implemented (2.2) | See "Phase 2.2 implementation" below |
| `dispute`, `open_review`, `rule_dispute`, `settle_bond` | Implemented (3.1) | See "Phase 3.1 implementation" below |
| `finalize` | Implemented | State OutcomePosted (`InvalidState`); `now > dispute_deadline` (`DisputeWindowOpen`); copies the posted result to the final fields |
| `expire` | Implemented (Disputed branch in 3.1) | Registered: `now > resolve_deadline` (`ResolveDeadlineNotPassed`) → Final, void, `VOID_REASON_EXPIRED`. Disputed: `now > dispute_deadline + max_ruling_period` (`RulingPeriodNotElapsed`) → Final, void, `VOID_REASON_RULING_TIMEOUT`, ruling stays `None`. Any other state: `InvalidState` |

Compute units (LiteSVM 0.15, measured in
`crates/trayse-invariants/tests/resolution_core.rs`, including the event
self-CPI): `register_resolution` 21,596 (permissionless crypto) and 21,786
(registrar co-signed football); `post_outcome` 12,699 (outcome) and 12,700
(void).

### Proposed choices made in Phase 2.1

None of these is settled by the spec; each is the stricter option.

1. **Configuration values.** Governance, registrar and arbiter must not be
   the default (all-zero) key; default dispute window, maximum ruling period
   and dispute bond must be positive. No upper bounds (every use is checked
   arithmetic). The treasury may not be the bond vault: `set_config` checks
   it; at `initialize` Anchor already refuses it, because the treasury is
   read before the vault exists (`AccountNotInitialized`, tested). Without an
   upper bound, a governance unit slip (milliseconds for seconds) in a
   template's dispute window is permanent for that version; a maximum is a
   candidate for O4.
2. **Template consistency.** `OnChainVerified` if and only if a price rule
   is set; such a template has exactly two outcomes and a non-empty
   allowlist; a template without a price rule has an empty allowlist;
   `Permissionless` only for `OnChainVerified` templates (§11.3: no
   approval only where the program can check the parameters itself, and the
   only parameters it can check are the clear price parameters). Text fields
   (id, category, market type, spec URI) are non-empty printable ASCII
   without spaces, zero-padded; spec hash non-zero; feeds non-zero and
   distinct; dispute window ≥ 0. `tier` is not checked against the modes
   (R34 not approved).
3. **Registration timing.** In addition to §21.2's `cut-off ≤ earliest <
   deadline`, the cut-off must be in the future (`now < cut-off`): a record
   registered at or after its own cut-off could never trade or be cancelled.
   The `InvalidTiming` message already said so in Phase 1.4.
4. *(Amended in Phase 2.2, choice 6 below: a resolver may post a template
   void, never an outcome, after the price window, and a valid update can
   overturn it.)* **A resolver cannot `post_outcome` on an `OnChainVerified` template**
   (new error `OnChainVerifiedTemplate`, 6047). Tier-0 outcomes are derived
   by the program (`resolve_with_pyth`); if none arrives, the record expires
   to a void after the deadline, so funds are not stuck. See open point 7.
5. **Deadline boundaries.** `post_outcome` is accepted up to and including
   `resolve_deadline`; `expire` only strictly after it, so the two never
   overlap and never leave a gap. `finalize` only strictly after
   `dispute_deadline` (the deadline second still belongs to the window).
   `cancel_resolution` only strictly before `trading_cutoff`, matching the
   Markets cut-off (INV-5).
6. **Dispute window.** `post_outcome` uses the template's window.
   `register_template` replaces 0 by the configuration default at
   registration, so a stored window is never 0 and a later `set_config` does
   not change an existing version's window.
7. **`remove_resolver` on a removed resolver** fails with
   `ResolverNotActive` (no silent second removal). **A removed resolver key
   is retired for good:** `add_resolver` uses `init` on the key's PDA, so
   re-adding it fails ("already in use"); a returning resolver needs a new
   key. Reactivation would need a separate governance instruction.
8. **A permissionless template may still be co-signed by the registrar**;
   the event records `approved_by_registrar = true`.
9. **A suspended integrator can still cancel** its own Registered records
   (it cannot register new ones; that constraint dates from Phase 1.4).

## Phase 2.2 implementation: `resolve_with_pyth`

`programs/trayse-resolution/src/pyth.rs` parses the account and compares
prices; the handler is in `instructions/outcomes.rs`. Observations behind
these choices: [`docs/research/pyth-timestamp-proof.md`](../research/pyth-timestamp-proof.md).

**Handler checks, in order** (each failure changes nothing):

| Check | Error |
|---|---|
| Template account is the record's (`has_one`) and `OnChainVerified` | `TemplateMismatch`, `NotOnChainVerified` |
| Record state Registered (single submission, INV-12), or OutcomePosted with a resolver's **void** (choice 7) | `InvalidState` |
| `now ≥ earliest_resolution`; then `now ≤ resolve_deadline`, or for an overturn `now ≤ dispute_deadline` | `TooEarlyToResolve`, `ResolveDeadlinePassed`, `DisputeWindowClosed` |
| Owner is a Pyth receiver; data starts with the `PriceUpdateV2` discriminator and holds a full message; verification level `Full` | `InvalidPriceUpdate` |
| Message feed id = the record's `price.feed_id` | `PriceFeedMismatch` |
| `publish_time ≥ expiry` (expiry = `earliest_resolution`) | `PriceUpdateTooEarly` |
| `publish_time ≤ expiry + 300 s` | `PriceUpdateOutsideWindow` (new, 6048) |
| `prev_publish_time < expiry` (the first update, not a later one) | `InvalidPriceUpdate` |

Outcome: `AtOrAbove` → Yes (0) if `price·10^exponent ≥ strike·10^strike_expo`,
else No (1); `Below` → Yes if `<`. The comparison is exact for any pair of
exponents (`pyth::cmp_scaled`: signs first, then the magnitude scaled in
u128; a scale of 10^20 or more decides by itself). It then writes the record
like `post_outcome` (state OutcomePosted, `posted_by` = default key,
`dispute_deadline = now + template.dispute_window`) and emits `PriceSettled`
(the update's feed, price, conf, exponent, publish times, the strike and the
outcome) followed by `OutcomePosted`.

**Evidence hash.** `sha256("trayse.evidence.pyth_price_message.v1" ‖ m)`,
where `m` is the 84-byte Borsh `PriceFeedMessage` of the update. Anyone can
recompute it from the posted account (bytes 41..125). The program uses
`solana-sha256-hasher` (the `sol_sha256` syscall on SBF); off-chain and in
the browser, `trayse_commit::pyth_price_evidence_hash` (WASM
`pythPriceEvidenceHash`) computes the same value, and a test checks they
agree.

**[Proposed] choices made in Phase 2.2:**

1. **Hand-written layout, no Pyth SDK dependency.** The program reads seven
   fixed-offset fields; the layout was checked against Pyth's source, and
   the test mock writes it byte for byte. The SDK would add a dependency tree
   not build-tested against the pinned toolchain. A unit test checks the
   discriminator against `sha256("account:PriceUpdateV2")`.
2. **Two receivers accepted.** Pyth Core (`rec5EKMG…`, upgraded in place on
   26 Aug 2026) and Pyth Core Compatible (`rec2HHDD…`, same interface).
   Pyth's documentation says both work and names no preferred one. Narrowing
   to one is a one-line change if governance prefers it.
3. **Price window of 300 s** (`PYTH_PRICE_WINDOW_SECS`), from the templates'
   `price_window_seconds`. It is a program constant applying to every
   on-chain-verified template, not a template field; a template needing
   another window would need a new layout version.
4. **Expiry = `earliest_resolution`.** The price templates set the trading
   cut-off and the earliest resolution both to `expiry_utc`; the program
   reads the expiry from `earliest_resolution`. The SDK and app check that
   the disclosed `expiry_utc` equals it (open point 1).
5. **Disputable.** A Pyth-derived outcome enters OutcomePosted with the
   template's dispute window, as the templates' `disputes` section provides
   (24 h). This settles open point 2.
6. **Tier-0 void path (task 2.2.3; settles open point 7).** The frozen
   `crypto.price_at_time.*@1` specifications have the resolver post
   `NO_PRICE_IN_WINDOW` when no provably first update exists. So on an
   on-chain-verified template `post_outcome` now accepts a **void with a
   template reason only**, never an outcome (`OnChainVerifiedTemplate`), and
   only once the price window has closed (`now > expiry + 300 s`, else
   `TooEarlyToResolve`). Without any post, `expire` voids after the
   deadline. *Trade-off for the founder:* this gives the resolver key a way
   to void a price market a valid update could have settled, if nobody
   submitted that update first. The answer in the template is the dispute,
   with the valid update as evidence, and choice 7 makes that automatic.
   A stricter option is to drop the resolver void and rely on `expire`
   alone (slower, reason `EXPIRED`).
7. **A valid update overturns a resolver's void** (found in the Phase 2.2
   review). While a void posted by the resolver is in its dispute window,
   `resolve_with_pyth` with the provably first update replaces it with the
   derived outcome, `posted_by` becomes the default key, and a new dispute
   window starts (`PriceSettled.overturned_void_reason` records the void).
   So a tier-0 outcome never depends on the resolver key, even before
   disputes exist (3.1). A Pyth-derived outcome is never replaced by
   anything except the dispute process (single submission, INV-12).
8. **Minimum resolution period for tier 0** (found in the Phase 2.2
   review). `register_resolution` refuses an on-chain-verified record whose
   `resolve_deadline` is less than 24 h after `earliest_resolution`
   (`InvalidTiming`; `PYTH_MIN_RESOLVE_PERIOD_SECS`, the price templates'
   `expiry_utc + 24 hours`). Without it, a creator could register a deadline
   one second after expiry and force a foreseeable void (open point 14).

Compute units (LiteSVM 0.15, including both event self-CPIs): see the
progress log for Phase 2.2.

## Phase 3.1 implementation: disputes, rulings and bonds

Code: `programs/trayse-resolution/src/instructions/disputes.rs` and the
Disputed branch of `expire` in `lifecycle.rs`. Tests:
`crates/trayse-invariants/tests/disputes.rs` (12 tests), plus the INV-6 and
INV-16 tests un-ignored in this phase.

| Instruction | Checks (error) and effect |
|---|---|
| `dispute` | Evidence hash ≠ 0 (`ZeroHash`); state OutcomePosted or Disputed (`InvalidState`); `now ≤ dispute_deadline` (`DisputeWindowClosed`). Moves exactly `config.dispute_bond_amount` from the disputer into the bond vault (`transfer_checked`). The first dispute sets Disputed and `disputed_at`; later ones join the same case. `dispute_count += 1`. One per disputer per record (the PDA is `init`) |
| `open_review` | Arbiter signs (`NotArbiter`); same state and window checks as `dispute`; not already opened (`ReviewAlreadyOpen`). No bond; sets Disputed (if not already) and `arbiter_review` |
| `rule_dispute` | Arbiter signs; reasons hash ≠ 0 (`ZeroHash`); state Disputed (`InvalidState`); `now ≤ dispute_deadline + max_ruling_period` (`RulingPeriodElapsed`). Confirm copies the posted result. Correct needs an index < outcome count and different from the posted outcome, unless a void was posted (`InvalidRuling`); the result is never void. Void needs a template reason `1..=void_reason_count` or `VOID_REASON_ARBITER` (`VoidReasonNotAllowed`). The record becomes Final; no funds move |
| `settle_bond` | State Final (`InvalidState`); dispute Open (`BondAlreadySettled`). Confirm → the bond goes to the treasury (BondForfeited); Correct, Void or a ruling timeout → back to the disputer's token account, whose owner must be the disputer (BondReturned). The bond vault signs as `config`. Anyone may call it |

### Proposed choices made in Phase 3.1

None of these is settled by the spec.

1. **The maximum ruling period starts when the dispute window ends**, not at
   the first dispute. Further disputers may join the case until the window
   closes (§13.5 step 3), so the arbiter is never asked to rule on a case
   that can still grow. The deadline is `dispute_deadline + max_ruling_period`.
2. **The arbiter may rule before the window ends.** The ruling makes the
   record Final, which closes the window: later disputes fail with
   `InvalidState`.
3. **A ruling after the ruling deadline is rejected** (`RulingPeriodElapsed`,
   new error). After it only `expire` can finalise, as a void with
   `VOID_REASON_RULING_TIMEOUT`. The last ruling second (deadline included)
   belongs to the arbiter; `expire` needs `now >` the deadline.
4. **`open_review` is allowed once per record**, on OutcomePosted or Disputed,
   within the window, so the arbiter can join a case that bonded disputers
   have already opened.
5. **A ruling timeout returns every bond**: the ruling stays `None`, and
   only Confirm forfeits. The protocol's failure to rule is not the
   disputers' fault.
6. **Confirm forfeits every bond on the case to the treasury**, including
   bonds filed after an arbiter review was opened. O4 (bond size and window)
   stays a placeholder in configuration.
7. **A posted void can be corrected to any valid outcome**; a posted outcome
   can only be corrected to a different one (correcting to the same outcome
   is a Confirm and must say so).

## Interface review (exit gate, Phase 1.4)

Every instruction in §21.2 against the program:

| §21.2 instruction | Present | Notes |
|---|---|---|
| `initialize` | Yes | Restricted to the upgrade authority (front-running guard) |
| `set_config` | Yes | Bond mint not changeable (vault bound to it) |
| `add_resolver` | Yes | |
| `remove_resolver` | Yes | Record kept; no re-activation |
| `register_template` | Yes | |
| `set_template_status` | Yes | Deprecate only; never deletes |
| `register_integrator` | Yes | R23 open/closed by config flag |
| `register_resolution` | Yes | Registrar co-signature; on-chain price params for permissionless templates |
| `cancel_resolution` | Yes | |
| `post_outcome` | Yes | Resolver-set and creator checks are account constraints |
| `dispute` | Yes | |
| `open_review` | Yes | |
| `rule_dispute` | Yes | Bond movements split out to `settle_bond` |
| `finalize` | Yes | |
| `expire` | Yes | Both R20 paths; Final as void with reserved reason |

In the phase plan but not in §21.2's table: `resolve_with_pyth` (the
on-chain-verified mode of §13.2 and §14.2) is present.

Added beyond §21.2: `settle_bond` (above).

Open points found in review, not settled by the spec:

1. **Clear parameters for on-chain verification.** The program cannot evaluate
   a price rule from a salted commitment, so `register_resolution` carries
   `price` (feed id, strike, exponent) in clear for on-chain-verified
   templates, and the program checks the feed against the allowlist.
   Consistency between these clear values and the commitment is checkable
   off-chain by anyone (public markets publish the salt) but is not checked
   on-chain. **Required verification step:** the SDK, the app and any
   integrator must check that the disclosed parameters' feed id, strike and
   expiry equal the record's clear fields, as well as checking the commitment;
   the app refuses to list a market that fails either check.
2. **Dispute window for on-chain-verified results.** The §12.4 template has
   no `disputes` section. The interface lets `resolve_with_pyth` post into
   OutcomePosted with the template's window. Whether such results are
   disputable is undecided. *Phase 2.1 correction:* a stored template window
   is never 0 (`register_template` copies the configuration default), so
   "a window of 0 makes it final at the next `finalize`" no longer applies;
   making Pyth results undisputable would need a separate rule. (The
   repository's `crypto.price_at_time.*@1` specifications carry a 24-hour
   `disputes` window.)
3. **Ruling stored per case, not per dispute.** §21.1 lists ruling and
   reasons hash on Dispute; one ruling covers the whole case (§13.5), so they
   are stored once on Resolution.
4. **Tier and size caps (R34, O18).** `tier` is stored on Template; no
   open-interest cap field exists on Resolution until R34 and O18 are decided
   (a new layout version would add it).
5. **Integrator suspension.** §21.1 has an integrator status but §21.2 has
   no instruction to change it.
6. **IDL directory.** Resolved: the IDL is committed under `idls/`, where
   Anchor's `declare_program!` (Phase 1.5.3) looks for it.

Open points found in Phase 2.1:

7. **Void path of a tier-0 template.** *Settled in Phase 2.2 (choice 6
   above).* The `crypto.price_at_time.*@1`
   specifications escalate on `no_valid_update_in_window` and
   `feed_deprecated` and mention a `NO_PRICE_IN_WINDOW` void, but Proposed
   choice 4 (Phase 2.1) stops a resolver posting on these records, so today
   the only void is `expire` (`VOID_REASON_EXPIRED`) after the deadline
   (expiry + 24 h). Phase 2.2.3 ("fallback if no valid update exists") must
   decide whether that is enough or whether a resolver may post a **void
   only** (with a template reason) on a tier-0 record.
8. **Strike and exponent are not checked on-chain.** `register_resolution`
   checks the feed against the allowlist but not that the strike is positive
   or expressed in the feed's exponent (the program does not know the
   exponent before a price update). The protocol API checks this (§12.10);
   `resolve_with_pyth` (2.2) must compare in exact arithmetic whatever the
   stored exponent is.
9. **Registrar co-signature tests green early.** INV-14's expired- and
   mismatched-approval tests were tagged 3.2 but pass with the 2.1
   co-signature check and are now un-ignored. U7 was decided for the
   co-signature on 8 Dec 2026, so they stay as written
   (`docs/testing/invariants.md` gap 9).
10. **Integrator suspension** (point 5) is still without an instruction;
    `register_resolution` already refuses a suspended integrator.

IDL check: `idls/trayse_resolution.json` is byte-identical to
`target/idl/trayse_resolution.json` from `anchor build`, and a scratch crate
with `declare_program!(trayse_resolution)` on it compiles against
`anchor-lang` 1.2.2. *Phase 2.1:* the only IDL change is the new error
`OnChainVerifiedTemplate` (6047), which moves `NotImplemented` to 6048
(6049 since Phase 2.2 appended `PriceUpdateOutsideWindow`).
The IDL was copied from the build, the Markets program rebuilt against it,
and both `idls/*.json` match `target/idl/` (`cmp`).

---

# Markets program: accounts, seeds and interface

Phase 1.5 of `phaseplan.md`. Spec: `product-detail.md` §10, §16, §21.3–§21.6,
§24.1–§24.2. Program: `programs/trayse-markets`. IDL:
`idls/trayse_markets.json` (byte-identical to `target/idl/trayse_markets.json`
from `anchor build`).

As with the Resolution program, everything here implements spec sections marked
**[Proposed]** (§21). Choices the spec does not settle are marked
**[Proposed]** below and are not agreed decisions.

Status: interface only. Every handler returns `NotImplemented` (error 6042).
Account constraints (signers, seeds, `has_one`, owners, phases, the pause flag,
`init`) are enforced by Anchor before the handler runs. Checks that need the
clock, arithmetic or the LMSR crate are written on each accounts struct as the
Stage 2 handler contract.

The layout rules of the Resolution program apply unchanged: fixed-size fields
only, unit-only enums, every account starts with `layout_version` (1) and
`bump`, `i64` Unix-second times with 0 meaning "not set", sizes include the
8-byte discriminator and are asserted in
`programs/trayse-markets/tests/account_sizes.rs`. "None" for a key is the
default key (all zeros), never `Option`. USDC amounts and shares are `u64` base
units (6 decimals); one share pays one USDC (§16.11).

## Limits and constants

| Constant | Value | Notes |
|---|---|---|
| `MIN_OUTCOMES` / `MAX_OUTCOMES` | 2 / 8 | R4; same as the Resolution program and `trayse-lmsr` |
| `BPS_DENOMINATOR` | 10,000 | Fee rate and fee split |
| `PPM` | 1,000,000 | Prices, price band, refund factor |
| `DEFAULT_PRICE_MIN_PPM` / `DEFAULT_PRICE_MAX_PPM` | 10,000 / 990,000 | **[Proposed]** 1% / 99%, equal to `trayse_lmsr::PriceBounds::DEFAULT`; the spec has not set the bound (§16.4) |
| `NO_OUTCOME` | 255 | `Market::winning_outcome` before a resolved settlement |
| `TEMPLATE_ID_LEN`, `FEED_ID_LEN` | 48, 32 | Mirrors of the Resolution program's lengths (not IDL constants there); a mismatch fails to compile in the CPI wiring |

## PDA seeds

| Account | Program | Seeds |
|---|---|---|
| `AppConfig` | Markets | `["app_config"]` |
| `Creator` | Markets | `["creator", wallet]` |
| `Channel` | Markets | `["channel", creator wallet, channel_number u64 LE]` |
| `ChannelMember` | Markets | `["channel_member", channel, wallet]` |
| `Market` | Markets | `["market", creator wallet, market_number u64 LE]` |
| `MarketAccess` | Markets | `["market_access", market, wallet]` |
| `Position` | Markets | `["position", market, wallet]` |
| Vault (SPL token account) | Markets | `["vault", market]` |
| Creator bond vault | Markets | `["creator_bond_vault"]`: **reserved, never created** (R12 undecided) |
| Integrator authority (no data) | Markets | `["integrator_authority"]` |
| Event authority (`event-cpi`) | Markets | `["__event_authority"]` |
| This app's `Integrator` | Resolution | `["integrator", integrator-authority PDA]` |
| A market's `Resolution` record | Resolution | `["resolution", Integrator PDA, market]` |

Market and channel numbers come from the creator's `Creator.market_count` and
`channel_count`, which `create_market` / `create_channel` use and then
increment. Numbers are never reused, including after a revoke and re-grant.

## Accounts

Rent: `(128 + size) × 6,960` lamports, as for the Resolution program.

### AppConfig: 232 bytes, rent 0.0025056 SOL

Seeds `["app_config"]`. Written by `initialize` (program upgrade authority,
once), `set_config` and `set_pause` (admin).

| Field | Type | Notes |
|---|---|---|
| `layout_version`, `bump`, `integrator_authority_bump` | u8 ×3 | |
| `admin` | Pubkey | Application admin, multisig (§21.7) |
| `creator_admin` | Pubkey | Online key: `grant_creator`, `revoke_creator` only |
| `collateral_mint` | Pubkey | USDC, classic SPL Token (D28). Fixed at `initialize` |
| `resolution_program` | Pubkey | Recorded for readers; the ID compiled in through `declare_program!` is what is enforced |
| `integrator` | Pubkey | This app's `Integrator` PDA in the Resolution program, derived and stored at `initialize` |
| `fee_destination` | Pubkey | Token account of `collateral_mint` receiving the app's fee share |
| `fee_rate_bps` | u16 | O2, not set |
| `creator_fee_share_bps` | u16 | Creator share of resolved-market fees; the app gets the rest (§16.7, not set) |
| `min_funding`, `min_trade` | u64 ×2 | Not set (§16.3, §16.11) |
| `price_min_ppm`, `price_max_ppm` | u32 ×2 | **[Proposed]** band for new markets |
| `paused` | bool | Blocks `create_market`, `fund_market`, `buy` only |

### Creator: 83 bytes, rent 0.00146856 SOL

Seeds `["creator", wallet]`. `layout_version`, `bump` (u8 ×2); `wallet`
(Pubkey); `status` (`CreatorStatus`: Active, Revoked); `bond_amount` (u64,
always 0 until R12); `market_count`, `channel_count` (u64 ×2, next numbers);
`granted_at`, `revoked_at` (i64 ×2). Written by the creator-admin
(`grant_creator` creates or reactivates, `revoke_creator`) and by the creator's
own `create_channel` / `create_market` (counters).

### Channel: 71 bytes, rent 0.00138504 SOL

Seeds `["channel", creator, channel_number LE]`. `layout_version`, `bump`;
`creator` (owner); `channel_number` u64; `status` (`ChannelStatus`: Active,
Closed); `member_count` u32; `created_at`, `updated_at`. No instruction closes
a channel yet (see open points).

### ChannelMember: 83 bytes, rent 0.00146856 SOL

Seeds `["channel_member", channel, wallet]`. `layout_version`, `bump`;
`channel`, `wallet`; `status` (`MemberStatus`: Approved, Removed);
`updated_at`. Created by `approve_member` with the **channel owner paying rent**
(§24.1); re-approval reuses the record.

### MarketAccess: 83 bytes, rent 0.00146856 SOL

Seeds `["market_access", market, wallet]`. `layout_version`, `bump`; `market`,
`wallet`; `status` (`AccessStatus`: Approved, Revoked); `updated_at`. Created by
`approve_trader` with the **market creator paying rent** (§24.1).

### Market: 364 bytes, rent 0.00342432 SOL

Seeds `["market", creator, market_number LE]`. Offsets include the
discriminator.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 8 | `layout_version`, `bump`, `vault_bump` | u8 ×3 | `vault_bump` 0 until funded |
| 11 | `creator` | Pubkey | |
| 43 | `market_number` | u64 | |
| 51 | `visibility` | `Visibility` (Public, Private) | Fixed at creation |
| 52 | `channel` | Pubkey | Default key = no channel; private markets only |
| 84 | `resolution` | Pubkey | The Resolution record |
| 116 | `question_commitment` | [u8; 32] | Salted question hash (§24.1); non-zero |
| 148 | `rule_commitment` | [u8; 32] | Zero unless a custom-rule market (§12.7, R21 undecided) |
| 180 | `outcome_count` | u8 | Copied from the registration |
| 181 | `trading_cutoff` | i64 | Copied from the registration |
| 189 | `fee_rate_bps`, `creator_fee_share_bps` | u16 ×2 | **[Proposed]** snapshot of `AppConfig` at creation |
| 193 | `price_min_ppm`, `price_max_ppm` | u32 ×2 | **[Proposed]** snapshot |
| 201 | `phase` | `MarketPhase` (Unfunded, Open, SettledResolved, SettledVoided, Cancelled) | |
| 202 | `b` | u64 | LMSR liquidity; 0 until funded |
| 210 | `q` | [u64; 8] | Shares outstanding per outcome |
| 274 | `reserve` | u64 | `R`, always `ceil(C_up(q))` |
| 282 | `accrued_fees` | u64 | Not counted toward solvency |
| 290 | `total_cost_basis` | u64 | Σ of all positions' bases (invariant below) |
| 298 | `funding` | u64 | `F` |
| 306 | `winning_outcome` | u8 | `NO_OUTCOME` unless SettledResolved |
| 307 | `void_reason` | u16 | The record's void reason when SettledVoided |
| 309 | `refund_pool` | u64 | Void snapshot: `reserve + accrued_fees` at settlement |
| 317 | `void_total_cost_basis` | u64 | Void snapshot: `total_cost_basis` at settlement |
| 325 | `refund_factor_ppm` | u32 | `min(1, pool/total)` in ppm, display only |
| 329 | `creator_leftover` | u64 | Set by `settle_market` |
| 337 | `creator_withdrawn`, `creator_fees_claimed`, `app_fees_claimed` | bool ×3 | |
| 340 | `created_at`, `funded_at`, `settled_at` | i64 ×3 | |

**Why the void snapshot stores two numbers.** `trayse_lmsr::void_refund(cost_basis,
pool, total_cost_basis)` computes `floor(cost_basis × pool / total)` from the
exact pool and total; a rounded ppm factor would refund a different amount.
So `settle_market` fixes `refund_pool` and `void_total_cost_basis`, every
`claim_refund` uses those two, and Σ refunds ≤ `refund_pool` whatever the claim
order. `refund_factor_ppm` is for display.

**Cost-basis invariant** (from `crates/trayse-lmsr/src/refund.rs`):
`Market.total_cost_basis == Σ Position.cost_basis[i]` over every position of
the market, at all times. A buy adds the same amount to both. A sale computes
`(new_basis, removed) = basis_after_sale(basis, held, sold)` and subtracts
exactly `removed` from both, never a separately rounded figure. If the total
drifted below the sum, `void_refund` could take factor 1 and over-refund.

### Position: 227 bytes, rent 0.0024708 SOL

Seeds `["position", market, wallet]`. Not a token (§16.10).

| Offset | Field | Type |
|---|---|---|
| 8 | `layout_version`, `bump` | u8 ×2 |
| 10 | `market` | Pubkey |
| 42 | `owner` | Pubkey |
| 74 | `shares` | [u64; 8] |
| 138 | `cost_basis` | [u64; 8], fees included, average cost (§16.9) |
| 202 | `realised_result` | i64, informational |
| 210 | `claimed` | bool (redeemed or refunded) |
| 211 | `created_at`, `updated_at` | i64 ×2 |

Created by the trader's first `buy` (`init_if_needed`, trader pays rent). The
Stage 2 handler sets `market`, `owner`, `bump` only when `layout_version == 0`.

### Vault: 165 bytes (SPL token account), rent 0.00203928 SOL

Seeds `["vault", market]`. Classic SPL Token account of `collateral_mint`.
**Authority: the `Market` PDA.** Only this program can sign for it, through its
own instruction logic. No admin, creator-admin, resolver, registrar or backend
key is an authority of any vault (§24.2, INV-8, INV-9). Created by
`fund_market` **[Proposed]** (an unfunded market has no vault). One vault holds
the reserve, the accrued fees and rounding dust; the `Market` fields say which
is which.

### Creator bond vault: not created

Seed `["creator_bond_vault"]` is defined and exported so the address is fixed,
but no instruction creates or uses it: creator bonds are R12, optional and not
decided (default "bond off"). `Creator.bond_amount` exists and stays 0. Same
treatment as the Resolution program's `Source` account.

## Instructions

Every state-changing instruction has `#[event_cpi]`; its accounts end with
`event_authority` and `program`. Accounts that the Resolution program itself
validates in a CPI (its config, template, registrar, event authority) are
passed as unchecked accounts and named `resolution_*` to avoid clashing with
this program's `event_authority` and `program`.

| Instruction | Signer(s) | Key account constraints | Args | Event |
|---|---|---|---|---|
| `initialize` | Program upgrade authority | `program_data.upgrade_authority_address == signer`; config `init`; fee destination mint = collateral mint; integrator-authority PDA and Resolution `Integrator` PDA derived (`seeds::program`) | `ConfigParams` | `AppInitialized` |
| `set_config` | Admin | `config.has_one(admin)`; fee destination mint = collateral mint | `ConfigParams` | `AppConfigUpdated` |
| `set_pause` | Admin | `config.has_one(admin)` | `paused: bool` | `PauseSet` |
| `register_integrator` *(Proposed addition)* | Admin, payer; Resolution governance while R23 is closed | `has_one(admin)`, `has_one(integrator)`; integrator-authority seeds with stored bump | — | (Resolution's `IntegratorRegistered`) |
| `grant_creator` | Creator-admin, payer | `has_one(creator_admin)`; creator `init_if_needed` from `wallet` | `wallet` | `CreatorGranted` |
| `revoke_creator` | Creator-admin | `has_one(creator_admin)`; creator seeds | — | `CreatorRevoked` |
| `create_channel` | Creator | Creator seeds from signer + Active; channel `init` at `channel_count` | — | `ChannelCreated` |
| `approve_member` | Channel owner (pays rent) | channel seeds + `has_one(creator)` + Active; member `init_if_needed` | `wallet` | `MemberApproved` |
| `remove_member` | Channel owner | channel `has_one(creator)`; member seeds + `has_one(channel)` | — | `MemberRemoved` |
| `leave_channel` | Member | member seeds from (channel, signer) + `has_one(wallet)` | — | `MemberRemoved` (`left = true`) |
| `create_market` | Creator; registrar for approval templates | not paused; creator Active; optional channel `has_one(creator)` + Active + `visibility == Private`; **a private market must set `restricted`**; market `init` at `market_count`; integrator `== config.integrator`; Resolution record = Resolution PDA `["resolution", integrator, market]` | `CreateMarketArgs` | `MarketCreated` |
| `fund_market` | Market creator | not paused; `has_one(creator)`; phase Unfunded; mint = collateral; creator token account mint/owner; vault `init` with `token::authority = market` | `amount` | `MarketFunded` |
| `approve_trader` | Market creator (pays rent) | `has_one(creator)`; private; access `init_if_needed` | `wallet` | `TraderApproved` |
| `revoke_trader` | Market creator | `has_one(creator)`; private; access seeds + `has_one(market)` | — | `TraderRevoked` |
| `cancel_market` | Market creator | `has_one(creator)`, `has_one(resolution)`; phase Unfunded or Open; **all `q` zero**; record owned by the Resolution program; `config.has_one(integrator)`; optional vault (seeds) and creator token account | — | `MarketCancelled` |
| `buy` | Trader | **not paused**; phase Open; outcome < count; position `init_if_needed`; optional `market_access` and `channel_member` derived from (market or channel, signer); vault seeds; trader token account mint/owner | `BuyArgs` | `Bought` |
| `sell` | Position holder | phase Open; outcome < count; position seeds from (market, signer); vault seeds. **No config, no access accounts** | `SellArgs` | `Sold` |
| `settle_market` | None | `has_one(resolution)`; phase Open or Unfunded; record typed as the generated `Resolution` (owner = Resolution program) with `state == Final` | — | `MarketSettled` |
| `redeem` | Position holder | `has_one(resolution)`; phase Open or SettledResolved; position seeds, not claimed. **No config, no access accounts** | — | `Redeemed` |
| `claim_refund` | Position holder | `has_one(resolution)`; phase Open or SettledVoided; position seeds, not claimed. **No config, no access accounts** | — | `RefundClaimed` |
| `withdraw_liquidity` | Market creator | `has_one(creator)`; phase SettledResolved, SettledVoided or Cancelled; not withdrawn | — | `LiquidityWithdrawn` |
| `claim_fees` | Market creator (`Creator` share) or admin (`App` share) | phase SettledResolved or Cancelled; share not claimed; destination owned by the creator, or `== config.fee_destination` | `FeeShare` | `FeesClaimed` |

Stage 2 handler checks (clock, amounts, LMSR, access route order, settling
inside `redeem` / `claim_refund`) are written on each struct in the source.

### The access check (§21.5)

`buy` takes two optional accounts:

- `market_access` with seeds `["market_access", market, signer]`
- `channel_member` with seeds `["channel_member", market.channel, signer]`

Both derive from **this market (or its channel) and the signer's own key**, so a
caller cannot supply another wallet's approval or an approval for a different
market or channel; Anchor rejects any other address before the handler runs. A
market without a channel stores the default key, under which no membership can
exist. The handler (Stage 2) then proceeds on the first that holds: public
market; signer is the creator; `market_access.status == Approved`; market has a
channel and `channel_member.status == Approved`. Otherwise `AccessDenied`.

### P9: restrictions never block exit

`sell`, `redeem` and `claim_refund` take **no `AppConfig` account** (so no
constraint can read `paused`) and **no access accounts**. They require only the
position derived from the market and the signer. Removed members and revoked
traders can always sell while trading is open, redeem and claim refunds (§10.3
item 13, §16.6, §24.2). The pause flag is read only by `create_market`,
`fund_market` and `buy`.

### Cross-program calls to the Resolution program

The Resolution program is reached through Anchor's
`declare_program!(trayse_resolution)` in `programs/trayse-markets/src/lib.rs`,
which reads `idls/trayse_resolution.json`. `trayse-resolution` is **not** a
Cargo dependency. Generated paths used (verified against the anchor-lang 1.2.2
macro source, `anchor-attribute-program-1.2.2/src/declare_program/`):
`trayse_resolution::program::TrayseResolution` (for `Program<'info, _>`),
`trayse_resolution::accounts::Resolution` (for `Account<'info, _>`; owner and
discriminator checked), `trayse_resolution::types::{ResolutionState,
RegisterResolutionArgs, PriceParams}`,
`trayse_resolution::constants::{RESOLUTION_SEED, INTEGRATOR_SEED}`,
`trayse_resolution::cpi::{register_integrator, register_resolution,
cancel_resolution}` and `trayse_resolution::cpi::accounts::*` (fields are
`AccountInfo`, optional accounts `Option<AccountInfo>`; the event-CPI accounts
are `event_authority` and `program`). In Anchor 1.x `CpiContext::new_with_signer`
takes the program ID (`trayse_resolution::ID`), not an `AccountInfo`.

| Markets instruction | Resolution instruction | Signer seeds | Notes |
|---|---|---|---|
| `register_integrator` | `register_integrator` | `["integrator_authority", bump]` | Creates this app's `Integrator`; Resolution governance co-signs while registration is closed |
| `create_market` | `register_resolution` | same | `market_ref` = the new Market address, `declared_creator` = the signer (set by the program, not by arguments, §21.6); the creator pays the record's rent; a registrar signature passes through |
| `cancel_market` | `cancel_resolution` | same | Only with every share count zero; the Resolution program requires Registered and before the cut-off |

The CPI builders exist now as methods (`register_integrator_cpi`,
`register_resolution_cpi`, `cancel_resolution_cpi`) so the generated API is
compile-checked against the committed IDL; handlers call them from Stage 2.
The Markets program writes to a Resolution record **only** through
`cancel_resolution` (and creates it through `register_resolution`).
`settle_market`, `redeem` and `claim_refund` read it as an `Account<Resolution>`
(owner = Resolution program, discriminator checked), require its address to
equal `market.resolution` (`has_one`), and `settle_market` requires
`state == Final` as an account constraint.

Because `Account<trayse_resolution::accounts::Resolution>` appears in this
program's accounts, the generated Markets IDL also lists `Resolution`,
`ResolutionState`, `RulingKind` and `PriceParams` under `types` (not
`accounts`), so a client of either IDL can decode the record.

### `register_integrator` [Proposed addition]

The Markets program's identity in the Resolution program is the PDA
`["integrator_authority"]` of the Markets program.
`trayse_resolution::register_integrator` requires the integrator authority as a
signer, and only the Markets program can sign for its PDA, so the registration
has to be a CPI from the Markets program. It is admin-only and runs once after
`initialize`. Like `settle_bond` in the Resolution program, it is an addition
the spec's instruction table needs but does not list.

### Proposed choices made in this phase

1. Config seed `"app_config"` (distinct from the Resolution program's
   `"config"`, to avoid confusion when both are in one transaction).
2. Fee rate, fee split and price band snapshotted into each Market at creation.
3. Price band default 1% / 99% (the `trayse-lmsr` placeholder).
4. Vault authority is the `Market` PDA itself; the vault is created in
   `fund_market`.
5. Visibility fixed at creation (stricter than §10.5's "fixed at funding").
6. Void settlement stores the exact pool and total cost basis; the ppm factor is
   display-only.
7. `grant_creator`, `approve_member`, `approve_trader` and `buy` (position) use
   `init_if_needed`, because re-approval and re-grant reuse the existing record
   and a trader's first buy creates the position. Handlers must set identity
   fields only when `layout_version == 0`.
8. `claim_fees` takes a `FeeShare` argument (Creator or App): one instruction
   for the two signers §21.4 names.
9. `initialize` restricted to the upgrade authority (same as Resolution).
10. `register_integrator` added (above).
11. The integrator's address is derived at `initialize` and stored; later
    instructions check `address == config.integrator` instead of re-deriving.

## Phase 2.3 implementation: Markets program core

Implemented: `initialize`, `set_config`, `set_pause`, `register_integrator`,
`grant_creator`, `revoke_creator`, `create_market`, `fund_market`, `buy`,
`sell`, `settle_market`, `redeem`, `claim_refund`, `withdraw_liquidity`,
`claim_fees` and `cancel_market`, each following the handler contract in its
account struct's doc comment. Shared logic is in
`programs/trayse-markets/src/logic.rs`. Still `NotImplemented` (Phase 4.3):
`create_channel`, `approve_member`, `remove_member`, `leave_channel`,
`approve_trader`, `revoke_trader`. The `buy` access check already reads
approvals and memberships, so those instructions only have to write them.

Every state change emits its event with `emit_cpi!`. Vault payments are
`transfer_checked` signed by the `Market` PDA; `cancel_market` has no mint
account, so it uses classic SPL Token `transfer` (the vault's mint is the
collateral mint by construction).

Compute units (LiteSVM 0.15, `crates/trayse-invariants/tests/markets_core.rs`):

| Instruction | 2 outcomes | 8 outcomes |
|---|---|---|
| `buy` (first, creates the position) | 48,651 | 68,150 |
| `buy` | 47,043 | 66,615 |
| `sell` | 37,046 | 58,809 |

### Proposed choices made in this phase

1. **LMSR error mapping.** `TradeTooSmall` (the net amount buys no whole
   share) becomes `TradeBelowMinimum`; `Overflow` becomes `MathOverflow`;
   every internal consistency failure (`SolvencyCheckFailed`,
   `ChargeCheckFailed`, `ReserveMismatch`, `InvalidLiquidity`,
   `InvalidPriceBounds`) becomes `SolvencyCheckFailed`. The test model in
   `crates/trayse-invariants/src/sim.rs` uses the same mapping.
2. **Maximum funding.** `fund_market` rejects an amount above
   `funding_for_liquidity(MAX_LIQUIDITY, n)` with the new error
   `FundingAboveMaximum` (6042; `NotImplemented` is now 6043). Above it the
   LMSR clamps `b` and the excess would never reach the reserve or the
   creator. The specification sets no maximum (§16.3).
3. **`revoke_creator` on a revoked creator** fails with `CreatorNotActive`
   instead of succeeding silently.
4. **Unfunded markets** settle from their record like any other: a void
   record gives SettledVoided with an empty pool; an outcome gives
   SettledResolved with nothing to pay. Neither has a vault, so
   `withdraw_liquidity` and `claim_fees` have nothing to move.
5. **`cancel_market`** returns the vault balance minus `accrued_fees`
   (rounding dust included) and sets `creator_leftover = 0`; the fees stay for
   `claim_fees`. It does not set `settled_at`.
6. **`redeem` and `claim_refund`** close the whole position (`claimed`) and
   add `received − Σ cost basis` to `realised_result`; share and cost-basis
   figures stay as a record.
7. **Fee split.** Creator part `floor(fees × share / 10_000)`, application
   part the remainder, so the two always add up to `accrued_fees`.

### Open points

1. **Rounding dust.** `creator_leftover` is `reserve − q[w]` (resolved) or
   `pool − total cost basis` (void), as the handler contracts say. The
   surplus that rounding leaves in the vault outside the reserve (the LMSR
   `Quote::dust`, a few base units per trade) is not paid to anyone. The
   `trayse-lmsr` documentation calls it "the creator's at the end". A
   sweep after every claim, or folding it into the leftover, needs a
   decision.
2. **INV-11 wording.** §27 says "the amount credited to reserve is at least
   the exact cost". The stored reserve is `ceil(C_up(q))` after every trade,
   so the reserve *increase* of one trade can be a few base units below
   `C(q') − C(q)` when the previous reserve was already rounded up. What
   holds, and what the tests now check, is that the trader's net charge
   (all of which enters the vault) is at least the exact cost, and the
   reserve after every trade is at least `C(q')`. **[Proposed]** reading;
   it needs founder confirmation.

## Interface review (exit gate, Phase 1.5)

| §21.4 instruction | Present | Notes |
|---|---|---|
| `initialize` | Yes | Upgrade authority only |
| `set_config` | Yes | Collateral mint not changeable |
| `set_pause` | Yes | |
| `grant_creator` | Yes | Creates or reactivates |
| `revoke_creator` | Yes | |
| `create_channel` | Yes | |
| `approve_member` | Yes | Owner pays rent |
| `remove_member` | Yes | Positions untouched |
| `leave_channel` | Yes | |
| `create_market` | Yes | CPI `register_resolution` |
| `fund_market` | Yes | Creates the vault |
| `approve_trader` | Yes | Creator pays rent; private only |
| `revoke_trader` | Yes | |
| `cancel_market` | Yes | CPI `cancel_resolution`; all `q` zero is a constraint |
| `buy` | Yes | Access accounts derived from market/channel and signer |
| `sell` | Yes | No pause, no access (P9) |
| `settle_market` | Yes | Typed record read; Final is a constraint |
| `redeem` | Yes | Settles first if needed; P9 |
| `claim_refund` | Yes | Settles first if needed; P9 |
| `withdraw_liquidity` | Yes | |
| `claim_fees` | Yes | Creator or app share |

Added beyond §21.4: `register_integrator`.

| §21.3 account | Present | Notes |
|---|---|---|
| AppConfig | Yes | Plus integrator-authority bump, fee destination, price band |
| Creator | Yes | Plus counters and times; `bond_amount` 0 |
| Channel | Yes | |
| ChannelMember | Yes | |
| Market | Yes | Plus commitments, terms snapshot, void snapshot, creator leftover, fee-claim flags |
| MarketAccess | Yes | |
| Position | Yes | |
| Vault | Yes | SPL token account, authority the Market PDA |
| Bond vault | Seed only | R12 not decided; never created |

### Open points (spec gaps, not settled here)

1. **Void dust when the refund factor is below 1.** Each refund rounds down, so
   `refund_pool − Σ refunds` is a few base units, known only after the last
   claim. `creator_leftover` is set at settlement to `pool − total` floored at
   0, so this dust has no withdrawal path. Likewise winnings and refunds that
   are never claimed (no deadline, §16.9) stay in the vault. INV-16 ("funds are
   never permanently stuck") needs a rule: a sweep after a deadline, or a
   last-claimant rule.
2. **Unfunded market after its cut-off.** *Resolved in review (6 Dec 2026),
   [Proposed]:* `settle_market` accepts an Unfunded market once its record is
   Final and moves it to SettledVoided with an empty pool, so its state always
   closes.
3. **Scope of the pause.** §21.4 says it affects "creation, funding and
   buying". Read as `create_market`, `fund_market` and `buy`; `create_channel`,
   approvals and `grant_creator` are not paused.
4. **Revoked creators and existing markets.** §21.4 names only "market creator"
   for funding, approvals, cancelling and withdrawals, so a revoked creator can
   still do these for markets they already created. Whether revocation should
   also block `fund_market` or approvals is not stated.
5. **Channel closing.** `Channel.status` exists (§21.3) but §21.4 has no
   instruction to close a channel.
6. **Rent recovery.** No instruction closes `MarketAccess`, `ChannelMember`,
   `Position` or vault accounts; creators pay rent per approval (§21.8) with no
   way back.
7. **`restricted` evidence flag.** *Resolved in review (6 Dec 2026):*
   §13.4 makes a private market's evidence readable only by those who can see
   the market, so `create_market` rejects a private market with
   `restricted = false` (`PrivateMustBeRestricted`). Public markets may still
   choose either.
8. **Sell fee.** §16.6 mentions "the fee" on sales; the interface assumes the
   same rate as buys.
9. **`withdraw_liquidity` on Cancelled** overlaps with `cancel_market`, which
   already returns the funding (§21.4 lists both). For a cancelled market it
   pays at most dust; an unfunded cancelled market has no vault.
   *Review fix (6 Dec 2026), [Proposed]:* a market that traded and was sold
   back to zero shares can be cancelled with fees accrued. `cancel_market`
   returns the vault balance minus `accrued_fees`, and `claim_fees` accepts
   Cancelled, so Trayse's fee share is never paid to the creator.
10. **Who may trigger the app fee claim.** §21.4 says the admin. The
    destination is fixed, so it could be permissionless; kept admin-only.
11. **Transaction size of `create_market`.** 16 accounts plus 225 bytes of
    arguments fits a legacy transaction, but with a compute-budget instruction
    and a registrar signature it is close to 1,232 bytes; clients should use an
    address lookup table. Stage 2 should measure it.
12. **IDL argument names.** Handler parameters follow the Resolution program's
    `_name` convention, so IDL argument names carry a leading underscore
    (`_args`, `_wallet`) into generated clients. Both programs would need the
    same change.
13. **Resolution program address.** `AppConfig.resolution_program` is recorded,
    but the enforced ID is compiled in by `declare_program!`; moving to a new
    Resolution program needs a Markets upgrade and a refreshed IDL.
14. **Void refunds can be gamed (Stage 1 security review, 7 Dec 2026; needs
    a founder decision before 3.1).** Average-cost basis removes basis in
    proportion to shares sold, but an LMSR sale always gives up the dearest
    shares, so buy-then-partly-sell leaves a recorded basis above the money
    still at risk. If a void is foreseeable (e.g. a postponed match) a trader
    profits from the refund at the creator's expense. Example, b = 1000,
    N = 2: buy 4,595 A, sell 2,000 back for 1,938.06; basis 2,209.23 against a
    direct cost of 1,973.84; full refund on void; trader +235.38, creator
    leftover 693.15 → 457.77. The bound is the creator's funding b·ln N. This
    contradicts §16.9 ("trading just before a void gains nothing") and T24.
    Options: refund net cash paid in (paid − received, floored at 0); or cap
    each holder's total received at total paid; and separately, whether trading
    halts once a void is known.
15. **Private markets on price templates expose their question (Stage 1
    security review, 7 Dec 2026; needs a decision).** On-chain-verified
    templates store feed, strike and exponent in clear on the public
    `Resolution` record, and nothing stops a private market from using one,
    so anyone can read "BTC/USD ≥ X at T" without approval. §24.1, §24.3 and
    §25.2 say private parameters stay off-chain. Options: reject private
    markets on on-chain-verified templates; or commit to the price parameters
    and reveal them at `resolve_with_pyth`; or list the case in §24.3.

IDL check: `idls/trayse_markets.json` is byte-identical to
`target/idl/trayse_markets.json`, and `idls/trayse_resolution.json` is still
byte-identical to `target/idl/trayse_resolution.json`.
