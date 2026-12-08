# Trayse build plan: stages, phases, tasks

This is the step-by-step guide for building Trayse from start to finish. Agents and engineers work from it in order. It does not replace the specification:

| Document | Answers |
|---|---|
| [`product-detail.md`](product-detail.md) | **What** Trayse is and how every part must behave. The source of truth. Section numbers below (§) point into it. |
| `phaseplan.md` (this file) | **In what order** it is built, broken into checkable tasks, and **how each piece is proven** before moving on. |
| [`CLAUDE.md`](CLAUDE.md) | **How** agents work on the project. |
| [`docs/setup/`](docs/setup/) | Accounts, services and the development environment. |

If this plan and the specification disagree, the specification wins. Flag the conflict and fix this plan.

---

## 1. How the plan is organised

```
Stage   a major part of the product, ending in something that works as a whole
 └─ Phase   one coherent piece of a stage, small enough to finish and verify on its own
     └─ Task   one concrete change, with the check that proves it is done
```

- **IDs.** Task `2.3.4` is task 4 of phase 2.3 (phase 3 of stage 2). Commits, reviews and the progress log refer to these IDs.
- **Status markers:**
  - `[ ]` not started
  - `[~]` in progress
  - `[x]` done **and** verified
  - `[!]` blocked, with the reason written next to it
- **Build order (decision D25).** Interfaces and invariant tests come first (Stage 1). Then one complete path runs through every layer (Stage 2). Then each layer widens to the full specification (Stages 3 to 6). This is an ordering, not a scope cut: every stage below is part of the product.

## 2. Rules for moving through the plan

1. **Work in order.** A phase starts only when every phase it depends on has passed its exit gate. Phases marked *parallel* may run at the same time, with one agent per phase and no two agents editing the same files.
2. **A task is done only when its check has passed.** "Done" means the stated check was run and passed, not that the code was written. If a check cannot be run, the task stays `[~]` with a note.
3. **A phase is done only when its exit gate passes.** That means its own gate items plus the standard gate in section 3. Record the evidence (commit, commands run, results) in the progress log (section 6).
4. **Do not skip ahead to "make it work".** If a later phase reveals a defect in an earlier one, reopen the earlier task, fix it there, re-run that phase's gate, then continue.
5. **Undecided items are not invented.** Where a phase depends on a recommendation the founder has not approved, the plan says so in a **Decision gate** line. The build follows the specification's recommendation, kept configurable, and the founder is asked before the phase exits. See section 5.
6. **Keep this file true.** Update the status markers and the progress log in the same commit as the work. If tasks have to be added, split or reordered, edit this file and say why in the log.
7. **Design before UI code.** No screen is built until its design has been signed off in the Design and brand track (Stage D). A UI phase names the D phases it depends on, and its gate includes design QA (G6).

## 3. The standard gate (applies to every phase)

Every phase exit also requires all of the following, where they apply to what the phase touched:

- [ ] **G1 Build:** `anchor build` succeeds for both programs. Rust services and crates compile. Web apps run `pnpm build` cleanly.
- [ ] **G2 Format and lint:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the web lint/typecheck all pass.
- [ ] **G3 Tests:** all existing tests pass, not only the new ones. New behaviour has tests, including failure and adversarial cases.
- [ ] **G4 Program safety:** every changed on-chain file has been run through the Solana MCP `program_autofixer`, until it reports no critical or high issue.
- [ ] **G5 Review:** the `code-review` skill has been run on the phase's diff, and real findings are fixed. At the end of each stage, also run the `security-review` skill.
- [ ] **G6 Design QA** (UI phases only). Every screen the phase touched passes all of these:
  - **Matches the design.** Opened in the browser pane at 1440px and 390px wide, in light and dark themes, and compared side by side with its signed-off design (D.6). Each difference is fixed, or approved and recorded.
  - **States.** Every state in §19.2 is exercised (loading, empty, error, pending transaction, not signed in, not permitted), plus the screen's states in §19.5.
  - **Tokens only.** No raw colour values, font sizes, shadows or durations outside the token files. A lint rule enforces this.
  - **Accessibility.** axe reports no serious or critical issue; Lighthouse accessibility is 95 or higher; a keyboard-only pass works with visible focus; reduced motion is respected; the page reflows at 320px wide and at 200% zoom.
  - **Copy.** Wording follows the content guide (D.9).
  - **Performance.** On the preview deployment, Lighthouse mobile reports LCP under 2.5 s and CLS under 0.1.
  - **Polish.** The `baseline-ui` skill has been run on the diff. Where motion changed, the `review-animations` skill has been run too.
- [ ] **G7 Docs:** this file, the relevant `docs/` pages and, for decisions, `product-detail.md` §31 are updated.
- [ ] **G8 CI:** committed and pushed, and the GitHub Actions run for that commit is green.

---

## 4. Stages

| Stage | Name | Ends with |
|---|---|---|
| 0 | Foundation | Toolchain, repo, agent tooling and accounts ready |
| D | Design and brand (runs alongside Stages 1–5) | Brand identity, design system and every screen designed, accessible and signed off before it is built |
| 1 | Interfaces and core libraries | Programs' interfaces frozen; maths and hashing proven; every invariant written as a test |
| 2 | First complete path | A public crypto-price market created, traded, resolved trustlessly and redeemed, through the real UI, on devnet |
| 3 | Full protocol | Disputes, voids, registrar approvals, football resolution with evidence, protocol API and SDK |
| 4 | Full application | Private markets and channels, creators, indexer, backend, every trader, creator and admin screen |
| 5 | Protocol website | `trayse.tech`: library, explorer, docs |
| 6 | Hardening | Fuzzing, the full invariant suite, threat review, monitoring, verifiable builds |
| 7 | Mainnet launch | Programs live on mainnet under multisig; first real markets |
| 8 | Hackathon submission | Submitted by Tue 8 Dec 2026, 4:00pm ET (time-triggered; see Stage 8) |
| 9 | After launch | The rest of the specification that depends on launch or on open decisions |

---

### Stage 0: Foundation

#### Phase 0.1: Repository and toolchain
*Spec: D25, D29. Depends on: nothing.*
- [x] 0.1.1 Initialise git on `main` and connect `github.com/xcjohnmark/trayse.tech`. *Check:* commit `5c4104f` exists on GitHub.
- [x] 0.1.2 Pin and install the toolchain in WSL (Agave 4.1.2, Anchor 1.2.2, Rust 1.89, platform tools). *Check:* `solana --version`, `anchor --version` match.
- [x] 0.1.3 Anchor workspace with `trayse-resolution` and `trayse-markets` skeletons and LiteSVM smoke tests. *Check:* `anchor build` and `cargo test` pass locally.
- [x] 0.1.4 Generate program keypairs outside the repo and sync `declare_id!`. *Check:* the addresses in `Anchor.toml` match the keypairs.
- [x] 0.1.5 `.gitignore`, `.gitattributes`, `.env.example`, README. *Check:* no `.env`, `target` or `.obsidian` on GitHub.
- [x] 0.1.6 First CI run green. *Check:* GitHub Actions shows `programs` passing on `main`. *(The founder checks this; the repo is private.)* *(7 Dec 2026: green on `7b0dc1d`, confirmed by the founder. Earlier runs never started: an unquoted `:` in a step name made `programs.yml` invalid YAML.)*

**Exit gate:** 0.1.6 green.

#### Phase 0.2: Agent tooling
*Depends on: 0.1.*
- [x] 0.2.1 Install the official Solana skill (`.claude/skills/solana-dev`, v2.9.0). *Check:* `SOURCE.txt` records the commit.
- [x] 0.2.2 Install the official Solana MCP (`.mcp.json`). *Check:* MCP tools available in a session.
- [x] 0.2.3 Write the development-environment doc. *Check:* `docs/setup/dev-environment.md`.
- [x] 0.2.4 Add `phaseplan.md` (this file) and point `CLAUDE.md` at it. *Check:* committed.

#### Phase 0.3: Accounts and services (founder actions)
*Spec: D32. Guide: `docs/setup/services-setup.md`. Runs in parallel with Stages 1 and 2.*
- [x] 0.3.1 Two personal wallets created; public addresses sent (`FGWu2es5XbnTmJQNBBRZ7jpQijK35JpXdHU11BWmZXPU`, `2Na4gzAUuzm1Qyd4v9GHTEHY8aEsRTXvfUcAj23kMNHi`). *Needed by:* 7.2.
- [x] 0.3.2 Helius account; `HELIUS_API_KEY` in `.env.local`. *Needed by:* 2.5.
- [x] 0.3.3 Pyth Hermes trial key; `PYTH_API_KEY` in `.env.local`. *Needed by:* 2.3.
- [x] 0.3.4 Neon project; `DATABASE_URL` (pooled, AWS eu-central-1). *Needed by:* 4.1.
- [x] 0.3.5 Vercel account linked to GitHub; tell us the `trayse.tech` registrar. Vercel user `xcjohnmark`; domain registered at Namify (`namify.get.tech`). *Needed by:* 2.7, 5.1.
- [x] 0.3.6 football-data.org and API-Football free keys. Both answered a test request on 6 Dec 2026 (API-Football: Free plan). *Needed by:* 3.4.
- [x] 0.3.7 Back up `~/.config/solana/trayse/` (program keypairs) to an encrypted location. *Needed by:* 7.1.
- [x] 0.3.8 Decide the X sign-in fallback (see section 5, decision gate X1). The founder chose option (a) on 6 Dec 2026. *Needed by:* 4.5.

---

### Stage D: Design and brand (parallel track)

Trayse is both infrastructure that companies integrate and an application people put money into, so it has to look trustworthy, read clearly and work for everyone from the first screen. This track does the work a hired design team would do: research, brand strategy, identity, a design system, UX, high-fidelity screens, motion, accessibility, content and usability testing. It runs alongside the engineering stages. A UI phase may start only when the D phases it names have passed their gates (rule 7).

**Quality bar.** On 6 December 2026 the founder set the reference: "a nice and clean brand", like Base, Kalshi and Polymarket, with Kalshi's green as Trayse's colour. This replaced the earlier anystock.xyz reference. The qualities taken from those three are in [`docs/design/inspiration.md`](docs/design/inspiration.md). We borrow qualities, never another product's logo, palette or artwork.

**How the work is made.** Designs are made in code: static screens built with the real design system and fixture data, reviewed in the browser pane. Agents can produce and check that work directly, and it needs no paid design tool (D32). Every font, icon set and component used must have an open licence, recorded in [`docs/design/licences.md`](docs/design/licences.md).

**The design team.** The founder is the creative director and approves at the brand gates (B1–B5, section 5). The other roles are covered by agents and these skills:

| Role | Responsible for | Skills and tools |
|---|---|---|
| Design lead | Direction, critique, consistency across the work | `frontend-design`, `design:design-critique` |
| Brand designer | Strategy, logo, colour, type, motif, guidelines | `frontend-design`, `dataviz` (palette validator), hand-built SVG |
| UX designer and researcher | Personas, information architecture, flows, wireframes, usability tests | `design:user-research`, `design:research-synthesis` |
| Design-system engineer | Tokens, components, the gallery | `shadcn` skill and shadcn MCP, `design:design-system`, `design:design-handoff`, ReUI registry |
| Motion designer | Interaction and motion | `motion` skill and Motion MCP, `emil-design-eng`, `review-animations`, `vercel-react-view-transitions` |
| Accessibility specialist | WCAG 2.2 AA, audits, fixes | `fixing-accessibility`, `design:accessibility-review`, `web-design-guidelines`, axe |
| Content designer | Voice, terminology, every message and state | `design:ux-copy`, `writing-guidelines` |
| Data-visualisation designer | Prices, charts, probabilities, outcome colours | `dataviz` |
| Design QA | Polish and fidelity checks against the designs (G6) | `baseline-ui`, `design:design-critique`, browser pane |
| Video and launch | Pitch video, social and launch assets | HyperFrames skills |

**Where the work lives.**
- Design documents: `docs/design/`.
- Brand assets (logos, icons, favicons, press kit): `brand/`.
- Tokens and components: `packages/ui/`.
- Living style guide: the `/design` route in the app.

#### Phase D.0: Design tooling
*Depends on: 0.2.*
- [x] D.0.1 Install the vetted design skills, copied as-is from their official repositories with `LICENSE` and `SOURCE.txt`: `shadcn`, `frontend-design`, `motion`, `emil-design-eng`, `review-animations`, `baseline-ui`, `fixing-accessibility`. *Check:* each folder in `.claude/skills/` has a `SOURCE.txt` recording its commit.
- [~] D.0.2 Add the Motion MCP (`https://mcp.motion.dev`) and the shadcn MCP (`npx shadcn@latest mcp`) to `.mcp.json`. *Check:* both servers' tools are available in a new session, after Claude Code asks once to enable them.
- [x] D.0.3 Record what was evaluated and not installed, and why. *Check:* listed in `docs/setup/dev-environment.md`.

#### Phase D.1: Research and inspiration
*Depends on: D.0.*
- [x] D.1.1 Teardown of the reference products (anystock.xyz first; replaced on 6 Dec 2026 by Base, Kalshi and Polymarket): colour, type, shape, density, decoration. *Check:* [`docs/design/inspiration.md`](docs/design/inspiration.md).
- [ ] D.1.2 Category study of Polymarket and Kalshi: how probability and price are shown, market-card density, the trade panel, how resolution is displayed. *Check:* findings, and what Trayse does differently, added to `inspiration.md`.
- [ ] D.1.3 Wallet and signing patterns from Phantom and Solflare: connect, sign a message, approve a transaction, errors. *Check:* as D.1.2.
- [ ] D.1.4 Quality references, each studied for one quality: Linear (keyboard-first density), Stripe docs (developer documentation), Mercury (calm in a money product). *Check:* as D.1.2.
- [~] D.1.5 Galleries. Dribbble and the Framer Marketplace have been reviewed. Behance is blocked by a CAPTCHA and Pinterest needs a login, so neither is used unless the founder shares boards in `docs/design/boards/`. *Check:* `inspiration.md` lists the gallery results.
- [!] D.1.6 "Kroma": the founder's intended tool or site is unconfirmed (`kroma.app` is a parked domain). It may be Khroma (`khroma.co`, an AI colour-palette tool), to be used in D.3.4. *Blocked on:* the founder's answer.
- [ ] D.1.7 Moodboard: 12–20 annotated references on one page, each tagged with the quality it contributes. *Check:* reviewed with the founder.

**Exit gate:** `inspiration.md` complete; moodboard reviewed.

#### Phase D.2: Brand strategy
*Spec: §1–§5 (problem, principles). Depends on: D.1.1.*
- [~] D.2.1 Positioning: what Trayse is, for whom (traders, creators, integrating companies), and the one thing it does that others don't (rules fixed in advance, outcomes traceable to evidence). *Check:* §2 of [`docs/design/brand/guidelines.md`](docs/design/brand/guidelines.md).
- [~] D.2.2 Personality: three or four traits, each written as "is / is not" (for example "exact, not cold"). *Check:* in §2 of `guidelines.md`.
- [~] D.2.3 Voice and tone: principles, with examples for marketing, app states, money errors and developer documentation. *Check:* in §2 of `guidelines.md`; reviewed with `writing-guidelines`.
- [~] D.2.4 Name architecture: how the application and the protocol are named and shown together. *Decision gate O10;* until it is decided, both are "Trayse", with "Trayse Protocol" as the descriptor on `trayse.tech`.
- [x] D.2.5 Brand idea. *Superseded on 6 Dec 2026:* the founder chose a direct identity (a TRAYSE wordmark on green) over a concept-driven mark, so there is no separate brand idea for the logo to express. The positioning line stays: every outcome traces back to its rule and evidence.

**Exit gate:** §2 of `guidelines.md` reviewed by the founder. *(Drafted 6 Dec 2026; awaiting review at B4.)*

#### Phase D.3: Brand identity
*Depends on: D.2.*
- [x] D.3.1 Two or three visual directions ("stylescapes"). Each combines colour, type, motif and the brand idea, applied to the same screens: the site home hero and a market page with its trade panel. *Check:* the founder picks one (gate **B1**). *(Three directions were presented on 6 Dec 2026 and Tally was picked, then the founder replaced them the same day with a direction of their own: clean, like Base, Kalshi and Polymarket, in Kalshi-style green. Recorded as D33.)*
- [x] D.3.2 Logo concepts within the chosen direction: three or four marks, each with a wordmark, drawn as SVG. Each is shown at 16, 32 and 512 px, on light and dark, and in one colour. *Check:* the founder picks one (gate **B2**). *(Decided by the founder on 6 Dec 2026: the word TRAYSE in bold capitals, white on green or green on white. Built in Outfit Black. Recorded in D33.)*
- [~] D.3.3 Logo refinement:
  - construction grid
  - clear space
  - minimum sizes
  - one-colour and reversed versions
  - correct and incorrect uses

  Optimised SVG and PNG exports go in `brand/logo/`. *Check:* exports render crisply at every listed size. *(6 Dec 2026: exports and `brand/tools/build_logo.py` done; clear space, minimum sizes, versions and misuse are on the Logo board and in `guidelines.md` §3. Construction grid and a crispness check at every size remain.)*
- [x] D.3.4 Colour system:
  - **Neutrals.** A 12-step neutral scale, slightly green-tinted, from white to ink `#0A0D0C`.
  - **Brand colour.** Trayse Green `#25C98F`, in Kalshi's family by the founder's choice (D33), with an 11-step scale. Green text uses green-700 `#0A7D57`.
  - **Semantic colours.** Success, warning, danger, info.
  - **Outcome colours.** Yes and No, plus an eight-colour palette for multi-outcome markets. They must stay distinguishable under protanopia, deuteranopia and tritanopia, and are always paired with a label or symbol, never colour alone.

  *Check:* a script produces a contrast table for every text-on-background pair in both themes, with every pair passing (4.5:1 for text, 3:1 for large text and interface parts); the `dataviz` palette validator passes; the founder approves (gate **B3**). *(6 Dec 2026: the outcome palette was replaced and the `dataviz` validator passes in both themes, on adjacent pairs and on all pairs among the first three outcomes. Tritanopia is reported but not gated by the validator: its worst neighbouring pair is 6.1 light and 5.9 dark, below the target of 8, so outcome labels stay mandatory. The contrast script passes. Approved by the founder at B3 on 7 Dec 2026, recorded as D34.)*
- [~] D.3.5 Typography: four roles (display, interface text, monospace for numbers, hashes and labels, and a pixel face for brand accents; chosen 6 Dec 2026: Outfit, Geist, Geist Mono, Geist Pixel, files in `brand/fonts/`). Every family must have an open licence (OFL or similar). The work also covers:
  - a fluid type scale
  - weights and tracking
  - tabular numerals for every price and amount
  - glyph coverage for `≥ ≤ ¢ $ → ±`

  *Check:* a specimen page; licences recorded in `docs/design/licences.md`. *(6 Dec 2026: specimen on the Type board; licences recorded; coverage checked: Outfit lacks `≥ ≤ →` and falls back to Geist. The fluid scale remains, in D.4.)*
- [ ] D.3.6 Iconography: one open-licence set (Lucide, the shadcn default), with stroke and size rules. Custom icons are drawn for the Trayse-specific concepts: tiers 0–3, verify, evidence, resolver, dispute, void. *Check:* the icons share a grid and stroke with the set.
- [~] D.3.7 Signature motif: the techno layer chosen on 6 Dec 2026 (pixel glyphs, pixel dissolve, scanlines, ticker, pixel progress; `guidelines.md` §6), built as code for the hero, OG images and empty states. It has a static fallback and a reduced-motion version, and pauses when off-screen. *Check:* holds 60 fps on a mid-range phone profile; under 30 KB.
- [x] D.3.8 Imagery rules: the real product interface is the hero; no stock photos; no generic 3D shapes; charts and diagrams follow `dataviz`. *Check:* in the guidelines (§8).
- [~] D.3.9 Brand guidelines covering every item above. *Check:* `docs/design/brand/guidelines.md`; the founder approves (gate **B4**).
- [~] D.3.10 Favicon and app icons:
  - `favicon.svg`, which adapts to dark mode
  - `favicon.ico`
  - Apple touch icon (180 px)
  - maskable PWA icons (192 and 512 px)
  - the icon shown in wallet connection prompts

  *Check:* correct in browser tabs in light and dark, and in a wallet's connection prompt on devnet.

**Exit gate:** B1–B4 passed; brand assets committed in `brand/`.

#### Phase D.4: Design system
*Depends on: D.3.1, D.3.4, D.3.5 (the rest of D.3 may finish in parallel).*
- [ ] D.4.1 Token architecture, as CSS variables in OKLCH in a single source, `packages/ui/tokens.css` (Tailwind v4 `@theme`). There are three layers: primitives, then semantic tokens with shadcn names (`--background`, `--primary`, `--muted-foreground`, ...), then Trayse tokens (`--yes`, `--no`, `--outcome-1` to `--outcome-8`, `--tier-0` to `--tier-3`). Light and dark themes share one base for the website and the app. *Check:* a lint rule fails CI on any raw colour value outside the token files. *(8 Dec 2026, in progress: `packages/ui/tokens.css` holds all three layers (primitives, shadcn semantic names for light and `.dark`, Trayse tokens), mapped through `@theme inline`. Not done: the values are the B3-approved hex, not yet OKLCH, and the raw-colour lint rule is not written. Tier colours are [Proposed].)*
- [ ] D.4.2 Spacing (4 px base), radius, elevation, glass surfaces, layering order, breakpoints, page grid and container widths. Density: comfortable on the website, compact for app tables and the admin console. *Check:* shown in the gallery. *(8 Dec 2026, in progress: spacing, radius (6/10/14/18 px), shadows and z-index tokens exist; glass surfaces, breakpoints and density are not yet defined.)*
- [ ] D.4.3 Motion tokens: a duration scale, easing curves (ease-out by default, plus one signature curve), and the reduced-motion policy. *Check:* reviewed with `emil-design-eng`. *(8 Dec 2026, in progress: duration scale, `--ease-standard`, `--ease-in-out`, the signature curve and a reduced-motion override exist; the `emil-design-eng` review has not run.)*
- [ ] D.4.4 Base components, installed through shadcn and themed only with tokens:
  - Actions and inputs: button, input, select, combobox, form validation.
  - Overlays: dialog, sheet, drawer, popover, tooltip, command menu.
  - Feedback: toast, skeleton.
  - Display: tabs, table, badge, card.

  The primitive library is chosen from the current shadcn guidance (Radix or Base UI), and the reason is recorded. *Check:* every component appears in the gallery in every state (hover, focus, active, disabled, loading, error), in light and dark. *(8 Dec 2026, in progress: shadcn 4.24 `base-nova` preset, so the primitive library is **Base UI**, chosen because it is the current shadcn default [Proposed, reason to confirm]. Installed: button, input, label, badge, card, dialog, tooltip, tabs, table, progress, separator, skeleton, sonner. Missing: select, combobox, form validation, sheet, drawer, popover, command menu. Components live in `apps/web/src/components/ui`, with only the tokens in `packages/ui` [Proposed deviation from "only `packages/ui` components"].)*
- [ ] D.4.5 ReUI components where they add value, installed through the shadcn registry and restyled with tokens: Data Grid for the portfolio and admin tables, Filters for discovery. *Check:* licence recorded; tokens only.
- [ ] D.4.6 Trayse components, each with a written specification of props, states and accessibility notes (`design:design-handoff`):
  - **Prices and outcomes.** Outcome price bar and probability display. Price chart, with a table alternative.
  - **Markets.** Market card, which flips to show its rules and tier.
  - **Trading.** Trade panel, with the quote breakdown, slippage and stale-quote states. Price-impact and depth preview.
  - **Transactions.** Transaction-state stepper: signing, submitted, confirmed, finalised, and failed with "nothing moved".
  - **Trust and evidence.** Tier badge. Verify badge, and a verify drawer that recomputes a hash in the browser and shows match or mismatch. Evidence timeline. Resolution status timeline.
  - **Data display.** Hash and address display: shortened, copyable, linked to an explorer, full value on request. Cut-off countdown. Refund-factor display.
  - **Status banners.** Closed; posted, not final; disputed; voided.
  - **Wallet.** Wallet button and account menu.
  - **Empty states.** One empty-state pattern used everywhere.

  *Check:* each component is in the gallery with every state. *(8 Dec 2026, in progress: built in `apps/web/src/components/trayse`: outcome prices, market card (no flip yet), trade panel (quote breakdown, slippage, stale notice), transaction stepper (signing, confirmed, failed with "nothing moved"; no separate submitted or finalised state yet), tier badge, "Verify rules" dialog (recomputes the template spec hash in WASM and compares it with the chain), resolution timeline, address display, countdown, status banners, wallet button, empty state. Not built: price chart, depth preview, evidence timeline, refund-factor display, written component specifications.)*
- [ ] D.4.7 The `/design` gallery: a route in the app, shown in development and preview builds only, that renders every token and every component in every state. This is the living style guide and the reference for G6. *Check:* the `design:accessibility-review` skill passes on it. *(8 Dec 2026, in progress: `/design` renders the tokens and the built components, in light and dark, and returns 404 when `VERCEL_ENV=production`. Checked in the browser pane with no console errors. The `design:accessibility-review` check has not run.)*
- [ ] D.4.8 Audit of the whole system with the `design:design-system` skill. *Check:* findings fixed.

**Exit gate:** standard gate (G1–G3, G6 on the gallery).

#### Phase D.5: UX architecture
*Spec: §6–§8 (actors), §17 (Flows 1–22), §19. Depends on: D.1. Parallel with D.2–D.4.*
- [ ] D.5.1 Personas and jobs to be done for each actor in the specification: trader, creator, channel member, integrator developer, admin and reviewer. Each persona lists its top tasks. *Check:* `docs/design/ux/personas.md`.
- [ ] D.5.2 Information architecture: the site map in §19.1 becomes navigation for `trayse.tech` and the app. That covers the header, the footer, the app navigation, the mobile navigation and the URL scheme. *Check:* `docs/design/ux/ia.md`.
- [ ] D.5.3 Screen-by-screen diagrams of Flows 1–22, including every signing step and every state where money moves. *Check:* `docs/design/ux/flows.md`.
- [ ] D.5.4 Wireframes for every screen in §19.3 and §19.4, at desktop and mobile widths, including the states in §19.2 and §19.5. *Check:* walked through with the founder.
- [ ] D.5.5 Trust patterns, defined once and reused everywhere:
  - how the tier is shown
  - what is centralised today (P12)
  - evidence and verification
  - "posted, not final"
  - refunds

  *Check:* in `docs/design/ux/patterns.md`.

**Exit gate:** wireframes walked through with the founder.

#### Phase D.6: High-fidelity screens
*Depends on: D.4, D.5.4. Each batch is signed off at gate **B5** before the engineering phase that builds it starts.*
- [ ] D.6.1 **Batch 1, the first path** (needed by 2.7):
  - app landing
  - wallet connection
  - market details
  - trade panel, in every state
  - rules view and verify
  - the creator flow for price markets
  - portfolio and redeem
  - the resolution view
- [ ] D.6.2 **Batch 2, `trayse.tech`** (needed by 5.1–5.3):
  - home, whose hero shows the real product with a four-step "how it works"
  - problem and solution
  - how resolution works, with its diagram
  - template library and template details
  - explorer and resolution record
  - architecture and security
  - the documentation layout
  - brand and press kit
  - accessibility statement
- [ ] D.6.3 **Batch 3, the rest of the app** (needed by 4.6 and 4.7):
  - discovery
  - activity and history
  - private markets, the channel page and the invitation preview
  - notifications
  - profile and settings
  - creator application and creator dashboard
  - the full market-creation wizard
  - channel, member, access-request and invitation-link management
  - analytics
- [ ] D.6.4 **Batch 4, the admin console** (needed by 4.8): dense, keyboard-first, enterprise grade.
- [ ] D.6.5 Responsive rules:
  - what collapses at each breakpoint (for example, the trade panel becomes a bottom sheet on mobile)
  - touch targets of at least 44 px
  - no horizontal scrolling at 320 px

  *Check:* every batch is shown at 1440 px and 390 px wide.

Every screen is designed in light and dark, at 1440 px and 390 px wide, with fixture data covering each §19.2 and §19.5 state.

#### Phase D.7: Interaction and motion
*Depends on: D.4.3. Parallel with D.6.*
- [ ] D.7.1 Interaction principles:
  - feedback within 100 ms
  - never show an optimistic balance (§19.2)
  - an explicit confirmation step for every action that moves money
  - undo wherever it is possible

  *Check:* in `docs/design/interaction.md`.
- [ ] D.7.2 Motion specifications for the key moments:
  - price changes
  - the transaction stepper
  - trade confirmation
  - flipping a market card to show its rules
  - verify success and mismatch
  - page transitions (the View Transitions API)
  - logo hover

  *Check:* each is shown in the gallery; `review-animations` passes.
- [ ] D.7.3 Reduced motion and performance: every animation has a reduced-motion version and animates only `transform` and `opacity`. *Check:* the gallery is tested with reduced motion turned on.
- [ ] D.7.4 Keyboard model: a command menu (Ctrl/⌘ K), trade-panel shortcuts, and the focus order on every screen. *Check:* documented, and tested in G6.

#### Phase D.8: Accessibility
*Target: WCAG 2.2 AA across the website and the app. Runs through D.3–D.6 and every UI phase.*
- [ ] D.8.1 Colour is never the only signal. Outcomes, gains and losses also carry a label, a sign (+/−) or an arrow. *Check:* the gallery passes in greyscale.
- [ ] D.8.2 Keyboard and focus: a focus-ring token, skip links, focus trapping in dialogs (including wallet dialogs), and focus returned when a dialog closes. *Check:* the gallery passes a keyboard-only test.
- [ ] D.8.3 Screen readers:
  - Price updates use polite live regions, rate-limited.
  - Transaction status changes are announced.
  - Hashes and addresses have readable names.
  - Charts have table alternatives.

  *Check:* NVDA on Windows (free) passes on the batch 1 screens.
- [ ] D.8.4 Automated checks in CI: axe through Playwright on the gallery and every key screen, plus `eslint-plugin-jsx-a11y`. *Check:* CI fails on a deliberately introduced violation.
- [ ] D.8.5 Manual audit of each batch with `fixing-accessibility` and `design:accessibility-review`. *Check:* findings fixed.
- [ ] D.8.6 Accessibility statement page on `trayse.tech`: what is supported, known gaps, and how to report a problem.

#### Phase D.9: Content design
*Depends on: D.2.3. Replaces the old task 2.6.4.*
- [ ] D.9.1 Content guide and glossary: one term per concept, matching the specification. It covers market, outcome, share, resolution, "posted" and "final", void, refund factor and tier. *Check:* `docs/design/content.md`.
- [ ] D.9.2 Microcopy for:
  - every state in §19.2 and §19.5
  - every API error code, saying whether funds could have moved (§23.3)
  - every wallet and signing prompt

  Written with `design:ux-copy`. *Check:* every string in batch 1 comes from the guide.
- [ ] D.9.3 Website copy. Factual claims only (P13), each linked to proof where it exists.
- [ ] D.9.4 Number and time formats:
  - **Prices.** One format, cents or percent, decided here and used everywhere.
  - **USDC.** Two decimals.
  - **Shares.** Precision fixed here.
  - **Cut-offs.** Local time with UTC on hover.
  - **Relative times.** Used only where exact time does not matter.

  *Check:* implemented as shared formatters with tests.

#### Phase D.10: Usability testing
*Depends on: 2.7 (a devnet preview exists). Repeated before 7.4.*
- [ ] D.10.1 Test plan with five tasks: find a market, buy, read the rules and verify them, create a price market, redeem. *Check:* `docs/research/usability-plan.md`.
- [ ] D.10.2 Sessions with the founder and three to five friends on the devnet preview. *Check:* findings synthesised with `design:research-synthesis` in `docs/research/usability-1.md`.
- [ ] D.10.3 Fix the findings and re-test the tasks that failed. *Check:* each finding marked fixed or deferred with a reason.

#### Phase D.11: Design QA (continuous)
- [ ] D.11.1 G6 on every UI phase (section 3).
- [ ] D.11.2 Visual regression: Playwright screenshots of the gallery and the key screens, compared on every pull request. *Check:* CI fails on an unapproved visual change.
- [ ] D.11.3 A `design:design-critique` pass at the end of each UI stage (2, 4, 5). *Check:* findings fixed or recorded.

#### Phase D.12: Launch and marketing assets
*Depends on: D.3. Needed by Stage 8.*
- [ ] D.12.1 Open Graph images for every page type, generated with `next/og` for markets and templates. *Check:* correct previews in the X and Discord card validators.
- [ ] D.12.2 Social profile images and banner; the GitHub repository's social preview.
- [ ] D.12.3 Brand video kit for the pitch and walkthrough videos (8.3, 8.4): title cards, lower thirds, transitions, the motif in motion, made with HyperFrames.
- [ ] D.12.4 Downloadable press kit on `trayse.tech/brand`: logos, colours, fonts and short descriptions.

---

### Stage 1: Interfaces and core libraries

The goal is to fix the shapes of everything before building the insides, and to prove the two hardest pieces of mathematics and hashing in isolation.

#### Phase 1.1: Canonical hashing and commitments (`crates/trayse-commit`)
*Spec: §12.3, §11.5, §13.4, §23.5, §24.1, D19. Depends on: 0.1.*
- [x] 1.1.1 Create the `crates/` workspace members: `trayse-commit` as a `no_std`-compatible Rust library. *Check:* builds for host and SBF.
- [x] 1.1.2 Canonical JSON serialisation (RFC 8785 JCS: sorted keys, fixed number and string formatting). *Check:* passes the RFC 8785 test vectors.
- [x] 1.1.3 SHA-256 helpers for template specifications, source declarations and evidence bundles. *Check:* known-answer tests.
- [x] 1.1.4 Salted parameter commitment `H(domain_tag ‖ canonical(params) ‖ salt)`, with a domain tag per use so a hash from one context cannot be replayed in another. *Check:* tests show that changing the parameters, the salt or the tag changes the hash.
- [x] 1.1.5 Compile to WebAssembly (`wasm-bindgen`) for browser "Verify" checks. *Check:* a Node test gets byte-identical hashes from the Rust and WebAssembly builds.

**Exit gate:** standard gate; a hash computed in the browser equals the same hash computed in Rust for the same input. *(6 Dec 2026: G1–G5 and G7 passed; the WASM, native Rust and a separate JavaScript reference agree on 1,010,586 checks. G8 passed 7 Dec 2026: `dc7409d` and `7b0dc1d` pushed, `programs` and `templates` CI green.)*

#### Phase 1.2: LMSR maths (`crates/trayse-lmsr`)
*Spec: §16.3–16.11, INV-1, INV-11, U3. Depends on: 0.1. Parallel with 1.1.*
- [x] 1.2.1 Fixed-point type and exp/ln that each return a guaranteed **lower** or **upper** bound (directed rounding), `no_std`, with no floating point in the on-chain path. *Check:* compared against a high-precision reference (`rug`/MPFR, or Python `mpmath`) over a dense grid; every result lies on its declared side of the true value, and the error is documented.
- [x] 1.2.2 Log-sum-exp cost function `C(q) = m + b·ln Σ exp((q_j − m)/b)` with `m = max q`, plus a certified upper bound `C_up`. *Check:* property tests confirm `C_up(q) ≥ C(q) ≥ max q` for random states.
- [x] 1.2.3 Buy with a fixed amount: the closed-form number of shares, rounded down. Sell a number of shares: the proceeds, rounded down. The cost of a fixed number of shares, rounded up. *Check:* property tests confirm no trade charges less, or pays more, than the exact value.
- [x] 1.2.4 Reserve accounting that cannot drift: after every trade the reserve is set from `ceil(C_up(q'))`, so it never depends on trade order. *Check:* random buy/sell sequences of up to 10,000 trades end with `reserve ≥ max q` and `reserve ≥ C(q)`, with no drift.
- [x] 1.2.5 A second, independent safety check: the charged amount is checked using exponentials only (`S·exp_down(cost/b) ≥ S'_up`). *Check:* a deliberately faulty logarithm is caught by this check in a test.
- [x] 1.2.6 Price bounds: reject any trade that would push a price outside `[p_min, p_max]` (placeholder 1% / 99%, configurable). *Check:* boundary tests.
- [x] 1.2.7 Prices and the funding needed for a given depth, `F = b·ln N`, for 2 to 8 outcomes. *Check:* reproduces the worked numbers table in §16.4.
- [x] 1.2.8 Void refund maths: cost-basis refunds, scaled down pro rata if the pool cannot cover them in full (§16.9). *Check:* reproduces the §16.9 insolvency example (495.81 against 469.31) and shows that the factor fixes it.
- [x] 1.2.9 Measure on-chain compute cost: a test program calls buy and sell with 2 and 8 outcomes. *Check:* the compute units are recorded in the progress log, and the worst case is below 200,000 per instruction with margin.
- [x] 1.2.10 WebAssembly build for front-end quotes. *Check:* WebAssembly quotes match the on-chain results exactly for 1,000 random trades.

**Exit gate:** standard gate; U3 is answered in `product-detail.md` §30.1, with precision and compute figures. *(6 Dec 2026: G1–G5 and G7 passed; U3 answered. Reference grid: 0 wrong-side results over 521,664 points; 29,581 reference trades, 0 violations; 10,000-trade sequences without drift; WASM and SBF match native on 1,000 trades. Compute: worst buy 40,569 CU and worst sell 36,400 CU with 8 outcomes; by outcome count n = 2..8, buys 17,868–40,486 and sells 14,574–36,385. Review: price band now applies to buys only (P9), `basis_after_sale` returns the removed amount, zero-proceeds sells allowed. G8 passed 7 Dec 2026: `dc7409d` and `7b0dc1d` pushed, `programs` and `templates` CI green.)*

#### Phase 1.3: Template specification format and the first templates
*Spec: §12.1–12.6, §12.10, §14.2, §14.5, D30. Depends on: 1.1.*
- [x] 1.3.1 JSON Schema for template specifications, covering every field group in §12.1 plus the resolution tier and the question pattern in §12.10. *Check:* the two §12 examples validate.
- [x] 1.3.2 JSON Schema for source capability declarations (§12.10, principle 2). *Decision gate R34.* *Check:* a Pyth crypto feed declaration validates.
- [x] 1.3.3 Write `crypto.price_at_time.gte@1` and `crypto.price_at_time.lt@1` (tier 0, permissionless, with a feed allowlist). *Check:* schema-valid; the question renders from fields.
- [x] 1.3.4 Write `football.match_result.ft@1`, `football.total_goals.ou@1` and `football.btts@1` (tier 1, two sources), each with a full edge-case list and void reasons. *Check:* schema-valid; a reviewer checklist is completed for each.
- [x] 1.3.5 Question renderer, shared Rust code compiled to WebAssembly. *Check:* the same parameters render the same text everywhere, and the rendering is covered by the template hash.
- [x] 1.3.6 Store the template files under `templates/`, with their hashes produced by `trayse-commit`. *Check:* CI recomputes the hashes and fails on any mismatch.

**Exit gate:** standard gate; five specifications frozen with recorded hashes. *(6 Dec 2026: G1–G5 and G7 passed. Schema checks 45/45; hashes match `templates/hashes.json`; WASM and native renderer agree on 206 checks over 46 vectors. R34 is not approved, so the source declaration schema (1.3.2) stays Proposed. Spec gaps are listed in `templates/REVIEW.md`. G8 passed 7 Dec 2026: `dc7409d` and `7b0dc1d` pushed, `programs` and `templates` CI green.)*

#### Phase 1.4: Resolution program interface
*Spec: §11, §13, §21.1, §21.2, §21.6, §21.7. Depends on: 1.1.*
- [x] 1.4.1 Account structs: `ProtocolConfig`, `Resolver`, `Template`, `Integrator`, `Resolution`, `Dispute`, bond vault, plus `Source` if R34 is approved. Sizes are documented.
- [x] 1.4.2 Instruction signatures with their account constraints and no logic yet: `initialize`, `set_config`, `add_resolver`, `remove_resolver`, `register_template`, `set_template_status`, `register_integrator`, `register_resolution`, `cancel_resolution`, `post_outcome`, `resolve_with_pyth`, `dispute`, `open_review`, `rule_dispute`, `finalize`, `expire`.
- [x] 1.4.3 Error codes and events (emitted with `emit_cpi!`, so long logs can't drop them).
- [x] 1.4.4 Seeds for every derived address (PDA), documented in `docs/protocol/accounts.md`.
- [x] 1.4.5 Generate the program's interface description (IDL). *Check:* `anchor build` emits it, and it is committed under `idls/` (the folder Anchor's `declare_program!` reads; the plan said `idl/` until 6 Dec 2026).

**Exit gate:** standard gate; the interface review is recorded (every instruction in §21.2 is present, or its absence is explained). *(6 Dec 2026: G1–G5 and G7 passed; review recorded in [`docs/protocol/accounts.md`](docs/protocol/accounts.md). All 16 instructions present, plus `settle_bond`. G8 passed 7 Dec 2026: `dc7409d` and `7b0dc1d` pushed, `programs` and `templates` CI green.)*

#### Phase 1.5: Markets program interface
*Spec: §16, §21.3–21.6. Depends on: 1.4. Parallel with 1.3.*
- [x] 1.5.1 Account structs: `AppConfig`, `Creator`, `Channel`, `ChannelMember`, `Market`, `MarketAccess`, `Position`, vault, bond vault.
- [x] 1.5.2 Instruction signatures: `initialize`, `set_config`, `set_pause`, `grant_creator`, `revoke_creator`, `create_channel`, `approve_member`, `remove_member`, `leave_channel`, `create_market`, `fund_market`, `approve_trader`, `revoke_trader`, `cancel_market`, `buy`, `sell`, `settle_market`, `redeem`, `claim_refund`, `withdraw_liquidity`, `claim_fees`.
- [x] 1.5.3 The Markets program calls into the Resolution program through `declare_program!` and the Resolution program's interface description.
- [x] 1.5.4 Error codes, events, seeds, interface description. *Check:* as in 1.4.

**Exit gate:** standard gate. *(6 Dec 2026: G1–G5 and G7 passed. All 21 instructions of §21.4 present, plus `register_integrator` (the integrator PDA can only sign through this program). Calls into the Resolution program use `declare_program!` on `idls/trayse_resolution.json`; `idls/trayse_markets.json` matches the build. Review fixed three nits (fee share on cancel, private markets must be restricted, unfunded markets can settle); void rounding dust is left for Stage 2 (INV-16). Interface and open points in [`docs/protocol/accounts.md`](docs/protocol/accounts.md). G8 passed 7 Dec 2026: `dc7409d` and `7b0dc1d` pushed, `programs` and `templates` CI green.)*

#### Phase 1.6: Invariant test suite
*Spec: §27 (INV-1 to INV-17). Depends on: 1.4, 1.5.*
- [x] 1.6.1 Test harness: LiteSVM fixtures for both programs, a mock Pyth update account, a USDC-like mint, and helpers for keys, markets and trades.
- [x] 1.6.2 Write every invariant as a test: accept, negative, adversarial and boundary cases, exactly as §27 lists them. Each test fails now, marked `#[ignore = "phase X.Y"]` with the phase that will make it pass.
- [x] 1.6.3 Coverage matrix in `docs/testing/invariants.md`: invariant → test names → the phase expected to turn them green.

**Exit gate:** standard gate; all 17 invariants exist as runnable tests. *(7 Dec 2026: G1–G5 and G7 passed. `crates/trayse-invariants`: LiteSVM harness for both programs, mock Pyth `PriceUpdateV2` (layout checked against Pyth's source), USDC-like mint. 117 invariant tests: 33 pass today on constraints alone, 84 are ignored with their phase and all 84 fail when run. Errors are matched by name and number, so a same-numbered error from the other program cannot pass a test. Coverage in [`docs/testing/invariants.md`](docs/testing/invariants.md). Stage 1 security review: no finding at the reporting threshold; two design gaps recorded for decision in `docs/protocol/accounts.md` open points 14 and 15. G8 passed 7 Dec 2026: `66ffe7a` pushed, CI green. Stage 1 complete.)*

---

### Stage 2: First complete path (devnet)

One market type all the way through: a **public crypto-price market**, created by a creator, traded, resolved from Pyth without any resolver, finalised and redeemed, through the real UI.

#### Phase 2.1: Resolution program core
*Depends on: 1.6.*
- [x] 2.1.1 `initialize`, `set_config`, `add_resolver`, `remove_resolver`, `register_template` (governance only).
- [x] 2.1.2 `register_integrator`. *Decision gate R23* (open or approved registration; build open, controlled by a configuration flag).
- [x] 2.1.3 `register_resolution` for permissionless tier-0 templates, with timing checks and the on-chain feed allowlist check (§12.10).
- [x] 2.1.4 `post_outcome` with every condition in §11.4: resolver set, not the creator, state, time, template version, outcome index, evidence hash.
- [x] 2.1.5 `finalize` and `expire` (void after the deadline).
- [x] 2.1.6 Tests now passing: INV-3, INV-9, INV-10, INV-12, and the expiry half of INV-16. *(Per Phase 1.6: "the expiry half" means anyone can expire the record; holders claiming refunds needs `claim_refund`, which is 3.1.)*

**Exit gate:** standard gate; the listed invariants are un-ignored and green. *(7 Dec 2026: G1–G5 and G7 passed. Handlers implemented: `initialize`, `set_config`, `add_resolver`, `remove_resolver`, `register_template`, `register_integrator` (open while `integrator_registration_open`, governance co-signs while closed: R23 built as a flag), `register_resolution`, `cancel_resolution` (brought forward for 2.3.5), `post_outcome`, `finalize`, and the deadline half of `expire`. Still stubbed: `set_template_status` (3.2), `resolve_with_pyth` (2.2), the dispute instructions and the ruling-timeout half of `expire` (3.1). All 15 tests tagged 2.1 un-ignored with assertions unchanged; two INV-14 approval tests tagged 3.2 also pass on the co-signature check (they need rewriting if U7 picks Ed25519). New error `OnChainVerifiedTemplate` (6047) moves `NotImplemented` to 6048. Nine boundary choices marked [Proposed] in `docs/protocol/accounts.md`, e.g. a resolver cannot post on an on-chain-verified template (open point 7 for 2.2.3). G8 passed 7 Dec 2026: `25e5e41` pushed, CI green.)*

#### Phase 2.2: Pyth trustless settlement
*Spec: §14.2, U4, U11. Depends on: 2.1. Needs 0.3.3.*
- [x] 2.2.1 Proof of concept on devnet: fetch real Hermes updates at chosen timestamps and confirm that `prev_publish_time < T ≤ publish_time` behaves as documented since the August 2026 upgrade. *Check:* the observations are written to `docs/research/pyth-timestamp-proof.md`. *(7 Dec 2026: 18 of 18 Hermes requests matched the rule. Posting through the receiver on devnet is moved to 2.5.3, because the development wallet has no devnet SOL.)*
- [x] 2.2.2 `resolve_with_pyth`. It checks:
  - the update account is owned by the Pyth receiver program
  - the feed is on the template's allowlist
  - the update is fully verified
  - `prev_publish_time < expiry ≤ publish_time`

  It then derives the outcome by comparing the price with the strike, and copies the price into the evidence fields. *Check:* tests with a valid update, a wrong feed, a partially verified update, an update earlier than the expiry, a later update that is not the first, and a substituted account. *(Done: `inv_12_single_submission.rs`, `resolve_with_pyth.rs`. The price goes into the `PriceSettled` event, and an evidence hash over the price message goes on the record.)*
- [x] 2.2.3 Fallback if no valid update exists: after a timeout, the template's void path applies. *Check:* test. *(Done. After the 300 s price window, a resolver may post a template void, never an outcome. A valid update overturns that void inside its dispute window. With no post at all, `expire` voids after the deadline. Tier-0 records need a deadline of at least expiry + 24 h. All [Proposed].)*

**Exit gate:** standard gate; U4 is marked answered in §30.1. *(7 Dec 2026: G1–G5 and G7 passed; G8 is pending the push. U4 answered. 198 tests pass and 0 fail; 65 are ignored, and all 65 fail when run. `resolve_with_pyth` costs 13,889 CU. The G5 review found 2 important issues, both fixed: a resolver void could pre-empt a valid update, and a tier-0 deadline could be too short. It also found 4 nits: 3 fixed, and 1 kept as a recorded Proposed choice (both Pyth receivers accepted).)*

#### Phase 2.3: Markets program core (public markets)
*Depends on: 1.2, 2.1.*
- [x] 2.3.1 `initialize`, `set_config`, `set_pause`, `grant_creator`, `revoke_creator`.
- [x] 2.3.2 `create_market` (calls `register_resolution` with the signer as declared creator) and `fund_market` (vault owned by a derived address, `b` set from the funding).
- [x] 2.3.3 `buy` and `sell` using `trayse-lmsr`, with slippage limits, the price bounds, the minimum trade, fees accounted separately, and the solvency assertion after every trade.
- [x] 2.3.4 `settle_market`, `redeem`, `withdraw_liquidity`, `claim_fees`. *Decision gate O2/O3:* fee rate and minimums are placeholders in on-chain configuration.
- [x] 2.3.5 `cancel_market` while no shares are outstanding (R25).
- [x] 2.3.6 Tests now passing: INV-1, INV-2, INV-5, INV-6, INV-8, INV-11, INV-14, and the public half of INV-13. *(Done: all 26 tests tagged 2.3 un-ignored and green; 5 refund tests tagged 3.1 also green, since `claim_refund` landed here. Three Phase 1.6 tests were corrected, recorded in `docs/testing/invariants.md`; the INV-11 reading is [Proposed].)*

**Exit gate:** standard gate; listed invariants green; compute units for buy and sell recorded. *(7 Dec 2026: G1–G5 and G7 passed; G8 pushed as `5d8f420`, CI result to be confirmed by the founder. 237 tests pass and 0 fail; 34 are ignored, and all 34 fail when run. Compute units: buy 47,043–48,651 at 2 outcomes and 66,615–68,150 at 8; sell 37,046 and 58,809. The G5 review found 1 important issue, fixed (funding above the maximum liquidity was stranded; now `FundingAboveMaximum`), 1 pre-existing open point (rounding dust is never withdrawn) and 4 nits: 1 fixed, 3 recorded as Proposed choices or left for Phase 4.3.)*

#### Phase 2.4: Generated clients
*Depends on: 2.3.*
- [x] 2.4.1 Generate TypeScript clients for both programs with Codama (`@solana/kit` 8.x) into `packages/clients`. *Check:* the TypeScript typecheck passes, and a script on a local Surfpool network runs create → fund → buy → sell. *(7 Dec 2026: Codama 1.11 with `@codama/renderers-js` 2.9 renders `packages/clients/src/generated/{resolution,markets}` from `idls/`; `tsc --noEmit` passes and regeneration is byte-identical. `scripts/local-network.sh` starts Surfpool 1.9 offline and deploys both programs at their fixed addresses; `npm run local:path` ran create → fund (100 USDC) → buy (10 USDC) → sell (half) and printed "local path OK".)*
- [x] 2.4.2 Rust client usage for services (`declare_program!` or the generated Rust client). *Check:* a Rust integration test calls both programs. *(7 Dec 2026: new crate `crates/trayse-client` uses `declare_program!` on `idls/*.json`, plus PDA helpers. `tests/client.rs` builds Resolution `initialize`, Markets `initialize`, `register_integrator` (CPI into Resolution), `grant_creator`, `buy` and `sell` only from client types, decodes the resulting accounts with the client and matches them against the program crates; every PDA helper matches the harness. 2 tests pass.)*

#### Phase 2.5: Devnet deployment and operations scripts
*Depends on: 2.2, 2.3. Needs 0.3.2.*
- [x] 2.5.1 Scripts in `scripts/` for: deploy, initialise the configurations, add a resolver, register the price templates, grant creator. *(7 Dec 2026: `scripts/deploy.sh` deploys or upgrades both programs at their fixed addresses, using Helius devnet when the key is set; the key is redacted from all output. `packages/clients/scripts/setup.ts` (`npm run setup -- <step>`) runs the steps `mint`, `init`, `templates`, `resolver`, `creator`, `faucet` and `all`. Each step is idempotent and records public addresses in `deployments/<cluster>.json`. Checked on local Surfpool: `setup all` ran after the local path and skipped every step already done. [Proposed] devnet collateral is a Trayse test-USDC mint (`COLLATERAL_MINT` selects another), and `DISPUTE_WINDOW_SECONDS` shortens the price templates' 24 h dispute window on test networks only.)*
- [x] 2.5.2 Deploy both programs to devnet at their fixed addresses. *Check:* `solana program show` for both. *(8 Dec 2026: `solana program show -u devnet` shows Resolution `8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC` (507,328 bytes, last deployed slot 530758500) and Markets `i9peEgj1KkjXARB9y7uZLuFpg8sgvyqrJcm1kTCupUc` (696,840 bytes, slot 530758593), both with upgrade authority `375QS4KYMQsHnmkxuBBgiLVcGtchJF5dpRivYxyrbkws`, the deployer funded with 9.5 devnet SOL. `npm run setup -- all` then initialised both configurations, registered the integrator and both price templates (dispute window 600 s for testing; spec 86,400 s), added the resolver and granted the creator; addresses in `deployments/devnet.json`.)*
- [x] 2.5.3 Run the full scripted path on devnet with a real Pyth update: create → fund → buy → sell → expiry → `resolve_with_pyth` → `finalize` → `redeem`. *Check:* transaction signatures are recorded in the progress log. *(8 Dec 2026, rehearsal only: `npm run full:path` ran every step on Surfpool forked from devnet, with a real Hermes update posted through Pyth Core (`rec5EKM…`); see `docs/research/pyth-timestamp-proof.md` §5. The devnet run is still to do, because it needs devnet SOL.)* *(8 Dec 2026, on devnet: `npm run full:path` passed on market `FdmmzLF3eVvR6Rw4t4CKeh7Ji15RXZoMumWYjuHwR6sr`. Hermes BTC/USD update published at T = expiry (1796717905, lag 0 s), posted through Pyth Core (price update `3Qae…C6x`, owner `rec5EKM…`); `resolve_with_pyth` posted Yes (47,701.44 ≥ 47,580); `finalize` after the 600 s test window; both traders redeemed; the creator withdrew the leftover. The vault ended at 267,480 units = accrued fees 267,477 + 3 dust. All 15 signatures are in `deployments/devnet-path-FdmmzLF3eVvR6Rw4t4CKeh7Ji15RXZoMumWYjuHwR6sr.json` and the progress log.)*
- [x] 2.5.4 Record the deployed program sizes and compute the mainnet rent from them. *Check:* the figure is added to `docs/setup/services-setup.md` §12. *(7 Dec 2026: 507,328 and 696,840 bytes; the sizes match `solana program show` after the local deploy. Mainnet rent is 2.578 + 3.541 SOL, about 6.12 SOL locked, read with `solana rent -u mainnet-beta`. Devnet rent is about 3.1 SOL.)*

**Exit gate:** standard gate; the full path is proven on devnet.

#### Phase 2.6: Design readiness for the first path
*Spec: §19. The design work itself is in Stage D. This phase is the checkpoint that it is ready for 2.7. Parallel with 2.1–2.5.*
- [x] 2.6.1 Brand gates B1–B3 passed (direction, logo, colours). *Check:* recorded in §31 of the specification. *(B1 and B2 in D33, 6 Dec 2026; B3 in D34, 7 Dec 2026.)*
- [ ] 2.6.2 D.4 complete: the tokens, the base components and every Trayse component used on the first path are in the `/design` gallery. *(8 Dec 2026: in progress; see D.4.)*
- [ ] 2.6.3 D.6.1 (batch 1 screens) signed off at gate B5.
- [ ] 2.6.4 D.9.2 microcopy is written for every batch 1 state.

**Exit gate:** standard gate (G6 on the gallery); the `design:accessibility-review` skill passes on the gallery.

#### Phase 2.7: Application skeleton for the price path
*Spec: Flows 1, 2, 7, 10, 11, 14, 15. Depends on: 2.4, 2.6. Every screen is built to its signed-off design from D.6.1, using only `packages/ui` components and tokens.*
- [ ] 2.7.1 Next.js app in `apps/web` using the `@solana/kit` client, wallet connection through Wallet Standard, and Sign In With Solana (with a fallback to a signed message). *(8 Dec 2026, built: Next.js 16.5 (Turbopack, Cache Components) in `apps/web`, `@solana/kit` 8.6 with `@solana/kit-plugin-wallet` (Wallet Standard discovery) and `@solana/react`; v0 transactions [Proposed]. Sign In With Solana is not built. Deviation, recorded here: 2.7 was built before gate B5 (D.6.1 sign-off) because of the deadline.)*
- [ ] 2.7.2 Market page: question, outcomes and prices, chart placeholder, rules view with "Verify rules", liquidity, cut-off, creator. *(8 Dec 2026, built and checked read-only in the browser pane against a local devnet fork: question, prices, rules facts, "Verify rules" showed a match against the on-chain template, liquidity, cut-off countdown, creator, resolution timeline, and the settled state after `full:path` (Final: No). The chart is a text placeholder.)*
- [ ] 2.7.3 Trade panel: buy and sell with WebAssembly quotes, the slippage setting, every transaction state, and a re-quote when the quote is stale. *(8 Dec 2026, built: buy and sell quotes from the `trayse-lmsr` WASM build (10 USDC gave 19.19 shares at 1% fee, matching the program's fee-first rule), slippage limit to `minShares`/`minProceeds`, the transaction stepper, and a notice when the market moves after the user typed. Signing is not yet exercised: the browser pane has no wallet; see 2.8.)*
- [ ] 2.7.4 Creator flow for the price templates: choose a template → set parameters → preview the rendered question → choose funding, with a price-impact preview → sign. *(8 Dec 2026, built: template, asset and strike (starting at the live Pyth price from the server route `/api/spot`, which keeps `PYTH_API_KEY` server-side), duration, rendered question, funding with a price-impact preview, then `create_market` and `fund_market` in one transaction; the expiry is fixed from the clock at signing. The commitment salt is kept in the browser's localStorage [Proposed]. Signing not yet exercised; see 2.8.)*
- [ ] 2.7.5 Portfolio (read directly from the chain for now), redeem, and the resolution view with "Verify evidence". *(8 Dec 2026, built: portfolio read from the chain (position accounts filtered by owner), redeem and `claim_refund` on the market page, the resolution timeline. Not built: "Verify evidence" (needs the settlement price from the `PriceSettled` event, so the indexer).)*
- [x] 2.7.6 Preview deployment on Vercel. *Check:* the preview URL works on devnet. *(8 Dec 2026: new Vercel project `trayse-app` (team hack-projects) linked to `xcjohnmark/trayse.tech`, root `apps/web`, install command in `apps/web/README.md`; every push to `main` deploys. https://trayse-app.vercel.app opens without a Vercel login, lists the devnet markets, and a market opened directly by URL (`/markets/FdmmzLF3…R6sr`) shows "Final: Yes" with its resolution timeline; `/design` is hidden there. The existing Vercel project `trayse` deploys a different repository (`xcjohnmark/trayse`) and was left alone. Still to do by the founder: add `PYTH_API_KEY` in the Vercel dashboard (until then the creator form asks for the strike without a current price); test wallets are off on the deployment.)*

**Exit gate:** standard gate (G6 on every screen).

#### Phase 2.8: End-to-end acceptance on devnet
*Depends on: 2.5, 2.7.*
- [x] 2.8.1 In the browser pane, with two test wallets: one creates and funds a price market, the other buys; both sell part of their position, wait for expiry, resolve, finalise and redeem. Every balance is checked against the maths crate. *(8 Dec 2026, rehearsed on Surfpool forked from devnet, not yet on devnet: in the browser pane, test wallet A created and funded market `4xT4…iTxX` (100 USDC) through the creator flow and bought 10 USDC of Yes; test wallet B bought 20 USDC of No; B sold 19.75 No and A sold 9.58 Yes; `npm run settle` (interim automation, see 2.5) posted the Pyth update 9 s after expiry and called `resolve_with_pyth` (BTC 47,283.63 ≥ 47,148: Yes) and then `finalize`; B redeemed (0), A redeemed 9.584050 and withdrew the 105.182127 leftover. Every transfer matched the WASM quote from `trayse-lmsr` to the unit: buys took exactly the amount and gave the quoted shares, sells paid 10.131022 and 4.653459 as quoted, and A's final 199.419636 and the vault's 0.449342 (fees 449,339 + 3 dust) reconcile exactly. Test wallets are [Proposed]: in-browser Wallet Standard wallets behind `NEXT_PUBLIC_TEST_WALLETS=1`.)* *(8 Dec 2026, **on devnet**, in the browser pane with test wallets A `3Nrx…ainV` and B `94Yr…KunU` (funded by the deployer with 0.3 SOL and 300 test USDC each; A granted creator): A created and funded market `BmF4TNKukE38psAUzKCBfKxmVdtddCJVqPZeCZubbTDE` through the creator flow (`3gXxzGPU…`) and bought 10 USDC of Yes (19.16 shares, `4fN26ybz…`); B bought 20 USDC of No (39.51, `28sb42qj…`); B sold 19.75 No for 10.131022 (`4NFCdM1L…`); A sold 9.58 Yes for 4.653459 (`2wZARaF6…`). `npm run settle -- <market> --watch` posted the Hermes update published at expiry and called `resolve_with_pyth` (`3nCGNrru…`: BTC 47,427.44 < 47,458, so No) and, after the 600 s window, `finalize` (`4taEZgQ4…`). B redeemed 19.768599 (`58sQpfRb…`); A withdrew the 94.997578 leftover (`22awuuCT…`). On-chain balances match the WASM quotes from `trayse-lmsr` to the unit: A 300 − 100 − 10 + 4.653459 + 94.997578 = 289.651037; B 300 − 20 + 10.131022 + 19.768599 = 309.899621; the vault holds 449,342 units (fees 449,339 + 3 dust), so 130 in = 129.550658 out + 0.449342.)*
- [x] 2.8.2 Failure paths: slippage exceeded, trading after the cut-off, redeeming before final, an insufficient balance. Each shows the correct message, and "nothing moved" where that is true. *(8 Dec 2026, rehearsed locally: an insufficient balance shows "Not enough balance for this transaction. Nothing moved." and the balance was unchanged; after the cut-off the panel shows "Trading has closed" with no trade controls; before final the position shows "Redeeming opens when the outcome is final" with no redeem button. Slippage: the app re-quotes whenever the market changes, so a stale quote could not be signed from the browser (the stale notice showed instead); the program's own rejection (6032) is covered by the Rust tests and mapped to "The price moved past your slippage limit. Nothing moved." Not yet run on devnet.)* *(8 Dec 2026, **on devnet**: insufficient balance (B, 285 USDC against 280): "Not enough balance for this transaction. Nothing moved.", position and balance unchanged. Trading after the cut-off: "Trading has closed" and no trade controls. Redeeming before final (outcome posted, window open): "Posted, not final: No" with the dispute deadline, and "Redeeming opens when the outcome is final." with no redeem button. Slippage exceeded: on market `BySTDy8R…KGFy` a second tab signed its quote after the first tab's 10 USDC buy moved the price; it showed "The price moved past your slippage limit. Nothing moved." and A's balance (179.651037) confirms only the first buy settled. Also found and fixed: market pages opened directly by URL stayed on the skeleton (`1e4e36e`), and a hydration mismatch on `/create` with a connected wallet.)*

**Exit gate:** the full stage-end review (code review and security review across Stages 1–2).

---

### Stage 3: Full protocol

#### Phase 3.1: Disputes, voids and refunds
*Spec: §13.5, §16.9, Flows 16, 17. Depends on: 2.3.*
- [x] 3.1.1 `dispute` (bond held in the bond vault), `open_review`, `rule_dispute` (confirm, correct or void; the bond is returned or forfeited). *Decision gate O4* (bond and window are placeholders in configuration). *(8 Dec 2026: implemented with `settle_bond`, which moves each bond after the ruling: forfeit to the treasury on Confirm, return otherwise. Twelve tests in `crates/trayse-invariants/tests/disputes.rs` pass. Seven [Proposed] choices are recorded in `docs/protocol/accounts.md` under "Phase 3.1 implementation", e.g. the ruling period starts when the dispute window ends. O4 still open: bond size and window stay configuration placeholders.)*
- [x] 3.1.2 Maximum ruling period: `expire` voids a dispute with no ruling (R20). *(`expire` on a Disputed record after `dispute_deadline + max_ruling_period` → void, `VOID_REASON_RULING_TIMEOUT`, every bond returned; a late ruling fails with the new `RulingPeriodElapsed`. INV-16 `accept_dispute_without_ruling_voids_after_max_ruling_period` and `ruling_period_bounds_the_arbiter` pass.)*
- [x] 3.1.3 Markets: settle as void, fix the refund factor, `claim_refund` (§16.9), and fees join the refund pool. *(Built in 2.3 (`settle_market` void branch, pool = reserve + accrued fees, `claim_refund`). Now exercised end to end through an arbiter void: `void_ruling_returns_bond_and_holders_claim_refunds` passes.)*
- [x] 3.1.4 Tests now passing: the rest of INV-16, the void cases of INV-6, and INV-11 at a refund factor just below 1. *(Un-ignored: INV-16 ruling timeout and INV-6 `accept_all_four_fail_before_final_real`; INV-11 `boundary_refund_factor_just_below_one` already passed. `cargo test --workspace` green; fmt and clippy `-D warnings` clean. Still ignored: INV-16 `void_dust_reaches_someone`, blocked on the founder's void-dust decision (accounts.md, Markets open point 1).)*

#### Phase 3.2: Registrar approvals
*Spec: §11.3, §21.2, U7, R22. Depends on: 2.1.*
- [x] 3.2.1 Registrar approval by co-signature (U7, decided 8 Dec 2026): `register_resolution` takes the registrar as an optional signer that must equal `config.registrar`, required when the template's registration mode is `Approval`. The signature covers the whole transaction, so no message format, expiry field or replay record is needed; Ed25519 approval messages are a later option. *(Built in Phase 1.4 and documented in `docs/protocol/accounts.md`; the INV-14 approval tests already pass on it. 8 Dec 2026: confirmed as the final design, no code change.)*
- [x] 3.2.2 `register_resolution` requires the registrar's co-signature for templates that need one. *Check:* tests for a missing co-signature, the wrong signer, a permissionless template registering without one, and a registrar rotated through `set_config` (the old key is rejected). Expiry, changed fields and replay are enforced by the runtime: the signature covers the transaction message and its blockhash. *(8 Dec 2026: all pass. Missing co-signature and changed fields: `negative_mismatched_approval_rejected`; wrong signer: `negative_wrong_registrar_signer_rejected_seeded`; permissionless without one: `resolution_core` `register_resolution` tests; rotation: new `negative_rotated_out_registrar_rejected`; expiry: `negative_expired_approval_rejected`; replay for another market: new `negative_approval_replay_for_another_market_rejected`.)*
- [x] 3.2.3 Template deprecation: new registrations are rejected, existing markets are unaffected (INV-14 negative case). *(8 Dec 2026: `set_template_status` implemented, governance only, Active → Deprecated only [Proposed]. Un-ignored and green: INV-14 `negative_registration_on_deprecated_template_rejected`, INV-10 `deprecating_a_template_does_not_change_existing_resolution`; new `tests/template_status.rs` (2 tests). Every Resolution handler now exists.)*

#### Phase 3.3: Source declarations and the compatibility check
*Spec: §12.10. **Decision gate R34**; if R34 is not approved, only the feed allowlist from 2.1.3 remains.*
*(8 Dec 2026: the founder left R34 unapproved and chose to skip this phase for the hackathon build. What remains is already built: the Pyth feed allowlist (2.1.3), and the tier stored on each template and returned in every `ResolutionRegistered` event. The tasks below stay open until R34 is approved; nothing here blocks 3.4 or later phases.)*
- [ ] 3.3.1 `Source` account and its governance instructions; templates name the source versions they use.
- [ ] 3.3.2 Compatibility check in the protocol API (every check in the §12.10 table that applies to tiers 0 and 1).
- [ ] 3.3.3 The tier is stored and returned on every registration.

#### Phase 3.4: Football resolver
*Spec: §13.3, §14.3–14.5, Flow 13. Depends on: 1.3, 3.2. Needs 0.3.6.*
- [x] 3.4.1 Data adapters for football-data.org and API-Football, with fixture matching across the two providers by teams, competition and kickoff, and the list of competitions both cover. *(8 Dec 2026: new crate `crates/trayse-resolver` (Rust, D29). Both adapters map to a provider-neutral `MatchReport`: regulation score from football-data.org `regularTime` after a longer match, from API-Football `score.fulltime`; actual kick-off only from API-Football `periods.first`; a hash of each raw response, not the body, since republishing terms are unverified. `matching.rs` lists the 10 competitions both cover and matches on league, kick-off within 15 min and both team names [Proposed]. Live check: `trayse-resolver match CL 2026-12-08` and `match ELC 2026-12-08` matched all 17 fixtures (e.g. QPR v Wolves, PAE AEK v AEK Athens FC). Limits found: API-Football's free plan serves current-season fixtures only by date within one day of today, so matching on the free plan works only close to kick-off; football-data.org's free plan has no past seasons.)*
- [x] 3.4.2 One resolver module per template version (pinned by version, never "latest"), replayed against past matches, including postponed, abandoned and extra-time cases. *(8 Dec 2026: `modules/football.rs`, one rule per template version (`rule_for` returns nothing for an unknown version, so its job escalates), each pinning its specification hash. 15 replay tests in `tests/football_replays.rs`. Real reads: a regulation finish (Real Sociedad 0-4 Real Madrid), extra time (Linfield) and penalties (the World Cup final) count only the 90-minute score; a real postponement (Den Haag) waits out the 48 hours, then voids; a real inconsistency between providers (Rīgas) escalates. Abandoned, awarded and cancelled are synthetic: no real case was reachable on the free plans, which have no past seasons. [Proposed]: a void needs both sources to agree; a name mismatch escalates; an early or late kick-off reported by API-Football escalates.)*
- [x] 3.4.3 The job procedure: scheduled at the earliest resolution time, wait the confirmation delay, read again, cross-check the second source, escalate on any difference. *(8 Dec 2026: `job.rs`, a resumable state machine saved as JSON in `resolution_jobs.job`; `worker.rs` runs it and first recomputes the parameter commitment and checks it, the template version and the timing against the on-chain record. 8 tests in `tests/job.rs` with scripted providers check when each read happens: nothing before the earliest time, the re-read only after 120 minutes, retries, the grace period, an unknown version, a restart. [Proposed]: unfinished or failed first reads restart after 15 minutes; a failed confirmation read retries alone.)*
- [x] 3.4.4 Evidence bundle builder (§13.4), canonical hash, upload to Arweave through ArDrive Turbo, with the transaction ID recorded. *(8 Dec 2026: `evidence.rs` builds `trayse.evidence@1` [Proposed]: registration, template and spec hash, parameters with salt, every read (extracted fields and response hash, no raw bodies, U9), the evaluation, any reviewer record, the software and the signer. The stored bytes are the RFC 8785 form, so `sha256sum` of the stored file is the on-chain hash. `arweave.rs` writes ANS-104 data items (ed25519, type 2) signed with a dedicated upload key, not the resolver key. Turbo checks signatures, so its acceptance confirmed the encoding: `football.match_result.ft@1` stored as `NjDWzGzOORd7GrH6YLtk-cq1Y5KmPcrNawEyfiEwnno`, read back byte for byte (SHA-256 `9adeb445…`) from turbo-gateway.com. The first evidence bundle upload is in 3.4.7. The live free limit is 107,520 bytes (`/info`); larger items are refused, not paid for.)*
- [x] 3.4.5 Signing service: refuses anything except exactly one `post_outcome` to the Resolution program; standby key registered on-chain. *(8 Dec 2026: `trayse-signer`, a separate process: the worker passes the message on stdin and never reads the key. `signer.rs` parses the raw message itself. It refuses versioned messages, any other signer or fee payer, more than one instruction, another program, another instruction, a wrong resolver account, a zero evidence hash, and trailing bytes. A ledger allows one result per record ([Proposed]: retries of the same result and hash are allowed). 3 tests in `tests/signer.rs`. A simulated `post_outcome` for the devnet market passed every account and template check and stopped only at `TooEarlyToResolve`. Resolver `9XaV7bKi…` (add_resolver `3roDMx3V…`) and standby `4znsxLG5…` (add_resolver `3hXppYFM…`) are registered on devnet.)*
- [x] 3.4.6 Escalation queue and the reviewer decision record (used by the admin console in 4.8). *(8 Dec 2026: `migrations/0001_resolver.sql` (`resolution_jobs` and `evidence_bundles` from §22.2, plus `reviewer_decisions` [Proposed]) applied to Neon. `db.rs` uses Neon's HTTP SQL endpoint, so no Postgres driver is needed. Commands: `escalations` lists the queue; `decide <resolution> outcome:i|void:code <reviewer> <reasoning> [docs]` records one decision per escalated record, and the worker then posts it with the reasoning in the bundle. `tests/db_live.rs` (run with `--ignored`) passed against Neon: queued with its reason, one decision accepted, a second refused, a posted job not overwritten; its rows are deleted afterwards. 4.1.1 should adopt this migration.)*
- [ ] 3.4.7 Devnet end to end: a football market on a real fixture resolves automatically with evidence. *Check:* signatures and the Arweave ID are in the progress log.

#### Phase 3.5: Protocol API (Rust, axum)
*Spec: §23.2. Depends on: 3.2, 3.4.*
- [x] 3.5.1 Template endpoints: list templates, get one, list parameter options (for example upcoming fixtures). *(8 Dec 2026: new crate `crates/trayse-api` (axum 0.8, tokio). The catalogue loads `templates/` and recomputes every spec hash at start-up (a mismatch refuses to start); status is read from the Template account. Live on devnet: both price templates and `football.match_result.ft@1` active, the other two football templates unregistered. Football options list fixtures in the competitions both providers cover, with the matched secondary ID: all 14 on 9 Dec 2026 matched. Cached 10 minutes because of API-Football's 100 requests a day. Price options are the feed allowlist.)*
- [x] 3.5.2 `POST /registrations/approve`: validation, the compatibility check, signing the approval. *(8 Dec 2026, [Proposed] two calls: a quote without a transaction (salt, commitments, timing), then the same request with the salt and a legacy message, which the registrar co-signs (U7). The API checks the parameters against the schema (unknown or derived names refused), then the data source (fixture at the primary with a kick-off time, matched at the secondary). It refuses deprecated templates (409) and permissionless templates (no approval needed). It co-signs only one `create_market` or `register_resolution` (plus at most two Compute Budget instructions) whose every field equals the quote, with the registrar a signer but not the fee payer. The full compatibility check of §12.10 is R34, not approved. The devnet registrar was rotated from the deployer to a dedicated API key `G8G3egSm…` (set_config `5DdFuiyG…`). Live: market `Gd2BxJAs…fDmTP` (Arsenal v Real Madrid, 9 Dec) created with the API's co-signature, create_market `48wWfSWu…`. `football-market.ts` now uses this flow.)*
- [x] 3.5.3 Resolution endpoints: get one, list, get its evidence; submit dispute evidence; disclose the parameters of a restricted market. *(8 Dec 2026: records come from `getProgramAccounts` (list: filters, newest first, cursor paging) or one account. Evidence is served only if its SHA-256 equals the on-chain hash (T22); restricted records get 403. Dispute evidence must be JSON, at most 64 KiB canonical; it is hashed with `dispute_evidence_hash` and stored on Arweave. Disclosure is accepted only if it matches the record's commitment, and only from the record's own integrator. Write endpoints take a bearer credential, stored as SHA-256 only (`migrations/0002_protocol_api.sql`, applied). Live: 6 devnet records listed; a disclosure for `CxtszPWS…` accepted, and a tampered one refused with 422.)*
- [x] 3.5.4 OpenAPI document. *Check:* a contract test runs against the OpenAPI document. *(8 Dec 2026: `openapi/protocol-v1.json` (OpenAPI 3.1). `crates/trayse-api/tests/contract.rs` runs the router in-process on fake ports through 36 requests and validates every body against the schema for its path, method and status (`jsonschema`). It fails if a documented operation is never exercised. Two negative tests prove the checker rejects a wrong body. The same test covers the co-signature policy: both instruction kinds signed and verified; registrar as fee payer, a changed commitment, and a missing salt refused.)*

#### Phase 3.6: SDK and example integrator
*Spec: §23.4–23.6, Flows 20, 21. Depends on: 3.5.*
- [x] 3.6.1 `@trayse/sdk` for TypeScript: API client, address derivation, transaction builders, account decoders, verify helpers, subscriptions. *(8 Dec 2026: `packages/sdk`. `ProtocolApi` with types generated from `openapi/protocol-v1.json` (openapi-typescript); addresses (resolution, template, dispute, integrator); builders `registerResolution` (also from an API quote), `fileDispute`, `finalize`; decoders for records, templates, disputes and every self-CPI event; `verifyTemplateSpec`, `verifyParameters`, `commitParameters`, `verifyEvidence`, `verifyPythEvidence`, `verifyDisputeEvidence` on the `trayse-commit` WebAssembly build; `watchResolution` (accountSubscribe). `npm test`: 8 offline tests pass (every committed template hash, the devnet commitment of `575280`, the devnet template addresses, codecs, events, builders, API errors). `npm run test:live` passes against the local API and devnet (read-only). `watchResolution`, `commitParameters` and `finalize` are exercised on devnet by 3.6.3. Not yet published to a registry.)*
- [x] 3.6.2 `trayse-resolution-reader`, a Rust crate that performs the checks an integrator's program must make before settling. *(8 Dec 2026: `crates/trayse-resolution-reader`, anchor-lang only. `Resolution` account type (`#[account]`, owner = the Resolution program) mirrored by hand; `read_final(account, integrator, market_ref)` checks owner, discriminator, layout version, binding, address (re-derived from the stored bump) and state Final, then returns `FinalResult::Outcome(i)` or `Void { reason }`; `Resolution::settle_on` does the same for a typed `Account`. Errors from 7100. 12 tests against records written by the program's own type: byte-identical round trip, every state, and each refusal (other owner, other address, other integrator, other account type, short data, unknown layout, not final). Autofixer: no issues. Used on devnet by 3.6.3, where it refused an early `settle` with `NotFinal` (7105).)*
- [x] 3.6.3 `examples/integrator`: a minimal external program and front end that registers a market and settles on the result. *Check:* runs on devnet using only the public interfaces (P1 interface parity). *(8 Dec 2026: a separate Anchor workspace that uses only the published IDL (`declare_program!`), `trayse-resolution-reader` and `@trayse/sdk`. The program is its own integrator (authority = its PDA): `initialize` (CPI `register_integrator`), `create_market` (creates the market and registers its record by CPI in one instruction, so no market exists unregistered), `settle` (`read_final`). Autofixer: no issues. The front end is a command-line client (`app/demo.ts`), not a web page. **On devnet:** deployed `4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE` (`5obbbvWf…`, 182,432 bytes, 0.47 SOL); `initialize` `4VrY3ip4…` (integrator `4FcKnavc…`); `create_market` `4qndwr16…` for market `5Juj4imu…` (BTC/USD ≥ 47,727 at 12:48 UTC; record `8w76cd67…`); an early `settle` was refused on-chain with `NotFinal` (7105); Trayse's interim price resolver posted No (Pyth 47,699.90, `resolve_with_pyth` `5J6C5XxW…`); `watchResolution` reported OutcomePosted, then Final; after the 600 s window the client's SDK `finalize` (`52wTrXdG…`); `settle` `5eaT7pkf…` stored outcome 1 (No); a second `settle` was refused (`AlreadySettled`); `status` re-derived the record address, saw the Resolution program as owner, matched the template spec hash and re-derived the parameter commitment. Not covered: an approval-mode template through the example (the CPI forwards the registrar's signature, but only the price template was run), and trading or custody, which are left to the integrator by design.)*

**Exit gate (Stage 3):** stage-end review; all protocol invariants green.

---

### Stage 4: Full application

#### Phase 4.1: Backend and database (Rust)
*Spec: §22. Depends on: 2.4. Needs 0.3.4.*
- [ ] 4.1.1 PostgreSQL schema and migrations (`sqlx`) for every table in §22.2.
- [ ] 4.1.2 Authentication: nonce challenge with domain, nonce and expiry; HTTP-only session cookie; replay protection (T14).
- [ ] 4.1.3 Application API (§23.3), with stable error codes that state whether funds could have moved.
- [ ] 4.1.4 Append-only admin audit log.

#### Phase 4.2: Indexer and background workers
*Spec: §22.5, §22.6. Depends on: 4.1.*
- [ ] 4.2.1 Carbon-based indexer: Helius as the live source, plus a crawler for backfill. Idempotent on transaction signature and instruction index.
- [ ] 4.2.2 Confirmed and finalized handling. Irreversible off-chain actions wait for finalized.
- [ ] 4.2.3 Finaliser worker (calls `finalize`, then `settle_market`); resolution scheduler; template sync.
- [ ] 4.2.4 Recovery test: kill the indexer, replay from the cursor, and the read model matches the chain.

#### Phase 4.3: Private markets on-chain
*Spec: §10, §21.5, Flows 4, 5, 6, 8, 18. Depends on: 2.3.*
- [ ] 4.3.1 `create_channel`, `approve_member`, `remove_member`, `leave_channel`, `approve_trader`, `revoke_trader`.
- [ ] 4.3.2 The access check in `buy` (§21.5). `sell`, `redeem` and `claim_refund` have no access check and ignore the pause.
- [ ] 4.3.3 Tests now passing: INV-4 (every negative case, built by hand without the app), INV-7, and the rest of INV-13.
- [ ] 4.3.4 Measure the cost of approvals and how many fit in one transaction (U8).

#### Phase 4.4: Private markets off-chain
*Spec: §10.3, §24, Flows 3, 19. Depends on: 4.1, 4.3.*
- [ ] 4.4.1 Invitation links: random tokens stored as hashes only; rotate, revoke and disable.
- [ ] 4.4.2 Access requests: pending, approved (only after the on-chain event is seen), rejected, withdrawn; rate limits.
- [ ] 4.4.3 Private content: question, parameters and salt encrypted at rest; served only to entitled wallets; "not found" to everyone else.
- [ ] 4.4.4 Tests now passing: INV-15, INV-17, and the backend half of INV-13.

#### Phase 4.5: Creator eligibility
*Spec: §8.4, D17. **Decision gate X1**. Depends on: 4.1.*
- [ ] 4.5.1 Creator application flow; admin review queue; on approval the admin signs `grant_creator`.
- [ ] 4.5.2 Sign in with X (OAuth 2.0 PKCE, threshold checks, one X account per wallet), behind a configuration switch that stays off until an X app exists.
- [ ] 4.5.3 Revocation: blocks new markets only; existing markets keep running.

#### Phase 4.6: Trader screens (complete)
*Spec: §18.2, §19.4. Depends on: 4.2, 4.4, D.6.3 (signed off at B5).*
- [ ] 4.6.1 Landing and discovery (filters, search, sort).
- [ ] 4.6.2 Market details with the chart and activity; the full rules view.
- [ ] 4.6.3 Resolution and dispute views.
- [ ] 4.6.4 Portfolio and history, including the refund-factor display.
- [ ] 4.6.5 My private markets, the channel page, the invitation preview, and the access-request status.
- [ ] 4.6.6 Notifications.
- [ ] 4.6.7 Profile and settings.

#### Phase 4.7: Creator screens (complete)
*Spec: §18.3. Depends on: 4.5, 4.6, D.6.3.*
- [ ] 4.7.1 Creator dashboard.
- [ ] 4.7.2 New-market wizard for every template: visibility, channel, funding preview.
- [ ] 4.7.3 Channel management: members, access requests (bulk approval in one transaction), invitation links.
- [ ] 4.7.4 Market analytics.
- [ ] 4.7.5 Resolution monitoring.
- [ ] 4.7.6 Earnings and withdrawals.

#### Phase 4.8: Admin console
*Spec: §18.5, §29. Depends on: 3.4, 4.1, D.6.4.*
- [ ] 4.8.1 Creator applications.
- [ ] 4.8.2 Resolver escalations, with the decision form that produces evidence.
- [ ] 4.8.3 Disputes, with reasons published.
- [ ] 4.8.4 Abuse actions: delist, revoke, rate limits.
- [ ] 4.8.5 Audit log viewer.
- [ ] 4.8.6 Staff roles; every read of private content is logged.

**Exit gate (Stage 4):** stage-end review; every flow in §17 (Flows 1–22) walked through in the browser and ticked off in `docs/testing/flows.md`.

---

### Stage 5: Protocol website (`trayse.tech`)

#### Phase 5.1: Site pages
*Spec: §19.3. Depends on: 3.5, D.6.2 (signed off at B5). Needs 0.3.5.*
- [ ] 5.1.1 Home and overview.
- [ ] 5.1.2 Problem and solution.
- [ ] 5.1.3 How resolution works, stating that the resolver is platform-operated (P12).
- [ ] 5.1.4 Architecture and security, including the trust model and the known limitations.
- [ ] 5.1.5 "Launch a Market" routing (§19.1).
- [ ] 5.1.6 Brand and press-kit page (D.12.4).
- [ ] 5.1.7 Accessibility statement (D.8.6).

#### Phase 5.2: Template library and resolution explorer
- [ ] 5.2.1 Template library and the template details page, with "Verify hash" and version differences.
- [ ] 5.2.2 Resolution explorer and the record page (private markets show no content), with "Verify evidence".

#### Phase 5.3: Developer documentation
- [ ] 5.3.1 Quick start.
- [ ] 5.3.2 Concepts.
- [ ] 5.3.3 API reference (from the OpenAPI document).
- [ ] 5.3.4 SDK reference.
- [ ] 5.3.5 Program interface and account layouts.
- [ ] 5.3.6 Examples.
- [ ] 5.3.7 Changelog.

**Exit gate:** standard gate; domains live: `trayse.tech`, `app.trayse.tech`, `api.trayse.tech`.

---

### Stage 6: Hardening

#### Phase 6.1: Adversarial testing
- [ ] 6.1.1 Trident fuzzing of both programs: random instruction sequences, with every invariant checked after each step.
- [ ] 6.1.2 Every INV-1 to INV-17 test green; no test left ignored.
- [ ] 6.1.3 Walk through threats T1–T24 (§26.2): each has a passing test or a documented residual risk.

#### Phase 6.2: Security review
- [ ] 6.2.1 Run the `security-review` skill on the whole repository.
- [ ] 6.2.2 Run `program_autofixer` over every program file.
- [ ] 6.2.3 Check the official skill's security checklist (`.claude/skills/solana-dev/references/security.md`) item by item.
- [ ] 6.2.4 Authority inventory: every key, where it lives, what it can do (§21.7, INV-8 review).

#### Phase 6.3: Operability
- [ ] 6.3.1 Monitoring for every item in §26.8, with alerts.
- [ ] 6.3.2 Incident runbooks for §29.2.
- [ ] 6.3.3 Verifiable builds (`solana-verify`); `security.json` filled in with real contacts.

**Exit gate:** stage-end review; no open critical or high findings.

---

### Stage 7: Mainnet launch

#### Phase 7.1: Pre-flight
*Needs 0.3.1, 0.3.7.*
- [ ] 7.1.1 Exact rent figure from the final binaries; the founder funds the deployer with that amount plus the buffer.
- [ ] 7.1.2 Mainnet configuration: the real USDC mint, the Pyth receiver addresses, fee and minimum values (O2–O4 decided, or placeholders confirmed).
- [ ] 7.1.3 Dry run of every deploy script on devnet from a clean state.

#### Phase 7.2: Deploy and hand over authority
- [ ] 7.2.1 Deploy both programs at their fixed addresses.
- [ ] 7.2.2 Initialise the configurations; register the templates; add the resolver and standby keys.
- [ ] 7.2.3 Create the Squads multisig. Transfer the upgrade authorities, governance, arbiter and app admin to it. *Check:* `solana program show` lists the multisig vault as the upgrade authority.
- [ ] 7.2.4 Verifiable-build attestation submitted.

#### Phase 7.3: Services live
- [ ] 7.3.1 Web apps on Vercel with the domains.
- [ ] 7.3.2 API, indexer, resolver, signer and finaliser on the chosen free hosting.
- [ ] 7.3.3 Mainnet RPC (Helius).

#### Phase 7.4: First real markets
- [ ] 7.4.1 Small-amount smoke test of every path with real USDC by the founder: create, trade, resolve, redeem, void and refund.
- [ ] 7.4.2 Public and private markets with friends; feedback recorded in `docs/research/first-users.md`, run as the second round of usability testing (D.10).

---

### Stage 8: Hackathon submission (time-triggered)

Starts no later than **Mon 7 Dec 2026**, whatever stage the build has reached, so the submission is in before **Tue 8 Dec, 4:00pm ET**. Nothing in it may claim more than has been verified (P13).

- [~] 8.1 README: what Trayse is, what was built during the hackathon, what works now (with proof links), and what is still being built. *(8 Dec 2026: rewritten with devnet Explorer links for the programs and the four recorded lifecycles, what the live demo can and cannot do, and the edges. `cargo test --workspace` re-run for it: 259 passed, 0 failed, 30 ignored. `description.md` (submission text) brought up to date. Still to add: the two video links.)*
- [ ] 8.2 Make the repository public. *(8 Dec 2026: checked first. No value from `.env.local` appears in any tracked file or anywhere in git history; no keypair arrays or private-key blocks. Commit author emails become public with the history. The founder flips visibility on GitHub.)*
- [~] 8.3 Pitch video, 3 minutes maximum, made with the HyperFrames skills and the brand video kit (D.12.3). *(8 Dec 2026: the founder chose storyline C "47,701.44" and HeyGen narration. `videos/pitch/`: SPEC, script and all ten scenes built from real captures of the live app; check passes except timing warnings. Waiting on the founder's free HeyGen sign-in for the voice and music, then retime and render.)*
- [ ] 8.4 Technical walkthrough, 5 minutes maximum.
- [x] 8.5 Live demo link (mainnet if Stage 7 is done, otherwise devnet, stated plainly). *(8 Dec 2026, 13:20 UTC: `trayse.tech`, `app.trayse.tech` and `www.trayse.tech` (308 to the apex) added to the `trayse-app` Vercel project; the founder set the A and CNAME records at Namify; all three answer over HTTPS with Vercel certificates, and `trayse.tech` serves the app until the Stage 5 site exists. `api.trayse.tech` is not live. 8 Dec 2026: https://trayse-app.vercel.app loads on devnet with no console errors; a market opened by URL shows its rules, settlement proof and timeline, and "Verify rules" shows Match. The README says it is devnet and read-only without test USDC. Found: Escape does not close the "Connect a wallet" dialog.)*
- [ ] 8.6 Submit on hackathons.solana.com; edit until the deadline as the build advances.

---

### Stage 9: After launch

These remain part of the product. Each depends on launch or on a decision not yet made.

- [ ] 9.1 Independent audit of both programs, and the fixes (O15).
- [ ] 9.2 Privacy: the Helius Privacy Rings proof of concept (§25.7), then the optional private-funding path (R29).
- [ ] 9.3 Custom-rule markets and tiers 2–3 with size caps (O7, R21, R34, O18, O19).
- [ ] 9.4 Historical dispute evaluation (§12.9, R33, U10).
- [ ] 9.5 Resolver independence, stages 2–4 (§13.8, R28).
- [ ] 9.6 First external integrator onboarded (step 17 of §32).
- [ ] 9.7 Notification channels beyond in-app (O12); protocol name (O10).
- [ ] 9.8 [Proposed] Averaged settlement price for price templates (U13): a TWAP of Pyth prices over a registered window before expiry, as a new template version. *Check:* a wick shorter than the window cannot change the outcome in a devnet test.

---

## 5. Decision gates

Only D1–D34 are approved. Where the build needs an item that is not approved, it follows the specification's recommendation, keeps it changeable (configuration, a flag, or a new template version), and asks the founder before the listed phase exits.

| Gate | Item | Default the build follows | Affects phases |
|---|---|---|---|
| X1 | Creator eligibility without an X developer app | **Decided 6 Dec 2026: option (a).** X sign-in built behind a switch that stays off; the admin approves creators by hand | 4.5 |
| R4 | Outcomes per market | 2 to 8 | 1.2, 1.5 |
| R5–R10 | Liquidity, fees, protocol fee, void refunds, positions, rounding | As §31.2 | 1.2, 2.3, 3.1 |
| R11–R12 | Creator thresholds and bond | Thresholds in configuration; bond off | 4.5 |
| R13–R16 | Visibility fixed at funding; channel rules; manual approval; follows | As §31.2 | 4.3–4.7 |
| R17–R20 | Dispute window, who may dispute, one round, liveness | As §31.2 | 3.1 |
| R21, R34 | Custom-rule markets; question admission and tiers | Tiers 0–1 now; tiers 2–3 in Stage 9. *8 Dec 2026: R34 left unapproved by the founder; Phase 3.3 skipped (feed allowlist and template tier only)* | 1.3, 3.3, 9.3 |
| R22–R27 | Registrar approvals, integrator registration, draft states, cancellation, redemption, evidence disclosure | As §31.2 | 2.1, 3.2, 4.4 |
| O2–O4 | Fee rate, minimums, bonds, windows | Placeholders in on-chain configuration | 2.3, 3.1, 7.1 |
| O11 | Permanent evidence storage | Arweave via ArDrive Turbo | 3.4 |
| O10 | Whether the protocol has its own name | "Trayse" for both, with "Trayse Protocol" as the descriptor on `trayse.tech` | D.2.4, 5.x |

**Brand gates.** These are the founder's choices as creative director. Each option is presented side by side in the browser, with the design lead's recommendation marked. Once approved, a choice is recorded in §31 of the specification. If the founder cannot answer before work must continue, the recommended option is used, marked *provisional*, and confirmed later.

| Gate | Choice | Presented in | Blocks |
|---|---|---|---|
| B1 | Visual direction and brand idea | D.3.1, D.2.5 | D.3.2 onward, D.4 |
| B2 | Logo | D.3.2 | D.3.3, D.3.10, D.12 |
| B3 | Accent and outcome colours | D.3.4 | D.4.1 |
| B4 | Brand guidelines | D.3.9 | D.12.4, 5.1.6 |
| B5 | High-fidelity screens, per batch | D.6.1–D.6.4 | 2.7, 5.1–5.3, 4.6–4.7, 4.8 |

## 6. Progress log

Newest first. One entry per finished phase (or significant event): the date, the phase, the commit, and the evidence.

| Date | Phase | Commit | Evidence |
|---|---|---|---|
| 2026-12-08 | 8.1 README refresh; domain live | `e16140a` | README and `description.md` now cover the football resolver, protocol API, SDK, reader and example integrator, with devnet proof links and the live domain; test count 318 / 0 / 32. Recent commits re-scanned before the repository goes public: no `.env.local` value, keypair array or private-key block. Domains: see 8.5. |
| 2026-12-08 | 3.6.1–3.6.3 SDK, reader crate, example integrator | (this commit) | `packages/sdk` (8 offline tests, live read-only check against the API and devnet), `crates/trayse-resolution-reader` (12 tests), `examples/integrator` deployed on devnet (`4e8uaDsA…`) and run end to end: register by CPI, early settle refused (`NotFinal`), outcome posted, finalized through the SDK, settled on outcome 1 (see 3.6.3). Root gate: fmt, clippy `-D warnings`, `cargo test --workspace` 318 passed / 0 failed / 32 ignored. Side effect: the interim price resolver, run with `--all`, also posted the outcome of an older Markets price record (`Brt43jaT…`, `25S5hkTf…`), which was due; it is not yet finalized. |
| 2026-12-08 | 3.5.1–3.5.4 protocol API | `509fcfd` | New crate `crates/trayse-api` serves `/protocol/v1` (templates, options, registration approval with registrar co-signature, resolutions, evidence, dispute evidence, disclosure); contract `openapi/protocol-v1.json`, held by `tests/contract.rs` (36 requests validated against the schemas, every operation seen). Migration `0002_protocol_api.sql` applied to Neon. Live on devnet: `football-market.ts` created Arsenal v Real Madrid (`Gd2BxJAs…`, resolution `CxtszPWS…`) with `create_market` co-signed by the API (`48wWfSWu…`); the resolver worker watches it. Gate: fmt, clippy `-D warnings`, `cargo test --workspace` 306 passed / 0 failed / 31 ignored, `anchor build` exit 0 with both IDLs unchanged. The API runs locally in WSL for now (not hosted). |
| 2026-12-08 | 3.4.2–3.4.6 football resolver; 3.4.7 market created | (this commit), `0e7fa00` | **3.4.7 setup (`0e7fa00`):** `football.match_result.ft@1` registered on devnet (`5iKUdDTP…`), resolver and standby keys added, market `6kFcxPmm…kJTt` on Villarreal v Sabah (CL, 17:45 UTC; FD 575413 / AF 1635749) created with the registrar co-signing (create_market `tAgjbBrS…`, fund_market `4xUahA5j…`) with the real parameter and question commitments from `trayse-resolver prepare`. **This commit:** job procedure, evidence bundles with Arweave upload (template spec stored as `NjDWzGzO…nno`), the `trayse-signer` signing service, and the Neon escalation queue (migration applied). The worker's first pass on the devnet market verified the parameter commitment against the record and queued the job for 19:35 UTC. A simulated `post_outcome` stopped only at `TooEarlyToResolve`. Tests: `trayse-resolver` 16 unit, 10 job and evidence, 3 signer, 15 replay, plus 1 live database test (`--ignored`), all passing. Workspace: `cargo fmt --check` and `clippy --all-targets -D warnings` clean; `cargo test --workspace` 303 passed, 0 failed, 31 ignored. |
| 2026-12-08 | 3.3 skipped (R34 not approved) | (this commit) | The founder left R34 unapproved and chose to skip 3.3. The feed allowlist (2.1.3) and the template tier in `ResolutionRegistered` stay as built; 3.3.1–3.3.3 remain open. |
| 2026-12-08 | Devnet redeploy after 3.1 and 3.2 | `26af37b` | Resolution upgraded at `8tu1BiEA…` (543,224 bytes, slot 530790164); `solana program dump` matches the local build byte for byte for both programs (Markets unchanged since `1039152`). `full-path.ts` gained `DISPUTE=confirm|correct`. Devnet runs: correct (`devnet-path-4Wwenw….json`: Pyth posted 0, the arbiter corrected it to 1, the 50 USDC bond was returned, the outcome-1 holder redeemed) and confirm (`devnet-path-26b5xc….json`: the bond was forfeited to the treasury, +50 USDC). |
| 2026-12-08 | 3.2.1–3.2.3 registrar approvals (co-signature, U7) and template deprecation | `4f6f586` | `set_template_status` implemented, so no Resolution handler returns `NotImplemented` any more (the variant stays for numbering). 3 new tests (replay for another market, registrar rotation, plus `template_status.rs` ×2) and 2 un-ignored; `cargo test --workspace`, fmt and clippy `-D warnings` clean; IDL unchanged. Programs not yet redeployed to devnet. |
| 2026-12-08 | 3.1.1–3.1.4 disputes, rulings, bonds, ruling timeout | `2d4f81d` | `dispute`, `open_review`, `rule_dispute`, `settle_bond` and the Disputed branch of `expire` implemented; errors `RulingPeriodElapsed` (6050) and `ReviewAlreadyOpen` (6051) appended; IDL and Codama clients regenerated. 12 new dispute tests plus two un-ignored invariant tests pass; workspace tests, fmt and clippy clean. Programs not yet redeployed to devnet. |
| 2026-12-08 | 2.7.6 Vercel deployment; 2.8 acceptance on devnet | `c8b5b4b` | https://trayse-app.vercel.app (project `trayse-app`) serves the app on devnet; see the 2.7.6 note. 2.8.1 and 2.8.2 ran on devnet in the browser pane; every balance reconciles exactly (see the task notes). Fixes: direct market URLs (`1e4e36e`), resolution times in UTC (`83386dd`), `useWalletAddress` hydration and the missing-price hint (`1039152`). |
| 2026-12-08 | 2.5.2 and 2.5.3 on devnet | `1039152` | **2.5.2:** both programs deployed to devnet at their fixed addresses (see the task note); `setup -- all` ran on devnet (dispute window 600 s for testing). **2.5.3:** market `FdmmzLF3…R6sr`: create_market `37Ym2PhN…AHLT1`, fund_market `XX1EfEY5…X5byL5R`, buy 0 `2VHq2ogG…S2syfUu8`, sell 0 `45iQwxB8…MYc7CV4aL`, buy 1 `5gKNaL6h…P4vNb3hFHfpnsp`, sell 1 `384yHeKN…JBLn6BZkBt`, Pyth post `7hMjxvwZ…Kpm9AXWM` and `5YZGTWLB…FBSFc2PMUUhv`, resolve_with_pyth `5nAaPC4A…LzVE9N2`, finalize `4kLiDZxt…AwTNKnBQ`, redeem 0 `Nv8nzTYB…XDUKu3Zz`, redeem 1 `Zd8RKqRp…UATAXLM`, withdraw_liquidity `4rgiHjC2…KAuKp9`. Full signatures: `deployments/devnet-path-FdmmzLF3eVvR6Rw4t4CKeh7Ji15RXZoMumWYjuHwR6sr.json`. |
| 2026-12-08 | 2.8 rehearsal on a local devnet fork; test wallets; `settle` script | `27b6bd4` | See the notes on 2.8.1 and 2.8.2. Added: in-browser test wallets (Wallet Standard, flag-gated) [Proposed]; `npm run settle` as the interim resolver automation (permissionless `resolve_with_pyth` and `finalize` only; never touches market funds) with the Pyth helpers moved to `scripts/pyth.ts`; the creator's "Withdraw liquidity" card (settles first if no one has redeemed); payout on the redeem button; kit's wrapped errors now explained from their cause and logs; outcome buttons named for screen readers; the trade panel resets on a wallet change; the strike no longer drifts with the live price; expiries are whole minutes so the question's time is exact. `tsc`, `eslint` and `next build` pass. |
| 2026-12-08 | 2.7 and D.4 in progress (app skeleton, tokens, gallery) | `6da3f6f` | `apps/web` (Next.js 16.5.1) and `packages/ui/tokens.css`. `next build`, `tsc --noEmit` and `eslint` pass. Checked in the browser pane against Surfpool forked from devnet with both programs deployed and `setup all` run: the markets list and market page read a live market made by `full:path` (EXPIRY_SECONDS=300), the WASM quote matched the fee-first rule, "Verify rules" matched the on-chain spec hash, and after settlement the page showed Final: No with the full resolution timeline; `/api/spot` returned the live BTC price and refused an unknown feed with 400; no console errors after fixing hydration mismatches (the clock and wallet discovery now render only after hydration). Not yet exercised: any signing flow, because the browser pane has no wallet. |
| 2026-12-08 | 2.5.3 rehearsal (devnet fork) | `0426b88` | `scripts/full-path.ts` ran on Surfpool forked from devnet: create → fund → two traders buy and sell → expiry → Hermes update at T = expiry (lag 0 s) posted fully verified by Pyth's SDK (owner `rec5EKM…`) → `resolve_with_pyth` (Yes) → `finalize` after a 60 s test window → `redeem` on both sides → `withdraw_liquidity`. The vault was left with the fees plus 3 units of dust. An npm override pins `jito-ts` (from Pyth's SDK) to the top-level `@solana/web3.js` 1.x; its own copy imported a path that `rpc-websockets` 9 no longer exports. `local-network.sh` gains `FORK=devnet`. Devnet itself is still blocked on SOL. |
| 2026-12-07 | 2.4 Generated clients; 2.5.1 and 2.5.4 | `6ee7d88` | **2.4.1:** Codama TypeScript clients in `packages/clients` (`@solana/kit` 8.6); `tsc --noEmit` passes; regeneration is byte-identical. `scripts/local-network.sh` ran Surfpool 1.9 offline and deployed both programs; `npm run local:path` ran create → fund 100 → buy 10 → sell half and printed "local path OK" (q[0] 9,582,025; reserve 104,870,550; fees 150,295; vault = reserve + fees + 2 units of dust). **2.4.2:** `crates/trayse-client` (`declare_program!` on `idls/`) with 2 tests: setup, buy and sell built from client types only, accounts decoded and matched against the program crates, and every PDA matched. Gate: `anchor build` IDLs unchanged; fmt and clippy clean; `cargo test --workspace` 239 passed, 0 failed, 34 ignored (all 34 fail when run). No program code changed, so G4 is not applicable. G5 review (high): 0 important, 2 nits fixed (an unknown template tier now throws; `~` is expanded only at the start of a path). **2.5.1:** deploy script and idempotent setup steps, checked on Surfpool. **2.5.4:** program sizes and rent added to `services-setup.md` §12. **2.5.2 and 2.5.3 are blocked:** the devnet deployer `375QS4KYMQsHnmkxuBBgiLVcGtchJF5dpRivYxyrbkws` has 0 SOL; the public faucet is rate-limited and the Helius airdrop failed. |
| 2026-12-07 | 2.3 Markets program core | `5d8f420` | All Markets handlers except channels and private-market approvals (Phase 4.3): configuration, creators, `create_market` (CPI `register_resolution`), `fund_market`, `buy`, `sell`, `settle_market`, `redeem`, `claim_refund`, `withdraw_liquidity`, `claim_fees`, `cancel_market` (CPI `cancel_resolution`); every state change emits its event; vault payments are signed only by the `Market` PDA. `trayse-lmsr` is now a dependency of the program. 26 tests tagged 2.3 and 5 tagged 3.1 un-ignored; 8 new tests in `markets_core.rs`. `cargo test --workspace` 237 passed, 0 failed, 34 ignored (all 34 fail when run); fmt and clippy clean; Resolution IDL unchanged, Markets IDL gains only `FundingAboveMaximum` (6042). CU: buy 47–68k, sell 37–59k. Autofixer: 0 critical/high (2 medium fixed). Review: 1 important fixed. Proposed choices and open points in `docs/protocol/accounts.md` (Phase 2.3). |
| 2026-12-07 | 2.2 Pyth trustless settlement | `c424245` | **2.2.1:** Hermes historical endpoint (key sent as `Authorization: Bearer`) returned the update with `prev_publish_time < T ≤ publish_time` and lag 0 s on 18 of 18 requests (BTC, ETH and SOL, from 1 h to 7 days back); a future time returns 404. See `docs/research/pyth-timestamp-proof.md`. **2.2.2:** `resolve_with_pyth` uses a hand-written `PriceUpdateV2` parser (`pyth.rs`). It checks the owner (Pyth Core or Core Compatible), the discriminator, Full verification, the feed, `expiry ≤ publish_time ≤ expiry + 300 s` and `prev_publish_time < expiry`, then compares prices exactly across exponents (tested against a big-number reference). It emits `PriceSettled` and `OutcomePosted`; the evidence hash is `sha256(tag ‖ price message)`, also in `trayse_commit::pyth_price_evidence_hash` and WASM. **2.2.3:** a resolver posts a template void (never an outcome) after the window; a valid update overturns it inside its dispute window; `expire` remains the last fallback. Tier-0 registrations need a deadline ≥ expiry + 24 h. New error `PriceUpdateOutsideWindow` (6048) moves `NotImplemented` to 6049. `anchor build` exit 0, both IDLs equal the build; `cargo test --workspace` 198 passed, 0 failed, 65 ignored, all 65 failing when run; fmt and clippy clean. CU: `resolve_with_pyth` 13,889. G4 `program_autofixer`: 0 issues. G5 review (high): 2 important (both fixed), 4 nits (3 fixed, 1 kept as Proposed). |
| 2026-12-07 | 2.1 Resolution program core | `25e5e41` | Resolution handlers for configuration, resolver set, templates, integrators (R23 flag), registration, cancellation, `post_outcome` (every §11.4 condition), `finalize` and `expire` (deadline half); every state change emits its event via `emit_cpi!`; no handler moves tokens. 15 tests tagged 2.1 un-ignored with assertions unchanged, 2 INV-14 approval tests green early, 23 new tests in `resolution_core.rs`. `anchor build` exit 0, both IDLs equal the build; `cargo test --workspace` 180 passed, 0 failed, 67 ignored; all 67 ignored fail when run (52 on a `NotImplemented` stub, 15 on placeholders); fmt and clippy clean. CU: `register_resolution` 21,596 to 21,786; `post_outcome` 12,699 to 12,700. G4 `program_autofixer`: 0 issues on every changed file. G5 code review (high): 5 nits, no important findings; 1 recorded as Proposed (a removed resolver key is retired), 1 disproved by a new test (Anchor already refuses the bond vault as treasury at `initialize`), 3 left as documented choices or open points (no maximum dispute window, `tier` informational, tier-0 void path for 2.2.3). |
| 2026-12-07 | 1.6 invariant test suite; Stage 1 security review | `66ffe7a` | `crates/trayse-invariants` with 117 tests over INV-1 to INV-17: 33 green now, 84 ignored by phase (2.1: 15, 2.2: 2, 2.3: 26, 3.1: 8, 3.2: 4, 3.4: 1, 4.3: 14, 4.4: 12, 4.6: 1, 6.2: 1), all 84 failing when run. Review fixed error matching across programs. `anchor build` exit 0; `cargo test --workspace` 140 passed, 0 failed, 84 ignored; fmt and clippy clean; `Cargo.lock` only gains the new crate. Security review (`security-review` skill, Stage 1): no vulnerability at confidence ≥ 8; two design gaps for founder decision: void refunds can be gamed when a void is foreseeable (open point 14, contradicts §16.9 and T24) and private markets on price templates expose the question (open point 15). Plan notes added to 2.1.6 (INV-16 split) and 3.2.1 (U7 conflict). |
| 2026-12-07 | 0.1.6; G8 for 1.1–1.5 | `7b0dc1d` | The `programs` workflow had never started (invalid YAML from an unquoted `:` in a step name). Fixed; the founder confirmed `programs` and `templates` green on `main`. Phases 0.1 and 1.1–1.5 are fully exited. |
| 2026-12-07 | D.3.4 done (gate B3); 2.6.1 | `7b0dc1d` | The founder approved the colour system at B3, including the validated outcome palette. Recorded as D34 in §31.1 of the specification. B1–B3 are now all recorded in §31 (D33, D34). |
| 2026-12-06 | Stage 1 interfaces and core libraries: 1.1, 1.2, 1.3, 1.4, 1.5 | `dc7409d` | **1.1** `trayse-commit`: RFC 8785 canonical JSON, SHA-256 content hashes, domain-tagged salted commitments; WASM, native Rust and an independent JS reference agree on 1,010,586 checks. **1.2** `trayse-lmsr`: Q64.64 LMSR with directed rounding; 0 wrong-side results over 521,664 reference points, 29,581 reference trades with 0 violations, WASM and SBF identical to native; worst case 40,569 CU (8-outcome buy), U3 answered in §30.1. **1.3** five templates and the source declaration under `templates/`, schema checks 45/45, hashes in `templates/hashes.json` checked in CI (`.github/workflows/templates.yml`), renderer identical in WASM and native on 206 checks. **1.4** Resolution program interface: 17 instructions (16 of §21.2 plus `settle_bond`), 48 errors, 16 events, IDL in `idls/`. **1.5** Markets program interface: 22 instructions (21 of §21.4 plus `register_integrator`), calls the Resolution program via `declare_program!`, IDL in `idls/`. G5 reviews fixed 2 important findings (number precision causing commitment collisions in 1.1; the price band blocking sells in 1.2) and 15 minor ones across the five phases; one (void rounding dust, INV-16) is left for Stage 2. Workspace gate in WSL: `anchor build` exit 0, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -D warnings` and `cargo test --workspace` all pass. Spec gaps recorded in `templates/REVIEW.md` and `docs/protocol/accounts.md`. |
| 2026-12-06 | D.3.4 outcome palette validated | `dc7409d` | The old eight-colour outcome palette failed the `dataviz` validator (blue and violet indistinguishable, amber too light, grey too dull). It was replaced with green, blue, magenta, amber, violet, cyan, lime and indigo, with dark-theme steps. The validator passes in both themes: neighbouring slots at least 13.4 colour-blind and 22.8 normal-vision light, and 11.6 and 20.4 dark (target 8, floor 15). The first three slots also pass on all pairs. Tokens, guidelines §4 and the canvas Colour board updated. |
| 2026-12-06 | Brand identity v1: D.3.1, D.3.2, D.3.8 done; D.2, D.3.3–D.3.5, D.3.7, D.3.9, D.3.10 in progress | `ed56335` | Three directions (Ink, Seal, Tally) and two logo rounds were presented and then replaced by the founder's own direction: clean, like Base, Kalshi and Polymarket, in Kalshi-style green (D33). The earlier strategy, directions and logo work was removed. Built: Trayse Green `#25C98F` palette and tokens (`brand/tokens/trayse.css`); the TRAYSE wordmark in Outfit Black, outlined with kerning, with block versions, icons and favicons (`brand/logo/`, `brand/tools/build_logo.py`); Outfit, Geist, Geist Mono and Geist Pixel in `brand/fonts/`. Satoshi excluded (its licence forbids repository redistribution), New Black excluded (paid). `brand/tools/check_contrast.py` passes every pair, with the two logo uses exempt at 2.14:1. Seven boards on the private design canvas, including two sample screens. Guidelines in `docs/design/brand/guidelines.md`. Remaining: the `dataviz` colour-blind check of the outcome palette, construction grid, favicon check in browsers and a wallet, founder approval at B3 and B4. |
| 2026-12-06 | Stage D added; D.0.1, D.0.3, D.1.1 | `03f38ee` | Design and brand track added, with design QA built into G6 and UI phases depending on design sign-off. Seven design skills installed from their official repositories, each with `SOURCE.txt` and `LICENSE`. Motion and shadcn MCP servers added to `.mcp.json`, available from the next session. anystock.xyz teardown written to `docs/design/inspiration.md`. |
| 2026-12-06 | 0.2.4 | `530b544` | `phaseplan.md` added; `CLAUDE.md` points to it |
| 2026-12-04 | 0.1 (except 0.1.6), 0.2.1–0.2.3 | `5c4104f` | `anchor build` and `cargo test` pass in WSL; fmt and clippy clean; 59 files on GitHub with no `.env`, `target` or `.obsidian` |
