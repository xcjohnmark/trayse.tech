# Trayse

**Prediction markets whose rules are fixed before trading starts, and whose outcome the creator cannot touch.**

Trayse is a resolution protocol for prediction markets on Solana, and the trading app built on top of it. Every market is bound on-chain to a pre-approved, versioned rule template before any money goes in. An independent resolver posts the outcome with evidence, and the program rejects any outcome submitted by the market's own creator. For crypto price markets, the program reads the Pyth price itself, so the outcome doesn't depend on trusting anyone.

*Solana Perps and Prediction Markets hackathon · Build areas: resolution and oracles; tools for creating markets · Runs on Solana devnet · Status as of 8 December 2026*

---

## The problem

A prediction market is only as good as the way it decides who won. In 2026 that is where markets have been breaking.

- **Ambiguous rules.** More than 1,150 Polymarket markets went to arbitration by mid-May 2026, more than in all of 2025. Kalshi conceded that the rules of one of its markets were "grammatically ambiguous". In the largest failures, the rule text didn't anticipate how the event played out: a match abandoned at 70 minutes, a result overturned on appeal, an official who "leaves office" in an unexpected way. A better oracle or a better vote can't fix a rule that was unclear from the start.
- **Rules that change after money is in.** If anyone can "clarify" a rule mid-market, whoever clarifies it can move the outcome.
- **Creators who decide their own markets.** On open-creation platforms, the person who earns from a market, and may hold a position in it, often also declares the result. Traders can't verify that this power wasn't abused.
- **Every platform rebuilds this alone.** A new prediction-market builder on Solana has to write rules, find data, run a resolver, handle disputes and publish evidence before their first market can be trusted.

## What Trayse does

Trayse turns resolution into shared infrastructure, the way a price oracle is shared infrastructure for lending markets. This section describes the full design; [What has been built](#what-has-been-built) says what runs today.

1. **A library of versioned resolution templates.** Each template defines one market type completely: the question, the outcomes, the settlement rule, the data sources, the timing and time zone, the edge cases, and when the market is voided. "Football" isn't one template. A match-result market and a total-goals market on the same match need different rules, so each gets its own.
2. **Rules locked on-chain before trading.** When a market is registered, the template version and a hash of the market's parameters are written on-chain. From then on, nothing can change them.
3. **Independent resolution.** Only an authorised resolver key can post an outcome, and the program rejects a post signed by the market's creator. The resolver's authority covers resolution only: it can't move or withdraw funds.
4. **Evidence and a public record.** Every outcome is posted with an evidence hash and opens a dispute window before it becomes final. Records are never deleted.
5. **Open to other builders.** Any Solana prediction-market app can register markets with the protocol and read the result, without building resolution infrastructure of its own. The Trayse app is the first integrator.

### The Trayse app

In the app, approved creators launch **public markets** open to everyone, and **private markets** open only to wallets they approve. Private access is checked by the on-chain program on every trade, so a stranger calling the program directly is rejected whatever website or script they use.

Creators may trade their own markets like anyone else, because they can't decide how those markets resolve. That's the core idea: **the creator keeps control over who trades, and gives up control over what happened.**

## How a market works

```mermaid
flowchart LR
  A[Creator picks a template<br/>and fills in fields] --> B[Question generated<br/>from the fields]
  B --> C[Registered on-chain:<br/>template version +<br/>parameter hash]
  C --> D[Trading<br/>LMSR market maker, USDC]
  D --> E[Cut-off]
  E --> F[Resolver posts outcome<br/>+ evidence hash]
  F --> G[Dispute window]
  G --> H[Final]
  H --> I[Winners redeem<br/>or refunds on void]
```

A worked example: *"Will BTC/USD be at or above 100,000 at 2026-12-31 16:00 UTC?"*

- The creator never types that sentence. They pick the crypto price template, choose BTC/USD from the feeds the template allows, and enter the level and the time. Trayse generates the question from those fields, and the generated text is covered by the template's hash. The question shown to traders can't say anything the settlement rule doesn't do.
- At expiry, **anyone** can submit the signed Pyth price update for that moment. The program checks the update itself (owner, feed, full verification, and that it's the first price at or after expiry) and works out the outcome. No one has to be trusted to say what the price was.
- If no valid price exists within five minutes of expiry, the template's void rule applies. If nobody posts anything by the deadline, anyone can expire the market as a void, so funds are never stuck.

## What makes Trayse different

- **Questions are built from fields, never parsed from free text.** That removes the "grammatically ambiguous" class of dispute for templated markets.
- **Questions are checked against their data source.** A template only accepts what its source can actually answer: the right asset and quote currency, a level the feed can represent, a time when the feed publishes. For price markets, the feed allowlist is enforced on-chain.
- **Every market carries a resolution tier,** shown to traders as a trust grade:

  | Tier | How the outcome is decided | Example |
  |---|---|---|
  | 0 | Checked on-chain by the program itself | Crypto price at a set time (Pyth) |
  | 1 | Automatic from two independent data sources; a human reviews if they disagree | Football full-time result |
  | 2 | A human reviewer, using named public documents | A court ruling by a date |
  | 3 | A named independent judge | An award decision |

  Questions that can't be resolved cleanly, such as counterfactuals or outcomes a participant controls, are declined with a reason, or rewritten into something observable.
- **No AI model decides an outcome.** A human or the program decides every one. Model help is limited to suggestions at creation time, which a person confirms before any money goes in.
- **Solvency is enforced by maths, not trust.** The market maker is an LMSR (logarithmic market scoring rule) in fixed-point arithmetic with directed rounding: every result is rounded in the vault's favour. After every trade the program checks that the vault can cover the largest possible payout.

## Why Solana

- **Fees are low enough for small community trades.** Transaction costs don't eat a small position in a community market.
- **Rules are enforced by programs, not websites.** Private-market access, resolver permissions and the creator ban are all checked on-chain.
- **Pyth publishes signed price updates natively on Solana,** which is what makes tier-0 settlement trustless.
- **Markets settle in USDC,** which is already liquid on Solana.

## What has been built

Everything below was built during the hackathon (first commit 4 December 2026) and runs on **Solana devnet**. Each item was checked with the commands and transactions recorded in `phaseplan.md`'s progress log.

**Live demo (devnet): https://trayse-app.vercel.app**. Open any market and press "Verify rules": your browser re-hashes the published template with the protocol's own code and compares it with the hash stored on chain.

**Full lifecycles on devnet, with real Pyth prices:**

- **Trustless settlement:** create → fund → two traders buy and sell → at expiry the Pyth BTC/USD update published exactly at expiry is posted → `resolve_with_pyth` derives the outcome on chain → finalise after the dispute window → winners redeem → the creator withdraws the remainder.
- **Through the web app** with two wallets: the creator flow, trading, settlement and redemption. Every balance matched the maths library's quote to the smallest unit.
- **Disputes:** a disputer posts a 50 USDC bond; the arbiter confirms (bond forfeited) or corrects (bond returned, the corrected side redeems). Both ran on devnet.
- **Failure paths in the app:** insufficient balance, trading after the cut-off, redeeming before final, slippage exceeded. Each says "Nothing moved" where that is true.

| Component | What it does | How it was verified |
|---|---|---|
| **Resolution program** (Anchor) | Templates and deprecation, resolver set, integrators, market registration with optional registrar co-signature, outcome posting with every authorisation check, trustless Pyth settlement, disputes, bonds and rulings, finalisation, expiry to void | LiteSVM tests and devnet runs; `resolve_with_pyth` ~13.9k compute units |
| **Markets program** (Anchor) | Creators, market creation (calls the Resolution program), funding, buy, sell, settle, redeem, void refunds, liquidity and fee withdrawal, cancellation | Buy 47–68k and sell 37–59k compute units; vault payouts signed only by the market's program-derived address |
| **LMSR maths library** (`trayse-lmsr`) | Fixed-point pricing with certified rounding; reserve accounting that can't drift | 0 wrong-side results over 521,664 high-precision reference points; identical results on chain, native and in WebAssembly |
| **Commitments library** (`trayse-commit`) | Canonical JSON (RFC 8785), SHA-256, salted parameter commitments; WebAssembly for in-browser "Verify" | Rust, WebAssembly and an independent JavaScript implementation agree on 1,010,586 checks |
| **Template library** | Five templates (crypto price at or above / below a level, live; football match result, total goals, both teams to score, written) with JSON Schemas and a Pyth source declaration | Schema checks; template hashes recomputed in CI |
| **Invariant test suite** | The 17 safety invariants from the specification as tests, e.g. "the creator cannot submit their market's resolution" and "funds are never permanently stuck" | `cargo test --workspace`: 259 passed, 0 failed; 30 tests for features not built yet are marked ignored |
| **Web app** (Next.js) | Markets, market page with trade panel, rules, settlement proof and resolution timeline, creator flow for price markets, portfolio, redeem and refunds | Deployed on Vercel against devnet |
| **Clients and scripts** | TypeScript clients generated with Codama (`@solana/kit`), a Rust client, deploy, setup, full-path and settlement scripts | The devnet runs above |

**Not yet built:** the football resolver, private markets and channels, the indexer and backend (so no price charts yet), the protocol website, API and SDK, and mainnet.

## Roadmap

1. **Full protocol:** the automatic football resolver with two data sources and human escalation; the protocol API and SDK so other apps can register markets.
2. **Private community markets:** wallet approvals and channels, enforced by the program on every trade.
3. **App:** indexer, price charts and activity, the complete trader and creator screens, admin console.
4. **`trayse.tech`:** template library, public resolution explorer, developer docs.
5. **Hardening and mainnet:** adversarial testing, security review and audit, then mainnet under a multisig with the first real creators.
6. **Less reliance on Trayse:** a path from Trayse running the resolver to independent resolvers.

## What we don't claim

- **The resolver is centralised at launch.** Trayse runs the first resolver and rules on disputes. Tier-0 price markets are the exception, because the program checks those itself.
- **Automatic resolution only exists where a machine-readable data source does.** Everything else needs a human reviewer, or is declined.
- **Trade amounts are public.** Private markets restrict who can trade; they don't hide trades on-chain.
- **Demand is inferred, not yet proven.** No community has run a live Trayse market yet.
- **The code isn't audited.**

## Links

- Live demo (devnet): https://trayse-app.vercel.app
- Repository: https://github.com/xcjohnmark/trayse.tech
- Full product specification: [`product-detail.md`](product-detail.md)
- Build plan and progress log: [`phaseplan.md`](phaseplan.md)
