# Trayse

**Prediction markets whose rules are fixed before trading starts, and whose outcome the creator can't touch.**

Trayse is a resolution protocol for prediction markets on Solana, and the trading app built on it. Every market is bound on chain to a published, versioned rule template before any money goes in. The program rejects an outcome posted by the market's own creator. For crypto-price markets, the program reads the Pyth price itself, so nobody has to be trusted to say what the price was.

Built for the Solana Perps and Prediction Markets hackathon (build areas: resolution and oracles; tools for creating markets). **Everything in this repository was built during the hackathon**: the first commit is 4 December 2026. It runs on **devnet**. Nothing is audited.

| | |
|---|---|
| Live demo (devnet) | Protocol website: **https://trayse.tech** (how it works, [templates](https://trayse.tech/templates), [resolution explorer](https://trayse.tech/explorer), [developers](https://trayse.tech/developers), [security](https://trayse.tech/security)). Trading app: **https://app.trayse.tech** |
| Pitch video | *link added at submission* |
| Technical walkthrough | *link added at submission* |
| Example integrator (devnet) | [`4e8uaDsA…qYJE`](https://explorer.solana.com/address/4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE?cluster=devnet), an outside program that uses the protocol through its public interfaces only ([`examples/integrator`](examples/integrator)) |
| Programs on devnet | Resolution [`8tu1BiEA…ZyiC`](https://explorer.solana.com/address/8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC?cluster=devnet) · Markets [`i9peEgj1…pUUc`](https://explorer.solana.com/address/i9peEgj1KkjXARB9y7uZLuFpg8sgvyqrJcm1kTCupUc?cluster=devnet) |

---

## The problem

A prediction market is only as good as the way it decides who won, and that is where markets keep breaking:

- **Rules that are ambiguous, or change after money is in.** Most big resolution fights start with rule text that didn't anticipate what happened. If someone can "clarify" a rule mid-market, they can move the outcome.
- **Creators who decide their own markets.** On open-creation platforms, the person who earns from a market, and may hold a position in it, often also declares the result.
- **Every new prediction-market app rebuilds resolution alone**: rules, data, a resolver, disputes and evidence, before its first market can be trusted.

## What Trayse does

1. **Versioned rule templates.** A template defines one market type completely: the settlement rule, the data source, timing, what happens exactly at the strike, and when the market is voided.
2. **Questions are built from fields, never typed.** The creator picks a template, an asset from the template's allowed feeds, a level and a time. The question is generated from those fields, so it can't say anything the settlement rule doesn't do.
3. **Rules locked on chain.** At registration the template version and a hash of the market's parameters are stored on chain and can't change. In the app, **"Verify rules"** re-hashes the published template in your browser (RFC 8785 canonical JSON, SHA-256, the protocol's own code compiled to WebAssembly) and compares it with the on-chain hash.
4. **The creator can't resolve.** Only an authorised resolver can post an outcome, the program rejects a post signed by the market's creator, and the resolver's authority can't move funds.
5. **Trustless price settlement.** At expiry, *anyone* can submit the signed Pyth price update. The program checks it (owner, full verification, the feed, and that it is the first price at or after expiry) and derives the outcome itself.
6. **Disputes and a public record.** Every outcome opens a dispute window. A disputer posts a bond; an arbiter confirms, corrects or voids; the bond is returned or forfeited. If no ruling arrives in time, or nobody posts an outcome at all, anyone can expire the market as a void, so funds are never stuck.
7. **Solvency enforced by maths.** The market maker is an LMSR in fixed-point arithmetic with directed rounding: every result rounds in the vault's favour, and the program checks after every trade that the vault covers the largest possible payout.

Creators can trade their own markets like anyone else, because they can't decide how those markets resolve.

```mermaid
flowchart LR
  A[Creator picks template<br/>+ fills fields] --> B[Question generated<br/>from fields]
  B --> C[Registered on chain:<br/>template version +<br/>parameter hash]
  C --> D[Trading<br/>LMSR, USDC]
  D --> E[Expiry]
  E --> F[Anyone submits Pyth update;<br/>program derives outcome]
  F --> G[Dispute window<br/>bond · arbiter ruling]
  G --> H[Final]
  H --> I[Winners redeem,<br/>or refunds on void]
```

## Why Solana

- **Pyth publishes signed price updates natively on Solana**, which is what makes on-chain, trustless settlement possible.
- **Rules are enforced by programs, not websites.** The creator ban, resolver permissions and solvency checks run on chain, whatever client calls them.
- **Fees are low enough for small trades**, and markets settle in USDC, which is liquid on Solana.

---

## What works now (with proof)

### On devnet

Both programs are deployed at their fixed addresses, and full market lifecycles have run on devnet with real Pyth prices. Every signature is recorded in [`deployments/`](deployments/).

| Path | Market | What happened | Key transactions |
|---|---|---|---|
| Create → trade → trustless settlement → redeem | [`FdmmzLF3…R6sr`](https://app.trayse.tech/markets/FdmmzLF3eVvR6Rw4t4CKeh7Ji15RXZoMumWYjuHwR6sr) | Two traders bought and sold. The Hermes BTC/USD update published exactly at expiry was posted through Pyth's receiver; `resolve_with_pyth` derived **Yes** (47,701.44 ≥ 47,580); finalised after the dispute window; both traders redeemed; the creator withdrew the remainder. | [create](https://explorer.solana.com/tx/37Ym2PhNqqoxZrVKwBRQ3VbvBBZXiVbHxaZREkZog5zPPzSd9L92tCdrEAwAk8RwShAH2wFWiTzd1L3uERcAHLT1?cluster=devnet) · [resolve_with_pyth](https://explorer.solana.com/tx/5nAaPC4AdX6aSeAfqJXa61eo82fxhywwfVmvmt4fUt7CGVRUpH9Enj7t26Kk1xef4dhhRFSkYQF5sEFn5LzVE9N2?cluster=devnet) · [finalize](https://explorer.solana.com/tx/4kLiDZxt2PBbbVmRDoSer4sYAaissjHvQnxmKCgVX9A1ZLyDQLebdPuth81ZcT8i7uYQmfFL25U32NacAwTNKnBQ?cluster=devnet) · [redeem](https://explorer.solana.com/tx/Nv8nzTYBndkxpdbzTstBi2wqWRBmmmnMvDREXfjFXSXaFJM1DeVVXMYFHkTB47CjkDt37G3KYW31xB7XKUDu3Zz?cluster=devnet) |
| The same path through the **web app**, with two in-browser test wallets | [`BmF4TNKu…TDE`](https://app.trayse.tech/markets/BmF4TNKukE38psAUzKCBfKxmVdtddCJVqPZeCZubbTDE) | Created and funded through the creator flow, traded from two wallets, settled (BTC 47,427.44 < 47,458, so **No**), redeemed. Every balance matched the WebAssembly quote from `trayse-lmsr` to the smallest unit. | [market account](https://explorer.solana.com/address/BmF4TNKukE38psAUzKCBfKxmVdtddCJVqPZeCZubbTDE?cluster=devnet) (its transaction history) |
| Dispute, arbiter **confirms** | [`26b5xcYM…vaB6`](https://app.trayse.tech/markets/26b5xcYMRET4yT9Wa6BtVfGui8PzqTQzVraYqWjMvaB6) | Pyth settled No; a disputer posted a 50 USDC bond; the arbiter confirmed; the bond was forfeited to the treasury. | [dispute](https://explorer.solana.com/tx/4os7bQ1WVGZhE1jRVzXVniExgiFrULeMhkgLsJYSK4T61cUS76pCmebahpQUoUZE5Sz7kj9SeNx6UBsvR6SqiZUh?cluster=devnet) · [rule_dispute](https://explorer.solana.com/tx/5MXWSEY1aEQ76hsW9rKPET4VpggLRUaJU15E9Twnrj2ucfhDqFVTMSQM5iryCZiUZKALVBrwz8BWEHwCKDAAVfr9?cluster=devnet) · [settle_bond](https://explorer.solana.com/tx/4zjgtA4EKVB2egQHDYrBYAoANGb12weH3HjQB8jJpyvHX37sd4NGhAK7JE2MUtEa55XYHi6AGFZEWNwSdGuAZLoc?cluster=devnet) |
| Dispute **filed in the web app** | [`5p7PYxLR…hkHQ`](https://app.trayse.tech/markets/5p7PYxLR2PEbYS6nXNK6z1mF1ob283gNEJjWvvMzhkHQ) | Created, traded and disputed in the browser with test wallets: Pyth settled Yes; a trader filed a dispute from the market page with a 50 USDC bond; the arbiter confirmed and the bond went to the treasury; the trader redeemed. | [dispute](https://explorer.solana.com/tx/29XXHA54gdmdbLM4FehWkwjk8mRtuXMSTFNo3dnsZyCcSmwmTsWewQj2VM84XjN3A9sC8aXrdnigipnxPozKj9AN?cluster=devnet) · [rule_dispute](https://explorer.solana.com/tx/4uj12DPmjK15E8tx2V9AdFcciASRTjp1sbaLRSBoPVtygQZVc7fdmhZi5T5APmD7qYM4MyaNNbrP1ynkDyBC48ak?cluster=devnet) · [settle_bond](https://explorer.solana.com/tx/2LXpE5b3EAsmnwfhKFeHmJwC31RqWeNTUispoH3zcw3vxCHu8TxwWRRbcGHeAPRVjbWHF5apq9izqBZbrc6Za4Ts?cluster=devnet) · [redeem](https://explorer.solana.com/tx/TAsnm5nJMabp2tXQx8tYAi3bUWyRpA2eEfKscHBwNpqQoqNsEwnLLxBZd93aVM3Dofg1iqSGUNj6ymZPZS5cj8w?cluster=devnet) |
| Dispute, arbiter **corrects** | [`4Wwenw…1Vvp`](https://app.trayse.tech/markets/4WwenwPMsmpDTt3PZMkSTgqUJ25RqTBREFEqiMyG1Vvp) | A test of the correction path: Pyth settled Yes, and the test arbiter was scripted to correct it to No. The bond was returned and the No holder redeemed. (The Yes result was right; the correction exists only to exercise the code path.) | [rule_dispute](https://explorer.solana.com/tx/2yP4oQ4gfzVREM7XVYZPULyvzUiWm25k6uUYabVwLnU6vRJsvHuXqfwE64v2zovhkBZ669kVSa5YyMAHiSxB3Yor?cluster=devnet) · [settle_bond](https://explorer.solana.com/tx/4LYu61rEecRB3UnGiMoG3s5tykufpt5KKMhUjieKj97mG4tywcWveQWALgZLxopHJKe3Sc1Ju6rURX5WFrWguCVq?cluster=devnet) |
| **Creator fee claim** on a final, unsettled market, in the web app | [`HYu56KH1…WxWT`](https://app.trayse.tech/markets/HYu56KH1yqLt3GyqJXqGnneG4LEeqNp2Y4UbNDXCWxWT) | A 15-minute BTC market: Pyth settled No ($47,614.49 against a $47,716 strike) and the record went final. Claim fees on My markets settled the market and paid the creator's $0.05 fee share in one transaction. | [settle + claim](https://explorer.solana.com/tx/kSyKSzz3bt7Nbb7tK1tfjmgESgrXh6CHKBftJ1KzQT2ZepfMqSv2LbfV7Yfj4Sgsjk2A7bHrJwzeeZRiQqKZSr6?cluster=devnet), [record](deployments/devnet-path-HYu56KH1yqLt3GyqJXqGnneG4LEeqNp2Y4UbNDXCWxWT.json) |
| **Private market**, in the web app | [`FJESLU61…pBPv`](https://trayse.tech/explorer/mKKgsPdjskHw6hha8qGGBQozP7dpGizCr4aNx34Ai7z) (its resolution record) | Created as "only wallets I approve". Test wallet B was refused before approval (the app shows why; the program enforces it); the creator approved B; B bought 18.60 Yes; the creator revoked B; B could no longer buy but still sold 9 shares (exit is never blocked). The market is not listed for other wallets. After expiry the Pyth proof was posted (BTC/USD 46,944.53, below the 47,708 strike) and the record became final **No** after the dispute window; the explorer shows the record without its question or parameters. | [approve_trader](https://explorer.solana.com/tx/4hsuz53KRFbFbhtzg799gF2nGTE8G24XD53vXyyd4fi9e1EumwLwVnJz2foud3sPZarRMeatGy1DfaFFWnhHb2kW?cluster=devnet) · [buy](https://explorer.solana.com/tx/5NGuwfqG2oyGd7gzkJxiAhecMYbGAFNxzavppUnvcKpZVr819B53sNd8CyNa1eRjvVc41kpxyXofX9Zcg8dCGYT6?cluster=devnet) · [revoke_trader](https://explorer.solana.com/tx/255h6LHUcXt6JpFY6TRv63GBe5a77mEv84dwndrSuXXHV3qcs4N4hbWwkLdGej16e2DKdX8T5HjJEcKpfmuqg1VJ?cluster=devnet) · [sell after revoke](https://explorer.solana.com/tx/3JqurQnaSmr1hrYkRLxZnqR4nS8CmRr1ciLcWxNYbhG4xk2RTW5Xg88DMt2PZnzKRcWSMKsVYs9xfCQpqE8gR7dr?cluster=devnet) · [resolve_with_pyth](https://explorer.solana.com/tx/2pZ98WwVfRveT1sGC6c9m6x1vwgMD6QU2tQqsoS4wWUWhjSqSjVFrnMF1Vt6W95FJxEmER96nhSw63Fqr9fw1di7?cluster=devnet) · [finalize](https://explorer.solana.com/tx/54q8oMrDdoCb9RPaKbw8cACm6PaV17TZv6MrL4GZ5XjGSKHS99qqXBVrJD6TeGncMPxpPMufMDeMiwnLzeBHvuwt?cluster=devnet) |
| **Football market** registered through the protocol API, with the registrar's co-signature | [`Gd2BxJAs…mDTP`](https://app.trayse.tech/markets/Gd2BxJAso2SNZmD8tMM6MzUisL6TNAbxmsRXQmLfDmTP) | Arsenal v Real Madrid (Champions League, 9 Dec, 20:00 UTC). The API checked the fixture at two data providers, built the parameters and co-signed `create_market`; the football resolver is watching it. A second market, Villarreal v Sabah (8 Dec), is due to be resolved by the same resolver after its two-source confirmation, after the submission deadline. | [create_market](https://explorer.solana.com/tx/48wWfSWue7mubxxCyAp12misRbuoKKq3Y4JaWGGLjbMnA1cJi5xNqbJbTvz9eBgpQLPivhZBhiMWoZMtK7Zgmsn3?cluster=devnet) · [fund_market](https://explorer.solana.com/tx/46yHCxhCNnRihWz2NryGLeZsRoABaKaGDUjzJwNmsHzmeqUdftgFMZijGW4qmop7zWBuuCsieStp9wECLnG6bz6a?cluster=devnet) |
| **Outside integrator**, end to end | [`5Juj4imu…Rex4`](examples/integrator/deployments/5Juj4imuJZJjH567QgrJdE7PUdYtPpn6MaPKSPuRPex4.json) | The example program created a market and registered its resolution record by CPI in one instruction; an early `settle` was refused on chain (`NotFinal`); Pyth settled **No** (BTC 47,699.90 < 47,727); the client finalised with the SDK; the program settled on outcome 1 and refused a second settle. | [create_market](https://explorer.solana.com/tx/4qndwr16e59jTYny8Zf7YfihobUymDsMiF4CqRZpDSKTnE2FPP81gP1GdLWH84ffUei5o911jT2PhcSnetSPzbvS?cluster=devnet) · [finalize](https://explorer.solana.com/tx/52wTrXdGUWn59vc5o5PVejY8Zan6cAdNbyi4nzQuYHFqfBCoQTtyPfK36BC7b9VWWENv7qpfTyT48q1yLc6eohj9?cluster=devnet) · [settle](https://explorer.solana.com/tx/5eaT7pkfjd49L1AX7kd5Np3Fqh96mxtJLW448FgkdEDbuVSneRurUkK44UEZQNFVSMd6vUfemtFyGE56vJK424Az?cluster=devnet) |

Failure paths were also run on devnet in the app: insufficient balance, trading after the cut-off, redeeming before final, and slippage exceeded. Each shows its message, and "Nothing moved" where that is true.

### In the live demo

**https://trayse.tech** is the protocol website and **https://app.trayse.tech** the trading app; both read devnet directly. Without a wallet you can:

- browse the markets (filter by status, search, sort) and open any of them; [this BTC market](https://app.trayse.tech/markets/3oKW7UAgs67gaHYtGxevKea3faWDzohw9dkfq75oif8Q) stays open for trading until 15 Dec 2026, 18:40 UTC;
- press **Verify rules** to check the template hash in your browser against the chain;
- read the full rules, the settlement proof, the resolution timeline (registered → posted → disputed → final), the price chart and the activity feed;
- open a football market and press **Verify market** to recompute its question and parameter commitments against the chain;
- on **[trayse.tech](https://trayse.tech)**: the template library (each template's full specification, with Verify rules), the resolution explorer (every resolution record from every integrator, with its outcome, evidence and transactions, and **Verify evidence**, which hashes an evidence file in your browser and compares it with the chain), the developer quick start and the security page (keys, their limits, known limitations).

Trading needs a devnet wallet (Phantom, Solflare or Backpack set to devnet), devnet SOL, and the demo's **test USDC**, a devnet mint we control, so it is sent on request rather than from a public faucet. Creating markets also needs a creator grant. With a wallet, the portfolio shows each position's value, profit or loss and resolution status; **My markets** shows a creator's markets, fee share (claimable once settled) and leftover liquidity; and any trader can dispute a posted outcome from the market page inside its window (the arbiter's ruling is then run by Trayse with `npm run rule`). The walkthrough video shows the trading and creator flows.

### In the code

| Component | What it does | How it was checked |
|---|---|---|
| **Resolution program** (Anchor, [`programs/trayse-resolution`](programs/trayse-resolution)) | Templates (register, deprecate), resolver set, integrators, registration with optional registrar co-signature, `post_outcome` with every authorisation check, `resolve_with_pyth`, disputes with bonds, rulings, `finalize`, `expire` | LiteSVM tests; devnet runs above. `resolve_with_pyth` ~13.9k compute units |
| **Markets program** (Anchor, [`programs/trayse-markets`](programs/trayse-markets)) | Creators, market creation (calls the Resolution program), funding, buy, sell, settle, redeem, void refunds, liquidity and fee withdrawal, cancellation; private markets: channels, member and trader approvals, checked on every buy | Buy 47–68k and sell 37–59k compute units; vault payouts signed only by the market's program-derived address. An approval is 13–18k compute units and 0.0015 SOL of rent; 11 fit in one transaction |
| **LMSR maths** ([`crates/trayse-lmsr`](crates/trayse-lmsr)) | Q64.64 fixed-point LMSR with certified directed rounding; reserve accounting that can't drift | 0 wrong-side results over 521,664 high-precision reference points; identical results on chain, native and in WebAssembly |
| **Commitments** ([`crates/trayse-commit`](crates/trayse-commit)) | RFC 8785 canonical JSON, SHA-256, salted parameter commitments; WebAssembly for in-browser verification | Rust, WebAssembly and an independent JavaScript implementation agree on 1,010,586 checks |
| **Templates** ([`templates/`](templates/)) | Five templates: crypto price at or above / below a level and football match result (registered on devnet); total goals and both-teams-to-score (written, not registered yet) | JSON Schema checks; hashes recomputed in CI |
| **Invariant suite** ([`crates/trayse-invariants`](crates/trayse-invariants)) | The specification's 17 safety invariants as tests, e.g. "the creator cannot resolve their own market" and "funds are never permanently stuck" | `cargo test --workspace` (see below) |
| **Clients** ([`packages/clients`](packages/clients), [`crates/trayse-client`](crates/trayse-client)) | TypeScript clients generated with Codama for `@solana/kit`; Rust client; deploy, setup, full-path and settlement scripts | The devnet runs above |
| **Football resolver** ([`crates/trayse-resolver`](crates/trayse-resolver)) | Reads two independent providers (football-data.org, API-Football), waits for a confirmation read, escalates disagreements to a human reviewer queue, builds an evidence bundle, stores it on Arweave, and posts through a separate signing service that only signs `post_outcome` | Replay tests on recorded matches; simulated `post_outcome` on devnet; first live post pending (see above) |
| **Protocol API** ([`crates/trayse-api`](crates/trayse-api), [`openapi/protocol-v1.json`](openapi/protocol-v1.json)) | Template catalogue, fixture options, registration approval (registrar co-signature), resolution records, evidence, dispute evidence, confidential disclosure | Contract test validates every response against the OpenAPI document; used for the football market above |
| **SDK and reader** ([`packages/sdk`](packages/sdk), [`crates/trayse-resolution-reader`](crates/trayse-resolution-reader)) | TypeScript: API client, addresses, builders, decoders, verification helpers, subscriptions. Rust: the checks an integrator's program makes before settling | 8 SDK tests plus a live read-only check; 12 reader tests; both used by the example integrator on devnet |
| **Web app and protocol website** ([`apps/web`](apps/web)) | Next.js, one deployment serving two hosts. app.trayse.tech: markets, market page with trade panel, Verify rules and Verify market, price chart and activity feed decoded from the program's events, multi-outcome football markets, creator flow for price markets (public or private), approvals for private markets, portfolio, redeem and refunds. trayse.tech: how it works, template library, resolution explorer, developer quick start and API reference, security; all chain data read in the browser | Used for the devnet runs above; deployed on Vercel |

Test suite, 8 December 2026: `cargo test --workspace` gives **337 passed, 0 failed, 18 ignored**. The ignored tests belong to work not built yet (most for the private-market backend: invitation links and private content), live checks that need network keys, and one open decision on void rounding dust; each names the phase that will turn it green ([`docs/testing/invariants.md`](docs/testing/invariants.md)).

## What is still being built

Being clear about the edges (nothing here claims more than was verified):

- **Not built yet:** the off-chain half of private markets (invitation links, access requests, encrypted question text) and channel screens in the app; the indexer and backend (the price chart and activity feed read the market's recent transactions directly, so older history is not shown); and mainnet.
- **Built but not hosted:** the protocol API and the football resolver run on the team's machine, not on a public server; `api.trayse.tech` is not live. The SDK is not published to a package registry.
- **Football:** the first live result (Villarreal v Sabah, 8 Dec) had not been posted by the submission deadline. The resolver read the match as finished at 19:50 UTC and, by design, waits the template's 120-minute confirmation delay before its second read; it is due to post after 21:50 UTC.
- **The resolver and arbiter are run by Trayse at launch.** Tier-0 price markets are the exception, because the program checks the price itself. The resolver can't move funds in any case. On devnet one deployer key holds the upgrade, governance, arbiter and admin roles; every key and its limits are listed in [`docs/security/authorities.md`](docs/security/authorities.md).
- **Interim automation.** On devnet, `npm run settle` submits the Pyth update and calls `finalize`. Both are permissionless and never touch market funds.
- **Devnet settings are for testing:** a 10-minute dispute window (the specification uses 24 hours) and placeholder fees and bonds.
- **Private markets restrict who can buy; they are not confidential yet.** A private market is unlisted and only wallets the creator approves can buy (enforced on chain), but trades are public and, until the encrypted-content backend exists, so are its parameters.
- **Not audited.** The code has been reviewed against the official Solana security checklist ([`docs/security/checklist.md`](docs/security/checklist.md)), each threat in the specification is mapped to its tests or stated as a gap ([`docs/security/threats.md`](docs/security/threats.md)), and the incident runbooks name the commands that carry them out ([`docs/security/runbooks.md`](docs/security/runbooks.md)); no external audit or fuzzing yet.

## Repository

```
programs/        Anchor programs: trayse-resolution, trayse-markets
crates/          trayse-lmsr, trayse-commit (+ WASM builds), trayse-templates,
                 trayse-client, trayse-invariants (the invariant test suite),
                 trayse-resolver (football), trayse-api, trayse-resolution-reader
templates/       Rule templates, schemas, source declarations, hashes
idls/            Program interfaces (committed, checked against the build)
packages/        clients (Codama TypeScript clients and scripts), sdk (@trayse/sdk), ui (design tokens)
examples/        integrator: an outside program and client using only the public interfaces
openapi/         Protocol API contract (OpenAPI 3.1)
migrations/      Database schema for the resolver and the API
apps/web/        The Trayse web app and the protocol site (Next.js)
deployments/     Devnet addresses and recorded transaction signatures
docs/            Protocol accounts, invariants, security (checklist, threats, keys, runbooks),
                 Pyth timestamp research, setup, brand
```

- Development environment: [`docs/setup/dev-environment.md`](docs/setup/dev-environment.md)

## Run it

Programs and tests (Linux or WSL; toolchain: Rust 1.89, Agave 4.1.2, Anchor 1.2.2):

```bash
anchor build
cargo test --workspace
```

A market on a local Surfpool network, after `anchor build`:

```bash
scripts/local-network.sh                  # starts Surfpool offline and deploys both programs
cd packages/clients && npm ci
npm run local:path                        # create → fund → buy → sell
```

The operations scripts (setup, the full path with a real Pyth update, settlement) are described in [`packages/clients/README.md`](packages/clients/README.md); the web app in [`apps/web/README.md`](apps/web/README.md).

## Open-source components

Built on Anchor, `@solana/kit`, Codama, the Pyth Solana receiver and Hermes, LiteSVM, Surfpool, Next.js and shadcn/ui. Their licences are in their own packages. Brand fonts and their licences are listed in [`docs/design/licences.md`](docs/design/licences.md).
