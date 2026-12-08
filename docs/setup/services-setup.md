# Trayse: accounts and services setup guide

Written 4 December 2026. The project runs on a zero budget (decision D32), so every item below uses a free tier where one exists. Prices and free-tier limits were read from each provider's own pages on 4 December 2026; anything not confirmed there is marked **[unverified]**.

## How to hand me credentials

Never paste a secret key into chat. Put each value in a file named `.env.local` at the repository root. It is git-ignored, so it will never be committed. A template, `.env.example`, lists every variable name. Tell me when a value is in place and I'll read it from there.

## Order of work

| When | Item | Cost |
|---|---|---|
| Now | 1. GitHub repository | Free (done) |
| Now | 2. Solana wallets | Free |
| Now | 3. Helius RPC | Free |
| Now | 4. Pyth API key | Free trial **[unverified limits]** |
| Phase 2 (first end-to-end path) | 5. Neon PostgreSQL | Free |
| Phase 2 | 6. Vercel hosting and the `trayse.tech` domain | Free |
| Phase 3 (widening) | 7. Football data: football-data.org and API-Football | Free tiers |
| Phase 3 | 8. Evidence storage on Arweave | Free under 105 KiB per upload |
| Phase 3 | 9. Worker hosting | Free options, chosen in Phase 3 |
| Phase 3 | 10. Resolver signing key | Free |
| Phase 3 | 11. X sign-in for creators | **Paid. Blocked; see section 11** |
| Before mainnet deploy | 12. SOL for mainnet programs | **The one unavoidable cost; see section 12** |
| Before mainnet deploy | 13. Squads multisig | Free app; small SOL rent |

---

## 1. GitHub repository: done

- Repository: `https://github.com/xcjohnmark/trayse.tech`.
- **Make it public** before submission. The hackathon accepts a repository link, and GitHub Actions is free for public repositories, so CI costs nothing.

## 2. Solana wallets

You need two kinds of key, and they must stay separate.

| Key | Who holds it | What for |
|---|---|---|
| Your personal wallet (Phantom or Solflare) | You, in the browser extension | Trading, creating markets, being a multisig member |
| A second personal wallet | You | A second multisig member, so one lost device does not lock the upgrade key |
| Deployer keypair | I generate it inside WSL at `~/.config/solana/trayse-deployer.json`; it never enters the repository | Pays for deploying the programs. Upgrade authority moves to the multisig right after deploy |

**What you do:** install Phantom (https://phantom.com) or Solflare (https://solflare.com) and create two wallets. Write down both recovery phrases on paper. Send me only the two **public** addresses.

## 3. Helius RPC

The default public RPC is rate-limited and unsuitable for the app or the indexer.

1. Sign up at https://dashboard.helius.dev with GitHub or email.
2. The Free plan gives 1M credits a month, webhooks, and devnet LaserStream. No card is needed.
3. Also claim the hackathon's free Helius RPC month from the hackathon page (listed as a non-judged perk).
4. Copy the API key into `.env.local` as `HELIUS_API_KEY`.

## 4. Pyth API key

This is needed to *fetch* historical prices for price-market resolution. On-chain *verification* needs no key.

1. Pyth has required an API key for Hermes since 26 August 2026. A free trial exists; the plan limits were not published on the pages read **[unverified]**.
2. Sign up through the link on https://docs.pyth.network/price-feeds/core/upgrade/preparing/solana.
3. Put the key in `.env.local` as `PYTH_API_KEY`.
4. If the trial runs out, price markets still settle. Anyone can submit the signed update, so I can fetch it with any valid key, including a new trial.

## 5. Neon PostgreSQL (Phase 2)

1. Sign up at https://neon.com.
2. The Free plan gives 0.5–1 GB per project and scales to zero.
3. Create a project named `trayse`, region nearest you.
4. Copy the pooled connection string into `.env.local` as `DATABASE_URL`.

## 6. Vercel and the `trayse.tech` domain (Phase 2)

1. Sign up at https://vercel.com with your GitHub account (Hobby plan, free).
2. Import the `trayse.tech` repository. I'll configure the two web apps (protocol site and application) when they exist.
3. **Tell me where `trayse.tech` is registered** (Namecheap, Porkbun, GoDaddy, etc.). The plan is:
   - `trayse.tech` for the protocol website
   - `app.trayse.tech` for the application
   - `api.trayse.tech` for the API

   You'll add the DNS records Vercel shows you at your registrar.

## 7. Football data (Phase 3)

Two independent sources are needed so the resolver can cross-check scores. The free options are:

| Provider | Free tier | Role |
|---|---|---|
| football-data.org (https://www.football-data.org) | Free: 12 competitions, 10 requests/minute. Has full-time, extra-time and penalty scores, and status values such as POSTPONED, SUSPENDED and CANCELLED | Primary |
| API-Football (https://www.api-football.com) | Free: 100 requests/day **[pricing page unreadable to automated access]** | Cross-check |
| Sportmonks (https://www.sportmonks.com) | Free plan covers only the Danish Superliga and Scottish Premiership | Optional third source for those two leagues |

**What you do:** register a free account with football-data.org and API-Football. Put the keys in `.env.local` as `FOOTBALL_DATA_API_KEY` and `API_FOOTBALL_KEY`.

**Consequence for the product:** at first, the football templates can only offer fixtures in competitions that **both** free sources cover. I'll compute that list when I build the fixture picker.

## 8. Evidence storage on Arweave (Phase 3)

- Evidence bundles and template specifications are stored permanently on Arweave through ArDrive Turbo (https://docs.ar.io/build/upload/).
- Uploads under 105 KiB are free, and evidence bundles are small JSON files.
- No account is needed from you. Uploads are signed with a dedicated key I generate.

## 9. Worker hosting (Phase 3)

The indexer, resolver and finaliser are Rust services. Free candidates, to be researched and decided when Phase 3 starts:

- Railway: trial credit, then $5/month Hobby.
- Render: free web services that sleep when idle.
- Cloudflare Workers: free tier, can run Rust compiled to WebAssembly.
- Scheduled GitHub Actions: free on public repositories, minimum interval about 5 minutes. This suits the resolver and finaliser, which are not latency-critical.

No action from you yet.

## 10. Resolver signing key (Phase 3)

The resolver key can only post outcomes; the program gives it no power over funds.

- **Zero-budget plan:**
  - The key lives as an encrypted secret in the worker host.
  - It sits behind our own signing service, which refuses anything except a single `post_outcome` instruction to the Resolution program.
  - A standby key is registered on-chain in advance.
- **Upgrade path when budget allows:**
  - Turnkey (free for 25 signatures/month, then $0.10 each) with an on-chain-instruction policy.
  - Or AWS KMS Ed25519.
- **Price markets need no resolver key at all.** They settle from Pyth data that the program verifies itself.

## 11. X sign-in for creators: blocked, decision needed

- **The cost.** Decision D17 makes Sign in with X part of creator eligibility. Reading an X profile needs an X developer app on pay-per-use pricing: about $0.01 per user read, with no free tier, only occasional promotional credits (https://docs.x.com/x-api/getting-started/pricing). Under D32 that is not available now.
- **Options:**
  - **(a) Build it but leave it switched off.** I build X sign-in completely, behind a configuration switch. While the switch is off, creators are approved manually by the application admin (you). The applicant types their X handle, and you check it by hand. When an X app exists, turning the switch on enables the automatic checks.
  - **(b) Wait for an X app.** Do not launch creator applications until an X app exists.
- **My recommendation is (a).** It keeps creator access selective and human-approved, which is the intent of D17. It needs your approval because it changes how D17 is met.
- **Decided 6 December 2026: (a).** The founder approved option (a).

## 12. SOL for mainnet programs: the one unavoidable cost

Deploying a Solana program locks SOL as rent for its stored bytecode.

- **How it is calculated.** At the current rent rate of 6,960 lamports per byte, rent is about **7 SOL per MB of program**. I'll re-check the live figure with `solana rent` before deploying.
- **What our two programs need:**
  - Anchor programs of this size are typically 300–600 KB each. That means roughly **4–8 SOL locked** for both.
  - The rent is **recoverable** if a program is ever closed.
  - A further, similar amount is needed briefly during deployment for the upload buffer, which is refunded at the end.
- **How I keep it low:**
  - All development and testing happen on devnet, where SOL is free from the faucet.
  - Mainnet is deployed once, with size optimisations and `--max-len` set to the actual size. I'll give you the exact figure from the built binaries before asking for any SOL.
- **Measured figure (7 December 2026, phase 2.5.4).** The two programs as built at commit `5d8f420` (Anchor 1.2.2, release profile):

  | Program | Bytecode size | ProgramData account (size + 45-byte header) | Rent-exempt minimum on mainnet |
  |---|---|---|---|
  | `trayse_resolution` | 507,328 bytes | 507,373 bytes | 2.57810508 SOL |
  | `trayse_markets` | 696,840 bytes | 696,885 bytes | 3.54082604 SOL |
  | Two program accounts | 36 bytes each | | 0.00166624 SOL |
  | **Total locked** | | | **about 6.12 SOL** |

  - **Source.** Rent was read with `solana rent -u mainnet-beta`; it is about 5.1 SOL per MB, below the 7 SOL estimate above. The sizes match `solana program show` after the local deploy with `scripts/local-network.sh`.
  - **During the deploy.** The deploy also needs transaction fees. The upload buffer's lamports become the ProgramData rent, so a first deploy needs about 6.2 SOL in total.
  - **Each later upgrade.** An upgrade needs a buffer of the new size for a short time, about another 6.1 SOL, which is refunded when the upgrade completes.
  - **Update (8 December 2026, after Phases 3.1 and 3.2).** `trayse_resolution` grew to 543,224 bytes (dispute handlers and `set_template_status`), so its mainnet rent is 2.76045676 SOL and the total locked is about **6.30 SOL**. `trayse_markets` is unchanged. The devnet upgrade extended the ProgramData account automatically (Agave CLI 4.1.2) and cost about 0.1 devnet SOL net.
  - **Devnet.** Devnet rent is lower today: 1.31 SOL for `trayse_resolution` and 1.79 SOL for `trayse_markets`, about 3.1 SOL in total. A first devnet deploy needs about 4 SOL, and about 7 SOL to leave room for one upgrade buffer. Devnet SOL is free from the faucet.
- **Other mainnet costs:**
  - A few dollars of USDC for test trades and market liquidity.
  - Transaction fees, which are fractions of a cent each.

## 13. Squads multisig (before mainnet deploy)

1. At https://app.squads.so, create a 2-of-2 multisig (or 2-of-3) with your two wallets as members. This needs a small amount of SOL for account rent.
2. Send me the multisig's **vault** address.
3. After deploy, I transfer each program's upgrade authority and the admin/governance roles to it.
4. From then on, no single key, including mine, can change the programs.

## 14. Claude API: not needed now

- **Wording check.** The automated wording check for custom-rule markets (section 12.7 of the spec) would call the Claude API, which a Claude Pro subscription does not include. Custom-rule markets are not yet approved (O7), so nothing is needed now.
- **If they are approved later, two options:**
  - a rule-based checker that costs nothing
  - API credits
