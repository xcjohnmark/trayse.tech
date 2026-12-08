# Pyth: settling on the price at a past moment (Phase 2.2.1)

**Question (U4, spec §14.2, §30.1).** Can a Solana program verify the Pyth price at an exact past time, as the `crypto.price_at_time.*@1` templates assume? The rule is "the first update at or after `expiry_utc`", identified by `prev_publish_time < expiry ≤ publish_time`.

**Answer: yes, for the crypto feeds the templates allow, with one part still to observe on devnet.** Every fact below was observed or read on 7 December 2026.

## 1. What Pyth's documentation says now

Read on 7 Dec 2026 from `docs.pyth.network/price-feeds/core/upgrade/preparing/solana` and `docs.pyth.network/pro/contract-addresses`:

- **API key.** Hermes needs a key, sent as `Authorization: Bearer <key>`. Requests without one return `401 unauthorized`, which we observed. The docs say `hermes.pyth.network` and `pyth.dourolabs.app/hermes` serve the same API. Both answered with our key.
- **Unchanged.** The docs state that "the Hermes API and the contract interface did not change" with the 26 August 2026 upgrade.
- **Receiver programs.** There are two Solana receiver programs:
  - **Pyth Core** at `rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ`, upgraded in place on 26 August 2026.
  - **Pyth Core Compatible** at `rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp`, which has the same interface.

  The docs say both work, and they don't say which one an integrator should require. The program accepts either as the owner of a `PriceUpdateV2` account. This is **[Proposed]**.
- **Not covered.** The pages read do not describe the `PriceUpdateV2` layout or `prev_publish_time`. The layout the program parses was checked against Pyth's SDK source (see `programs/trayse-resolution/src/pyth.rs`), and the mock in the test suite is written byte for byte from it.

Python's default `User-Agent` was refused by the endpoint. Any client must send its own `User-Agent`.

## 2. Observation: the historical endpoint returns the first update at or after T

**Method.** We sent `GET /v2/updates/price/{T}?ids[]=<feed>&parsed=true` to `pyth.dourolabs.app/hermes` with our key, for the three allowlisted feeds (BTC/USD, ETH/USD and SOL/USD). Run at Unix time `1796649577`. The script is reproducible from this description: fetch, then compare `parsed[0].metadata.prev_publish_time` and `parsed[0].price.publish_time` with `T`.

Each feed was queried at six requested times `T`:
- 1 hour ago, on a whole second
- 1 hour ago plus 1 s
- 1 day ago plus 37 s
- 7 days ago
- 7 days ago plus 13 s
- 10 minutes ago plus 59 s

| Feed | Requests | `prev_publish_time < T ≤ publish_time` | `publish_time − T` | Exponent | Update size |
|---|---|---|---|---|---|
| BTC/USD | 6 | 6 of 6 | 0 s in every case | −8 | 631 bytes |
| ETH/USD | 6 | 6 of 6 | 0 s | −8 | 631 bytes |
| SOL/USD | 6 | 6 of 6 | 0 s | −8 | 631 bytes |

Example (BTC/USD, `T = 1796645977`):
- `publish_time = 1796645977`
- `prev_publish_time = 1796645976`
- `price = 4738726540686`, with exponent −8, which is 47,387.27 USD
- `conf = 2596059314`
- slot `35932919540`

Further probes:
- **Requesting a timestamp exactly equal to a returned `publish_time`** returns that same update. The rule's "at or after" is inclusive, as the template says.
- **A timestamp in the future** (`now + 3600`) returns `404`: "Timestamp is too recent or in the future". The resolution service must wait until the expiry has passed before fetching. The program also refuses any submission before `earliest_resolution`.

**Conclusions.**
1. **Cadence.** Since the upgrade, these crypto feeds publish every second, with `prev_publish_time = publish_time − 1`. For any whole-second expiry, the endpoint returns exactly the one update that satisfies `prev_publish_time < expiry ≤ publish_time`. The program's "first update" check accepts it and rejects every later update.
2. **No stale price.** All three feeds use exponent −8, but the program does not rely on that. It compares `price × 10^exponent` with the stored `strike × 10^strike_expo` exactly, for any pair of exponents (`pyth::cmp_scaled`, with tests against a big-number reference).
3. **Price window.** The 300-second window in the templates (`expiry ≤ publish_time ≤ expiry + 300`) was never needed in these samples, because the lag was 0 s every time. It still guards against a feed that pauses.

## 3. What is still unobserved

- **Posting on devnet.** The update has not yet been posted through the receiver on devnet with the program reading it. This development machine's devnet wallet holds 0 SOL. This is done in Phase 2.5.3, where the scripted path posts a real Hermes update and calls `resolve_with_pyth` on devnet. Until then, on-chain acceptance is proven only against the byte-exact mock in LiteSVM.
- **Which receiver devnet uses.** The Pyth SDK the scripts use will show which of the two receivers owns a devnet-posted update. Both are accepted.
- **Non-crypto feeds.** Equities and metals have market hours, and their behaviour when closed is unknown (U11). No template uses them.

## 4. Status

U4 is answered **yes** in §30.1 of the specification, with the devnet posting caveat above.

## 5. Rehearsal on a devnet fork (8 December 2026, phase 2.5.3)

`packages/clients/scripts/full-path.ts` ran end to end on Surfpool 1.9 forked from devnet (`FORK=devnet scripts/local-network.sh`). Surfpool cloned Pyth's receiver and Wormhole programs and accounts from devnet on first use. The run used both Trayse programs, built at `5d8f420`:

- **Market.** BTC/USD ≥ 47,110 at expiry `1796701785`. Two traders took opposite sides and each sold a third back.
- **Update.** Hermes's historical endpoint returned `publish_time 1796701785`, `prev_publish_time 1796701784` (lag 0 s) and price `4712016036109e-8`.
- **Posting.** Pyth's SDK (`@pythnetwork/pyth-solana-receiver` 0.17.0) posted the update fully verified in two transactions. The resulting `PriceUpdateV2` account is owned by **`rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ` (Pyth Core)**. This answers the question in §3 of which receiver the devnet tools use.
- **Settlement.** `resolve_with_pyth` posted outcome 0 (Yes). After the dispute window, `finalize` ran, and both `redeem` calls and `withdraw_liquidity` followed. The winner's account ended at 26.11 test USDC and the loser's at 13.34. The vault was left holding the accrued fees (267,477) plus 3 units of rounding dust.
- **Dispute window.** The window was a 60-second test override (`DISPUTE_WINDOW_SECONDS`, **[Proposed]**, test networks only).

This was a local fork, not devnet itself. The same script with `CLUSTER=devnet` is the 2.5.3 check, which still needs devnet SOL.
