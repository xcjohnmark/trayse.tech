# Incident runbooks

First responses for the incidents in §29.2 of the specification, as they can be carried out on devnet today. Commands run from `packages/clients` with `CLUSTER=devnet` and the key named by `KEYPAIR` (on devnet one deployer key is governance, arbiter and Markets admin: see [authorities.md](authorities.md)). Each instruction checks its role on chain; the scripts only build and send it.

| Command | Instruction | Signer |
|---|---|---|
| `npm run ops -- status [resolver key ...]` | (read only) pause flag, roles, settings, resolver status | — |
| `npm run ops -- pause` / `unpause` | `set_pause` | Markets admin |
| `npm run ops -- posted-by <resolver key>` | (read only) records the key posted that are not final | — |
| `npm run ops -- remove-resolver <key>` / `add-resolver <key>` | `remove_resolver` / `add_resolver` | governance |
| `npm run ops -- open-review <market or record>` | `open_review` (bondless case; dispute window open; once per record) | arbiter |
| `npm run rule -- <market or record> <disputer or -> confirm \| correct <index> \| void <code>` | `rule_dispute`, then `settle_bond` for that disputer | arbiter (settle: anyone) |
| `npm run ops -- set-registrar <key>` | `set_config`, every other setting copied unchanged | governance |

Run on devnet on 8 Dec 2026: `status`, `posted-by`, `pause` then `unpause`, `add-resolver` then `remove-resolver` (a throwaway key), and `set-registrar` with the current registrar (config identical before and after). `open-review` and `rule` on a bondless case are tested in LiteSVM (`disputes.rs::open_review_without_bond`), not run on devnet; `rule` with a bonded dispute ran on devnet (see `deployments/`).

## Suspected program defect

1. `npm run ops -- pause`. This stops `create_market`, `fund_market` and `buy` only. Selling, redeeming, refunds, withdrawals and fee claims stay open, so holders can always exit.
2. Check whether an exit path is affected; if it is, say so publicly at once.
3. Prepare the fix and upgrade. On devnet the upgrade authority is one key; the multisig is phase 7.2.3.
4. `npm run ops -- unpause` once the fix is deployed. Post what happened.

## Resolver key compromise

1. `npm run ops -- remove-resolver <compromised key>`. A removed key's `post_outcome` is refused (`inv_09_resolver_powers.rs::adversarial_removed_resolver_rejected`).
2. `npm run ops -- posted-by <compromised key>` lists its records that are not final.
3. For each with the window open: `npm run ops -- open-review <record>`, check the outcome against the evidence, then `npm run rule -- <record> - confirm | correct <index> | void <code>`, with the reasons in `REASONS="..."`. If traders also filed disputes, run `rule` again with each disputer's address to settle their bonds.
4. Records already final cannot be changed on chain.
5. Switch the resolver service to the standby key (`RESOLVER_KEYPAIR=~/.config/solana/trayse/standby.json` for `trayse-signer`); the standby is already registered. Add a new standby with `add-resolver`.

## Wrong outcome discovered before final

`npm run ops -- open-review <market>` (or a trader's bonded dispute), then `npm run rule -- <market> <disputer or -> correct <index>` or `void <code>`. The ruling is final; its reasons are hashed on the record. Rule before the record's ruling deadline (the end of the dispute window plus the maximum ruling period), or anyone can expire it to void.

## Wrong outcome discovered after final

No on-chain remedy: final means final. Publish a post-mortem. Compensation is a policy decision not yet made (§29.2).

## Data provider outage

The football resolver needs two agreeing sources and a confirmation read; otherwise it escalates to a reviewer instead of posting (`trayse-resolver/tests/football_replays.rs`). The template's source-unavailable rule decides what the reviewer may post. If nothing is posted by the record's resolve deadline, anyone can `expire` it and holders get refunds. Price markets read Pyth only; if no valid update exists, the record waits for one or expires.

## Backend breach

1. The backend holds no key that can move market funds (`inv_08_backend_keys.rs`). On devnet the API holds only the registrar key, and the resolver service only the resolver key.
2. Rotate the registrar: create a new key, `npm run ops -- set-registrar <new key>`, restart the API with it. The old key's approvals are refused afterwards (`inv_14_registration_first.rs::negative_rotated_out_registrar_rejected`).
3. If the resolver host is affected too, follow "Resolver key compromise".
4. Private content and its exposure assessment wait for the application backend, which is not built.
