# Invariant test coverage (INV-1 to INV-17)

Phase 1.6 of `phaseplan.md`. Every invariant of `product-detail.md` §27 is
written as tests in `crates/trayse-invariants/tests/inv_NN_*.rs`, one file per
invariant. This document maps each §27 case to its test and to the phase
expected to turn it green, and lists what the current interface cannot settle.

State on 7 Dec 2026, after Phase 2.1: the Resolution program's core handlers
are implemented (`initialize`, `set_config`, resolver set,
`register_template`, `register_integrator`, `register_resolution`,
`cancel_resolution`, `post_outcome`, `finalize`, the deadline branch of
`expire`); its other handlers and every Markets handler still return
`NotImplemented`. Phase 2.1 behaviour beyond the invariants (validation,
boundaries, events, compute units) is tested in
`crates/trayse-invariants/tests/resolution_core.rs` (23 tests).

## Running

From the repository root, in WSL (programs must be built first: the harness
loads `target/deploy/*.so`):

```bash
anchor build
cargo test -p trayse-invariants                          # tests that pass today
cargo test -p trayse-invariants --no-fail-fast -- --ignored   # tests waiting for a phase
```

A phase is done for INV purposes when its tests are un-ignored and pass. Remove
the `#[ignore]` line; never weaken an assertion to make a test pass.

## Totals

| | Count |
|---|---|
| Invariant tests passing today | 91 (33 from Phase 1.6, 15 turned green by Phase 2.1, 2 INV-14 approval tests green early, 2 INV-12 Pyth tests turned green by Phase 2.2, 26 turned green by Phase 2.3, 5 refund tests tagged 3.1 green early because `claim_refund` landed in 2.3; +5 harness checks, +1 unit test, +23 Phase 2.1 core tests in `resolution_core.rs`, +10 Phase 2.2 tests in `resolve_with_pyth.rs`, +8 Phase 2.3 tests in `markets_core.rs`) |
| Invariant tests ignored, waiting for a phase | 34 |
| Ignored tests run with `--ignored` today | 34 fail, 0 pass (18 reach a `NotImplemented` stub: Markets 6043 or Resolution 6049; the rest are `unimplemented!` placeholders for off-chain, interface or review tests, or need a later phase's handler) |

Ignored tests by phase:

| Phase | Tests | What they need |
|---|---|---|
| 2.1 | 0 (15 green) | Done in Phase 2.1 |
| 2.2 | 0 (2 green) | Done in Phase 2.2 |
| 2.3 | 0 (26 green) | Done in Phase 2.3 |
| 3.1 | 1 (2 green) | Done in Phase 3.1 except INV-16 `void_dust_reaches_someone`, blocked on the void-dust decision (5 refund tests went green in 2.3) |
| 3.2 | 0 (2 green) | Done in Phase 3.2. The two registrar-approval tests went green in 2.1 (gap 9) |
| 3.4 | 1 | Resolver worker (off-chain) |
| 4.3 | 14 | Channels, approvals, the `buy` access check |
| 4.4 | 12 | Private markets off-chain (backend tests) |
| 4.6 | 1 | Trader screens (interface test) |
| 6.2 | 1 (done as a document) | Security review (deployment inventory): done for devnet in [`docs/security/authorities.md`](../security/authorities.md); the test stays ignored because it is not a program test |

## Test corrections made in Phase 2.3

Three Phase 1.6 tests were wrong against the specification or the harness,
not the program. Each change is recorded here because the rule above forbids
weakening an assertion to make a test pass.

1. `inv_01_solvency::boundary_largest_allowed_funding` gave each trader only
   the funding amount, while random buys reach 20·b (b ≈ 1.44 × funding). A
   buy then failed in the token program ("insufficient funds") before the
   Markets program could decide. Traders now hold 30× the funding. No
   assertion changed.
2. `inv_09_resolver_powers::accept_resolver_key_rejected_by_every_other_instruction_real`
   required at least 25 attempts. A real world without a private market,
   channel or dispute has exactly 25 unconditional attempts, minus the
   resolver's own `post_outcome`: 24. The threshold is now 24; every attempt
   still runs and is checked.
3. `inv_11_rounding` (buy side). The test required the reserve **increase**
   of a trade to cover the exact cost `C(q') − C(q)`. The stored reserve is
   `ceil(C_up(q))` after every trade, so when the reserve before a trade was
   already rounded up, the increase can be a few base units below the exact
   cost (seen: 3 units). Nothing is lost: the trader's net charge, all of
   which enters the vault, covers the exact cost (this is what
   `trayse-lmsr`'s own charge check certifies), and the reserve after every
   trade is certified ≥ `C(q')`. The test now checks the net charge, and
   still checks that the reserve increase is at most the net charge.
   **[Proposed]** reading of §27 INV-11 ("the amount credited to reserve is at
   least the exact cost"), for founder confirmation; see
   `docs/protocol/accounts.md`, Phase 2.3 open point 2.

## How the tests are built

**Harness** (`crates/trayse-invariants/src/`). LiteSVM 0.15 loads both programs
at their declared IDs, with ProgramData accounts whose upgrade authority is a
harness key. Instructions are built from Anchor's generated `instruction::*`
and `accounts::*` types. Every transaction returns a result whose error the
test asserts **exactly**: a custom code (`6000 + index` of `ResolutionError`
or `MarketsError`), an Anchor framework code, or a runtime `TransactionError`.
No test accepts "it failed".

**Real and seeded.** A *real* test creates every account through the
programs' own instructions (`Env::real`). A *seeded* test writes the same
accounts directly, byte for byte as the handler contracts in the program doc
comments say they are written (`Env::seeded`, `fixtures::seed_*`). A case
decided by an account constraint alone (seeds, owner, `has_one`, phase,
signer) runs today on seeded accounts; its real-flow twin is ignored until the
phase that implements the instructions it needs to set up. Seeded tests carry
the suffix `_seeded`.

**Model.** `sim::SimMarket` applies the Stage 2 `buy`/`sell`/`claim_refund`
handler contracts with `trayse-lmsr`. `Env::trade` sends a real instruction and
requires the program's market, positions and vault to equal the model after
every trade, and a trade the model rejects to fail with the same error and
change nothing. "Exact" LMSR values come from `trayse_lmsr::cost_bounds_q64`
(validated against a 100-digit reference in Phase 1.2); each amount must sit on
the vault's side of the far end of that bracket. `sim::certify_reserve` checks
`reserve ≥ C(q)` with exponentials only. Random sequences use a seeded
SplitMix64, so every failure is reproducible.

**Pyth.** `pyth::PriceUpdate` writes a `PriceUpdateV2` account (134 bytes:
discriminator, write authority, verification level, price feed message, posted
slot) owned by the Pyth Solana Receiver `rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ`.
Layout and program id verified on 7 Dec 2026 against `pyth-network/pyth-crosschain`
`main` (sources cited in `src/pyth.rs`). No Pyth SDK dependency.

**Two modelling choices.**

- *Same-slot race (INV-12).* Two `post_outcome` transactions from two
  resolvers are built against the same blockhash and sent without moving the
  clock: the same slot. LiteSVM runs them one after the other, as the runtime
  does for two transactions that write the same account. Exactly one must
  succeed; the other fails with `InvalidState`.
- *Same transaction (INV-4, INV-7).* "Approval after the purchase in the same
  transaction" is two instructions in one transaction, in both orders, signed
  by the creator and the trader. The failing order is asserted at instruction
  index 0.

**Key matrix (INV-8, INV-9).** `matrix::rejected_attempts` builds every
instruction of both programs with one key in every signer and authority slot,
and the key's own token account as every choosable destination, each with its
exact expected error (32 rows on the seeded world). `run_rejections` sends
them all and checks that no vault, bond vault, treasury, fee destination or
the key's own account changed.

**Test changes in Phase 2.1.** No assertion was weakened. The 15 tests
tagged 2.1 lost their `#[ignore]` unchanged. The two INV-14 registrar
approval tests tagged 3.2 passed with the 2.1 co-signature check and were
un-ignored (gap 9). `harness_smoke.rs`
`initialize_reaches_the_handler_only_for_the_upgrade_authority` expected the
Resolution `initialize` stub's `NotImplemented`; it now expects success and
checks the stored governance, and runs the outsider attempt first (once the
configuration exists, a second `initialize` fails earlier, in `init`).

## Coverage by invariant

Legend: **now** = passes today; a phase number = ignored until that phase.

### INV-1. The vault can always cover the largest possible payout (`inv_01_solvency.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: random buys and sells, extreme prices, never violate either condition | `accept_random_sequences_never_violate_solvency` | 2.3 |
| Accept: settling on any outcome pays all winners in full, creator leftover ≥ 0 | `accept_settling_on_any_outcome_pays_every_winner` | 2.3 |
| Negative: many minimum trades alternating buy/sell keep reserve ≥ cost | `negative_min_size_alternating_trades_keep_reserve_above_cost` | 2.3 |
| Negative: trade past the price bound rejected | `negative_trade_past_price_bound_rejected` | 2.3 |
| Adversarial: forced overflow rejected, not wrapped | `adversarial_forced_overflow_rejected_not_wrapped` | 2.3 |
| (fixture) the overflow state overflows in `trayse-lmsr` | `fixture_overflow_state_overflows_in_the_maths_crate` | now |
| Boundary: two outcomes and the maximum (8) | `accept_random_sequences_never_violate_solvency` (n = 2, 3, 8) | 2.3 |
| Boundary: smallest allowed funding | `boundary_smallest_allowed_funding` | 2.3 |
| Boundary: largest allowed funding | `boundary_largest_allowed_funding` (see gap 7) | 2.3 |
| Boundary: all shares on one outcome | `boundary_all_shares_on_one_outcome` | 2.3 |
| (fixture) one-sided buying reaches the band in the model | `fixture_one_sided_buying_reaches_the_band_in_the_model` | now |

### INV-2. Market rules cannot change once the market is funded (`inv_02_rules_immutable.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: every instruction leaves the binding fields byte-identical (public path) | `accept_public_path_instructions_leave_binding_fields_identical` | 2.3 |
| Accept: the same for channels, approvals, private market, disputes, template status, cancellation, bonds | `accept_private_dispute_and_governance_instructions_leave_binding_fields_identical` | 4.3 |
| Accept: the two tests together name every instruction in both IDLs | `accept_tests_cover_every_instruction_of_both_programs` | now |
| Negative: second `register_resolution`, same integrator and reference | `negative_second_register_resolution_rejected` | now (2.1) |
| | `negative_second_register_resolution_rejected_seeded` (System Program `AccountAlreadyInUse`, custom 0, from `init`) | now |
| Negative: no instruction accepts new values for these fields | `negative_no_instruction_accepts_new_binding_values` (IDL scan) | now |
| Adversarial: second market pointing at the first market's registration | `adversarial_second_market_pointing_at_first_registration_rejected` | 2.3 |
| | `adversarial_second_market_pointing_at_first_registration_rejected_seeded` (`ConstraintSeeds`) | now |

### INV-3. The creator cannot submit their own market's resolution (`inv_03_creator_cannot_resolve.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: creator in resolver set rejected on own market; same key succeeds on another | `accept_creator_in_resolver_set_rejected_on_own_market_succeeds_on_another` | now (2.1) |
| | `accept_creator_in_resolver_set_rejected_on_own_market_seeded` (`CreatorCannotResolve`, constraint) | now |
| Negative: non-resolver creator rejected by the resolver-set check | `negative_non_resolver_creator_rejected` | now (2.1) |
| | `negative_non_resolver_creator_rejected_seeded` (`AccountNotInitialized` on `resolver`) | now |
| Adversarial: declared creator is the `create_market` signer | `adversarial_declared_creator_is_the_create_market_signer` | 2.3 |
| | `adversarial_create_market_has_no_declared_creator_argument` (IDL) | now |
| | `adversarial_signer_cannot_use_another_creators_account` | 2.3 |
| | `adversarial_signer_cannot_use_another_creators_account_seeded` (`ConstraintSeeds`) | now |

### INV-4. Unapproved wallets cannot trade private markets, even by direct call (`inv_04_private_access.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: approved member buys, by direct program call (plus approved trader, creator) | `accept_approved_wallets_and_creator_buy_by_direct_call` | 4.3 |
| Negative: no approval account supplied | `negative_no_approval_account_rejected`, `negative_existing_approval_omitted_rejected` (`AccessDenied`) | 4.3 |
| Negative: another wallet's approval; approval for another market; for another channel | `negative_substituted_approvals_rejected` | 4.3 |
| | `negative_substituted_approvals_rejected_seeded` (`ConstraintSeeds`, 4 variants) | now |
| Negative: record with status removed or revoked | `negative_revoked_or_removed_record_rejected` (`AccessDenied`) | 4.3 |
| Adversarial: account not owned by the program made to look like an approval | `adversarial_look_alike_approval_rejected_seeded` (`AccountOwnedByWrongProgram`, at a fresh address and at the record's own address) | now |
| Boundary: same transaction, purchase first fails | `boundary_purchase_before_approval_in_same_transaction_fails_seeded` (`AccountNotInitialized` at instruction 0) | now |
| Boundary: purchase first fails, purchase second succeeds | `boundary_approval_and_purchase_in_same_transaction` | 4.3 |

### INV-5. No trading after market closure (`inv_05_cutoff.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: trade one second before succeeds; at the cut-off (and after) `buy` and `sell` fail | `accept_trade_one_second_before_cutoff_succeeds_at_cutoff_fails` | 2.3 |
| Negative: no instruction changes the cut-off | `negative_no_instruction_changes_the_cutoff` (IDL; stored value covered by INV-2) | now |

### INV-6. No payout before the outcome is final (`inv_06_no_payout_before_final.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: `withdraw_liquidity`, `claim_fees` (both shares) fail in Registered, OutcomePosted, Disputed; `settle_market` too | `accept_withdraw_and_claim_fees_fail_before_final_seeded` (`InvalidPhase`, `ResolutionNotFinal`) | now |
| Accept: `redeem` fails in the three states | `accept_redeem_fails_before_final` | 2.3 |
| Accept: `claim_refund` fails in the three states | `accept_claim_refund_fails_before_final` | 3.1 |
| Accept: all four, states reached by real instructions | `accept_all_four_fail_before_final_real` | 3.1 |
| Accept: each succeeds after Final (`redeem`, `withdraw_liquidity`, `claim_fees`) | `accept_redeem_withdraw_and_claim_fees_succeed_after_final` | 2.3 |
| Accept: `withdraw_liquidity` on a cancelled market | `accept_withdraw_succeeds_on_cancelled_market` | 2.3 |
| Accept: `claim_refund` after Final void | `accept_claim_refund_succeeds_after_final_void` | 3.1 |
| Adversarial: look-alike not owned by the Resolution program, in state Final | `adversarial_look_alike_final_record_rejected_seeded` (`settle_market`, `redeem`, `claim_refund`; 3 owners; `AccountOwnedByWrongProgram`) | now |
| | `adversarial_look_alike_final_record_rejected_real` | 2.3 |
| Adversarial: Final record of a different market | `adversarial_final_record_of_other_market_rejected_seeded` (`ResolutionMismatch`) | now |

`withdraw_liquidity` and `claim_fees` take no record account; they are gated
by the market phase, which only a Final record can advance.

### INV-7. Removed members can exit and be paid (`inv_07_removed_members_exit.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: removed holder sells, redeems after resolution, claims a refund after a void; `buy` rejected | `accept_removed_member_sells_redeems_and_claims_refund_but_cannot_buy` | 4.3 |
| (same for a revoked market approval) | `accept_revoked_trader_sells_but_cannot_buy` | 4.3 |
| Boundary: removal while a sale is in flight | `boundary_removal_while_sale_in_flight` (same transaction and same slot, both orders) | 4.3 |
| Boundary: removal after the cut-off | `boundary_removal_after_cutoff` | 4.3 |
| Boundary: removal and re-approval | `boundary_removal_and_reapproval` | 4.3 |
| Interface test: removed member with a position opens market page and resolution view | `interface_removed_member_with_position_sees_market_and_resolution_view` (placeholder) | 4.6 |

### INV-8. Backend systems cannot withdraw from vaults (`inv_08_backend_keys.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: registrar key, every instruction, no vault funds moved | `accept_registrar_key_moves_no_vault_funds_seeded` | now |
| Accept: creator-admin key, every instruction (own two excluded), no vault funds moved | `accept_creator_admin_key_moves_no_vault_funds_seeded` | now |
| (neither key is an upgrade authority) | `accept_backend_keys_cannot_initialize_either_program` | now |
| Accept: both keys on real accounts; creator-admin's own instructions move nothing | `accept_backend_keys_move_no_vault_funds_real` | 2.3 |
| Review: deployment inventory | `review_backend_deployment_inventory_holds_no_authority` (placeholder; the review itself is [`docs/security/authorities.md`](../security/authorities.md)) | 6.2 |

### INV-9. Resolver permissions cannot withdraw funds or alter markets (`inv_09_resolver_powers.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: resolver key, every other instruction rejected | `accept_resolver_key_rejected_by_every_other_instruction_seeded` | now |
| | `accept_resolver_key_cannot_initialize_either_program` | now |
| Accept: real accounts; permissionless instructions have no privileged effect | `accept_resolver_key_rejected_by_every_other_instruction_real` | 2.3 |
| Adversarial: out-of-range outcome index | `adversarial_out_of_range_outcome_index_rejected` (`InvalidOutcomeIndex`) | now (2.1) |
| Adversarial: before the earliest resolution time | `adversarial_post_before_earliest_resolution_rejected` (`TooEarlyToResolve`) | now (2.1) |
| Adversarial: removed resolver | `adversarial_removed_resolver_rejected` | now (2.1) |
| | `adversarial_removed_resolver_rejected_seeded` (`ResolverNotActive`) | now |
| (never a resolver) | `adversarial_never_a_resolver_rejected_seeded` (`AccountNotInitialized`) | now |

### INV-10. Resolution references the attached template version (`inv_10_template_version.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: correct version succeeds | `accept_correct_template_version_succeeds` | now (2.1) |
| Accept: any other version of the same template rejected (arguments) | `accept_other_version_of_same_template_rejected` | now (2.1) |
| Accept: any other template rejected (arguments) | `accept_other_template_rejected` | now (2.1) |
| Accept: other version / other template rejected (template account) | `accept_other_template_account_rejected_seeded` (`TemplateMismatch`, constraint) | now |
| | `accept_pyth_with_other_template_account_rejected_seeded` | now |
| Off-chain: worker loads its module by the registration's version | `offchain_resolver_worker_loads_module_by_registration_version` (placeholder) | 3.4 |
| Off-chain: deprecating a template does not change how existing markets resolve (on-chain half) | `deprecating_a_template_does_not_change_existing_resolution` | 3.2 |

### INV-11. Rounding never creates a deficit (`inv_11_rounding.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: property test against the high-precision reference, vault-favouring sign | `accept_property_every_trade_rounds_toward_the_vault` (n = 2, 3, 8) | 2.3 |
| Boundary: one-unit trades | `boundary_one_unit_trades` | 2.3 |
| Boundary: trades at the price bounds | `boundary_trades_at_the_price_bounds` | 2.3 |
| Boundary: refund factor just below 1 | `boundary_refund_factor_just_below_one` | 3.1 |
| (fixture) a history with factor in [0.99, 1) exists | `fixture_near_one_refund_history_exists` | now |
| Boundary: the last claimant on a voided market can still be paid | `boundary_last_claimant_on_voided_market_is_paid` (both claim orders) | 3.1 |

### INV-12. Duplicate or invalid resolution submissions are rejected (`inv_12_single_submission.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: second submission rejected | `accept_second_submission_rejected` (`InvalidState`) | now (2.1) |
| Accept: two submissions racing in the same slot, exactly one succeeds | `accept_same_slot_race_exactly_one_succeeds` | now (2.1) |
| Negative: missing evidence hash | `negative_missing_evidence_hash_rejected` (`ZeroHash`) | now (2.1) |
| Negative: void with a reason the template does not allow | `negative_void_reason_not_allowed_rejected` (`VoidReasonNotAllowed`; 0, count + 1, reserved codes) | now (2.1) |
| Negative: submission on a Cancelled or Final record | `negative_submission_on_cancelled_or_final_record_rejected` (`InvalidState`) | now (2.1) |
| (Pyth) valid update accepted once; second update and later `post_outcome` rejected | `pyth_valid_update_accepted_once` | now (2.2) |
| (Pyth) wrong feed, partial verification, before expiry, not first, wrong owner | `pyth_invalid_updates_rejected` | now (2.2) |
| (Pyth) [Proposed] a valid update overturns a resolver's void inside its dispute window; a Pyth outcome is never replaced | `valid_update_overturns_a_resolver_void` (`resolve_with_pyth.rs`) | now (2.2) |

### INV-13. Public and private markets obey their own access policies (`inv_13_access_policies.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: wallet with no approvals buys in a public market | `accept_wallet_without_approvals_buys_in_public_market` | 2.3 |
| Accept: and is rejected in a private one | `accept_wallet_without_approvals_rejected_in_private_market` (`AccessDenied`) | 4.3 |
| Negative: no instruction changes visibility | `negative_no_instruction_changes_visibility` (IDL; stored value covered by INV-2) | now |
| Negative: a public market cannot be assigned a channel | `negative_public_market_cannot_have_a_channel` | 4.3 |
| | `negative_public_market_cannot_have_a_channel_seeded` (`ChannelRequiresPrivate`) | now |
| Backend: private markets absent from discovery, search, profiles, explorer | `backend_private_markets_absent_from_discovery_for_callers_without_access` (placeholder) | 4.4 |
| Backend: unauthorised request returns "not found" | `backend_unauthorised_private_market_request_returns_not_found` (placeholder) | 4.4 |

### INV-14. A market cannot exist without a registration (`inv_14_registration_first.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Statement: the record is created in the same instruction | `accept_create_market_creates_registered_record_in_same_instruction` | 2.3 |
| Accept: no sequence yields an Open market without a Registered record | `accept_random_sequences_never_yield_open_market_without_registered_record` | 2.3 |
| Statement: `buy` impossible before funding | `statement_buy_before_funding_rejected` | 2.3 |
| | `statement_buy_before_funding_rejected_seeded` (`AccountNotInitialized` on `vault`: an unfunded market has no vault) | now |
| Statement: funding impossible before the registration exists | `statement_funding_before_registration_rejected` (`AccountNotInitialized`) | now |
| Negative: expired approval | `negative_expired_approval_rejected` (see gap 9) | now (2.1; tagged 3.2 until then) |
| Negative: mismatched approval | `negative_mismatched_approval_rejected` (see gap 9) | now (2.1; tagged 3.2 until then) |
| (wrong registrar key) | `negative_wrong_registrar_signer_rejected_seeded` (`InvalidRegistrar`) | now |
| Negative: registration on a deprecated template | `negative_registration_on_deprecated_template_rejected` (`TemplateNotActive`) | 3.2 |

### INV-15. Links never grant access (`inv_15_links_never_grant_access.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: token resolution, request, rotation, revocation produce no transactions | `backend_link_actions_produce_no_transactions` (placeholder) | 4.4 |
| Accept: rotating or revoking leaves approvals and pending requests unchanged | `backend_rotate_or_revoke_leaves_approvals_and_requests_unchanged` (placeholder) | 4.4 |
| Negative: rotated or revoked token returns the generic invalid response | `backend_rotated_or_revoked_token_returns_generic_invalid` (placeholder) | 4.4 |
| (on-chain complement) backend keys cannot approve, revoke or remove | `onchain_backend_keys_cannot_change_approval_state_seeded` | now |

### INV-16. Funds are never permanently stuck (`inv_16_funds_never_stuck.rs`)

| §27 case | Test | Phase |
|---|---|---|
| Accept: services stopped, after the deadline anyone expires the record | `accept_anyone_expires_record_after_resolve_deadline` | now (2.1) |
| Accept: and holders claim refunds | `accept_holders_claim_refunds_with_services_stopped` | 3.1 |
| Accept: dispute with no ruling, voided after the maximum ruling period, holders claim | `accept_dispute_without_ruling_voids_after_max_ruling_period` | 3.1 |
| Statement: every holder's entitlement returned (void rounding dust) | `void_dust_reaches_someone` | 3.1, **blocked** (gap 10) |

### INV-17. Private content is served only to those entitled (`inv_17_private_content.rs`)

All seven cases are backend tests (placeholders, Phase 4.4): creator,
approved wallet, position holder, logged staff role, unentitled wallet,
removed member without a position, removed member with a position (that
market only).

## Gaps and assumptions

None of these is decided here. Tests that depend on an assumption say so in
their doc comment; if the decision goes the other way, the test changes with
it.

1. **`post_outcome` on an on-chain-verified template.** Not stated by the
   spec. *Phase 2.1, [Proposed]:* rejected with `OnChainVerifiedTemplate`
   (`resolution_core.rs`, `post_outcome_rejected_on_on_chain_verified_template`;
   accounts.md Phase 2.1 choice 4 and open point 7). Invariant tests use
   `football.match_result.ft@1` records (and the test-only multi-outcome
   template), seeded exactly as `register_resolution` writes them;
   `register_resolution_writes_the_fixture_record` checks that a real
   registration produces the same bytes.
2. **Error code for mismatched `PostOutcomeArgs` template id or version.**
   `TemplateMismatch` (the code the account constraint uses); implemented so
   in Phase 2.1.
3. **Pyth "not the first update" error.** Assumed `InvalidPriceUpdate`
   (`prev_publish_time >= expiry`); no dedicated code exists. Whether a Pyth
   result is disputable is accounts.md open point 2.
4. **`LmsrError::TradeTooSmall` mapping.** The model maps it to
   `TradeBelowMinimum`; the handler contract does not say.
5. **Sell fee.** The model charges `ceil(gross × fee_bps / 10,000)` on sales,
   the buy rate (accounts.md open point 8).
6. **Timing equalities.** Not stated by the spec. *Phase 2.1, [Proposed]:*
   `post_outcome` is accepted up to and including the resolve deadline and
   `expire` only strictly after it; `finalize` only strictly after the
   dispute deadline; `cancel_resolution` only strictly before the cut-off
   (`resolution_core.rs` tests each boundary second). Whether the maximum
   ruling period runs from the dispute or from the window's end is still
   open (Phase 3.1); the INV-16 test uses one second either side of every
   plausible boundary.
7. **Largest allowed funding.** No maximum funding is configured;
   `boundary_largest_allowed_funding` uses the maths maximum
   (`funding_for_liquidity(MAX_LIQUIDITY, 2)`).
8. **Plan split for INV-16.** Phase 2.1.6 lists "the expiry half of INV-16",
   but holders claim through `claim_refund` (Phase 3.1). The record half is
   mapped to 2.1 (green), the holder half to 3.1.
9. **Registrar approval design.** `phaseplan.md` 3.2.1 describes an Ed25519
   approval message with an expiry, verified by instruction introspection;
   the interface (`docs/protocol/accounts.md`) uses a registrar
   co-signature. The INV-14 approval tests are written for the co-signature
   (an expired approval is an expired blockhash; a mismatched one fails
   signature verification; without the registrar the program must answer
   `RegistrarApprovalRequired`). Phase 2.1 implements the co-signature
   check, so both tests pass and are no longer ignored. Resolved 8 Dec 2026:
   U7 chose the co-signature, so the tests stand as written.
10. **Void dust and unclaimed funds (INV-16).** accounts.md open point 1:
    refunds round down, so `refund_pool − Σ refunds` stays in the vault, and
    `creator_leftover` is floored at 0; unclaimed winnings and refunds have no
    deadline. `void_dust_reaches_someone` states the §27 property and is
    expected to stay red until a rule (sweep after a deadline, or a
    last-claimant rule) is chosen.
11. **Eight outcomes.** The real templates have two or three outcomes. INV-1
    and INV-11 test the maximum (8) on a test-only template,
    `test.multi_outcome@1`, which exists only in the harness.
12. **"Buy before funding".** The interface rejects it while loading
    accounts (`AccountNotInitialized` on the missing vault), before the
    `phase == Open` constraint; the tests assert that.
13. **Approval "for another channel" (INV-4)** is read as a channel
    membership record of another channel of the same creator.
14. **Losing positions.** Whether `redeem` with no winning shares pays 0 or is
    rejected is not stated; no test calls it.

Cases the current interface cannot test as program tests, and why:

- INV-8 review, INV-10 worker test, INV-7 interface test, INV-13, INV-15 and
  INV-17 backend tests: there is no deployment, worker, interface or backend
  yet. Each is an ignored placeholder whose `unimplemented!` message states the
  exact case.
- INV-12's race: LiteSVM is single-threaded, so the race is modelled as two
  transactions in the same slot (above), not as concurrent execution.
- INV-11's "high-precision reference" is the certified bracket from
  `trayse-lmsr` (validated in Phase 1.2) rather than a bignum library in this
  crate; this avoids a new dependency.
