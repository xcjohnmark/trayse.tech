# Trayse: Product Requirements and Technical Specification

|                     |                                                                                                                        |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| **Product**         | Trayse                                                                                                                 |
| **Domain**          | `trayse.tech`                                                                                                          |
| **Ecosystem**       | Solana (mainnet target)                                                                                                |
| **Hackathon**       | Solana Foundation "Perps and Prediction Markets" hackathon                                                             |
| **Document date**   | 4 December 2026                                                                                                        |
| **Document status** | Specification. No application code, program code or deployed infrastructure exists.                                    |
| **Supersedes**      | The app-first spec dated 3 December 2026 (`https://claude.ai/artifact/RzyjokNSGMhmqTded84fYE`) wherever the two differ |

## Contents

1. [Document overview and status](#1-document-overview-and-status)
2. [Executive summary](#2-executive-summary)
3. [Product vision](#3-product-vision)
4. [Problem statement](#4-problem-statement)
5. [Proposed solution](#5-proposed-solution)
6. [Product positioning and differentiation](#6-product-positioning-and-differentiation)
7. [Product architecture: protocol and application](#7-product-architecture-protocol-and-application)
8. [User roles and permissions](#8-user-roles-and-permissions)
9. [Core product principles](#9-core-product-principles)
10. [Public and private market model](#10-public-and-private-market-model)
11. [Resolution protocol](#11-resolution-protocol)
12. [Resolution template system](#12-resolution-template-system)
13. [Independent resolution and disputes](#13-independent-resolution-and-disputes)
14. [Data providers and oracle infrastructure](#14-data-providers-and-oracle-infrastructure)
15. [Market creation and management](#15-market-creation-and-management)
16. [Trading and AMM mechanics](#16-trading-and-amm-mechanics)
17. [User journeys and flow diagrams](#17-user-journeys-and-flow-diagrams)
18. [Feature specifications](#18-feature-specifications)
19. [User interface and information architecture](#19-user-interface-and-information-architecture)
20. [Technical architecture](#20-technical-architecture)
21. [On-chain program specification](#21-on-chain-program-specification)
22. [Backend and database specification](#22-backend-and-database-specification)
23. [API and third-party integration specification](#23-api-and-third-party-integration-specification)
24. [On-chain and off-chain trust boundaries](#24-on-chain-and-off-chain-trust-boundaries)
25. [Privacy architecture](#25-privacy-architecture)
26. [Security and threat model](#26-security-and-threat-model)
27. [Invariants and acceptance criteria](#27-invariants-and-acceptance-criteria)
28. [Business model and incentives](#28-business-model-and-incentives)
29. [Operations and administration](#29-operations-and-administration)
30. [Risks and limitations](#30-risks-and-limitations)
31. [Decision register](#31-decision-register)
32. [Recommended implementation sequence](#32-recommended-implementation-sequence)
33. [Glossary](#33-glossary)
34. [Sources](#34-sources)

---

## 1. Document overview and status

### 1.1 Purpose

This document is the single reference for what Trayse is, what problem it addresses, how every part of the product behaves, and what has to be built. A developer, designer, researcher or coding agent should be able to work from it without reading the planning conversations.

### 1.2 What it was built from

- Two planning conversations held 2–4 December 2026 (the original and a fork).
- The handoff file `CONTEXT.md` in the project folder.
- The research report `reports/Solana hackathon track ideas.md` and its six source notes in `research_notes/`.
- Official documentation re-read on 4 December 2026 for three dependencies: Helius Privacy Rings, Pyth price feeds, and sports data providers. Section 34 lists every source.

### 1.3 Status labels

Every requirement in this document carries one of three statuses. Where a paragraph has no label, the heading or table it sits under gives the status.

| Label | Meaning |
|---|---|
| **[Decided]** | The founder has explicitly agreed to it. Treat it as a requirement. |
| **[Proposed]** | A recommendation made in this document or in earlier sessions. It is not agreed. It needs founder approval, and for technical items, engineering validation. |
| **[Unverified]** | A fact or integration that has not been proven. It needs a proof of concept, a primary source, or professional advice. |

Program names, account layouts, instruction names, database tables, API paths and SDK names in this document are all **[Proposed]** unless stated otherwise. None of them is a confirmed interface.

### 1.4 Direction change this document reflects

The earlier spec described an application first: private markets, with a resolution system inside it. On 4 December 2026 the founder reversed the order. **The resolution protocol is the main product. The application is built on it and demonstrates it.** Section 31.4 lists the ideas this change, and earlier corrections, retired.

### 1.5 Working rules carried from the founder

These are instructions about how work on Trayse is done, not product features.

- Nothing is built until the founder explicitly says to build. On 4 December 2026 the founder authorised development in the order recorded in D25.
- The target is the complete product on Solana mainnet with real users. The work is not framed as a minimum viable product or a devnet prototype, and scope is not cut for time.
- Technical, legal and evidence gaps are stated plainly.

---

## 2. Executive summary

Trayse is a **resolution protocol for prediction markets on Solana**. A prediction market is only as trustworthy as the process that decides its outcome. Trayse supplies that process as shared infrastructure:

1. **A library of pre-approved, versioned resolution templates.** Each template defines one market type completely: the question structure, the outcomes, the settlement rule, the data sources, timing and time zones, edge cases, and the conditions for voiding.
2. **A Solana program that registers templates and binds each market to one template version before trading starts.** After that, the rules cannot change.
3. **An independent resolver that submits the outcome.** The market's creator can never submit it. The program rejects any attempt.
4. **A public resolution record.** Each outcome is stored on-chain with a reference to the evidence used, so traders and integrating applications can inspect how it was decided.
5. **Integration interfaces** so any prediction-market builder on Solana can use the protocol without building resolution infrastructure of their own.

The **Trayse application** is the first product built on the protocol. In it, eligible third-party creators launch **public markets**, open to everyone, and **private markets**, open only to wallets the creator has approved. Private access is enforced by the on-chain program on every trade, not by the website. Every market in the application resolves through the protocol.

The product therefore has two connected surfaces:

- **`trayse.tech`**, the protocol website: what the protocol does, the template library, the resolution record, developer documentation, and a "Launch a Market" route into the application.
- **The Trayse application**: discovery, trading, portfolios, private community markets, market creation for eligible creators, and payouts.

The supported claim is narrow and specific: **a community owner can run a market whose rules were fixed before trading began and whose outcome they cannot touch.** Two things are not claimed, because there is no evidence for them yet: that communities are asking for this, and that operating it with real money is legally cleared.

---

## 3. Product vision

Trayse aims to make market resolution a dependable, inspectable service that any prediction market can adopt, in the way a price oracle is a service any lending market can adopt.

- **For traders**, the rules of a market are readable before they trade, cannot change afterwards, and are applied by a party that has no position as the market's creator.
- **For creators and community owners**, launching a well-specified market means choosing a template and filling in parameters. They do not write rules, find data providers, or carry the suspicion that comes with deciding their own market.
- **For other prediction-market builders**, resolution becomes something they integrate: a template registry to pick from, an on-chain result to read, and an evidence record to show their users.
- **For the Trayse application**, the protocol is what makes creator-run markets credible, including private ones where the creator personally knows and approves every participant.

The long-term direction is a resolver that Trayse does not operate alone. Section 13.8 sets out the proposed path. The initial resolver is operated by Trayse and is centralised; this document says so wherever it matters.

---

## 4. Problem statement

### 4.1 Resolution is the foundation of a prediction market

A share in a prediction market is a claim on a future payout that depends entirely on a declared outcome. Pricing, liquidity and interface quality are worthless if traders do not believe the declared outcome will match what happened under the rules they read. Every other property of the market inherits its credibility from resolution.

### 4.2 Ambiguous wording produces disputes

A market question is a short sentence. The world it refers to is not short. A rule that reads clearly on the day it is written can fail when the event unfolds in a way the author did not picture: a match is abandoned at 70 minutes, a result is overturned on appeal, an official "leaves office" in a way the wording did not anticipate.

The project's research report records this as the best-documented unsolved prediction-market problem of 2026. The figures below are quoted from that report and its cited sources; they were not re-opened for this document.

- More than 1,150 Polymarket markets went to arbitration by mid-May 2026, more than in all of 2025 ([Finance Magnates](https://financemagnates.com/fintech/polymarkets-arbitration-model-faces-conflict-of-interest-questions)).
- Kalshi conceded that the rules of its "Khamenei out" market were "grammatically ambiguous" and faces a proposed class action ([Finance Magnates](https://www.financemagnates.com/fintech/khamenei-out-market-becomes-legal-headache-for-kalshi/)).
- The report's inference is that the largest failures share one cause: rule text that did not anticipate the event. Better voting or a better oracle would not have fixed a rule that was unclear to begin with.

### 4.3 Resolution failures damage trust for everyone involved

- **Traders** lose money they believe they won, or have funds locked while a dispute runs.
- **Market operators** absorb reputational damage, support load and, as the Kalshi case shows, legal exposure.
- **The market's price** stops being informative once traders start pricing the risk of a bad resolution instead of the event.

### 4.4 A creator who controls the outcome has a conflict of interest

On platforms where third parties create markets, the creator often earns a share of fees, sometimes holds a position, and in some designs also declares the result. Those roles conflict. The research report notes that the open-source pm-AMM resolves through a single admin key with no timelock and no dispute process ([predict-pm-amm.dev](https://predict-pm-amm.dev/)), and that a Wall Street Journal analysis found at least 60% of active UMA voters linked to Polymarket accounts (same Finance Magnates source as above). Whether or not any individual abuses the position, traders cannot verify that they did not.

### 4.5 Rules must exist before trading begins

If rules can be written, clarified or reinterpreted after money is in the market, whoever does the clarifying can move the outcome. The fix recommended in the literature the report cites is to commit, at creation, the criteria, the permitted sources and the resolver configuration, and to run exactly that at resolution ([a16z](https://a16zfrontier.com/posts/article/ai-judges-scale-prediction-markets)).

### 4.6 Different market types need different procedures and data

"Football" is not one market type. A match-winner market, a total-goals market and a first-goalscorer market on the same match need different data fields, different treatment of extra time, and different void conditions. A crypto price market needs a named feed, an exact timestamp and a rule for which published price counts. A single generic rule cannot cover them. Each type needs its own procedure and an appropriate source.

### 4.7 Every platform rebuilds this alone

The research found no shared, reusable library of resolution rules with named data sources. Each venue writes its own. That finding is an absence from an extended search, not a confirmed absence. For a new prediction-market builder on Solana the consequence is the same either way: they must write rules, license data, run a resolver, handle disputes and publish evidence before their first market can be trusted. Supply of alternatives narrowed in 2026: the report records that Switchboard, the permissionless custom-feed oracle on Solana, wound down on 19 September 2026 ([crypto.news](https://crypto.news/a-solana-oracles-support-ends-today-who-still-relies-on-its-prices/)), and that the only Solana optimistic oracle found is a devnet repository with no releases.

### 4.8 The private community market problem

A creator with a community may want a market only that community can trade. Two things make this hard on a public blockchain.

- **Access.** A Solana program can be called by anyone. Hiding a market in a website does not stop a stranger from calling the program directly. Access control has to be enforced by the program itself.
- **Trust inside a small group.** In a private market the creator knows the participants, often holds a position, and has the strongest motive of anyone to decide the result. A private market needs independent resolution more than a public one does, not less.

### 4.9 What is not established

- No user research has been done. That communities want real-money private markets, or that builders want a shared rules library, is inferred from the problems above and from the existence of points-only "predict with friends" apps. It has not been shown.
- The research report ranks this idea fourth of nine overall and first among prediction-market ideas, and names demand, legal exposure and data coverage as its weak flanks.

---

## 5. Proposed solution

### 5.1 How the protocol addresses each problem

| Problem | Trayse mechanism |
|---|---|
| Ambiguous wording | Creators do not write rules for templated markets. They select a pre-approved template whose wording, edge cases and void conditions were written and reviewed once. |
| Rules changing after trading starts | The template identifier, template version and a commitment to the market's parameters are written on-chain when the market is registered. Nothing can alter them afterwards. |
| Creator controls the outcome | Only an authorised resolver can submit an outcome. The program rejects a submission signed by the market's creator. |
| No way to check a result | Each outcome is posted with an evidence reference. A dispute window runs before the outcome becomes final. |
| Each market type needs its own procedure | Templates are per market type, not per category. Each names its data fields, sources and timing. |
| Every platform rebuilds resolution | The registry, the resolver and the record are exposed through an on-chain interface and an SDK that external applications integrate. |

### 5.2 How the application addresses private markets

| Problem | Trayse mechanism |
|---|---|
| Anyone can call the program | Approval of each wallet is recorded on-chain. The program checks that record on every purchase. An unapproved wallet is rejected whichever website or script sends the transaction. |
| Invitation links leak | A link only allows a wallet to request access. The creator approves each wallet. Links can be rotated or revoked without affecting wallets already approved. |
| The creator is an interested party | Every application market resolves through the protocol. The creator cannot submit the outcome, so the creator may trade their own market like anyone else. |
| Removing a member could trap their funds | Removal blocks new purchases only. A removed member can still sell, redeem and claim refunds. |

### 5.3 What the solution does not do

- It does not make the initial resolver decentralised. Trayse operates it.
- It does not resolve every conceivable question automatically. Templates resolve cleanly only where a named, machine-readable source exists. Other questions need a human reviewer applying pre-approved rules, or are declined. Section 12.10 proposes how questions are admitted, assigned a trust tier, or declined.
- It does not hide trades. Section 25 explains what a privacy layer could and could not add.

---

## 6. Product positioning and differentiation

### 6.1 What is different

Trayse's position rests on a combination. No single element is claimed as new.

1. A **reusable resolution protocol** that other applications integrate.
2. **Versioned, pre-approved templates** per market type.
3. **Rules fixed before trading begins**, enforced on-chain.
4. **Independent resolution**: the creator can never submit the outcome.
5. **Evidence-backed, inspectable outcomes** with a dispute window.
6. **Third-party protocol integration** through an on-chain interface and SDK.
7. **Public and private community markets** built on the protocol.
8. **On-chain enforcement of private-market access.**

### 6.2 What is not claimed as new

Third-party market creation already exists on Solana. The research report names Melee (creators earn a share of fees; a reported $3.5M seed round) and Worm; the handoff context also names Hedgehog. Creation speed is not Trayse's angle.

### 6.3 The meaningful angle

Open creation platforms have a structural problem: the party that earns from a market, and may trade it, also controls how it resolves. Curated platforms avoid that by not letting third parties create markets at all. Trayse takes a third position: third parties create markets, including private ones for people they personally approve, and the outcome is decided by rules they chose from a library and a resolver they do not control.

Controlled participation and independent outcomes usually pull against each other, because the closer a creator is to the participants, the less a self-declared result can be trusted. Trayse's design keeps the creator's control over *who trades* and removes the creator's control over *what happened*.

### 6.4 Hackathon positioning

| Item | Detail |
|---|---|
| Event | Solana Foundation "Perps and Prediction Markets" hackathon ([page](https://hackathons.solana.com/hackathons/perps-and-prediction-markets)) |
| Submissions close | Tuesday 8 December 2026, 4:00pm ET. Late entries are not accepted. Judging runs to 15 December. |
| Prize structure | Main track of $50,000 across six places, $9,900 for first to $7,100 for sixth |
| Judging question | "Could this be a real product that people will actually use?" Judges look for a real user and problem, a working end-to-end demo, a reason it belongs on Solana, and quality of execution. |
| Network | Devnet and mainnet are both accepted. The founder's target is mainnet. **[Decided]** |
| Scope rule | Only work built during the hackathon is scored. |
| Judging partners | World (world.xyz, a Solana prediction market inside Phantom), Phoenix (on-chain perps), Solflare (wallet) |
| Sponsor bounty | $1,000 "Best use of the pm-AMM". Not pursued, because the pm-AMM cannot restrict who trades. **[Decided]** |

**Build areas the product maps to.** The hackathon page lists "resolution and oracles" and "tools for creating markets" among its suggested areas. Trayse fits both directly. For "new market designs", the claim is the combination in 6.3, not creator markets as such.

**Reason it belongs on Solana.** Transaction fees are low enough for small community trades; access rules and resolution roles are enforced by programs rather than a website; settlement is in a stablecoin already liquid on Solana.

**Known weaknesses of the positioning**, from the research report:

- The product runs on none of the three judging partners' platforms. The three ideas the report ranks above Trayse all build on Phoenix.
- Demand is inferred, not demonstrated.
- The strongest single piece of evidence for the judges' "real user" question would be one real community owner running a live market. That does not exist yet.

**What must not be overstated in the submission.** The resolver is centralised. Privacy of trade amounts is not delivered. No sports data provider is licensed. No user validation has been done.

---

## 7. Product architecture: protocol and application

### 7.1 Two layers, two surfaces

```mermaid
flowchart TB
  subgraph Surfaces
    SITE["trayse.tech<br/>Protocol website"]
    APP["Trayse application<br/>traders and creators"]
    EXT["External prediction-market apps"]
  end
  subgraph Protocol["Trayse protocol (main product)"]
    RP["Resolution program<br/>templates, market registrations,<br/>outcomes, disputes, record"]
    RES["Resolver service<br/>reads data, submits outcomes"]
    PAPI["Protocol API and SDK<br/>template discovery, evidence"]
  end
  subgraph Application["Trayse application layer (first integrator)"]
    MP["Markets program<br/>AMM, vaults, positions,<br/>access control, channels"]
    BE["App backend and indexer<br/>accounts, links, requests,<br/>private text, notifications"]
  end
  DATA["External data sources<br/>sports data, price feeds"]

  SITE --> PAPI
  SITE -- "Launch a Market" --> APP
  APP --> BE
  APP -- "signed transactions" --> MP
  MP -- "registers each market, reads result" --> RP
  EXT -- "register markets, read results" --> RP
  EXT --> PAPI
  RES -- "post outcome" --> RP
  RES --> DATA
  BE --> PAPI
```

### 7.2 Responsibilities

| Concern | Protocol | Application |
|---|---|---|
| Template library and versions | Owns | Consumes |
| Binding a market to its rules | Owns (registration) | Calls it for every market |
| Deciding and posting outcomes | Owns | Never |
| Disputes and the final result | Owns | Shows them; lets traders file them |
| Evidence and resolution history | Owns | Displays |
| Trading, pricing, liquidity | Not involved | Owns |
| Holding traders' funds | Never | Owns, in per-market vaults |
| Who may trade a market | Not involved | Owns (public or approved wallets) |
| Creator eligibility | Not involved | Owns |
| Paying winners | Not involved | Owns, using the protocol's final result |

### 7.3 How they communicate

- **Application to protocol, at creation.** Creating a market in the application registers a resolution record in the protocol in the same transaction. A market cannot exist in the application without one. **[Proposed mechanism; the requirement that every application market uses the protocol is Decided]**
- **Protocol to application, at settlement.** The Markets program reads the protocol's resolution record. It pays out only when that record is final.
- **Off-chain.** The application backend calls the protocol API for template listings, parameter validation and evidence, exactly as an external integrator would.

### 7.4 Why the application is a valid demonstration

The application uses the same registration, the same result-reading and the same evidence interfaces that an external integrator uses. It has no private route into the protocol. If the application can run public and private markets with real money on those interfaces, an external builder can too. **[Proposed as a design constraint]**

### 7.5 One program or two

**[Proposed]** Two Solana programs: a **Resolution program** (the protocol) and a **Markets program** (the application's trading layer). Reasons:

- It makes the boundary in 7.2 real. An external integrator depends only on the Resolution program.
- A defect in AMM code cannot touch resolution state, and the reverse.
- Each can be audited and upgraded separately.

The alternative is one program with two modules. It is simpler to deploy but blurs the protocol-first claim and gives integrators a dependency on trading code they do not use. The founder decided on "our own Anchor program and our own AMM"; whether that is deployed as one program or two is not yet approved (R1 in section 31.2).

---

## 8. User roles and permissions

### 8.1 One account type **[Decided]**

There is one kind of account. Everyone begins as a trader and authenticates with a Solana wallet. Creator functionality is unlocked on the same account after the eligibility process. No one needs an X account to trade.

### 8.2 Roles

| Role | How it is obtained | What it can do |
|---|---|---|
| **Visitor** | No wallet connected | Browse the protocol site, the template library, the public resolution record, and public markets. Cannot trade. |
| **Trader** | Connects and signs in with a Solana wallet | Trade public markets. Request access to private markets and channels. Trade private markets they are approved for. File disputes. Redeem, claim refunds. Follow creators. Apply to become a creator. |
| **Creator** | A trader who passes eligibility, including Sign in with X | Everything a trader can do, plus: create public and private markets, create channels, approve and remove members, manage invitation links, fund liquidity, collect creator earnings. |
| **Integrator** | An external application registered with the protocol | Register markets against templates. Read outcomes and evidence. |
| **Resolver** | A key authorised in the protocol | Submit outcomes for registered markets. Nothing else. |
| **Arbiter** | A protocol authority | Rule on disputed outcomes: confirm, correct, or void. |
| **Protocol governance** | A protocol authority | Approve and retire templates. Add and remove resolver keys. Set protocol configuration. |
| **Application admin** | An application authority | Grant and revoke creator status. Set application fees and limits. Pause new activity in an emergency. Review markets that need review. |

### 8.3 Permission matrix

| Action | Visitor | Trader | Creator (own market) | Resolver | Arbiter | App admin |
|---|---|---|---|---|---|---|
| View public market | Yes | Yes | Yes | n/a | n/a | Yes |
| View private market content | No | Only if approved | Yes | Yes, to resolve it | Yes, to rule | Yes, logged |
| Buy in public market | No | Yes | Yes | Policy: no | Policy: no | Policy: no |
| Buy in private market | No | Only if approved | Yes | Policy: no | Policy: no | Policy: no |
| Sell own position | n/a | Yes | Yes | n/a | n/a | n/a |
| Create market or channel | No | No | Yes | No | No | No |
| Approve or remove members | No | No | Yes | No | No | No |
| Submit outcome | No | No | **Never** | Yes | No | No |
| Rule on dispute | No | No | No | No | Yes | No |
| Withdraw from a market vault | No | Own entitlement only | Own entitlement only | **Never** | **Never** | **Never** |

"Policy: no" means the restriction is an operating rule for people who hold those keys, not something the program can enforce, because a person can use a different wallet. Section 29 covers it.

### 8.4 Creator eligibility

| Element | Status |
|---|---|
| Creator status is gated by eligibility requirements | **[Decided]** |
| Sign in with X is part of creator verification | **[Decided]** |
| Creator access is selective even though anyone may apply | **[Decided]** |
| Traders never need X | **[Decided]** |
| X account at least 6 months old | **[Proposed]** threshold |
| At least 1,000 followers | **[Proposed]** threshold |
| Verified badge counts in the applicant's favour, not required | **[Proposed]** |
| Refundable creator bond | **[Proposed]**, amount not set |
| Final approval by a human at Trayse after automatic checks pass | **[Proposed]**, as the way to keep access selective |
| Loss of status after repeated lost disputes or rule breaches | **[Proposed]** |
| Use of post impressions as a signal | **[Unverified]** whether the X API exposes it at acceptable cost |

**Application and approval process [Proposed].**

1. A signed-in trader opens the creator application.
2. They sign in with X through OAuth 2.0. The backend reads the X user ID, account creation date and follower count. X prices its API per use; a profile read costs about $0.01 ([X API pricing](https://docs.x.com/x-api/getting-started/pricing), read 2 December 2026).
3. The backend links one X account to one wallet. An X account already linked to another wallet is rejected.
4. Automatic checks compare the data with the thresholds. A failed check tells the applicant which requirement is unmet.
5. Applications that pass go to an application admin, who approves or declines.
6. On approval, creator status is recorded on-chain for the wallet. The Markets program checks that record whenever a market or channel is created.
7. If a bond is adopted, the creator deposits it before their first market.

**Revocation [Proposed].** An application admin can revoke creator status. Revocation blocks new markets and channels. It does not touch the creator's existing markets: they keep trading, resolve through the protocol, and the creator can still withdraw leftover liquidity and earnings once each market is final.

### 8.5 Creators trading their own markets **[Decided]**

A creator may trade their own markets. The trust model:

- The creator chose the rules from a pre-approved template, or had custom rules approved before the market opened.
- The rules are fixed on-chain when the market is registered.
- The creator cannot submit the outcome. The program rejects it.
- The creator cannot rule on a dispute.

The creator therefore trades with the same information about resolution as everyone else. What the design does **not** remove is ordinary information advantage: a creator may know more about the subject than members do. **[Proposed]** safeguards: the creator's position is shown to everyone who can see the market, and reviewers decline custom markets whose outcome one participant can decide alone.

---

## 9. Core product principles

Each principle below is a requirement that other sections must satisfy.

| # | Principle | Status |
|---|---|---|
| P1 | The protocol is the product. The application is its first integrator and uses only interfaces available to others. | Decided (direction); Proposed (interface parity) |
| P2 | A market's resolution rules are established and approved before it becomes active. | Decided |
| P3 | Rules cannot change once a market is funded. | Decided |
| P4 | The creator never submits or determines the outcome of their own market. The program enforces this. | Decided |
| P5 | The resolver's authority is limited to resolution operations. It cannot withdraw funds or manage markets. | Decided |
| P6 | Every outcome carries an evidence reference that can be inspected independently. | Decided |
| P7 | Private-market access is enforced on-chain on every trade, never only by the interface. | Decided |
| P8 | An invitation link allows a request. It never grants access. | Decided |
| P9 | Restrictions never block exit. Selling, redeeming and refund claims always remain available to legitimate holders. | Decided |
| P10 | Funds are held by the program in per-market vaults. No backend system holds a key that can withdraw them. | Decided |
| P11 | Sensitive text stays off-chain. Question text, custom rules, link tokens and access requests are not written to the chain. | Decided |
| P12 | Centralisation is stated, not hidden. The initial resolver is described as platform-operated wherever resolution is described. | Decided |
| P13 | Planned capabilities are not described as delivered. This applies above all to privacy. | Decided |
| P14 | Third parties can create both public and private markets. | Decided |


---

## 10. Public and private market model

### 10.1 Requirement **[Decided]**

Eligible third-party creators can create both public and private markets in the Trayse application. Both kinds use the resolution protocol in the same way. They differ only in who can see them and who can trade them.

### 10.2 Comparison

| Aspect | Public market | Private market |
|---|---|---|
| Who can create one | Any creator | Any creator |
| Who can see it | Everyone, including visitors | The creator, approved wallets, and Trayse staff who need it to review, resolve or rule |
| Discovery | Listed in market discovery and search; appears on the creator's profile | Never listed or searchable. Reached through an invitation link or channel membership. |
| Sharing | A normal public URL | An invitation link that only allows a request |
| Who can buy | Any signed-in wallet | Only wallets with an on-chain approval for the market or its channel, and the creator |
| Creator approval of each trader | None | Required for every wallet |
| On-chain access check on purchase | Passes for any wallet | Requires an approval record |
| Question text | Public | Kept in the backend; only a salted commitment is on-chain |
| Channel | Not part of a channel **[Proposed]** | May be standalone or assigned to one channel |
| Resolution | Through the protocol | Through the protocol |
| Evidence | Published openly | Commitment is public; full content is shown to people who can see the market |
| Creator may trade | Yes | Yes |
| Selling, redeeming, refunds | Any position holder | Any position holder, including removed members |

### 10.3 Private access model **[Decided]**

1. A creator can create a private market on its own, or organise private markets into a **channel**.
2. A channel has an approved membership list.
3. The creator manually approves individual wallets.
4. A wallet approved for a channel can trade every market assigned to that channel, subject to each market's other rules (it must be open, and trading must not have closed).
5. An invitation link only lets someone request access. It grants nothing by itself.
6. The creator approves each requesting wallet.
7. Each approval is recorded on-chain.
8. The Markets program checks access on every purchase.
9. An unapproved wallet cannot trade by calling the program directly.
10. Invitation links can be rotated and revoked.
11. Revoking a link does not remove wallets already approved.
12. Creators can remove existing members.
13. Removal never confiscates or invalidates positions. A removed member can still sell, redeem and receive payouts and refunds.

### 10.4 Market-level access and channel-level membership

A private market has up to two independent routes to access. The program accepts a purchase if **either** applies.

| Route | Record on-chain | Scope | Typical use |
|---|---|---|---|
| Market approval | One record per market and wallet | That market only | A standalone private market; or a guest admitted to one market of a channel |
| Channel membership | One record per channel and wallet | Every market assigned to the channel, present and future | A creator's standing community |

Consequences that follow from checking at the moment of each trade:

- A wallet approved into a channel today can immediately trade channel markets that were opened earlier.
- A wallet removed from a channel is blocked from buying in every market of that channel at once.
- Removing channel membership does not remove a separate market approval for the same wallet, and the reverse. The creator manages them separately.
- A market belongs to at most one channel, and its channel cannot be changed after funding. **[Proposed]**
- Only the channel's creator opens markets in it. **[Proposed]**

### 10.5 Design points that are interpretation, not prior agreement

| Point | Interpretation used in this document | Status |
|---|---|---|
| Can a market's visibility change after creation? | No. It is fixed when the market is funded. Making a private market public would expose earlier traders; making a public one private would lock people out mid-market. | Proposed |
| Can a channel hold public markets? | No. A channel is the membership list for private markets. A creator's public markets appear on their profile. | Proposed |
| What does a link preview show before approval? | Creator profile and channel or market title. The creator can choose to hide the question until approval. | Proposed |
| Do public markets need extra review because everyone can see them? | Template-based public markets open without manual review. Custom-rule markets, public or private, are reviewed first. Trayse can remove a public market from discovery for abuse but cannot block its holders from exiting. | Proposed |
| Approval modes other than manual | Manual approval is the founder's stated model. Invite codes or automatic approval of in-app followers were suggested for creators with large audiences and are not adopted. | Proposed, not adopted |
| Follows | Following a creator in the application drives notifications and a quick access request. It never grants access. Follows on X are not used. | Proposed |

---

## 11. Resolution protocol

### 11.1 Components

| Component | What it is | Where it lives |
|---|---|---|
| Template registry | The list of approved template versions, each with a hash of its full specification | On-chain (Resolution program) |
| Template specifications | The full human- and machine-readable rule documents | Off-chain, content-addressed, published; hash on-chain |
| Market registration | A record that binds one market to one template version and one set of parameters | On-chain |
| Resolver set | The keys authorised to submit outcomes | On-chain |
| Resolver service | Software that gathers data, applies the template's rule and submits the outcome | Off-chain |
| Outcome and evidence reference | The posted result and the hash of its evidence bundle | On-chain |
| Evidence bundles | The data and reasoning behind each outcome | Off-chain, content-addressed; hash on-chain |
| Dispute records | Challenges, bonds and rulings | On-chain |
| Protocol API and SDK | Template discovery, parameter validation, evidence retrieval, transaction building | Off-chain |
| Protocol website | Explanation, template library, resolution explorer, documentation | `trayse.tech` |

### 11.2 Lifecycle of a resolution

Each registered market has one resolution record in the protocol. Its states are separate from the application's market states (section 16.2), which are partly derived from it.

```mermaid
stateDiagram-v2
  [*] --> Registered: register (rules approved)
  Registered --> Cancelled: integrator cancels before any trading
  Registered --> OutcomePosted: resolver posts outcome or void
  Registered --> Expired: resolve deadline passes with no outcome
  OutcomePosted --> Disputed: dispute filed within window
  OutcomePosted --> Final: window ends, no dispute
  Disputed --> Final: arbiter rules (confirm, correct, or void)
  Expired --> Final: treated as void
  Final --> [*]
  Cancelled --> [*]
```

| State | Meaning | Who can move it on |
|---|---|---|
| Registered | Rules are bound and approved. The market may trade. | Resolver (post), integrator (cancel, restricted), anyone (expire after deadline) |
| OutcomePosted | An outcome or a void has been submitted with evidence. The dispute window is running. | Anyone with a bond (dispute), anyone (finalise after window) |
| Disputed | At least one dispute is open. Finalisation is blocked. | Arbiter |
| Final | The result is permanent. Integrators may settle on it. | Nobody |
| Expired | No outcome arrived by the deadline. | Anyone triggers; result is void |
| Cancelled | The registration was withdrawn before trading. | Nobody |

**[Proposed]** The **Expired** path is a liveness safeguard. If the resolver never posts, funds in integrating applications are not stuck: after the deadline anyone can make the record final as a void, and applications refund on it.

### 11.3 Establishing rules before trading **[Decided requirement; Proposed mechanism]**

1. The integrator (the Trayse application or an external app) chooses a template version and supplies parameters, for example a fixture and a team.
2. The protocol API validates the parameters against the template's parameter schema and against the data source (the fixture exists; its kickoff time is known). Section 12.10 proposes the full compatibility check.
3. On success the API issues an **approval** for exactly that registration: template, version, parameter commitment, timing, declared creator. For templates whose parameters can be fully checked on-chain, such as a price feed and a timestamp, no approval is needed and registration is permissionless.
4. The integrator submits the registration on-chain with the approval. The program stores the template reference, the parameter commitment, the declared creator, the number of outcomes, and the timing fields.
5. From that moment the record is immutable except for its state and result fields.

For custom-rule markets (section 12.7), step 2 is replaced by review: an automated wording check, then a human decision. The approval is issued only after the human approves.

The integrating application must not allow trading before the registration exists. The Trayse application enforces this on-chain: a market cannot be created without its registration (section 21).

### 11.4 Outcome submission **[Decided requirements]**

The program accepts an outcome only if all of these hold:

- The signer is an active resolver in the protocol's resolver set.
- The signer is not the market's declared creator.
- The record is in state Registered. A second submission is rejected.
- The current time is at or after the template's earliest resolution time for this market.
- The submission names the same template identifier and version that the record stores.
- The outcome is a valid index for this market's outcomes, or a void with a reason code the template allows.
- An evidence hash is supplied.

### 11.5 What integrators get

- **A result to read.** One account per market, owned by the Resolution program, at an address the integrator can derive. When its state is Final it holds the winning outcome index or a void flag.
- **A record to show.** Template version, parameters commitment, outcome, evidence hash, who posted, when, and any dispute history.
- **Proof the rules did not change.** The template's specification hash and the market's parameter commitment were fixed at registration. Anyone can re-hash the published specification and the disclosed parameters and compare.

### 11.6 Historical record **[Decided requirement; Proposed mechanism]**

Resolution records are never deleted. The protocol website's resolution explorer lists every registered market with its template, state, outcome, evidence link and dispute history. For private markets the explorer shows the record without the question text or parameters: template type, timestamps, outcome index, evidence hash. People approved for the market see the full content in the application and can verify it against the on-chain commitment.

---

## 12. Resolution template system

### 12.1 What a template defines **[Decided]**

Each template defines, as applicable:

| Field group | Contents |
|---|---|
| Identity | Template identifier, version, category, market type, human-readable name |
| Question structure | The supported question pattern and the parameters a creator fills in |
| Outcomes | The fixed outcome set, or how outcomes are generated from parameters |
| Resolution criteria | The exact rule that maps facts to an outcome |
| Data sources | Primary source, secondary source, provider requirements such as licence and latency |
| Collection and verification | Which fields are read, when, how many confirmations, how sources are compared |
| Timing | Trading cut-off, earliest resolution time, resolution deadline |
| Time zones | The reference time zone for every date in the rule; how local dates are converted |
| Edge cases | Postponement, abandonment, interruption, corrections after the fact, ties |
| Invalidation | The conditions under which the market is voided, each with a reason code |
| Disputes | Dispute window length, bond, what evidence a disputer must supply |
| Resolver behaviour | Automatic, assisted or manual; what triggers escalation to a human |
| Compatibility | Which earlier versions it replaces; whether existing integrations need changes |

### 12.2 One template per market type, not per sport

Different questions about the same event need different rules. Football illustrates it. **The table is illustrative; no template has been approved.**

| Market type | Example question | Facts needed | Rule details that differ |
|---|---|---|---|
| Match result | Who wins, or is it a draw? | Full-time score | 90 minutes plus stoppage time only. Extra time and penalties excluded. |
| To qualify / lift the trophy | Which team advances? | Final result including extra time and penalties | The opposite treatment of extra time from the row above |
| Total goals over/under | Over 2.5 goals? | Full-time goals for both teams | Own goals count. Extra time excluded. |
| Both teams to score | Do both score? | Full-time goals per team | Own goals count for the team credited |
| Exact score | Is it 2–1? | Full-time score | Abandoned match voids even if the score was reached |
| Half-time result | Who leads at half time? | Half-time score | Settles even if the match is later abandoned in the second half |
| First goalscorer | Does a named player score first? | Ordered goal events with scorer and type | Own goals ignored when finding the first scorer. Void if the player takes no part before the first goal. |
| Cards, corners | Over 4.5 cards? | Event or statistics feed | Needs a provider that carries the statistic; definitions of "card" vary (second yellow counts once or twice) |

A creator choosing "Football" in the application then chooses the fixture and one of these market types. That choice selects the template. The template's own rule, not a general football rule, determines the outcome.

### 12.3 Structure of a template specification **[Proposed]**

A template specification is a structured document. It is serialised canonically (deterministic key order and formatting) and hashed with SHA-256. The hash is stored on-chain with the template version; the document is published at a content-addressed location and on the protocol website.

**Illustrative example. Not an approved production template.** Provider names are placeholders because no provider has been selected.

```yaml
template_id: football.match_result.ft
version: 1
status: illustrative
category: sports/football
market_type: match_result
name: "Football: full-time match result"

question:
  pattern: "{home_team} v {away_team}, {competition}, {kickoff_date}: full-time result"
  parameters:
    fixture_id:      { type: provider_fixture_ref, required: true }
    home_team:       { type: string, derived_from: fixture_id }
    away_team:       { type: string, derived_from: fixture_id }
    scheduled_kickoff_utc: { type: timestamp, derived_from: fixture_id }

outcomes:
  - { index: 0, label: "Home win" }
  - { index: 1, label: "Draw" }
  - { index: 2, label: "Away win" }

resolution_criteria:
  rule: >
    The outcome is decided by the score at the end of regulation time,
    meaning 90 minutes plus any stoppage time added by the referee.
    Extra time and penalty shoot-outs are not counted.
  fields_used: [status, score.fulltime.home, score.fulltime.away]

data_sources:
  primary:   { provider: "<licensed sports data API, not yet selected>", role: settlement }
  secondary: { provider: "<second independent source, not yet selected>", role: cross_check }
  requirements:
    - licence permits use for settling real-money markets
    - exposes a distinct full-time score separate from extra time
    - exposes match status values for postponed, abandoned, cancelled, awarded

collection_and_verification:
  first_read_after: "final whistle status reported by primary"
  confirmation_delay_minutes: 120
  procedure:
    - read primary; require a finished status
    - read secondary; compare full-time score
    - if equal, resolve automatically
    - if different or secondary missing, escalate to a human reviewer

timing:
  trading_cutoff: "scheduled_kickoff_utc"
  cutoff_follows_reschedule: false
  earliest_resolution: "scheduled_kickoff_utc + 110 minutes"
  resolution_deadline: "scheduled_kickoff_utc + 7 days"
  reference_timezone: UTC

edge_cases:
  postponed: >
    If the match kicks off within 48 hours of scheduled_kickoff_utc, the market
    stands. Otherwise void (reason: POSTPONED).
  abandoned: "Void unless the competition declares the result final within the deadline (reason: ABANDONED)."
  awarded_or_walkover: "Void (reason: AWARDED)."
  result_changed_later: "The first official full-time result stands. Later changes are ignored."
  venue_or_kickoff_time_change: "Stands if the 48-hour rule above is met."
  brought_forward: "Void if the match kicks off before trading_cutoff (reason: EARLY_START)."

invalidation:
  reasons: [POSTPONED, ABANDONED, CANCELLED, AWARDED, EARLY_START, SOURCE_UNAVAILABLE, FIXTURE_MISIDENTIFIED]

disputes:
  window_hours: 24
  bond_usdc: "<not set>"
  required_evidence: "A link to an official competition or club source stating a different full-time score or match status."

resolver_behaviour:
  mode: automatic_with_escalation
  module: "football.match_result.ft@1"
  escalate_when: [sources_disagree, secondary_missing, status_not_final_by_deadline_minus_24h]

compatibility:
  replaces: null
  parameter_schema_version: 1
```

### 12.4 Second illustrative example: crypto price

**Illustrative. Not approved.**

```yaml
template_id: crypto.price_at_time.gte
version: 1
status: illustrative
category: crypto/price
market_type: price_threshold_at_time
name: "Crypto: price at or above a level at a set time"

question:
  pattern: "Will {asset}/USD be at or above {strike} at {expiry_utc}?"
  parameters:
    feed_id:    { type: pyth_feed_id, required: true }   # must be on the template's feed allowlist (12.10)
    asset:      { type: string, derived_from: feed_id }  # from the source's capability declaration, never typed
    strike:     { type: decimal, required: true }
    expiry_utc: { type: timestamp, required: true }

outcomes:
  - { index: 0, label: "Yes" }
  - { index: 1, label: "No" }

resolution_criteria:
  rule: >
    Take the first Pyth price update for feed_id whose publish time is at or
    after expiry_utc. If its price is greater than or equal to strike, the
    outcome is Yes; otherwise No. The confidence interval is recorded in
    evidence and does not change the outcome.

data_sources:
  primary: { provider: "Pyth Core price feed", role: settlement }
  secondary: null

collection_and_verification:
  procedure:
    - fetch the signed update at expiry_utc from Pyth's historical endpoint
    - post it on-chain; the program checks feed id and publish time
    - if no update exists within 5 minutes after expiry_utc, void

timing:
  trading_cutoff: "expiry_utc"
  earliest_resolution: "expiry_utc"
  resolution_deadline: "expiry_utc + 24 hours"
  reference_timezone: UTC

invalidation:
  reasons: [NO_PRICE_IN_WINDOW, FEED_DEPRECATED]

resolver_behaviour:
  mode: on_chain_verified
  registration: permissionless
```

Section 14.2 explains what is verified and unverified about this design.

### 12.5 Template lifecycle **[Proposed]**

```mermaid
stateDiagram-v2
  [*] --> Draft: authored
  Draft --> InReview: submitted
  InReview --> Draft: changes requested
  InReview --> Active: approved and registered on-chain
  Active --> Deprecated: superseded or source changed
  Deprecated --> Retired: all markets using it are final
  Retired --> [*]
```

| Stage | What happens | Who |
|---|---|---|
| Draft | A template author writes the specification and a resolver module that implements its rule. | Trayse; later, external contributors |
| In review | Checks: wording review for ambiguity, an edge-case checklist, replay of the rule against historical events, licence check on each data source. | Trayse template reviewers |
| Active | Protocol governance registers the version on-chain with its specification hash. New markets can attach to it. | Protocol governance |
| Deprecated | No new markets can attach. Markets already attached are unaffected and resolve under the version they registered with. | Protocol governance |
| Retired | Every market on the version is final. The version remains in the registry as history. | Automatic |

### 12.6 Versioning **[Proposed]**

- A version is immutable. Any change to rule text, outcomes, sources, timing or void conditions creates a new version.
- A market stores the exact template identifier and version it registered with. Resolution must reference that same version (requirement in 11.4).
- **A source change creates a new version.** If a provider is replaced, existing markets keep the version that names the old provider. If the old provider becomes unavailable, those markets follow their version's own "source unavailable" rule, which normally means escalation to a human and, failing that, a void.
- Each version records which version it replaces and whether the parameter schema changed, so integrators know if they must update.

### 12.7 Custom-rule markets **[Proposed; inclusion needs a decision]**

The earlier spec allowed markets with hand-written rules, reviewed before opening. Under the protocol-first direction this document models them as a special template family, so that custom markets still use the protocol like every other market.

- Template family `custom.reviewed`: the creator writes the question, the outcomes, the settlement rule, the evidence source, and the timing.
- The rule text is stored in the backend. Its salted hash is part of the on-chain registration.
- An automated wording check flags vague terms and conditions that cannot be resolved. A human reviewer then approves or returns the market. Research cited in the report found that launch-time contract features can rank dispute risk across groups of markets ([arXiv 2610.29578](https://arxiv.org/abs/2610.29578)), which supports an automated check as a filter, not as the decision.
- Resolution is manual: a human reviewer applies the approved rule and the resolver key posts the result with evidence.

Whether custom-rule markets are supported at all is an open decision. The research report argues that a library which honestly lists what it can resolve without a human, and declines the rest, is easier to defend than a claim to resolve anything. Section 12.10 proposes treating custom-rule markets as resolution tiers 2 and 3, with size caps.

### 12.8 How markets consume templates

1. **Discover.** The application or integrator lists active templates from the registry or the protocol API, filtered by category.
2. **Select.** The creator picks a market type. That fixes the template and its latest active version.
3. **Configure.** The creator fills in the parameters. Derived parameters, such as team names and kickoff time, come from the data source.
4. **Validate.** The protocol API checks the parameters.
5. **Register.** The registration transaction stores the template reference and parameter commitment on-chain.
6. **Resolve.** At resolution time the resolver runs the module named by that template version on those parameters.
7. **Record.** The outcome and evidence hash are stored against the registration.

### 12.9 Evaluation against historical disputes **[Proposed]**

Added 4 December 2026 at the founder's request. Not yet approved to run (R33).

**Purpose.** Section 4.2 rests on one claim: the largest resolution failures come from rule text that did not anticipate the event. This evaluation tests that claim, and the protocol's response to it, against real disputed markets rather than argument. It extends the "replay against historical events" check in 12.5 from one template to the whole library and the wording check.

**Corpus.**

- **Disputed set.** Polymarket markets that went to dispute or arbitration. Section 4.2 cites more than 1,150 by mid-May 2026. That figure reached this document through the research report from a secondary source and has not been checked against primary data. The evaluation defines "disputed" from primary records and reports its own count.
- **Control set.** Markets from the same period and categories that resolved without dispute. Without it, a wording check that flags every market would appear perfect.
- **Recorded per market.** The question and rule text as published at launch, any clarification added after launch, the dispute history, the final outcome, the category and the dates.
- **Exclusions.** Disputes with no bearing on the rule or the facts, such as spam or bond games, are removed and counted. They are never dropped silently.
- **Data access [Unverified].** Polymarket publishes market metadata and UMA dispute events are on-chain, but neither the endpoints nor the terms for reusing the data have been checked (U10).

**Three questions asked of each disputed market.**

| # | Question | Answer recorded |
|---|---|---|
| 1 | Why did the original rule fail? | One failure type from the table below |
| 2 | What would Trayse have done at creation? | **Template-covered**: an existing template specifies the case. **Custom rule**: whether the wording check would have flagged it and a reviewer approved it (12.7). **Declined**: the question would not have been accepted, because it has no rule Trayse can apply to a named source |
| 3 | What would Trayse have resolved? | For template-covered markets: the template's output from its named sources, whether escalation would have fired, or a void with its reason code |

**Failure types and the mechanism expected to address each.**

| Failure type | Example | Trayse mechanism |
|---|---|---|
| Ambiguous term | A word in the rule has two reasonable readings | Reviewed template wording; wording check for custom rules (12.7) |
| Unanticipated event path | Match abandoned, result overturned, partial event | Template edge cases and void conditions (12.3) |
| Definitional gap | "Announced" against "confirmed"; "leaves office" | Definitions fixed in the template |
| Source conflict | Sources report different results | Primary and secondary sources with escalation on disagreement (13.3) |
| Source missing | The named source never publishes | The version's "source unavailable" rule (12.6) |
| Timing | Time zone, cut-off, which publication counts | Cut-off rules (14.5) |
| Rule changed after trading | Clarification issued with money in the market | Commitment at registration (11.3, INV-2) |
| Resolver error | A clear rule applied wrongly | Evidence and dispute window (13.4, 13.5) |
| Resolver conflict | The deciding party had a stake | Creator cannot submit (D10). Partial only: Trayse's own resolver is centralised (13.7). Recorded as suspected, never as established, since public records rarely prove it |

**Method controls.**

- **Freeze before looking.** The template set, the wording check and its thresholds are fixed and their hashes recorded before the evaluation set is opened. Development uses a separate slice of the data; results are reported only on the held-out slice. A template written after seeing a case is reported separately as "written with hindsight" and does not count towards coverage.
- **No claim of ground truth.** These markets were disputed because the right answer was contested. The evaluation measures whether a rule yields one determinate outcome from named sources, not whether that outcome is correct. Where Trayse's answer differs from Polymarket's final outcome, the difference is reported without calling either right.
- **Automated classification is checked.** A language model may do the first pass of classification. A random subset is labelled by hand, and agreement between model and human labels is reported with the results.
- **The wording check is scored on both sets.** Precision and recall come from the disputed and control sets together.

**Outputs.**

- A headline table: the share of disputed markets that were template-covered, flagged by the wording check, declined at creation, or not caught by anything.
- Wording-check precision and recall.
- The distribution of failure types, each mapped to its mechanism.
- A small number of well-known disputes walked through end to end: the original rule, what happened, why the rule broke, and what Trayse would have done.
- The dataset, classification and code published so others can rerun it.

**What it does not show.**

- Demand. It is evidence about the problem and the design, not about users or integrators. The gaps in 30.3 remain.
- Live performance. It is retrospective and cannot show how Trayse's resolver behaves under pressure.
- Broad coverage. The first templates are expected to cover crypto prices and sports, while the disputed set is likely weighted towards politics and news; that mix has not been measured. A large "declined" share is a valid finding consistent with 5.3, but it also shows how much of what Polymarket lists the protocol, as specified, would not serve. Both readings are reported.
- Results on a second run over the same data. If these results are used to choose the first template set (O6), later runs on the same markets measure hindsight. A fresh run needs disputes that occurred after the template set was frozen.

### 12.10 Admitting a question: generated questions, source compatibility and resolution tiers **[Proposed]**

Added 4 December 2026 at the founder's request. Not approved (R34).

**The question this answers.** Can the protocol resolve any market? Not in the sense of always producing the correct answer: some questions have no observable fact behind them, and for others the only available judgment can be wrong or captured. What the protocol can guarantee is narrower and checkable: **every question submitted is either admitted, with a resolution procedure committed before trading and a stated trust tier, or declined with a reason.** This section describes how. It generalises the template path (11.3) and the custom-rule path (12.7) into one admission flow.

```mermaid
flowchart TD
  A[Creator picks category and market type] --> B[Creator fills structured fields]
  B --> C[Protocol renders the question from the template pattern]
  C --> D{Compatibility check:<br/>does a registered source<br/>cover what the question needs?}
  D -- "yes, verifiable on-chain" --> T0[Tier 0]
  D -- "yes, official machine-readable source" --> T1[Tier 1]
  D -- no --> R{Can it be rewritten<br/>to an observable question?}
  R -- yes, documentary evidence --> T2[Tier 2: review]
  R -- yes, named independent judge --> T3[Tier 3: review]
  R -- no --> X[Declined, with reason]
  T0 --> E[Edge-case pass]
  T1 --> E
  T2 --> E
  T3 --> E
  E --> G[Registration: template, version,<br/>parameter commitment, tier]
```

**Principle 1: the question is generated from fields, never parsed from text.**

- The creator chooses values from controlled inputs: an asset from the list the source covers, a comparison, a level, a time. The protocol writes the question text from the template's pattern and those values. Section 15.1 already generates question text this way; this section makes it a protocol rule.
- The rendering is part of the template specification and is covered by its hash. Anyone can re-render the question from the disclosed parameters and get the same text, so the displayed question cannot say something the resolution logic does not do.
- The rendering states every term explicitly: "at or above", not "above"; the timestamp in UTC with the viewer's local time beside it (14.5).
- Typed questions checked for keywords are **not** used for tiers 0 and 1. Text matching cannot tell "Bitcoin" from a wrapped variant, "Friday close" from a timestamp, or "above" from "at or above", which is the class of ambiguity section 4.2 describes.

**Principle 2: sources declare what they can answer.**

Each data source used by a template is registered with a **capability declaration**:

| Field | Example for a price feed |
|---|---|
| Identifiers covered, and what each represents | Feed ID → base asset, quote currency |
| Fields provided | Price, confidence interval, publish time |
| Precision | The feed's exponent |
| Publishing hours and sessions | Continuous for crypto. For other feeds, Pyth's own `schedule` string (time zone, weekly hours, holidays) and named sessions, copied from the feed's metadata at declaration time (14.2) |
| Closed-market behaviour | Whether the source stops publishing, publishes stale prices, or carries the last price forward while closed, and how a carried-forward value is recognised |
| History retention | How far back a past value can be fetched |
| Latency and correction behaviour | Typical delay; whether values are revised |
| Licence | Whether settlement and republication as evidence are permitted |
| Status | Active, or deprecation scheduled from a date |

The declaration is canonically serialised and hashed like a template specification. If adopted, this adds a Source account (source identifier, version, declaration hash, status) to the Resolution program's accounts in 21.1. Any change to a declaration is a new source version, and a template version names the source versions it uses (12.6).

**Principle 3: the compatibility check.**

A template states what a question needs; the parameters make it concrete; the check confirms a registered source covers it. For the crypto price template (12.4):

| Check | Failure it prevents |
|---|---|
| The feed is on the template's allowlist and represents the asset named | Question says BTC/USD, feed is BTC/USDT or a wrapped asset |
| The question's unit matches the feed's quote currency | Strike in USD against a feed quoted in another currency |
| The strike fits the feed's precision | A level the feed cannot represent exactly |
| The expiry falls within the feed's publishing hours | Always true for crypto. Pyth equity and metal feeds follow market hours (14.2), so a weekend expiry on them is rejected at creation using the feed's `schedule`. Schedule holiday entries carry no year, so expiries beyond the published holiday list are declined |
| The template names which sessions count | For equity feeds: whether a pre-market, after-hours or overnight price settles the market, or only the regular session |
| The price used is fresh, not carried forward | Pyth Pro carries the last price forward while a market is closed (14.2). A rule of "first update at or after expiry" could then settle on a stale price with a later timestamp. Crypto is unaffected. Templates for feeds with market hours must also require a fresh price, and stay unapproved until Pyth Core's closed-market behaviour is known (U11) |
| The feed is active through the resolution deadline | Void with `FEED_DEPRECATED` |
| The source supports the market type | "Price at a time" is supported. "Touches a level at any time in a week" or "market cap" need data the source may not provide: a different template or a refusal |
| History is retained until the resolution deadline | The price at expiry can no longer be fetched |
| The licence permits settlement | Settling real-money markets on data the provider forbids for that use |

Where the check runs:

- **Protocol API, every template.** All checks above, before an approval is issued (11.3 step 2).
- **On-chain, permissionless templates.** The program checks the feed identifier against the template's allowlist and checks the timing fields. Without the allowlist, the program can confirm a feed identifier and a time but cannot confirm the feed is the asset the question names. This is what makes permissionless registration (11.3 step 3) safe.

**Principle 4: the edge-case pass and the completeness rule.**

- Before approval, failure scenarios are listed and each is mapped to an outcome, a void reason, or escalation. Examples: event abandoned, result overturned, source stops publishing, event moved earlier than the cut-off.
- For tiers 0 and 1 this happens once per template, in review (12.5). For tiers 2 and 3 it happens per market.
- Scenarios come from a per-category checklist. A language model may suggest further scenarios. A human confirms the mapping; the model decides nothing.
- **Completeness rule.** Every possible state of the world at the deadline maps to an outcome, a void, or the arbiter. Anything unmapped goes to the arbiter. If the arbiter does not rule within the maximum ruling period, the market voids (R20). Every admitted market therefore ends under rules fixed in advance. Correctness of tier 2 and 3 outcomes is not guaranteed.

**Resolution tiers.**

The tier follows from the template, is stored with it, and is shown to traders on every market as a trust grade.

| Tier | Source of truth | Resolver mode (13.2) | Registration | Example | Size cap |
|---|---|---|---|---|---|
| 0. On-chain verifiable | Data the program checks itself | On-chain verified | Permissionless | Pyth price at a timestamp | None |
| 1. Official machine-readable source | A registered source with a capability declaration | Automatic with escalation | Registrar approval | Football full-time result; a scheduled statistics release | None |
| 2. Documentary evidence | Named public documents: court records, official statements | Manual | Human review | "Does the court rule by…?" | Yes, value not set (O18) |
| 3. Named independent judge | The published declaration of a judge named at creation | Manual | Human review | An award or expert-judged outcome | Yes, value not set (O18) |
| Declined | n/a | n/a | Refused with a reason | See below | n/a |

- **No model decides an outcome.** A human reviewer decides every tier 2 and tier 3 outcome from the sources, and the resolver key posts it. A language model never proposes, drafts or recommends an outcome, and nothing a model produces is posted as the outcome. Reasons, recorded 4 December 2026 after discussion with the founder:
  - Sources are adversarial. Anyone with a stake can plant text in a source a model reads (prompt injection), and the market itself pays for the attack.
  - Models are least reliable on ambiguous cases, which are the only cases that reach tier 2 or 3.
  - A confident, cited draft anchors the reviewer, who drifts towards approving it. Review gets worse, not better.
  - Committing a model and version at creation does not hold: providers retire models within a market's life, and output can vary on the same input.
  - "The model drafted it" is no answer to a trader who disputes the outcome.
- **Permitted model uses at resolution [Proposed; Unverified].** Only uses whose output can be checked mechanically or that cannot steer the decision:
  - **Evidence gathering.** A model may locate documents in the committed sources and extract exact quotes with their locations. Code confirms each quote appears verbatim at that location before the reviewer sees it; quotes that fail are discarded. The reviewer reads verified quotes, never a verdict.
  - **Blind second opinion.** After the reviewer has recorded a decision, a model may be run separately on the same sources. If it disagrees, a second reviewer must confirm before posting. The model can add scrutiny; it cannot overrule or anchor.
  - The evidence bundle records whether either use occurred and, for the second opinion, whether it agreed.
- **Model uses at creation.** A model may suggest edge-case scenarios (principle 4), rewrites of declined questions (below), and ambiguity flags for custom rules (the wording checker in 20.1). Each suggestion is confirmed by the creator or a reviewer before any money is in the market, so an error costs little.
- **Not in the hackathon build.** None of the model uses at resolution is planned for the hackathon submission.
- **Tier 3, named judge.** The question becomes "what will this judge declare?", which is observable. The judge must not be the market's creator and must hold no position (extending D10). The judge, where the declaration will be published, and the fallback if none is published are fixed at creation. Who may act as a judge is open (O19).
- **Size caps.** In tiers 2 and 3 the cost of corrupting a resolution must exceed what corrupting it could earn, so open interest is capped. The cap is stored in the registration. The Markets program enforces it for application markets; external integrators are told the cap and are responsible for enforcing it.

**Declined, and rewritten, questions.**

Many questions that cannot be resolved as written can be rewritten as an observable question. The creation flow offers the rewrite, from a per-category checklist or a model suggestion, and the creator confirms it; if none exists, the question is declined with the reason shown.

| Class | Example | Rewrite or reason code |
|---|---|---|
| Subjective | "Will the album be good?" | Rewrite: "Metacritic score at or above 80 by a date" |
| No deadline | "Will X ever happen?" | Rewrite: add a deadline |
| Not observable | "Does the CEO privately plan to resign?" | Rewrite: "Resignation announced by a date", or `NOT_OBSERVABLE` |
| Counterfactual | "Would Y have won without the red card?" | `COUNTERFACTUAL` |
| No evidence in time | "Life on Europa by 2030?" | Rewrite to an announcement, or `NOT_OBSERVABLE` |
| Self-referential or controllable | "Will this market's price exceed 50%?"; an outcome the creator can cause | `PARTICIPANT_CONTROLLED` |
| Source too weak for the stake | A single obscure page as the only source | Require a stronger source, lower the cap, or `SOURCE_INSUFFICIENT` |
| Prohibited subject | Death, harm, minors | `PROHIBITED` (list set by O8) |

**What this claims and what it does not.**

- It claims: every admitted market has a committed resolution path and a stated tier, and every admitted market ends. No model decides any outcome.
- It does not claim that tiers 2 and 3 produce correct outcomes, or that every question can be admitted. Consistent with 5.3 and with the research report's view that a library which lists what it can resolve and declines the rest is easier to defend than a claim to resolve anything.
- Tiers 2 and 3 are a generalisation of custom-rule markets (12.7). If O7 decides against custom-rule markets, the protocol admits tiers 0 and 1 only and this section's declined list still applies.
- The evaluation in 12.9 can score the compatibility check and the edge-case pass, under its freeze rule: would the frozen checks have caught the cause of each historical dispute?

---

## 13. Independent resolution and disputes

### 13.1 Requirements **[Decided]**

- Rules are established and approved before a market becomes active.
- The creator can never submit or determine the final outcome of their own market.
- An independent resolver submits the outcome.
- The program rejects a resolution signed by the market's creator.
- The resolver's authority is limited to resolution operations. It cannot withdraw funds or arbitrarily manage markets.
- Evidence is attached to each resolution and is independently inspectable.
- The initial resolver is platform-operated, and its centralisation limits are documented.

### 13.2 Resolver modes **[Proposed]**

| Mode | How the outcome is produced | Used for |
|---|---|---|
| On-chain verified | The program itself checks a signed data update, for example a Pyth price at a timestamp. Anyone can submit the transaction. | Price templates, if the Pyth design in 14.2 is validated |
| Automatic with escalation | The resolver service reads the primary and secondary sources, applies the rule, and posts. Disagreement or missing data sends the market to a human. | Sports and other templates with machine-readable sources |
| Manual | A human reviewer applies the approved rule and records evidence. The resolver key posts. | Custom-rule markets; escalations |

### 13.3 Resolution procedure for an automatic template **[Proposed]**

1. The resolver service schedules a job at the market's earliest resolution time.
2. It reads the fields the template names from the primary source and checks that the event has a final status.
3. It waits for the template's confirmation delay, then reads again. This guards against a provider correcting a result minutes after full time.
4. It reads the secondary source and compares.
5. If both agree, it evaluates the rule, builds the evidence bundle, stores it, and submits the outcome with the evidence hash.
6. If they disagree, if a source is missing, or if the event status is one of the template's edge cases, the job is escalated. A human reviewer applies the template's edge-case rule and either posts an outcome, posts a void with a reason code, or leaves the market waiting where the template allows a grace period.
7. If nothing has been posted by the resolution deadline, anyone can expire the record, which voids it.

### 13.4 Evidence **[Decided requirement; Proposed format]**

An evidence bundle is a structured document containing:

- The registration it belongs to, the template identifier, version and specification hash.
- The market parameters in clear text.
- For each source read: the provider, the request made, the time of the read, the fields extracted, and a hash of the raw response.
- The rule evaluation: the inputs and the resulting outcome.
- For manual decisions: the reviewer's written reasoning and the documents relied on.
- The resolver software version and the signer.

The bundle is hashed. The hash is stored on-chain with the outcome. Anyone holding the bundle can verify it has not been altered.

| Market kind | Who can read the bundle |
|---|---|
| Public market in the Trayse application | Anyone, on the market page and the resolution explorer |
| Private market in the Trayse application | The creator and wallets that can see the market. Outsiders see only the hash. |
| External integrator's market | Published by default. The integrator can mark a registration as restricted, in which case it handles disclosure to its own users. |

**Constraint [Unverified].** A data provider's licence may forbid republishing its raw responses. If so, the bundle carries the extracted facts, the response hash and a citation, not the raw payload. This has to be checked against the chosen provider's terms.

### 13.5 Dispute process **[Proposed]**

1. When an outcome is posted, a dispute window opens. Its length comes from the template. Proposed range: 24 to 48 hours.
2. During the window, a disputer submits a dispute on-chain with a bond and a hash of their evidence. They upload the evidence itself through the API.
3. The first dispute moves the record to Disputed and blocks finalisation. Further disputes on the same record are attached to the same case.
4. An arbiter reviews the template's rule, the resolver's evidence and the disputer's evidence.
5. The arbiter rules on-chain. Three rulings are possible:

| Ruling | Effect on the outcome | Effect on the bond |
|---|---|---|
| Confirm | The posted outcome stands | Forfeited to the protocol |
| Correct | Replaced with another valid outcome | Returned |
| Void | The market is voided with a reason code | Returned |

6. The ruling makes the record Final. There is one round. **[Proposed]**
7. Integrating applications settle on the final record: payouts for an outcome, refunds for a void.

**Who may dispute [Proposed].** The protocol does not know who holds positions in an integrator's market, so at protocol level anyone may dispute by posting the bond. The Trayse application offers the dispute action to position holders. For a private market, only people who can see the market know enough to file one. The earlier spec said "any position holder can dispute"; that is now the application's presentation of an open, bonded protocol mechanism.

**Arbiter-initiated review [Proposed].** The arbiter can open a review of a posted outcome during the window without a bond, for example when the resolver operator discovers its own mistake. The arbiter's powers remain the three rulings above, on a record that is posted and not yet final.

**Why a bond.** Without one, anyone could freeze payouts on any market at no cost. The amount is not set.

### 13.6 Authority limits

| Key | Can | Cannot |
|---|---|---|
| Resolver | Post an outcome or void, once, on a Registered record, after its earliest resolution time, with an evidence hash | Change rules, post on a market whose declared creator is the same key, post twice, finalise early, rule on disputes, touch any vault, pause anything |
| Arbiter | Rule on a Disputed record; open a review on a posted, non-final record | Post first outcomes, change a Final record, touch any vault |
| Registrar (approval issuer) | Approve a specific registration payload | Post outcomes, rule, move funds |
| Protocol governance | Add or remove resolvers, register or deprecate templates, set configuration | Edit an existing registration or a Final result |
| Market creator | Choose the template and parameters before funding | Anything in resolution |

No protocol key has any authority over an integrating application's funds. In the Trayse application, vaults are controlled only by the Markets program's own logic.

### 13.7 Centralisation of the initial model **[Decided to disclose]**

At the start, Trayse operates the resolver, the arbiter and governance. That means:

- Trayse can post a wrong outcome. The checks are the evidence record, the dispute window, and reputational cost. The dispute is ruled on by Trayse as well, so the dispute process does not protect against a dishonest operator; it protects against an honest operator's mistakes.
- Trayse can fail to post at all. The Expired path returns funds through a void.
- A stolen resolver key can post wrong outcomes on open records. The dispute window gives time to detect it, the arbiter can correct or void, and governance can remove the key.
- Separation of roles from the creator is real and enforced on-chain. Separation from the platform is not.

Product copy, the protocol website and the hackathon submission must describe the resolver as platform-operated.

### 13.8 Path to independent resolution **[Proposed]**

| Stage | Resolver | Arbiter |
|---|---|---|
| 1. Initial | One Trayse-operated resolver key in hardware-backed signing | Trayse multisig |
| 2. Split duties | Resolver keys and arbiter keys held by different people; all rulings published with written reasons | Multisig including at least one non-Trayse signer |
| 3. Multiple signers | An outcome needs agreement from a threshold of independently operated resolvers, each fetching data separately | Independent panel |
| 4. Open network | Resolvers stake and can be penalised for outcomes overturned on dispute; on-chain verification wherever a signed data source exists | Appeals to a broader body |

Two facts constrain this path. The research report records that Switchboard, which could have served as an external custom-data oracle on Solana, wound down in September 2026, so there is no ready-made network to hand resolution to. And the report notes that building a conflict-free dispute panel is institution-building, not software.

---

## 14. Data providers and oracle infrastructure

### 14.1 Status summary

**No data provider has been selected, licensed or integrated.**

| Need | Candidate | What is established | Status |
|---|---|---|---|
| Crypto prices | Pyth Core price feeds | On-chain consumption on Solana is documented. Historical signed updates can be fetched for a timestamp. The off-chain service has required an API key since 26 August 2026. | Verified from Pyth docs, 4 Dec 2026; settlement design not yet validated in code |
| Crypto prices, alternative | Chainlink Data Streams | The research report says World settles through it. The Chainlink documentation URL tried on 4 Dec 2026 returned an error, so Solana availability and access terms were not read. | Unverified |
| Football data | API-Football | Considered as the lower-cost option. Its pricing, terms and documentation pages refused automated access on 4 Dec 2026. Plans, permitted uses and exact fields are not confirmed. | Unverified |
| Football data | Sportradar | Publishes no pricing; sales contact only. Markets "Official Sports Data" for prediction-market settlement. | Marketing claims read 4 Dec 2026; terms unknown |
| Football data | Genius Sports | Publishes no pricing; sales contact only. Describes itself as an official data partner to leagues; the pages read name the NFL and NCAA, not a football league. | Marketing claims read 4 Dec 2026; terms unknown |
| Football data | Sofascore | Suggested by the founder. Whether it has an official API or licensing programme, and what its terms say about automated access, is not established. | Unverified |

### 14.2 Crypto prices through Pyth

Facts from Pyth's documentation, read 4 December 2026:

- A Solana program consumes prices through the `pyth-solana-receiver-sdk` crate and a `PriceUpdateV2` account. Price update accounts can be created by anyone and, in the documentation's words, suit "applications that want to consume prices for a specific timestamp."
- The program is responsible for checking that the update is for the right feed and the right time. The documented helper checks that an update is no older than a maximum age relative to the current clock and that the feed identifier matches. The example does not check the confidence interval.
- A signed update for a past time can be fetched from the historical endpoint, which returns each feed's first update at or after the requested time and searches at most five minutes past it.
- Pyth's off-chain service "now requires a Pyth API Key", effective 26 August 2026. A free trial exists; paid plans cover ongoing use. Prices and limits of the plans were not found.

Design consequences **[Proposed; needs engineering validation]**:

- The template rule is written to match the endpoint's behaviour: "the first update at or after the expiry time". Section 12.4 does this.
- The documented age check compares against the current clock, so it does not prove a price at a past moment. The program must read the update's publish time directly and compare it with the market's expiry. Whether the account exposes what is needed to prove "first at or after" was not shown in the pages read and must be confirmed in the SDK source.
- If that check can be done on-chain, price markets can resolve without trusting the resolver: anyone fetches the update and submits it, and the program derives the outcome.
- Someone must hold a Pyth API key and pay for it. That is a running cost and a dependency for whoever submits the update.
- If on-chain verification proves impractical, price templates fall back to the automatic resolver mode with the Pyth update stored as evidence.

**Market hours.** Facts from Pyth's documentation and blog, read 4 December 2026:

- Crypto feeds publish continuously. The only explicit statement found is a BTC/USD example in Pyth Pro's reference data showing every day open for 24 hours.
- Precious metals follow CME futures hours: Sunday 6:00 p.m. to Friday 5:00 p.m. ET, with a daily 5:00–6:00 p.m. ET break (Pyth Pro FAQ).
- US equities have sessions (pre-market, regular, post-market, overnight) and are closed at weekends and on holidays. A Pyth blog post says that from 6 December 2026 Pyth publishes US equity prices from Sunday 8:00 p.m. to Friday 8:00 p.m. ET under a single feed ID, across all sessions. The post's two publication dates disagree.
- FX hours were not found on any page read. A search-result summary of an older version of the market-hours page gave Sunday 5:00 p.m. to Friday 5:00 p.m. ET; that is unverified.
- Hermes price-feed metadata includes a `schedule` field ("Trading schedule for the feed") and a `market_hours` object with `is_open`, `next_open` and `next_close`. The schedule string has the form `America/New_York;0930-1600,…,C,C;0101/C,1127/0930-1300,1225/C`: a time zone, seven weekly entries from Monday, then holidays. Holiday entries carry a month and day but no year.
- Pyth Pro, from 23 March 2026, carries the most recent price forward while a market is closed instead of omitting it. A carried-forward value is recognised by comparing `feedUpdateTimestamp` with `timestampUs`.
- **Not found:** what Pyth Core feeds, the ones consumed on Solana through `PriceUpdateV2`, do while a market is closed. The Core market-hours and best-practices addresses now serve Pyth Pro pages.
- The historical endpoint is documented at `pyth.dourolabs.app/hermes/v2/updates/price/{publish_time}`, needs an API key, and returns 404 when no update exists in the five minutes after the requested time. The page says nothing about closed markets.

Design consequences **[Proposed]**:

- Crypto price templates are unaffected.
- A template on a feed with market hours rejects expiries outside open hours (12.10), names the sessions that count, and requires a fresh price rather than only a publish time at or after expiry. No such template is approved until Core's closed-market behaviour is known (U11).

### 14.3 Sports data

**Requirements a football provider must meet [Proposed].**

- A licence that permits use for settling real-money markets, and states what may be republished as evidence.
- Fixture identifiers that are stable from scheduling to result.
- A full-time score distinct from extra-time and penalty scores.
- Match status values that distinguish finished, finished after extra time, finished after penalties, postponed, cancelled, abandoned, suspended, and awarded.
- Ordered goal events with scorer and type, for goalscorer templates.
- Statistics such as cards and corners, for those templates only.
- Stated latency and correction behaviour after full time.

**Selection is open.** A second, independent source is needed for cross-checking. Sofascore can serve as a source a human reviewer looks at during an escalation only if doing so is consistent with its terms, which is unverified.

### 14.4 How data becomes an outcome

| Situation | Handling |
|---|---|
| Normal case | Primary read, confirmation delay, second read, secondary cross-check, automatic outcome |
| Sources disagree | Escalate to a human reviewer. The reviewer applies the template's rule using official competition sources and records reasoning as evidence. |
| Secondary source missing | Escalate. The template states whether a single source plus human confirmation is enough. |
| Primary provider unavailable | Retry until the template's deadline minus a safety margin, then escalate. If no reliable data exists by the deadline, void with reason SOURCE_UNAVAILABLE. |
| Event postponed | Apply the template's postponement rule. Typically the market stands if the event starts within a stated period; otherwise void. |
| Event abandoned or interrupted | Apply the template's rule. Markets already decided at the moment of abandonment, such as a half-time result, can settle if the template says so. |
| Event cancelled | Void. |
| Result changed after the fact | The template states which result counts. The proposed default is the first official result. |
| Fixture misidentified at creation | Void with reason FIXTURE_MISIDENTIFIED. |

### 14.5 Time zones and cut-offs **[Proposed]**

- Every timestamp on-chain and in the API is UTC, in seconds.
- A template names its reference time zone for any calendar date in its rule. "On 14 March" is meaningless without one.
- The trading cut-off is a fixed timestamp stored at registration. For sports it is the scheduled kickoff known at registration.
- If an event is rescheduled, the stored cut-off does not move, because rules cannot change after funding. Templates must therefore say what happens to a market whose event moves: an earlier kickoff than the cut-off is a void condition, because trading would otherwise continue during play.
- The interface shows times in the viewer's local zone and states the reference zone beside the rule.

### 14.6 Provider changes

Replacing a provider is a new template version (12.6). Markets already registered keep their version. This is the cost of immutable rules, and it is why each template carries a "source unavailable" rule.


---

## 15. Market creation and management

### 15.1 What a creator specifies

| Setting | Source | Editable after funding |
|---|---|---|
| Category and market type | Chosen from the template library | No |
| Template and version | Follows from market type; latest active version | No |
| Parameters (fixture, asset, strike, date) | Creator selects; derived values filled from the data source | No |
| Question text and outcome labels | Generated from the template and parameters; written by hand only for custom-rule markets | No |
| Visibility: public or private | Creator | No **[Proposed]** |
| Channel (private only) | Creator picks one of their channels, or none | No **[Proposed]** |
| Liquidity funding | Creator enters a USDC amount | No **[Proposed]** |
| Title image, description shown to members | Creator | Yes; presentation only, not part of the rules |
| Invitation link (private only) | Generated by the backend | Rotate, revoke, disable at any time |
| Approved wallets (private only) | Creator | Approve and remove at any time |

### 15.2 Creation paths

| Path | Review | When it opens |
|---|---|---|
| Template market, parameters valid | None. The template was approved in advance and the parameters are checked automatically. | As soon as the creator funds it |
| Template market, parameters fail validation | Not accepted. The creator corrects them. | n/a |
| Custom-rule market **[Proposed]** | Automated wording check, then a human reviewer | After approval, when the creator funds it |

The requirement that rules are approved before a market is active (P2) is met in both paths: by template approval plus parameter validation, or by human review.

### 15.3 Managing a live market

A creator can:

- See price, volume, trader count, open interest, their own position, and fee earnings.
- For private markets: review access requests, approve or reject wallets, remove wallets, rotate or revoke the link.
- See the resolution status, the posted outcome and evidence, and any dispute.
- After the market is final: withdraw leftover liquidity and earnings.

A creator cannot:

- Edit the question, rules, outcomes, timing, template, visibility or channel.
- Add or withdraw liquidity while the market is live. **[Proposed]**
- Close the market early, extend it, or pause it.
- Submit, influence or veto the outcome.
- Take anything from the vault beyond their own entitlement.

### 15.4 Cancelling **[Proposed]**

A creator can cancel a market only while no shares are outstanding. Funding is returned and the protocol registration is marked Cancelled. Once anyone holds a position, the market runs to resolution or void.

---

## 16. Trading and AMM mechanics

### 16.1 Decided and undecided

| Topic | Status |
|---|---|
| Trayse builds its own AMM in its own Anchor program | **Decided** |
| The sponsor's pm-AMM is not used, because it cannot restrict who trades | **Decided** |
| The AMM formula | **Proposed**: LMSR. Not confirmed. |
| Collateral asset | **Proposed**: USDC |
| Number of outcomes | **Proposed**: two to eight |
| Trading fee and its split | **Not set** |
| Who funds liquidity | **Proposed**: the creator |
| Liquidity incentives beyond fees | **Not set** |
| Void refund method | **Proposed**: capped cost-basis refund (16.9) |
| Position representation | **Proposed**: non-transferable records |
| Rounding | **Proposed**: always in the vault's favour |

### 16.2 Market state machine

The lifecycle named in planning is `Draft → In review → Open → Closed → Outcome posted → Resolved`, with `Voided` as an alternative ending. It is validated here against the architecture. Two refinements are **[Proposed]**: Draft and In review exist only in the backend, and several later states are derived from the clock and the protocol record instead of being written by a transaction.

```mermaid
stateDiagram-v2
  [*] --> Draft: creator starts
  Draft --> InReview: submitted (custom rules, or awaiting funding)
  Draft --> [*]: discarded
  InReview --> Draft: returned for changes
  InReview --> Open: approved, registered, funded
  Open --> Cancelled: creator cancels, no shares outstanding
  Open --> Closed: trading cut-off passes
  Closed --> OutcomePosted: resolver posts outcome or void
  Closed --> Voided: resolve deadline passes, no outcome
  OutcomePosted --> Resolved: final with an outcome
  OutcomePosted --> Voided: final as void
  Resolved --> [*]
  Voided --> [*]
  Cancelled --> [*]
```

| State | Where it is recorded | Entered when | Permitted operations |
|---|---|---|---|
| Draft | Backend | The creator starts a market | Edit anything; discard |
| In review | Backend | The creator submits. For template markets this is momentary: validation passes and the market waits only for funding. For custom-rule markets it lasts until a reviewer decides. | Reviewer approves or returns. Creator can withdraw the submission. |
| Open | On-chain | The registration exists and the creator has funded the vault | Buy (subject to access), sell, approve and remove members, cancel if no shares outstanding |
| Closed | Derived: clock is past the trading cut-off and no outcome is posted | Automatically, with no transaction | No buying, no selling. Access management still allowed but has no effect on trading. |
| Outcome posted | Derived from the protocol record (OutcomePosted or Disputed) | The resolver posts | Dispute. No payouts. |
| Resolved | Protocol record Final with an outcome; settled on-chain in the Markets program | The dispute window ends without dispute, or the arbiter rules | Redeem winning shares. Creator withdraws leftover liquidity and earnings. |
| Voided | Protocol record Final as void, or Expired | The resolver or arbiter voids, or the deadline passes | Claim refunds. Creator withdraws what remains. |
| Cancelled | On-chain | Creator cancels with no shares outstanding | Creator withdraws funding |

**Note on the "approved but unfunded" moment.** Approval and funding are separate creator actions, so a market can be approved and not yet open. This document treats that as the end of In review. Giving it its own name ("Approved") is a presentation decision left open.

**Disputed** is a condition inside Outcome posted, not a separate market state.

### 16.3 Funding and liquidity **[Proposed]**

- The creator funds the market's vault in USDC when opening it. Until then nobody can trade.
- With LMSR, a funding amount `F` on a market with `N` outcomes sets the liquidity parameter `b = F / ln(N)`. `F` is exactly the creator's worst-case loss.
- Liquidity is fixed for the life of the market. Under LMSR, changing `b` mid-market moves prices, so top-ups are not price-neutral.
- A minimum funding amount applies. It is not set.
- After the market is final, whatever the vault holds beyond what traders are owed returns to the creator.

Alternatives discussed and not adopted: members adding liquidity; Trayse or a sponsor funding liquidity for selected creators. The research report suggests a "sponsored liquidity" quote, where the cost of a given depth is priced in advance, as a natural companion.

### 16.4 The recommended formula: LMSR

**Recommendation, not a decision.** The logarithmic market scoring rule prices any number of outcomes from one cost function.

Let `q_i` be the shares outstanding for outcome `i`, and `b` the liquidity parameter.

```
Cost function:   C(q) = b · ln( Σ_j exp(q_j / b) )
Price:           p_i  = exp(q_i / b) / Σ_j exp(q_j / b)
Buy Δ shares:    cost     = C(q + Δ·e_i) − C(q)
Sell Δ shares:   proceeds = C(q) − C(q − Δ·e_i)
```

With `S = Σ_j exp(q_j / b)` and `S_i = exp(q_i / b)`, the shares received for spending an amount `A` on outcome `i` have a closed form, so no search is needed on-chain:

```
Δ = b · ln( ( S · (exp(A / b) − 1) + S_i ) / S_i )
proceeds for selling Δ = b · ln( S / ( S − S_i + S_i · exp(−Δ / b) ) )
```

Prices always sum to 1 and each lies strictly between 0 and 1.

**Worked numbers.** Binary market, `b = 100` USDC, so the creator funds `100 · ln 2 ≈ 69.31` USDC. Starting at 50%, buying only "Yes":

| Target price of Yes | Shares bought | USDC paid | Average price paid |
|---|---|---|---|
| 55% | 20.07 | 10.54 | 0.525 |
| 60% | 40.55 | 22.31 | 0.550 |
| 75% | 109.86 | 69.31 | 0.631 |
| 90% | 219.72 | 160.94 | 0.732 |
| 99% | 459.51 | 391.20 | 0.851 |

Near 50%, each USDC spent moves the price by about `0.5 / b`. With `b = 100`, a 10 USDC trade moves the price about five points. A creator who wants prices to move half as much must fund twice as much.

**Advantages.**

- One formula for two or many outcomes.
- The creator's maximum loss is known before the market opens: `b · ln(N)`.
- Solvency is a property of the formula: `C(q)` is never less than the largest `q_i`, so the vault can always pay the winning side (16.8).
- Path-independent: the cost of reaching a state does not depend on the order of trades.

**Limitations.**

- The creator almost always loses part of the funding. The loss is largest when the market ends far from its starting prices, which is exactly when it was informative. Fee income may or may not cover it. The research report states the general point: any AMM imposes a measurable loss on whoever funds it.
- Liquidity does not grow with interest. A market that attracts a lot of volume stays as thin as it was funded.
- It needs exponentials and logarithms in fixed-point arithmetic on-chain, with attention to overflow, precision and compute cost.
- A trade that pushes a price very close to 0 or 1 involves very large exponents. The program should refuse trades beyond a price bound. The bound is not set.

**Alternatives.**

| Alternative | For | Against |
|---|---|---|
| Constant-product pool of outcome tokens (as used by Gnosis and early Polymarket) | Integer arithmetic only; widely understood | Awkward beyond two outcomes; the funder's loss is less cleanly bounded in advance |
| The pm-AMM formula, implemented in Trayse's own program (the design is published; the sponsor's deployment is what cannot be gated) | Designed for prediction markets; liquidity concentrates as expiry approaches | More complex mathematics; the research report quotes an expected loss of about half of initial value for its dynamic pool |
| Liquidity-sensitive LMSR | Depth grows with volume | Prices no longer sum to exactly 1; harder to explain and audit |
| Parimutuel pool | No liquidity funding and no funder loss at all | No price to sell at before close; odds are unknown when a trader commits |
| Order book | No AMM loss | Needs many active traders; unsuitable for small communities. This is why an AMM was chosen. |

### 16.5 Buying

1. The trader chooses an outcome and a USDC amount `A`.
2. The interface computes the fee, the shares received, the average price and the price after the trade, using the same formula as the program.
3. The trader signs. The transaction carries a **minimum shares** value. If the program computes fewer shares than that because the price moved, the trade fails and nothing is transferred.
4. The program checks, in order: the market is open; the clock is before the trading cut-off; new purchases are not paused; the access policy is satisfied (section 21.5); the amount is above the minimum trade size.
5. It takes `A` from the trader's token account into the vault, credits the fee portion to the market's fee balance, updates `q`, updates the trader's position and cost basis, and asserts the solvency condition.

### 16.6 Selling

1. The trader chooses an outcome they hold and a number of shares.
2. The interface shows gross proceeds, the fee, and net proceeds.
3. The trader signs with a **minimum proceeds** value.
4. The program checks: the market is open; the clock is before the cut-off; the trader holds the shares. **It performs no access check and ignores the pause flag**, so removed members and everyone else can always exit while the market is trading.
5. It reduces `q`, pays net proceeds from the vault, credits the fee, reduces the position's cost basis in proportion to the shares sold, and asserts solvency.

### 16.7 Fees **[Not set; structure Proposed]**

- A percentage fee on the USDC side of each trade.
- The fee is held in the market until the market is final. On Resolved it is split between the creator and Trayse. On Voided it joins the refund pool (16.9).
- The rate and the split are undecided. The only reference point from research is the pm-AMM's 2%, shared equally between its protocol and the market creator.
- Whether the protocol charges its own resolution fee, separate from the application's trading fee, is covered in section 28.

### 16.8 Solvency **[Proposed design; the guarantee itself is a Decided invariant]**

The vault must always be able to pay the largest possible payout. The largest possible payout is `max_i q_i`: every share of the winning outcome pays 1 USDC, and the program does not know in advance which outcome wins.

- The vault's trading reserve `R` starts at the creator's funding `b · ln(N) = C(0)`.
- Every buy adds its cost; every sell removes its proceeds. So `R = C(q)` up to rounding.
- For every `i`, `C(q) = b · ln(Σ exp(q_j / b)) ≥ b · ln(exp(q_i / b)) = q_i`. So `R ≥ max_i q_i`.
- Rounding is always against the trader: costs round up, proceeds round down. So `R ≥ C(q)` in practice.
- The program does not rely on the mathematics library being exact. After every trade it asserts `R ≥ max_i q_i` directly and fails the transaction otherwise.

Fees are accounted separately from `R` and are never counted toward solvency.

### 16.9 Settlement, payouts, voids and refunds

**Resolved with winning outcome `w`.**

- Each share of `w` redeems for exactly 1 USDC. Shares of other outcomes are worth nothing.
- Traders redeem whenever they choose; there is no deadline. **[Proposed]**
- The creator's leftover is `R − q_w`, which is never negative.
- Fees are released to the creator and Trayse according to the split.

**Voided [Proposed method].** The method has to satisfy two things: the vault must be able to pay it, and it must not reward someone who trades just before a void they can see coming.

| Method | Solvent? | Weakness |
|---|---|---|
| Refund each trader's net payment | Not always | A trader who sold at a profit has taken money out. Refunding the remaining holders in full can exceed the vault. |
| Pay every share an equal value `1/N` | Yes | Anyone can buy an outcome priced below `1/N` when a void looks likely and profit from the refund. |
| Pay every share its last price | Yes | Buying pushes the price up; the buyer is then refunded at the final price on shares bought more cheaply. Profitable when a void is predictable. |
| **Refund cost basis, capped pro rata** (recommended) | Yes, by construction | Needs per-position cost-basis tracking. In rare cases holders receive slightly less than they paid. |

Recommended rule:

```
pool    = R + accrued fees
factor  = min(1, pool / total cost basis of all open positions)
refund  = floor(position cost basis × factor)
creator = pool − Σ refunds
```

Each position's cost basis is what its holder paid, fees included, for the shares they still hold, using average cost. Nobody is refunded more than they paid, so trading just before a void gains nothing.

**Why the cap is needed.** A numerical check with `b = 100` shows the uncapped version can fail. Two rounds in which an early buyer is followed by a larger buyer on the same side and then sells at a profit, once on each outcome, leave open positions with a combined cost basis of 495.81 USDC against a vault of 469.31. The profit-takers removed more than the creator's 69.31 of funding. The cap spreads that shortfall across remaining holders; without profit-taking of that size, the factor is 1 and the creator recovers their full funding.

**Expired.** Treated exactly as Voided.

### 16.10 Positions **[Proposed]**

Positions are records inside the Markets program, one per market and wallet, holding share counts per outcome and cost basis. They are not tokens.

- A transferable token could be sent to an unapproved wallet, which would bypass the access model.
- Cost-basis refunds need per-holder accounting that a fungible token does not carry.

The cost is composability: positions cannot be traded or used elsewhere. For public markets, tokenised positions are possible later without changing the private model.

### 16.11 Units and rounding **[Proposed]**

- USDC amounts are integers in the token's smallest unit (six decimal places).
- Shares use the same six-decimal scale, so one whole share pays one whole USDC.
- Costs and fees round up. Proceeds, payouts and refunds round down.
- Rounding dust stays in the vault and goes to the creator at the end.
- A minimum trade size prevents trades whose fee rounds to zero.

### 16.12 Price manipulation and ordering

- **Slippage limits** on every trade bound what a trader can lose to a price change between quoting and execution.
- **Sandwiching.** A party who can order transactions around a trader's can buy before and sell after. LMSR is path-independent, so the attacker's profit comes only from the victim's slippage allowance. Tight default limits reduce it. Private markets limit who can do it to approved wallets.
- **Last-moment trading.** Trading stops at a fixed cut-off. For sports the cut-off is kickoff, so no one trades on events in play.
- **Price as a signal.** Thin markets are cheap to move. The interface should show liquidity so a displayed probability is not over-read.


---

## 17. User journeys and flow diagrams

Every flow below follows the architecture in sections 20 to 24. Instruction names, API operations and screen names are **[Proposed]**. The behaviour they implement is Decided wherever sections 8 to 16 mark it so.

Conventions used in every flow:

- **Wallet** means a prompt in the user's Solana wallet. A *message signature* costs nothing and proves ownership. A *transaction signature* changes on-chain state and costs a network fee.
- **Program** instructions are named `program.instruction`: `markets.*` for the Markets program, `resolution.*` for the Resolution program.
- **Backend** means the application API unless "protocol API" is stated.

### Flow 1. A new user discovers Trayse, connects a wallet, and becomes a trader

| | |
|---|---|
| Starting state | No account. Has a Solana wallet installed. |
| Entry point | `trayse.tech`, then "Launch a Market" or "Open app"; or a shared public market link |
| Screens | Protocol home, application landing, wallet connection, market discovery |

1. The visitor reads the protocol site and follows the link into the application.
2. The application shows public markets without sign-in. Trading controls show "Connect wallet".
3. The visitor chooses a wallet. **Wallet:** approve connection (no signature).
4. The application requests a sign-in challenge. **Backend:** creates a single-use nonce bound to the wallet address, the application's domain and an expiry.
5. **Wallet:** message signature over the challenge.
6. **Backend:** verifies the signature, the domain and the nonce; creates the user record if the wallet is new, with the trader role; starts a session.
7. **On-chain:** nothing. No account is created on-chain at sign-up.
8. **State change:** a user row keyed by wallet address; a session.
9. **Success:** the visitor is a trader and lands on discovery with their empty portfolio available.

**Failure and edge cases.** Signature rejected: stay signed out, no error state persists. Nonce expired or reused: issue a new challenge. Wrong domain in the signed message: reject; this is the defence against a phishing site replaying a signature. Wallet has no SOL or USDC: sign-in still works; the trade screen explains what is needed.

### Flow 2. A trader discovers and participates in a public market

| | |
|---|---|
| Starting state | Signed-in trader with USDC and a little SOL |
| Entry point | Market discovery, search, a creator's profile, or a shared public URL |
| Screens | Discovery, market details, trade panel, portfolio |

1. The trader browses or searches. **Backend:** returns public markets only, from the indexer's read model.
2. They open a market. The page shows the question, outcomes and prices, the full resolution rules with the template name and version, the trading cut-off, liquidity, the creator's profile and position, and recent activity.
3. They enter an amount and choose an outcome. The interface quotes shares, fee, average price and resulting price.
4. **Wallet:** transaction signature for `markets.buy` with the amount and a minimum-shares limit.
5. **Program checks:** market open; before cut-off; purchases not paused; visibility is public, so the access check passes for any wallet; amount at least the minimum.
6. **State change:** USDC moves from the trader to the vault; the market's share counts and reserve update; the trader's position record is created or updated.
7. **Indexer:** records the trade, the new price point, and the position; the portfolio updates.
8. **Success:** the position appears on the market page and in the portfolio.

**Failure and edge cases.** Price moved past the limit: the transaction fails, nothing moves, the interface re-quotes. Cut-off passed between quote and submission: fails with "trading closed". Insufficient USDC or SOL: the wallet or program rejects; the interface explains which. No associated token account for USDC: the transaction creates it.

### Flow 3. A user receives a private market invitation and requests access

| | |
|---|---|
| Starting state | Has an invitation link. May or may not have an account. |
| Entry point | The link, opened in a browser |
| Screens | Invitation preview, wallet connection, request confirmation |

```mermaid
sequenceDiagram
  actor U as Invitee
  participant A as Application
  participant B as Backend
  actor C as Creator
  participant M as Markets program
  U->>A: Open invitation link
  A->>B: Resolve link token
  B-->>A: Preview (creator, title) or "link not valid"
  U->>A: Connect wallet, sign in (message signature)
  U->>A: Request access
  A->>B: Create access request (wallet, market or channel)
  B-->>C: Notification: new request
  C->>A: Review request, approve
  A->>C: Wallet prompt
  C->>M: approve_trader or approve_member (transaction)
  M-->>B: Event indexed
  B-->>U: Notification: approved
```

1. The invitee opens the link. **Backend:** hashes the token and looks it up. A valid, active token returns the preview. A rotated, revoked or unknown token returns "This invitation is no longer valid" and reveals nothing about the market.
2. The preview shows the creator's profile and the market or channel title. If the creator chose to hide the question until approval, it is not shown.
3. The invitee connects a wallet and signs in (Flow 1, steps 3 to 6).
4. They select "Request access" and may add a short note to the creator.
5. **Backend:** creates an access request in state pending for that wallet and target. Duplicate pending requests are merged. **On-chain:** nothing; requests are never written to the chain.
6. **Backend:** notifies the creator.
7. **Success:** the invitee sees "Request sent. You will be notified when the creator decides."

**Failure and edge cases.** Already approved: go straight to the market. Previously removed by the creator: the request is still created, and the creator sees the removal history. Creator has disabled requests: "Requests are closed". Rate limit on requests per wallet and per link, to stop flooding.

### Flow 4. A creator reviews and approves a private-market access request

| | |
|---|---|
| Starting state | Creator with at least one pending request |
| Entry point | Notification, or the access-requests screen in the creator dashboard |
| Screens | Access requests, requester detail |

1. The creator opens the request queue. Each entry shows the wallet address, the note, when it was requested, which link was used, and any history with this creator.
2. The creator chooses approve or reject. They can select several requests at once.
3. **Reject:** **Backend** marks the request rejected and notifies the requester. Nothing on-chain.
4. **Approve:** **Wallet:** transaction signature for `markets.approve_trader` (a single market) or `markets.approve_member` (a channel). Several approvals can be batched into one transaction up to the transaction size limit.
5. **Program checks:** the signer is the market's creator or the channel's owner; the target exists.
6. **State change:** an approval record for that market or channel and wallet, with status approved. The creator pays the small account rent.
7. **Indexer:** sees the event. **Backend:** marks the request approved only after the on-chain event is confirmed, then notifies the requester.
8. **Success:** the wallet can trade.

**Failure and edge cases.** The creator approves in the interface but the transaction fails: the request stays pending. The backend never treats a request as approved without the on-chain record, because the program, not the backend, decides who can trade. Approving a wallet that was removed earlier: the same record is set back to approved.

### Flow 5. An approved member discovers and participates in a private market

| | |
|---|---|
| Starting state | Signed-in trader whose wallet has an approval record |
| Entry point | "My private markets" on the dashboard, a channel page, or a notification |
| Screens | Dashboard, channel page, market details, trade panel |

1. **Backend:** returns private markets where the indexer shows an approval for this wallet, by market or by channel, plus markets where the wallet holds a position.
2. The member opens the market. **Backend:** serves the question text and rules after checking the session wallet against the indexed approval. The page shows the same information as a public market, plus the member list.
3. The member verifies, if they wish, that the question and parameters match the on-chain commitment. The interface offers a "Verify rules" check that re-computes the hash.
4. They trade as in Flow 2. **Wallet:** `markets.buy`.
5. **Program checks:** as Flow 2, except the access check: the transaction includes the wallet's approval record, and the program verifies that the record belongs to this market or to this market's channel, belongs to the signer, and has status approved.
6. **Success:** the position is recorded.

**Failure and edge cases.** Membership removed between page load and trade: the program rejects the purchase; the interface explains that buying is no longer available and that selling still is. The backend's view is stale and hides a market the member can trade: they can still reach it through the channel page, since the program is the authority.

### Flow 6. A creator creates and manages a private channel

| | |
|---|---|
| Starting state | Approved creator |
| Entry point | Creator dashboard, "New channel" |
| Screens | Channel creation, channel management, member management, link management |

1. The creator enters a name, description and image. These are stored in the backend only.
2. **Wallet:** transaction signature for `markets.create_channel`.
3. **Program checks:** the signer has active creator status.
4. **State change:** a channel record owned by the creator. **Backend:** stores the profile and generates an invitation link token, storing only its hash.
5. The creator copies the link and shares it wherever their community is.
6. Requests arrive and are handled as in Flow 4.
7. Ongoing management: view members and their join dates, remove members (Flow 18), rotate or revoke the link (Flow 19), disable requests, open markets in the channel (Flow 8).
8. **Success:** every market the creator assigns to the channel is tradable by all approved members with no further approvals.

**Failure and edge cases.** Creator status revoked: existing channels and their markets keep working; new markets and channels are blocked. A creator may run several channels; membership is per channel.

### Flow 7. A creator creates a public market

| | |
|---|---|
| Starting state | Approved creator with USDC for funding |
| Entry point | "Launch a Market" on the protocol site, or "New market" in the creator dashboard |
| Screens | Template selection, market configuration, visibility, funding, confirmation |

1. The creator picks a category and market type (Flow 9 covers this step in detail).
2. They fill in the parameters. The interface shows the generated question and the full rules.
3. Under visibility they choose **Public**. The interface states that anyone can see and trade it and that this cannot be changed later.
4. They enter the funding amount. The interface shows the resulting depth: how far a typical trade moves the price, and the maximum they can lose.
5. They submit. **Protocol API:** validates the parameters and issues the registration approval. **Backend:** stores the market as a draft with its content.
6. **Wallet:** one transaction signature covering `markets.create_market`, which registers the resolution record in the Resolution program, and `markets.fund_market`.
7. **Program checks:** active creator status; the registration approval is valid for exactly this template, version, parameters and creator; funding is at least the minimum.
8. **State change:** resolution record (Registered); market record with visibility public; vault holding the funding. The market is Open.
9. **Indexer and backend:** the market appears in discovery and on the creator's profile. Followers are notified.
10. **Success:** a public URL the creator can share anywhere.

**Failure and edge cases.** Parameters invalid, for example a fixture that has already kicked off: rejected at step 5 with the reason. The approval expires before the creator signs: request a new one. The transaction fails: no market exists; the draft remains.

### Flow 8. A creator creates a private market

Identical to Flow 7 except:

- Step 3: the creator chooses **Private**, then either assigns the market to one of their channels or leaves it standalone.
- **Backend:** stores the question text and parameters privately and generates the salt for the on-chain commitment. For a standalone market it also generates an invitation link.
- **State change:** the market record has visibility private and, if chosen, the channel reference. The on-chain records contain no question text.
- Step 9: the market is not listed in discovery. If it belongs to a channel, approved members are notified and can trade at once. If standalone, nobody but the creator can trade until wallets are approved (Flow 4).
- The creator can also approve a guest wallet for a channel market without adding them to the channel.

**Failure and edge cases.** The channel belongs to another creator: rejected by the program. Standalone market with no approved wallets at cut-off: it closes with no trades; the creator recovers the full funding at settlement.

### Flow 9. A creator selects a template, configures the market, and submits it for approval

| | |
|---|---|
| Starting state | Approved creator |
| Entry point | "New market" |
| Screens | Template selection, template details, market configuration, review status |

1. **Template selection.** The creator sees categories, then market types within a category. Each type shows a one-line description and whether it resolves automatically. **Protocol API:** lists active templates.
2. **Template details.** The creator opens a type and reads the full rule: settlement rule, sources, timing, edge cases, void conditions, dispute window. This is the same text traders will see.
3. **Configuration.** The creator fills in parameters. For a football template they pick a competition and an upcoming fixture from a list supplied by the data provider; team names and kickoff time are filled in. For a price template they pick an asset, a level and an expiry.
4. The interface renders the final question and outcome labels and highlights anything derived, such as "Trading closes at kickoff: 14 March, 20:00 UTC".
5. **Submission.** **Protocol API:** validates the parameters against the template schema and the data source.
   - **Template market:** validation is the approval. The registration approval is issued immediately. The market moves to funding.
   - **Custom-rule market [Proposed]:** the creator writes question, outcomes, rule, evidence source and timing. The automated wording check runs at once and lists problems to fix. The creator submits; the market enters In review; a reviewer approves or returns it with comments. Approval issues the registration approval.
6. **State change so far:** backend only. Nothing is on-chain until the creator funds the market (Flows 7 and 8, step 6).
7. **Success:** an approved market awaiting funding.

**Failure and edge cases.** No suitable template exists: the interface offers the custom path, if supported, or a "request a template" form. The template is deprecated between selection and submission: the creator is moved to its replacement and shown what changed. A reviewer rejects a custom market: the creator sees the reasons and can revise.

### Flow 10. A market becomes active and accepts trades

| | |
|---|---|
| Starting state | Approved market, not yet funded |
| Trigger | The creator signs the creation and funding transaction |

1. **Program:** `markets.create_market` calls `resolution.register_resolution`. The Resolution program verifies the approval, checks the template version is Active, and writes the resolution record.
2. **Program:** the Markets program writes the market record, storing the address of the resolution record, the trading cut-off and the outcome count copied from it.
3. **Program:** `markets.fund_market` moves the funding into the vault and sets the liquidity parameter and the reserve.
4. **State change:** the market is Open. Its rules are now immutable.
5. **Indexer:** emits the market to the read model. **Backend:** attaches the stored content; lists it (public) or notifies members (private).
6. From this point `markets.buy` and `markets.sell` succeed subject to their checks.

**Failure and edge cases.** Any step failing reverts the whole transaction, so there is never a funded market without a registration or a registration pointing at an unfunded application market that could trade.

### Flow 11. A trader purchases, sells, and tracks positions

| | |
|---|---|
| Starting state | Trader with access to an open market |
| Screens | Market details, trade panel, portfolio, activity |

1. **Buy:** as Flow 2 or Flow 5.
2. **Track:** the portfolio shows, per market: shares per outcome, average cost, current value at the current price, unrealised and realised profit, and the market's state. Values come from the indexer and are recomputed from on-chain records when the page loads.
3. **Sell:** the trader opens the position, enters shares to sell, sees gross proceeds, fee and net. **Wallet:** `markets.sell` with a minimum-proceeds limit.
4. **Program checks:** market open; before cut-off; the trader holds at least that many shares. No access check. Not affected by the pause flag.
5. **State change:** shares and reserve decrease; USDC moves from the vault to the trader; cost basis reduces proportionally.
6. **Activity:** every buy, sell, redemption and refund is listed with its transaction signature and a link to a block explorer.

**Failure and edge cases.** Selling more than held: rejected. Price moved past the limit: rejected, re-quote. After the cut-off: selling is unavailable; the position waits for resolution.

### Flow 12. A market closes and enters the resolution process

| | |
|---|---|
| Starting state | Open market |
| Trigger | The clock passes the trading cut-off |

1. No transaction is needed. From the cut-off, `markets.buy` and `markets.sell` fail.
2. **Interface:** the market shows "Closed. Awaiting result" with the template's expected resolution time.
3. **Backend:** notifies position holders that trading has closed.
4. **Resolver service:** already holds a scheduled job for the earliest resolution time, created when the registration was indexed.
5. **State:** Closed (derived).

**Failure and edge cases.** The event is postponed: the market stays Closed while the template's grace period runs, and the page says so. The resolver posts nothing by the deadline: Flow 17, expiry path.

### Flow 13. An independent resolver determines and submits the outcome

| | |
|---|---|
| Actor | Resolver service, and a human reviewer on escalation |
| Starting state | Resolution record Registered; earliest resolution time reached |

```mermaid
sequenceDiagram
  participant W as Resolver worker
  participant P as Primary source
  participant S as Secondary source
  participant H as Human reviewer
  participant K as Signing service
  participant R as Resolution program
  W->>P: Read result fields
  W->>W: Wait confirmation delay
  W->>P: Read again
  W->>S: Read for cross-check
  alt sources agree
    W->>W: Apply template rule, build evidence bundle
  else disagree, missing, or edge case
    W->>H: Escalate with data collected
    H->>W: Decision under template rule, with reasoning
  end
  W->>W: Store bundle, compute hash
  W->>K: Request signature for post_outcome
  K->>R: post_outcome(template, version, outcome or void, evidence hash)
  R-->>W: Event: outcome posted, dispute window open
```

1. The worker loads the registration and the parameters. For a private market it obtains the parameters from the application backend over an authenticated internal channel.
2. It runs the module pinned by the template version through the procedure in 13.3.
3. It stores the evidence bundle and computes its hash.
4. It asks the signing service to sign `resolution.post_outcome`. The signing service only signs that one instruction type.
5. **Program checks:** the eight conditions in 11.4, including that the signer is not the market's creator and that the template version matches.
6. **State change:** the record holds the outcome or void, the evidence hash, the resolver's key and the time. State becomes OutcomePosted. The dispute deadline is set from the template.
7. **Backend:** notifies position holders with the outcome and the dispute deadline.

**Failure and edge cases.** A second submission for the same record: rejected. A submission naming a different template version: rejected. A submission before the earliest resolution time: rejected. The resolver key has been removed from the resolver set: rejected. The transaction fails for network reasons: the worker retries; the first one to land wins and later ones are rejected as duplicates.

### Flow 14. Traders inspect the outcome, evidence, and resolution history

| | |
|---|---|
| Starting state | Outcome posted or final |
| Entry point | Market page "Resolution" tab; or the resolution explorer on `trayse.tech` |

1. The resolution view shows: the declared outcome; the template name and version with a link to the full specification; the parameters; each source consulted with the values read and the time; the rule evaluation; for manual decisions, the reviewer's reasoning; the resolver key; the transaction; the dispute deadline or final time; any disputes and rulings.
2. "Verify" re-computes the evidence bundle's hash in the browser and compares it with the on-chain value. A second check re-computes the parameter commitment.
3. **Public market:** all of this is visible to anyone, in the application and in the explorer.
4. **Private market:** the application shows it to people who can see the market. The explorer shows the record without content: template type, times, outcome index, hashes.
5. **Success:** a trader can see why the outcome was declared and confirm the record was not altered.

**Failure and edge cases.** Evidence storage is unavailable: the on-chain record and hash still show; the interface says the bundle cannot be loaded and does not present the outcome as verified. Hash mismatch: shown prominently as a failure; this should never happen and is an incident.

### Flow 15. A trader receives a payout after resolution

| | |
|---|---|
| Starting state | Market Resolved; trader holds shares of the winning outcome |
| Entry point | Notification, portfolio "Redeemable", or the market page |

1. The dispute window ends with no dispute, or the arbiter rules. Anyone, typically a Trayse automation, calls `resolution.finalize`. The record is Final.
2. **Backend:** notifies holders that winnings are available.
3. The trader selects "Redeem". **Wallet:** transaction signature for `markets.redeem`.
4. **Program checks:** the market's resolution record is Final with an outcome; the position belongs to the signer; it has not been redeemed. If the market has not yet been settled, the instruction settles it first by reading the resolution record.
5. **State change:** the trader receives 1 USDC per winning share; the position is marked redeemed.
6. **Creator:** separately calls `markets.withdraw_liquidity` and `markets.claim_fees` for leftover funding and earnings.
7. **Success:** USDC in the trader's wallet; the portfolio shows the realised result.

**Failure and edge cases.** Redeem attempted before Final: rejected. Redeem twice: rejected. The trader holds only losing shares: nothing to redeem; the position shows as settled at zero. The trader was removed from the channel earlier: redemption works exactly the same. There is no expiry on redemption.

### Flow 16. A market is disputed

| | |
|---|---|
| Starting state | Outcome posted; dispute window open |
| Entry point | "Dispute this outcome" in the resolution view |
| Screens | Dispute form, dispute status |

1. The trader states what they believe the correct result is, under which clause of the rule, and attaches evidence. The form shows the bond and the conditions for its return.
2. **Backend:** stores the evidence and returns its hash.
3. **Wallet:** transaction signature for `resolution.dispute` with the bond and evidence hash.
4. **Program checks:** the record is OutcomePosted or Disputed; the window has not ended; the bond amount is correct.
5. **State change:** dispute record created; bond held by the Resolution program; record state Disputed; finalisation blocked.
6. **Backend:** notifies the arbiter, the creator and all position holders that payout is paused.
7. An arbiter reviews and signs `resolution.rule_dispute` with confirm, correct or void, and a hash of the written reasons.
8. **State change:** the record becomes Final with the ruled result. The bond is returned or forfeited.
9. **Application:** settles on the final record. Holders are notified with the ruling and reasons.

**Failure and edge cases.** Dispute after the window: rejected. A second disputer: joins the same case with their own bond; one ruling covers all. The arbiter does not act: this is an operational failure of a centralised role; the proposed safeguard is a maximum ruling period after which anyone can void the record. That safeguard is **[Proposed]** and its length is not set.

### Flow 17. A market is voided and traders receive refunds

| | |
|---|---|
| Starting state | Market Closed or Outcome posted |
| Routes to a void | (a) the resolver posts a void under a template condition; (b) the arbiter rules void; (c) the resolve deadline passes with no outcome and someone calls `resolution.expire` |

1. For routes (a) and (b) the dispute window or ruling completes as usual and the record becomes Final as void, with a reason code. For route (c) the record becomes Final as void immediately.
2. **Backend:** notifies holders: the market was voided, the reason, and that refunds are available.
3. The trader selects "Claim refund". **Wallet:** `markets.claim_refund`.
4. **Program:** on first use, settles the market as voided and fixes the refund factor from the vault balance and total cost basis (16.9).
5. **Program checks:** final as void; position belongs to the signer; not already claimed.
6. **State change:** the trader receives their cost basis multiplied by the factor; the position is marked claimed.
7. The creator withdraws whatever remains.

**Failure and edge cases.** The factor is below 1: the claim screen shows the percentage and why. A trader who sold everything before the void has no position and nothing to claim. Removed members claim exactly like anyone else.

### Flow 18. A creator removes a member while preserving their positions and exit rights

| | |
|---|---|
| Starting state | Creator; the member has an approved record and may hold positions |
| Entry point | Member management for a channel or a private market |

1. The creator selects the member and "Remove". The confirmation states exactly what removal does and does not do.
2. **Wallet:** transaction signature for `markets.remove_member` (channel) or `markets.revoke_trader` (market).
3. **Program checks:** the signer owns the channel or created the market.
4. **State change:** the approval record's status becomes removed. Nothing else changes. The member's position records and the vault are untouched.
5. **Backend:** notifies the member.
6. From now on, for the affected markets:

| Action by the removed member | Result |
|---|---|
| Buy | Rejected by the program |
| Sell an existing position | Allowed |
| Redeem after resolution | Allowed |
| Claim a refund after a void | Allowed |
| File a dispute | Allowed |
| View markets where they hold a position | Allowed, including rules and resolution view |
| View other private markets of the channel | Not allowed |

**Failure and edge cases.** The member also holds a separate market-level approval: that record is unaffected and they can still buy in that one market; the interface tells the creator. Removing and re-approving: the same record toggles.

### Flow 19. A creator rotates or revokes a private invitation link

| | |
|---|---|
| Starting state | Creator with an active link |
| Entry point | Link management for a channel or standalone private market |

1. **Rotate:** the creator selects "Generate new link". **Backend:** invalidates the old token and creates a new one, storing only the hash. The old link stops working at once.
2. **Revoke:** the creator selects "Disable link". **Backend:** invalidates the token and creates none. No one can request access by link until the creator generates a new one.
3. **On-chain:** nothing. Links never touch the chain. No wallet prompt.
4. **State change:** link record only. Approval records, pending requests already submitted, members and positions are all unchanged.
5. **Success:** the creator shares the new link, or keeps the group closed.

**Failure and edge cases.** A person opens the old link: "This invitation is no longer valid", with no information about the market. Requests made through the old link before rotation remain in the queue, marked with the link they came from, so the creator can reject them in bulk if the link leaked.

### Flow 20. A third-party developer integrates the protocol into an external application

| | |
|---|---|
| Actor | A developer building their own prediction market on Solana, with their own trading program |
| Entry point | `trayse.tech` developer documentation |

1. **Read.** The developer reads the protocol overview, the integration guide, and the template library.
2. **Register as an integrator.** They register an integrator identity on-chain (`resolution.register_integrator`), naming the key or program-derived address that will sign their registrations. Whether this is open to anyone or approved by Trayse is an open decision.
3. **Install.** They add the TypeScript SDK to their application and, if their program will read results on-chain, the Rust crate.
4. **Wire creation.** In their market-creation code they call the protocol API to validate parameters and obtain the registration approval, then include `resolution.register_resolution` in their own creation transaction.
5. **Wire settlement.** In their program's settlement instruction they accept the resolution record as an account, verify that it is owned by the Resolution program and derived from their integrator identity and market reference, require state Final, and read the outcome or the void flag.
6. **Wire display.** They show their users the rules from the template specification, and the outcome and evidence from the protocol API.
7. **Test** on devnet against a test deployment of the protocol, where a test resolver posts outcomes on demand.
8. **Go live** on mainnet.

**What the integrator must still build.** Trading, custody, their own access rules, their own interface, stopping trading at the cut-off, and paying out on the final result.

**Failure and edge cases.** The integrator lets users trade before registering: the protocol cannot prevent it, and the documentation states that rules are only fixed once the registration exists. The integrator's program reads a record that is not Final: its own code must refuse to settle; the SDK's helper does this check.

### Flow 21. A third-party application creates a market on a template and retrieves its resolution

```mermaid
sequenceDiagram
  participant X as External app
  participant A as Protocol API
  participant R as Resolution program
  participant W as Resolver
  participant XP as External app's program
  X->>A: List templates, pick football.match_result.ft v1
  X->>A: Validate parameters (fixture)
  A-->>X: Registration approval + parameter commitment
  X->>R: register_resolution (with approval)
  R-->>X: Resolution record address
  Note over X,XP: External app runs its own trading until cut-off
  W->>R: post_outcome (after the match)
  Note over R: Dispute window
  X->>R: finalize (anyone may call)
  XP->>R: Read record: Final, outcome index
  XP->>XP: Settle and pay its users
  X->>A: Fetch evidence bundle for display
```

1. The application lists active templates and selects one and its version.
2. It submits the parameters for validation and receives an approval and the parameter commitment.
3. It sends `resolution.register_resolution`, signed by its integrator authority, with a market reference of its own choosing.
4. It stores the record's address against its market and opens trading in its own system.
5. After the event the resolver posts the outcome. The application can subscribe to the record or poll it.
6. After the dispute window, anyone calls `resolution.finalize`.
7. The application's program reads the Final record and settles.
8. The application fetches the evidence bundle and shows it.
9. At any time, the application or its users can verify the rules were not changed: the template's specification hash and the parameter commitment in the record match what was published at registration.

**Failure and edge cases.** Validation fails: no approval, no registration. The record is voided: the application applies its own refund policy. The record expires with no outcome: same as void.

### Flow 22. A user attempts an unauthorised action and the system rejects it

Each row is an attempt and the layer that stops it.

| Attempt | Interface | Backend | Program | Result for the user |
|---|---|---|---|---|
| Unapproved wallet opens a private market's URL directly | No content rendered | Refuses to serve question text or rules; returns "not found" so existence is not confirmed | n/a | Sees nothing about the market |
| Unapproved wallet builds a `markets.buy` transaction by hand for a private market | Bypassed | Bypassed | No valid approval record can be supplied; the access check fails | Transaction fails; no funds move |
| Wallet supplies another wallet's approval record | Bypassed | Bypassed | The record's wallet does not match the signer | Fails |
| Wallet supplies its approval for a different market or channel | Bypassed | Bypassed | The record does not derive from this market or its channel | Fails |
| Removed member tries to buy | Buy control disabled with explanation | n/a | Record status is removed | Fails; selling still works |
| Non-creator tries to create a market | Control absent | Refuses to issue an approval | No active creator record | Fails |
| Creator tries to approve wallets for another creator's channel | Not offered | n/a | Signer is not the channel owner | Fails |
| Creator tries to post the outcome of their own market | Not offered | n/a | Signer is not a resolver; and the creator check would reject it even if they were | Fails |
| Anyone tries to trade after the cut-off | Controls disabled | n/a | Clock check | Fails |
| Anyone tries to redeem before the outcome is final | Control absent | n/a | Resolution record is not Final | Fails |
| Resolver key tries to withdraw from a vault | n/a | n/a | No instruction grants it; vault authority is the Markets program's own logic | Fails |
| Someone replays a sign-in signature on another site | n/a | Domain and nonce checks | n/a | Rejected |


---

## 18. Feature specifications

Features are grouped by product surface and role. Each entry states its purpose, how it behaves, what it depends on, and how it relates to the rest. Flows are in section 17; technical detail is in sections 20 to 23. Features are **[Proposed]** in their detail unless the behaviour is marked Decided elsewhere.

### 18.1 Protocol

| Feature | Purpose | How it works | Depends on | Relates to |
|---|---|---|---|---|
| Resolution template library | Give every market type a complete, pre-approved rule | Structured specifications, one per market type and version, published in full; each has a hash on-chain | Template authors and reviewers; data provider terms | Every market; the template pages on the website |
| Template categories and versions | Let creators and integrators find the right rule and know exactly which wording applies | Templates are grouped by category and market type. Versions are immutable; a change is a new version | Registry | Market creation; integration compatibility |
| Template approval and registry | Make "pre-approved" verifiable | Governance registers a version on-chain with its specification hash and status. Only Active versions accept new markets | Governance keys | Registration checks |
| Market-to-template association | Fix a market's rules before trading | A registration stores template, version and a commitment to the parameters. It is immutable | Protocol API validation; registrar approval | Application market creation; external integrations |
| Resolution interfaces | Let any program or application read a result | One record per market at a derivable address; a Final state with an outcome index or void flag; SDK helpers | Resolution program | Markets program settlement; external settlement |
| Outcome submission | Record the result under strict conditions | A resolver posts once, after the earliest time, naming the same template version, with an evidence hash; never the creator | Resolver set; signing service | Dispute window; evidence |
| Evidence and public history | Make each decision inspectable | Evidence bundles are stored off-chain and hashed on-chain. The explorer lists every record | Evidence storage; provider licence terms | Resolution views in the application |
| Dispute handling | Catch resolver mistakes before payout | Bonded disputes during a window; an arbiter confirms, corrects or voids; the result becomes Final | Arbiter; bond settings | Application settlement waits for Final |
| Developer integration | Let others use all of the above | Protocol API, TypeScript SDK, Rust crate, published program interface description, devnet deployment | Documentation | Section 23 |
| Protocol documentation | Explain the protocol and how to integrate | Overview, concepts, template authoring rules, integration guide, reference, security model, changelog | Website | Developer experience |
| Resolver management and future decentralisation | Control who can post outcomes; show the path beyond one operator | Governance adds and removes resolver keys on-chain; the website states the current model and the staged plan | Governance | Section 13.8 |

### 18.2 Trader application

| Feature | Purpose | How it works | Depends on |
|---|---|---|---|
| Wallet connection and authentication | Identify the user without passwords | Connect a Solana wallet, sign a challenge message, receive a session | Wallet adapter; backend sessions |
| User profile | Give a trader an identity others can recognise | Optional display name and avatar stored in the backend, tied to the wallet. Shows creator badge and X handle for creators | Backend |
| Market discovery | Find public markets | Browse by category, status and closing time; search; sort by volume, liquidity, newest, closing soon | Indexer read model |
| Public and private visibility | Show each user exactly what they may see | Public markets appear to everyone. Private markets appear only in a user's own "private markets" area when their wallet is approved or holds a position | Indexed approvals; backend authorisation |
| Market details | Everything needed to decide on a trade | Question, outcomes, prices, chart, liquidity, cut-off, creator and their position, activity, members (private) | Indexer; backend content |
| Market rules and resolution criteria | Let traders read the rule before trading | The template's full text with the market's parameters filled in, the template version, sources, edge cases, void conditions, and a rule-verification check | Protocol API; on-chain commitment |
| Trading interface | Buy and sell | Amount entry, live quote, slippage setting, wallet prompt, result | Markets program; quote library shared with the program's formula |
| Position tracking | Know what you hold | Shares, average cost, current value, profit per market | Indexer; on-chain position records |
| Portfolio and transaction history | See everything in one place | Open positions, closed positions, redeemable winnings, claimable refunds, full history with transaction links | Indexer |
| Market closing and resolution | Follow a market after trading stops | Status banner through Closed, Outcome posted, Disputed, Resolved, Voided; resolution view with evidence | Protocol records |
| Payouts, redemptions, refunds, voids | Collect what is owed | Redeem winning shares; claim refunds on voids; both available to any holder with no deadline | Markets program; Final protocol record |
| Notifications | Tell users when something needs attention | In-application notification list: access decision, new market in a channel, trading closed, outcome posted, dispute opened, result final, winnings or refund available. Other delivery channels are not specified | Backend; indexer events |
| Access requests and membership status | Manage private access from the trader's side | See pending, approved, rejected and removed states per channel and market; withdraw a request; leave a channel | Backend requests; indexed approvals |
| Follows | Keep up with a creator | Follow a creator to be notified of their public markets and to request channel access in one step. Grants nothing | Backend |

### 18.3 Creator application

| Feature | Purpose | How it works | Depends on |
|---|---|---|---|
| Creator eligibility and verification | Keep creators few and identifiable | Sign in with X; automatic checks against thresholds; one X account per wallet | X API; backend |
| Creator application and approval | Human gate on creator status | Application form, automatic result, admin decision, on-chain grant | Application admin; Markets program |
| Creator dashboard | One place to run markets | Lists the creator's markets and channels with state, volume, traders, liquidity at risk, earnings, pending requests, and anything awaiting action | Indexer |
| Public market creation | Launch a market anyone can trade | Flow 7 | Protocol API; both programs |
| Private market creation | Launch a market for approved wallets | Flow 8 | As above, plus private content storage |
| Channel creation and management | Maintain a standing community | Create a channel, edit its profile, see its markets and members | Markets program; backend |
| Template selection | Choose the right rule | Browse categories and market types; read the full rule before choosing | Protocol API |
| Rule configuration | Fill in parameters | Guided forms per template; derived values filled from the data source; a preview of the final question and rule | Protocol API; data provider |
| Market submission and review | Meet the "approved before active" requirement | Automatic validation for template markets; wording check and human review for custom-rule markets; status shown to the creator | Protocol API; reviewers |
| Funding and liquidity configuration | Set depth knowingly | Enter funding; see price impact for sample trade sizes and the maximum possible loss | Quote library |
| Market monitoring | Watch a live market | Price, volume, traders, open interest, own position, fees accrued | Indexer |
| Community and member management | Control who trades | Member list with join date and activity; approve, reject, remove; guest approvals per market | Markets program |
| Invitation-link management | Control how people ask to join | Copy, rotate, revoke, disable requests; see which link each request used | Backend |
| Market analytics and activity | Understand participation | Trades over time, unique traders, largest positions, price history | Indexer |
| Resolution monitoring | See how the market was decided | Expected resolution time, posted outcome, evidence, dispute status. Read-only | Protocol records |
| Creator fees and earnings | Collect what the creator is owed | After a market is final: leftover liquidity and fee share, per market and in total. Amounts depend on fee decisions not yet made | Markets program |

### 18.4 Third-party developer experience

| Feature | Purpose | How it works |
|---|---|---|
| Protocol overview | Explain what is on offer and its trust model | Pages on `trayse.tech` |
| Integration documentation | Take a developer from nothing to a resolving market | Step-by-step guide matching Flows 20 and 21 |
| Template discovery | Find and understand templates programmatically | API listing with filters; full specification per version; machine-readable parameter schema |
| SDK and interfaces | Remove boilerplate | TypeScript SDK for API calls, transaction building, address derivation, verification helpers; Rust crate for reading records inside a program |
| Program integration | Settle on-chain against the protocol | Published interface description; documented account layout for the resolution record; documented checks an integrator's program must perform |
| Resolution status retrieval | Know when to settle | Read the record on-chain; or use the API; or subscribe to events |
| Evidence retrieval | Show users why | API returns the bundle by registration; SDK verifies it against the on-chain hash |
| Integration examples | Show working code | A minimal example program that registers a market and settles on the result; a minimal front end |
| Version compatibility | Avoid surprises | Each template version states what it replaces and whether the parameter schema changed; SDK and program versions are listed against each other; deprecations are announced with a changelog |

### 18.5 Administration and operations

| Feature | Purpose | How it works |
|---|---|---|
| Template governance and approval | Control what enters the library | Authoring workspace, review checklist, replay tests, on-chain registration by governance, deprecation |
| Creator eligibility administration | Decide who becomes a creator | Application queue with X data and check results; approve, decline, revoke; every action logged |
| Resolver operations | Run resolution reliably | Job queue by due time; escalation queue; reviewer decision form that produces evidence; signing requests; retry and alerting |
| Market review | Approve custom-rule markets | Queue with the wording-check output; approve or return with comments |
| Disputes | Rule fairly and visibly | Case view with rule, resolver evidence and disputer evidence; ruling with written reasons; on-chain ruling by the arbiter |
| Abuse prevention | Limit harm from bad actors | Rate limits on requests and applications; removal of public markets from discovery; creator revocation; reviewers decline markets on prohibited subjects (the list is not defined) |
| Platform configuration | Change settings safely | Fees, minimums, dispute windows and bonds are on-chain configuration changed by multisig |
| Monitoring and incident handling | Detect and respond | Section 29 |

---

## 19. User interface and information architecture

This section specifies function and structure. The visual direction is D33. The full visual identity is developed in Stage D of `phaseplan.md`.

### 19.1 Site map

```mermaid
flowchart LR
  subgraph SITE["trayse.tech"]
    H["Home / overview"] --> PS["Problem and solution"]
    H --> HW[How resolution works]
    H --> TL[Template library] --> TD[Template details]
    H --> DEV[Developer docs]
    H --> AS[Architecture and security]
    H --> EX[Resolution explorer] --> RR[Resolution record]
    H --> LAUNCH[Launch a Market]
  end
  subgraph APPL["Application"]
    D[Discover] --> MD[Market details] --> TR[Trade panel]
    MD --> RV[Resolution and disputes]
    PF[Portfolio] --> MD
    PM[My private markets] --> CH[Channel page] --> MD
    N[Notifications]
    PR[Profile and settings]
    CA[Creator application]
    CD[Creator dashboard] --> NM["New market: template, configure, visibility, funding"]
    CD --> CM[Channel management] --> MM[Members]
    CM --> AR[Access requests]
    CM --> LK[Invitation links]
    CD --> AN[Market analytics]
  end
  LAUNCH --> D
  LAUNCH --> NM
```

"Launch a Market" takes an approved creator straight to market creation, a signed-in trader to the creator application, and a visitor to the application's landing page.

### 19.2 States every screen must handle

| State | Requirement |
|---|---|
| Loading | Show the page structure immediately; never show stale prices as current |
| Empty | Say what will appear here and what the user can do next |
| Error | Say what failed and whether funds were affected. For a failed transaction, state plainly that nothing moved |
| Pending transaction | Show the transaction as submitted, then confirmed. Do not show a balance change until confirmed |
| Not signed in | Show public content; replace actions with "Connect wallet" |
| Not permitted | For private content, do not confirm that it exists |

### 19.3 Protocol website pages

| Page | Purpose | Main components | Data shown | Actions |
|---|---|---|---|---|
| Home / overview | Say what the protocol is in one screen | Statement of the problem, the four parts of the solution, current trust model, entry points | Counts of templates and resolved markets once real | Read on; open docs; Launch a Market |
| Problem and solution | Make the case factually | The problem as in section 4 with sources; how each mechanism answers it | Cited figures | Read on |
| How resolution works | Explain the lifecycle | Diagram of registration to final; who can do what; the dispute process; what is centralised today | Static | Open explorer |
| Template library | Let anyone browse the rules | Categories, market types, status (active, deprecated), resolution mode | Registry | Filter; open a template |
| Template details | Show one rule completely | Full specification text; version history and differences; specification hash with a verify check; data sources; markets using it | Specification; registry | Verify hash; copy identifier; open docs for this template |
| Developer documentation | Enable integration | Overview, quick start, concepts, API reference, SDK reference, program interface, examples, changelog | Static plus reference | Copy code; open examples |
| Architecture and security | State the trust model | Components, key roles and their limits, on-chain and off-chain boundary, audit status, known limitations | Static; audit reports when they exist | Read |
| Resolution explorer | Public record of outcomes | List of resolution records with filters by template, state, date, integrator | On-chain records | Open a record |
| Resolution record | One market's resolution in full | Template and version, parameters (if public), timeline, outcome, evidence with verify check, disputes and rulings, transactions | Record; evidence bundle | Verify; open transactions |
| Launch a Market | Route into the application | A button, present in the header on every page | n/a | Go to the application |

### 19.4 Application screens

| Screen | Purpose | Main components | Data shown | Actions | Who |
|---|---|---|---|---|---|
| Landing | Orient a newcomer | What the application is; featured public markets; connect | Public markets | Connect; browse | All |
| Wallet connection | Sign in | Wallet list; challenge prompt; explanation that signing is free | n/a | Connect; sign | Visitors |
| Market discovery | Find public markets | Filters, search, sort, market cards with price, liquidity and closing time | Public markets | Open a market | All |
| Market details | Decide and trade | Question; outcomes and prices; chart; rules summary with link to full rule; cut-off; liquidity; creator and their position; activity; members for private markets | Indexer and backend content | Trade; open rules; open resolution; follow creator | All for public; approved wallets and position holders for private |
| Trading interface | Execute a trade | Outcome selector; amount; quote with fee, shares, average price, price after; slippage setting; confirm | Live market state | Buy; sell | Signed-in; access-checked |
| Rules view | Read the rule | Full template text with parameters; version; sources; edge cases; void conditions; verify check | Protocol API; on-chain commitment | Verify | Same as market details |
| Resolution and dispute views | Follow and challenge the result | Status timeline; outcome; evidence; verify; dispute form; dispute status and ruling | Protocol record; evidence | Dispute; redeem; claim refund | Same as market details; dispute needs a wallet and bond |
| User profile | Identity | Display name, avatar, wallet, creator badge and X handle, public markets created | Backend; indexer | Edit own; follow others | All |
| Portfolio and positions | Holdings | Open positions with value and profit; redeemable; refundable; closed | Indexer; on-chain | Open market; redeem; claim | Signed-in |
| Activity and history | Record | Every transaction with type, market, amount, time, link | Indexer | Filter; export | Signed-in |
| My private markets | Reach private markets | Channels the wallet belongs to; standalone private markets; pending and past requests | Indexed approvals; backend | Open; withdraw request; leave channel | Signed-in |
| Channel page (member view) | See a community's markets | Channel profile; markets by state; member count | Backend; indexer | Open a market | Approved members |
| Invitation preview | Handle a link | Creator profile; title; request button; or "no longer valid" | Backend | Connect; request access | Anyone with the link |
| Notifications | What needs attention | List grouped by type; unread state; link to the relevant screen | Backend | Open; mark read | Signed-in |
| Creator application | Apply | Requirements; Sign in with X; check results; status | Backend; X | Apply; reapply | Signed-in traders |
| Creator dashboard | Run everything | Markets and channels with state; funding at risk; earnings; pending requests; items awaiting action | Indexer | Open any item; new market; new channel | Creators |
| Market creation: template selection | Choose the rule | Categories; market types; rule preview | Protocol API | Select | Creators |
| Market creation: configuration | Fill parameters | Template-specific form; derived values; final question preview; full rule | Protocol API; data provider | Edit; continue | Creators |
| Market creation: visibility | Public or private | Choice with plain consequences; channel picker for private | Creator's channels | Choose | Creators |
| Market creation: funding and confirm | Set depth and launch | Funding amount; price-impact preview; maximum loss; summary; sign | Quote library | Sign | Creators |
| Review status | Track a submitted custom market | Stage; wording-check results; reviewer comments | Backend | Revise; withdraw | Creators |
| Channel management | Run a channel | Profile; markets; member count; settings | Backend; indexer | Edit; new market | Channel owner |
| Member management | Control membership | Members with join date, positions held (count only), last activity | Indexer | Remove; view history | Channel owner or market creator |
| Access-request management | Decide requests | Queue with wallet, note, link used, history | Backend | Approve (signs transaction); reject; bulk actions | Channel owner or market creator |
| Invitation-link management | Control links | Current link; created date; requests received through it; request toggle | Backend | Copy; rotate; revoke; disable requests | Channel owner or market creator |
| Market analytics | Understand a market | Volume and traders over time; price history; position distribution; fees | Indexer | Change range | Creator |
| Settings | Preferences | Display name; notification preferences; linked X account (creators); sessions | Backend | Edit; sign out | Signed-in |

### 19.5 Screen-specific states worth specifying

| Screen | State | Behaviour |
|---|---|---|
| Market details | Closed | Trade panel replaced by "Trading closed" and the expected resolution time |
| Market details | Outcome posted | Outcome shown as "posted, not final" with the time remaining to dispute |
| Market details | Disputed | Banner: payout is paused pending a ruling |
| Market details | Voided | Reason shown in plain words; refund action |
| Trading interface | Removed member | Buy disabled with explanation; sell enabled |
| Trading interface | Quote stale | Re-quote before allowing confirmation |
| Portfolio | Refund factor below 1 | Show the percentage and a link to the explanation |
| Invitation preview | Token invalid | "No longer valid"; nothing else |
| Access requests | Approval transaction failed | Request stays pending; error states that the wallet was not approved |
| Creator dashboard | Creator status revoked | Existing markets shown and manageable; creation disabled with the reason |
| Resolution view | Evidence unavailable | Show on-chain record; state that evidence could not be loaded; do not show "verified" |


---

## 20. Technical architecture

The stack named in planning is Next.js, React, TypeScript, Solana tooling, PostgreSQL, an indexer and a resolver worker. It is the current direction and is **[Proposed]**. Only two things are Decided at this level: Solana, and an in-house Anchor program with its own AMM.

### 20.1 Components

| Component | Responsibility | Proposed technology |
|---|---|---|
| Protocol website (`trayse.tech`) | Explanation, template library, resolution explorer, developer documentation, route into the application | Next.js; mostly static, with explorer pages reading the protocol API |
| Application front end | All trader and creator screens; builds transactions for the wallet to sign; computes quotes locally | Next.js, React, TypeScript |
| Wallet integration | Connect wallets, request message and transaction signatures | Solana wallet adapter; Phantom, Solflare and others |
| Wallet authentication | Turn a signed challenge into a session | Sign-in message with domain, nonce and expiry; server-side session |
| Resolution program | Template registry, registrations, outcomes, disputes, final results | Rust, Anchor |
| Markets program | Creator status, channels, approvals, markets, AMM, vaults, positions, settlement | Rust, Anchor |
| Token and collateral handling | Hold and move USDC | SPL Token accounts owned by program-derived addresses |
| Application backend API | Sessions, profiles, creator applications, private content, links, access requests, notifications, admin tools | TypeScript service |
| Protocol API | Template listings, parameter validation, registration approvals, evidence retrieval | TypeScript service; may be deployed with the application backend but is a separate interface |
| Database | Everything off-chain | PostgreSQL |
| Indexer | Turn on-chain events into a queryable read model | Worker fed by the RPC provider's webhooks or streaming; idempotent writes |
| Resolver worker | Scheduled resolution jobs, data collection, rule evaluation, evidence, escalation | TypeScript worker |
| Resolver signing infrastructure | Hold the resolver key and sign only outcome submissions | Hardware-backed key service with a policy restricting what can be signed |
| Notification service | Create and deliver notifications from indexed events and backend actions | Backend module; in-application delivery |
| Wording checker | Flag ambiguity in custom-rule markets before human review | A language model behind the backend. If built on Claude, the current models are the Claude 5 family |
| Evidence storage | Keep evidence bundles and template specifications addressable by hash | Object storage; permanent public storage for public records is an open choice |
| External data providers | Facts for resolution | Not selected (section 14) |
| Developer SDK | Integration library | TypeScript package and Rust crate |
| Privacy infrastructure | Planned capability | Helius Privacy Rings, if a proof of concept succeeds (section 25) |
| RPC provider | Read and send transactions; event delivery | Helius is the likely choice; not confirmed |

### 20.2 Data ownership

| Data | Authoritative store | Copies |
|---|---|---|
| Funds, positions, share counts, reserves | Markets program | Indexer read model |
| Approvals and channel membership | Markets program | Indexer read model |
| Creator status | Markets program | Backend |
| Template versions and hashes | Resolution program | Protocol API cache |
| Registrations, outcomes, disputes | Resolution program | Indexer read model |
| Template specification text | Evidence storage, addressed by hash | Website |
| Evidence bundles | Evidence storage, addressed by hash | None |
| Question text, custom rules, parameters of private markets | Backend database | None |
| Invitation tokens (hashed), access requests | Backend database | None |
| Profiles, X linkage, follows, notifications | Backend database | None |

The rule for conflicts: where a program is authoritative, the program wins. The backend never grants, in its own logic, something the program would refuse, and never treats an action as done until the indexer has seen the confirmed on-chain event.

### 20.3 Communication

| From | To | How | For |
|---|---|---|---|
| Front end | Backend | HTTPS with a session cookie | Everything off-chain |
| Front end | Programs | Transactions signed in the user's wallet, sent through the RPC provider | Every state change involving funds or access |
| Front end | RPC | Direct reads | Fresh on-chain state at decision points such as quoting |
| Markets program | Resolution program | Cross-program call at market creation; account read at settlement | Registration; result |
| Backend | Protocol API | HTTPS | Templates, validation, approvals, evidence |
| Indexer | Programs | Event stream from the RPC provider, plus periodic backfill | Read model |
| Resolver worker | Data providers | HTTPS with provider credentials | Facts |
| Resolver worker | Signing service | Authenticated request | Signature on an outcome submission |
| Resolver worker | Backend | Authenticated internal call | Parameters of private markets |
| External application | Protocol API and Resolution program | HTTPS; transactions | Integration |

### 20.4 Critical dependencies and failure handling

| Dependency | If it fails | Handling |
|---|---|---|
| RPC provider | No reads or sends through it | A second provider configured for failover; the front end can be pointed at any RPC endpoint |
| Backend | No private content, links, requests or notifications | Approved traders can still buy, sell, redeem and claim by calling the programs directly. Funds are never trapped by a backend outage |
| Indexer | Read model is stale | Decision points read on-chain state directly; backfill on recovery; idempotent processing |
| Resolver worker | Outcomes are late | Alerting on overdue jobs; manual posting by an operator; expiry to void as the last resort |
| Signing service | Cannot post outcomes | Standby resolver key in a separate service, registered on-chain in advance |
| Data provider | No facts | Retry; secondary source; human escalation; template's source-unavailable rule |
| Evidence storage | Bundles unavailable | Replicated storage; the on-chain hash still proves integrity once the bundle is restored |
| X API | Creator applications stall | Applications queue; existing creators unaffected |
| Protocol API | No new registrations needing approval | Existing markets unaffected; price templates with permissionless registration unaffected |

---

## 21. On-chain program specification

Everything in this section is a **[Proposed]** design for engineering to validate. It is written to make the Decided requirements concrete, not to fix an interface.

### 21.1 Resolution program: accounts

| Account | Address derived from | Key fields |
|---|---|---|
| ProtocolConfig | constant seed | governance authority; registrar key; arbiter authority; default dispute window; dispute bond amount; maximum ruling period; collateral mint for bonds; treasury |
| Resolver | resolver public key | status (active, removed); added and removed times |
| Template | template identifier, version | category; market type; outcome count or bounds; specification hash; specification location; resolver mode; dispute window; registration mode (approval or permissionless); status (active, deprecated) |
| Integrator | integrator authority | status; registered time |
| Resolution | integrator, market reference | template identifier and version; parameter commitment; declared creator; outcome count; trading cut-off; earliest resolution time; resolve deadline; state; outcome index or void flag; void reason; evidence hash; posting resolver; posted time; dispute deadline; final time; restricted-disclosure flag |
| Dispute | resolution, disputer | bond amount; evidence hash; state; ruling; reasons hash |
| Bond vault | constant seed | token account holding dispute bonds |

### 21.2 Resolution program: instructions

| Instruction | Signer | Preconditions | Effect |
|---|---|---|---|
| `initialize`, `set_config` | Governance | n/a | Create and update configuration |
| `add_resolver`, `remove_resolver` | Governance | n/a | Maintain the resolver set |
| `register_template` | Governance | Version does not exist | Create an active template version |
| `set_template_status` | Governance | Version exists | Deprecate; never deletes |
| `register_integrator` | Integrator authority | Policy open or approved (undecided) | Create integrator identity |
| `register_resolution` | Integrator authority, plus a valid registrar approval unless the template is permissionless | Template active; timing fields consistent (cut-off ≤ earliest resolution < deadline); record does not exist | Create an immutable resolution record in state Registered |
| `cancel_resolution` | Integrator authority | State Registered; before the trading cut-off | State Cancelled. The Markets program only calls this when no shares are outstanding |
| `post_outcome` | Resolver | The conditions in 11.4 | Store outcome or void, evidence hash, resolver, time; set dispute deadline; state OutcomePosted |
| `dispute` | Anyone | State OutcomePosted or Disputed; before dispute deadline; bond transferred | Create dispute; state Disputed |
| `open_review` | Arbiter | State OutcomePosted; before dispute deadline | State Disputed, no bond |
| `rule_dispute` | Arbiter | State Disputed | Confirm, correct to a valid outcome, or void; return or forfeit bonds; state Final |
| `finalize` | Anyone | State OutcomePosted; dispute deadline passed | State Final |
| `expire` | Anyone | State Registered and resolve deadline passed; or state Disputed and maximum ruling period passed | State Final as void |

**Registrar approval mechanism.** Decided 8 December 2026 (U7): the registrar co-signs the registration transaction. Its signature covers the whole transaction, so it binds every argument and needs no separate message format, expiry or replay protection. The cost is that an approval lives only as long as the transaction's blockhash (about a minute). The alternative, a short-lived approval message verified on-chain through the Ed25519 program, is not tied to one transaction's lifetime; it can be revisited before mainnet if external integrators need it.

### 21.3 Markets program: accounts

| Account | Address derived from | Key fields |
|---|---|---|
| AppConfig | constant seed | admin authority; creator-admin key; fee rate; fee split; collateral mint; Resolution program address; this application's integrator identity; minimum funding; minimum trade; pause flag for new activity |
| Creator | wallet | status (active, revoked); bond amount |
| Channel | creator, channel number | owner; status; member count |
| ChannelMember | channel, wallet | status (approved, removed); updated time |
| Market | creator, market number | creator; visibility (public, private); optional channel; resolution record address; outcome count; liquidity parameter `b`; share counts per outcome; reserve; accrued fees; total cost basis; trading cut-off; phase (unfunded, open, settled-resolved, settled-voided, cancelled); winning outcome; refund factor; creator-withdrawn flags |
| MarketAccess | market, wallet | status (approved, revoked); updated time |
| Position | market, wallet | shares per outcome; cost basis per outcome; realised result; redeemed or refunded flag |
| Vault | market | USDC token account whose authority is a program-derived address |
| Bond vault | constant seed | creator bonds, if adopted |

### 21.4 Markets program: instructions

| Instruction | Signer | Preconditions | Effect |
|---|---|---|---|
| `initialize`, `set_config`, `set_pause` | Admin | n/a | Configuration; pause affects only creation, funding and buying |
| `grant_creator`, `revoke_creator` | Creator-admin | n/a | Set creator status |
| `create_channel` | Creator | Active creator | Create channel |
| `approve_member`, `remove_member` | Channel owner | Channel exists | Set ChannelMember status |
| `leave_channel` | Member | Own record | Set own status to removed |
| `create_market` | Creator | Active creator; not paused; if a channel is named, the signer owns it and visibility is private | Calls `resolution.register_resolution` as this application's integrator, with the signer as declared creator; creates Market in phase unfunded, copying cut-off and outcome count from the new record |
| `fund_market` | Market creator | Phase unfunded; amount ≥ minimum; before cut-off | Move funding into the vault; set `b` and reserve; phase open |
| `approve_trader`, `revoke_trader` | Market creator | Market is private | Set MarketAccess status |
| `cancel_market` | Market creator | Phase open or unfunded; all share counts zero | Calls `resolution.cancel_resolution`; returns funding; phase cancelled |
| `buy` | Trader | Phase open; before cut-off; not paused; access check; amount ≥ minimum; shares ≥ caller's minimum | Section 16.5 |
| `sell` | Position holder | Phase open; before cut-off; holds the shares; proceeds ≥ caller's minimum | Section 16.6 |
| `settle_market` | Anyone | Resolution record Final | Read outcome or void; set phase; compute creator leftover or refund factor |
| `redeem` | Position holder | Settled-resolved (settles first if needed); not redeemed | Pay 1 USDC per winning share |
| `claim_refund` | Position holder | Settled-voided (settles first if needed); not claimed | Pay cost basis × refund factor |
| `withdraw_liquidity` | Market creator | Settled or cancelled; not withdrawn | Pay creator's leftover |
| `claim_fees` | Market creator; admin for the application's share | Settled-resolved | Pay fee shares |

### 21.5 The access check

`buy` evaluates, in order, and proceeds on the first that holds:

1. The market's visibility is public.
2. The signer is the market's creator.
3. A MarketAccess account is supplied whose address derives from this market and the signer, and whose status is approved.
4. The market has a channel, and a ChannelMember account is supplied whose address derives from that channel and the signer, and whose status is approved.

If none holds, the instruction fails. Because the accounts' addresses are derived by the program from the market or channel and the signer's own key, a caller cannot substitute someone else's approval or an approval for a different market.

`sell`, `redeem` and `claim_refund` perform no access check. They require only that the signer owns the position.

### 21.6 Resolution restrictions as enforced

- A Market cannot exist without a Resolution record, because `create_market` creates it in the same instruction.
- The Resolution record's declared creator is set by the Markets program to the signer of `create_market`. The creator cannot register a market under another name to evade the creator check.
- `post_outcome` rejects a signer equal to the declared creator, and separately rejects any signer not in the resolver set.
- The Markets program never writes to a Resolution record after creation, except through `cancel_resolution` under its conditions.
- Settlement reads the Resolution record and requires: owned by the Resolution program; address equal to the one stored in the Market; state Final.

### 21.7 Authorities

| Authority | Held by | Scope |
|---|---|---|
| Protocol governance | Multisig | Resolution program configuration, templates, resolver set |
| Arbiter | Multisig, distinct signers from the resolver operators where possible | Dispute rulings |
| Registrar | Online key in the protocol API | Approving registrations only |
| Resolver | Hardware-backed signing service | `post_outcome` only |
| Application admin | Multisig | Markets program configuration and pause |
| Creator-admin | Online key in the application backend | `grant_creator`, `revoke_creator` only |
| Program upgrade authority | Multisig, for each program | Deploying new program code |

Two online keys exist in backend systems. Neither can move funds, post outcomes or change a market. The upgrade authority is the most powerful key in the system, since new program code can do anything; it must be a multisig, and its use must be announced.

### 21.8 Engineering constraints to validate

- Fixed-point exponent and logarithm functions with tested error bounds, and their compute cost per trade.
- The maximum number of outcomes that fits account size and compute limits. Eight is a starting assumption.
- Account sizes and rent for approvals, which the creator pays on each approval.
- Whether batching several approvals in one transaction fits size limits.
- The on-chain Pyth verification described in 14.2.

---

## 22. Backend and database specification

**[Proposed]** throughout.

### 22.1 Core entities

```mermaid
erDiagram
  USER ||--o| CREATOR_PROFILE : may_have
  USER ||--o{ SESSION : has
  USER ||--o{ CREATOR_APPLICATION : submits
  CREATOR_PROFILE ||--o{ CHANNEL : owns
  CREATOR_PROFILE ||--o{ MARKET : creates
  CHANNEL ||--o{ MARKET : contains
  CHANNEL ||--o{ INVITE_LINK : has
  MARKET ||--o{ INVITE_LINK : has
  INVITE_LINK ||--o{ ACCESS_REQUEST : receives
  USER ||--o{ ACCESS_REQUEST : makes
  MARKET ||--|| MARKET_CONTENT : has
  MARKET ||--|| RESOLUTION_MIRROR : resolves_through
  TEMPLATE_VERSION ||--o{ RESOLUTION_MIRROR : governs
  RESOLUTION_MIRROR ||--o| EVIDENCE_BUNDLE : has
  RESOLUTION_MIRROR ||--o{ DISPUTE_MIRROR : has
  MARKET ||--o{ TRADE : has
  MARKET ||--o{ POSITION_MIRROR : has
  USER ||--o{ POSITION_MIRROR : holds
  USER ||--o{ NOTIFICATION : receives
  USER ||--o{ FOLLOW : follows
```

### 22.2 Tables

| Table | Purpose | Important fields | Indexes |
|---|---|---|---|
| `users` | One row per wallet | wallet address (unique), display name, avatar, created time | wallet |
| `sessions` | Signed-in sessions | user, token hash, expiry, user agent | token hash |
| `auth_nonces` | Sign-in challenges | wallet, nonce, expiry, used flag | wallet and nonce |
| `creator_applications` | Applications and outcomes | user, X user identifier, X handle, account created date, follower count at application, check results, status, decided by, decided time, reason | user; status |
| `creator_profiles` | Approved creators | user, X user identifier (unique), X handle, on-chain status mirror, bio | user; X identifier |
| `channels` | Off-chain profile of a channel | on-chain address (unique), owner, name, description, image, requests-enabled flag | owner; address |
| `markets` | Off-chain record of a market, from draft onward | on-chain address (null until created), creator, channel, visibility, template identifier and version, backend status (draft, in review, approved, live), review notes, slug for public URLs | creator; channel; visibility and status; address |
| `market_content` | Text and parameters | market, question text, outcome labels, parameters in clear, custom rule text, salt, commitment; encrypted at rest for private markets | market |
| `invite_links` | Invitation tokens | target type and identifier, token hash (unique), status (active, rotated, revoked), created time | token hash; target |
| `access_requests` | Requests to join | requester, target, link used, note, status (pending, approved, rejected, withdrawn), decided time, confirming transaction | target and status; requester |
| `templates`, `template_versions` | Mirror of the registry with full specification | identifier, version, category, market type, status, specification hash, specification document, parameter schema, resolver module reference | identifier and version; category and status |
| `integrators` | Known integrators | on-chain address, name, contact, status | address |
| `resolutions` | Mirror of resolution records | on-chain address, integrator, market reference, template version, state, outcome, timings, evidence hash | state and earliest resolution time; integrator |
| `resolution_jobs` | Resolver work queue | resolution, due time, attempt count, status, escalation reason, assigned reviewer | status and due time |
| `evidence_bundles` | Evidence | resolution, hash (unique), storage location, public flag | hash; resolution |
| `disputes` | Mirror of disputes plus uploaded evidence | on-chain address, resolution, disputer, evidence location, status, ruling, reasons | resolution; status |
| `trades` | Indexed trades | transaction signature and instruction index (unique), market, wallet, outcome, side, shares, amount, fee, price after, time | market and time; wallet and time |
| `positions` | Indexed positions | market, wallet, shares per outcome, cost basis, realised result, settled flag | wallet; market |
| `approvals` | Indexed approval records | target type and address, wallet, status, updated slot | wallet; target |
| `price_points` | Chart data | market, time, price per outcome | market and time |
| `notifications` | Notification list | user, type, payload, read flag, created time | user and read flag |
| `follows` | Follow relationships | follower, creator | follower; creator |
| `admin_audit_log` | Every staff action | actor, action, target, before and after, time; append-only | actor; target; time |
| `indexer_cursor` | Progress marker per program | last processed slot and signature | program |

### 22.3 API responsibilities

- Authenticate wallets and manage sessions.
- Serve public market data from the read model.
- Serve private content only after checking the session wallet against indexed approvals or positions.
- Create and manage invitation links and access requests.
- Run the creator application process.
- Hold drafts and custom-market review.
- Broker registration approvals from the protocol API.
- Produce notifications.
- Provide admin tools with full audit logging.

It does **not**: hold user funds, hold any key that can move funds, decide access, or decide outcomes.

### 22.4 Authentication and authorisation

- **Authentication.** A wallet signs a challenge containing the application's domain, a single-use nonce, an issue time and an expiry. The session is an HTTP-only cookie.
- **Authorisation for private content.** Allowed if the wallet is the creator, or the read model shows an approved record for the market or its channel, or the wallet holds a position in the market. When the read model may be stale, the backend checks the on-chain record directly.
- **Staff.** Separate staff identities with roles (reviewer, resolver operator, arbiter, creator administrator). Every read of private market content by staff is logged.

### 22.5 Background workers

| Worker | Job |
|---|---|
| Indexer | Consume events; write the read model; trigger notifications |
| Backfill | Periodically re-scan each program to repair gaps |
| Resolution scheduler | Create resolution jobs when registrations are indexed |
| Resolver worker | Run jobs (section 13.3) |
| Finaliser | Call `resolution.finalize` when dispute windows end, and `markets.settle_market` after |
| Template sync | Mirror registry changes |
| Creator refresh | Periodically re-read X data for active creators |
| Notification dispatcher | Deliver notifications |

### 22.6 Event processing and consistency

- Events are keyed by transaction signature and instruction index. Processing is idempotent, so replays are harmless.
- The read model is updated at the confirmed commitment level and marked settled at finalized. Anything that triggers an irreversible off-chain action, such as marking an access request approved, waits for finalized.
- If the indexer and the chain disagree, the chain wins and the read model is rebuilt from it.
- The front end reads on-chain state directly before quoting a trade, so a lagging indexer cannot cause a wrong quote.

---

## 23. API and third-party integration specification

### 23.1 Confirmed requirements and proposed interfaces

| Requirement | Status |
|---|---|
| External applications can discover templates, select one, register a market against a template version, have it resolved independently, read the final result, access evidence and history, and verify the rules did not change | **Decided** |
| The specific endpoints, SDK functions, package names and account layouts below | **Proposed** |

### 23.2 Protocol API (public)

Proposed base: `https://api.trayse.tech/protocol/v1`. Read endpoints need no authentication. Write endpoints need an integrator credential.

| Operation | Method and path | Request | Response | Validation and errors |
|---|---|---|---|---|
| List templates | `GET /templates` | Filters: category, market type, status | Identifier, version, name, mode, status, specification hash | n/a |
| Get a template version | `GET /templates/{id}/{version}` | n/a | Full specification, parameter schema, hash, on-chain address, replaced-by | 404 if unknown |
| List selectable parameter values | `GET /templates/{id}/{version}/options` | Template-specific, for example competition and date range | For example upcoming fixtures with identifiers and kickoff times | Provider errors surfaced as temporary failures |
| Validate and approve a registration | `POST /registrations/approve` | Integrator, market reference, template version, parameters, declared creator, salt (optional), restricted flag | Parameter commitment, timing fields, registrar approval, expiry | 422 with field-level reasons; 409 if the template is deprecated; 401 without a credential |
| Get a resolution | `GET /resolutions/{address}` | n/a | Mirror of the on-chain record plus template name; parameters if public | 404 |
| List resolutions | `GET /resolutions` | Filters: integrator, template, state, time range | Paged list | n/a |
| Get evidence | `GET /resolutions/{address}/evidence` | n/a | Evidence bundle and its hash | 403 if restricted; 404 if not yet posted |
| Submit dispute evidence | `POST /resolutions/{address}/dispute-evidence` | Document | Hash to include in the on-chain dispute | Size and type limits |
| Disclose parameters for a restricted registration | `POST /registrations/{address}/disclose` | Parameters and salt | Accepted if they match the commitment | 422 on mismatch |

The last operation exists because the resolver must know the real parameters of a market whose commitment hides them. An integrator with private markets discloses parameters to the protocol confidentially; the resolver verifies them against the on-chain commitment before use.

### 23.3 Application API (first-party)

Proposed base: `https://api.trayse.tech/app/v1`. Session cookie required except where noted.

| Area | Operations |
|---|---|
| Authentication | Request challenge (public); verify signature (public); sign out; current user |
| Discovery | List public markets (public); search (public); get market by slug or address (public for public markets) |
| Private access | List my private markets and channels; resolve invitation token (public); create, list and withdraw access requests |
| Market content | Get question, rules and parameters for a market the caller may see; get commitment inputs for verification |
| Portfolio | Positions; history; redeemable and refundable |
| Notifications | List; mark read; preferences |
| Profiles and follows | Get and edit profile; follow and unfollow |
| Creator application | Start X sign-in; submit; status |
| Creator | Drafts: create, edit, submit, withdraw; request registration approval; channels: create profile, edit; links: get, rotate, revoke, toggle requests; requests: list, reject, mark approved (confirmed by indexer); analytics |
| Admin | Applications; custom-market review; resolver escalations; disputes; abuse actions; audit log |

**Errors.** Every error carries a stable code, a human-readable message, and for anything involving a transaction, an explicit statement of whether funds could have moved. Private resources return "not found" to callers without access.

### 23.4 SDK **[Proposed]**

| Package | Contents |
|---|---|
| TypeScript SDK | Protocol API client; address derivation for resolution, template and dispute accounts; builders for `register_resolution`, `dispute` and `finalize`; decoders for accounts and events; verification helpers that re-hash a specification, a parameter set or an evidence bundle and compare with on-chain values; a subscription helper for state changes |
| Rust crate | Account type for the resolution record; a helper that performs the checks an integrator's program must make before settling: owner, address derivation, Final state; outcome and void accessors |
| Interface description | The published description of both programs' instructions, accounts and events |
| Examples | A minimal integrating program and front end |

### 23.5 How on-chain state is read and verified by an integrator

1. Derive the resolution record's address from the integrator identity and market reference. Never trust an address supplied by a user.
2. Confirm the account is owned by the Resolution program.
3. Require state Final before settling.
4. Read the outcome index or void flag.
5. To prove rules were not changed: fetch the template specification, hash it, and compare with the template account; hash the parameters with the salt and compare with the record's commitment.
6. To prove evidence was not changed: hash the bundle and compare with the record's evidence hash.

### 23.6 Division of responsibility

| Handled by Trayse | Remains with the integrating application |
|---|---|
| Template authoring, review and versioning | Choosing which templates to offer its users |
| Parameter validation | Its own market creation flow and interface |
| Binding rules on-chain | Not opening trading before registration |
| Data collection and rule evaluation | Trading, pricing, liquidity |
| Posting the outcome | Custody of its users' funds |
| Evidence storage and publication | Stopping trading at the cut-off |
| Dispute window and rulings | Settling and paying on the Final result |
| The public record | Its own refund policy on a void |
| | Its own access rules, compliance and user support |

### 23.7 Third-party creators in the application versus external integrations

These are separate capabilities that share the protocol.

| | Third-party creator in the Trayse application | External protocol integration |
|---|---|---|
| Who | A person or community owner | A development team with its own product |
| Needs | An approved creator account | An integrator identity and engineering work |
| Trading and custody | Trayse's Markets program and vaults | The integrator's own program |
| Access control | Trayse's public or private model | The integrator's own |
| Interface | The Trayse application | The integrator's own |
| Uses the protocol through | The application, automatically, for every market | The API, SDK and on-chain interface |
| Eligibility | Creator requirements, including Sign in with X | Integrator registration; policy undecided |
| Pays | Funds liquidity; shares trading fees | Possibly a resolution fee; undecided |

---

## 24. On-chain and off-chain trust boundaries

### 24.1 Placement

| Information | Placement | Reason | Implementation implication |
|---|---|---|---|
| Collateral, reserves, share counts, positions | On-chain | Users must not need to trust Trayse with money | All fund movement is by program logic |
| Approvals, channel membership | On-chain | Access must be enforced where trades execute | The creator signs and pays for each approval |
| Creator status | On-chain | The program must refuse creation by non-creators | A narrow online key grants it |
| Template identifier and version on each market | On-chain | Anyone can verify which rules apply | Immutable after registration |
| Template specification hash | On-chain | Proves the published rule text is the approved one | Full text off-chain, content-addressed |
| Final outcome and evidence reference | On-chain | Payout depends on it; integrity must be checkable | Evidence itself off-chain |
| Dispute state, bonds, rulings | On-chain | Payout must wait on them | Written reasons off-chain, hashed |
| Question text | Off-chain. Salted hash on-chain where applicable | Private questions must not be public; the hash still proves the text was not altered | The salt is stored with the content and disclosed to people who can see the market. For public markets the salt is published |
| Custom rule text | Off-chain, hash on-chain | Same | Same |
| Market parameters | Off-chain for private markets, commitment on-chain; public for public markets | Parameters such as a fixture reveal the question | The resolver receives them confidentially and verifies the commitment |
| Invitation-link tokens | Off-chain, stored hashed | A token on-chain would be readable by anyone | Rotation and revocation involve no transaction |
| Access requests | Off-chain | Requesters should not pay fees or be publicly listed before approval | The backend never treats a request as access |
| Profiles, X data, follows, notifications | Off-chain | Not needed for settlement | n/a |

### 24.2 Boundaries that must hold

| Boundary | Statement | How it is kept |
|---|---|---|
| Backend and funds | No backend system holds a key that can withdraw from a market vault | Vault authority is a program-derived address; only program logic signs for it. The two online keys can only approve registrations and set creator status |
| Resolver and funds | The resolver key cannot withdraw funds or alter markets | The Resolution program has no instruction touching the Markets program's vaults; the resolver's only instruction is `post_outcome` |
| Creator and outcome | The creator cannot submit their market's outcome | Resolver-set check plus an explicit creator check |
| Interface and access | Hiding a market in the interface is not access control | The program's access check on `buy` |
| Restrictions and exit | No restriction prevents legitimate selling, redemption or refund claims | `sell`, `redeem` and `claim_refund` have no access check and ignore the pause flag |
| Backend and access | The backend cannot grant trading access | Only an on-chain record signed for by the creator does |

### 24.3 What the on-chain data reveals even for a private market

Honest disclosure for anyone designing copy or assessing privacy:

- That a market exists, who created it, and when.
- Which template type it uses, which reveals the kind of question though not the specific one.
- Every approved wallet address, and every member of a channel.
- Every trade: wallet, outcome index, amount, time.
- Every position size.
- The outcome index and the evidence hash.

What is hidden is the meaning: the question, the outcome labels and the parameters.

### 24.4 Differences from the earlier spec

| Earlier | Now | Reason |
|---|---|---|
| One program holding templates, markets and resolution | Two programs proposed | Protocol-first boundary |
| Market created on-chain in Draft, then approved by an admin instruction | Draft and In review are backend states; the on-chain record is created at approval | Cheaper; nothing on-chain for rejected drafts; approval is carried by the registration |
| Any position holder may dispute | Anyone may dispute with a bond at protocol level; the application offers it to holders | The protocol cannot see positions in an integrator's market |
| Switchboard named as a possible future oracle network | Removed | The research report records its wind-down in September 2026 |
| All markets private | Public and private | Founder requirement |


---

## 25. Privacy architecture

### 25.1 Status

**Trayse does not support private or anonymous trading.** A privacy layer is a planned capability whose integration has not been demonstrated. Access control does not depend on it and works without it.

### 25.2 Three kinds of privacy

| Kind | Question | Delivered by | Status |
|---|---|---|---|
| Access | Who can trade? | On-chain approval records checked on every purchase | Part of the core design |
| Content | What is the market about? | Question, rules and parameters kept off-chain; only commitments on-chain; nothing listed to outsiders | Part of the core design. The template type and all activity remain visible (24.3) |
| Financial | Who traded, and how much? | Nothing by default. Would need an added layer | Planned; unverified; limited by the analysis in 25.5 |

### 25.3 Privacy objective

The objective discussed was to stop outside observers from learning how much a given person has put into a private market, and ideally who the participants are.

Two different properties are involved, and they are not equally achievable:

- **Amount privacy (confidentiality):** observers cannot see the asset or amount of a transfer.
- **Identity privacy (anonymity):** observers cannot see who sent or received it.

### 25.4 What the available technology supports

The founder asked about Gloam. Research on 2 December 2026 found that Gloam's own privacy contracts and SDK run on Ethereum-style chains only, and that on Solana Gloam runs on **Helius Privacy Rings** with no program of its own. The technology to evaluate is therefore Privacy Rings directly. The following is from Helius's documentation, read 4 December 2026.

| Property | What the documentation says |
|---|---|
| Default Ring | Asset and amount are "Private. Encrypted onchain." Sender and recipient are "Public." It is permissionless, with "No auditor visibility". |
| Custom anonymous Ring | Asset, amount, sender and recipient are private within the ring. "A relayer submits transfers from anonymous Rings, so the public ledger does not reveal the source private wallet." The Custom Ring's program identifier stays public. |
| Entering and leaving | Deposits from and withdrawals to public accounts reveal asset, amount, sender and recipient. |
| Mainnet status | A documentation summary dated 3 December 2026 says the permissionless ring "is live on Solana mainnet". The endpoints are listed under a "Beta Endpoints" heading. "Custom Rings are currently being audited, with a target mainnet release in Q4 2026." |
| Audits | Certora (October 2026), OtterSec (November 2026) and zkSecurity (August 2026), scope "Solana Privacy Program and circuits". The reports were not opened. Custom Ring audits "are expected to conclude December 2026." |
| Trusted setup | Completed 2 November 2026, with 15 accepted contributions per circuit, according to the security page. |
| Tokens | "Rings support SOL, SPL tokens, and Token-2022 tokens." A mainnet interface account for the USDC mint is listed. |
| Calls from other programs | "Other programs can invoke SPP through CPI to execute private state transitions", within Solana's limits including a call depth of 5. |
| Proof generation | "Proofs are generated server-side using GPUs, or can be generated locally." By default the RPC provider generates the proof. |
| Custom Ring controls | Whitelist, blocklist, freeze, co-signing, permanent delegate, auditor access with a view key, and pause. |
| SDKs | TypeScript `@heliuslabs/spr` (documented version 0.9.0-alpha) and Rust crates (0.10.0), including a "Program SDK". |

**What the documentation does not provide.** No account lists, instruction layouts or worked example for a third-party program calling in. The escrow and swap example repositories returned "not found". There is no documented way for an ordinary program-owned token vault to hold or move private balances. The trust placed in the default server-side prover is not explained.

### 25.5 Assessment: what a privacy layer can and cannot add to Trayse

This is technical analysis in this document, **[Proposed]**, and should be challenged in engineering.

1. **Individual trade sizes cannot be hidden while the AMM's state is public.** The AMM prices from public share counts. Every trade changes those counts, and the change reveals the trade's size and direction. Hiding the token transfer does not hide the trade. Hiding trade sizes would need an AMM whose state is itself encrypted, which is outside anything discussed.
2. **Identity privacy conflicts with per-wallet approval.** The access model works by the program checking an approval record for the signing wallet. That requires the wallet to be visible. Hiding who trades would need a proof of membership that does not reveal which member, which is a different and larger design.
3. **What is realistically achievable: unlinking a trading wallet from a person's main wallet.** A trader could fund a fresh wallet through an anonymous Custom Ring, so observers cannot connect it to their known wallet. The creator approves the fresh wallet, knowing socially whose it is. Outsiders see activity by an address they cannot attribute. This depends on Custom Rings reaching mainnet.
4. **The Default Ring alone adds little here.** It hides amounts in transit but keeps sender and recipient public, and entering or leaving the ring reveals the amount.

### 25.6 Proposed integration

- Offer an optional "fund a trading wallet privately" path in the application: deposit from the main wallet into a ring, transfer privately, withdraw to a fresh wallet used only for Trayse.
- Leave the Markets program unchanged. Vaults remain ordinary program-owned USDC accounts. Access control is unaffected.
- State plainly in the interface what this does and does not hide.

A deeper integration, in which market vaults hold private balances, is not proposed, for reason 1 above.

### 25.7 Proof of concept required **[Unverified]**

Before any privacy feature is promised:

1. On devnet, deposit USDC into a ring, transfer, and withdraw to a second wallet using the TypeScript SDK. Record what an observer can see at each step.
2. Repeat on mainnet with the Default Ring and small amounts.
3. When Custom Rings are available on mainnet, test an anonymous ring and confirm that the source wallet is not linkable.
4. Establish the cost per operation, the failure modes when the prover or RPC is unavailable, and what the prover learns.
5. Separately, obtain the actual interface for calls from other programs and assess whether any deeper integration is worthwhile.

### 25.8 If integration proves infeasible

The product ships its privacy claims at the access and content levels only.

- Private markets remain private in the sense that only approved wallets can trade and outsiders cannot read the question.
- The interface and the protocol site state that trades, positions and membership are visible on-chain.
- Users who want separation can still use a dedicated wallet funded however they choose; Trayse offers no built-in path.
- Nothing else in this specification changes.

---

## 26. Security and threat model

### 26.1 Assets to protect

1. Collateral in market vaults.
2. The integrity of outcomes.
3. The integrity of access control.
4. Private market content.
5. The integrity of templates and their history.
6. Keys: upgrade authorities, governance, arbiter, resolver, registrar, creator-admin.

### 26.2 Threats and controls

| # | Threat | Actor | Control | Residual risk |
|---|---|---|---|---|
| T1 | Creator declares a false outcome | Creator | Cannot post outcomes; explicit creator rejection; rules fixed at registration | None by this route |
| T2 | Creator writes rules that favour them | Creator | Templates; review of custom rules; rules visible before trading | A custom rule that passes review but hides an edge |
| T3 | Creator changes rules after trading starts | Creator | Registration is immutable | None |
| T4 | Operator posts a false outcome | Trayse insider, or thief of the resolver key | Evidence hash; dispute window; arbiter correction; key removal; hardware-backed signing limited to one instruction | A colluding resolver and arbiter cannot be stopped in the initial model |
| T5 | Operator never posts | Trayse | Expiry to void; maximum ruling period | Traders get refunds, not the true outcome |
| T6 | Unapproved wallet trades a private market | Outsider | Program access check with derived account addresses | None by direct call |
| T7 | Approved member lets others trade through their wallet | Member | Not preventable; the creator approved that wallet | Accepted |
| T8 | Backend compromise | External attacker | Backend has no fund-moving key; online keys are narrow | Private content leak; forged registrations of validly-formed markets; wrongly granted creator status, reversible by admin |
| T9 | Registrar key stolen | External attacker | Can approve registrations only; governance replaces it | Registrations with parameters that should have failed validation; resolver escalates or voids them |
| T10 | Creator-admin key stolen | External attacker | Can only grant or revoke creator status; admin replaces it and revokes | Unvetted creators until detected |
| T11 | Upgrade authority abused or stolen | Insider or attacker | Multisig; announced upgrades; ideally a delay before upgrades take effect | Total, if the multisig is compromised. This is the system's root of trust |
| T12 | Arithmetic error drains a vault | Anyone | Rounding against the trader; direct solvency assertion after every trade; bounded prices; tested math; audit | Undiscovered defects |
| T13 | Duplicate or replayed outcome submission | Anyone | State check allows one submission; transactions cannot be replayed on Solana after their blockhash expires | None |
| T14 | Replay of a sign-in signature | Phishing site | Domain, nonce and expiry in the signed message | Users who sign on a look-alike domain that proxies in real time |
| T15 | Sandwiching a trade | Anyone who can order transactions | Slippage limits; restricted participants in private markets | Up to the slippage allowance |
| T16 | Trading on a result already known | Anyone | Cut-off at event start; void if the event starts before the cut-off | Events with no clear start |
| T17 | Dispute spam to freeze payouts | Anyone | Bond forfeited on confirmation | Well-funded griefing for the length of the ruling period |
| T18 | Wrong data from a provider | Provider | Confirmation delay; second source; escalation; dispute window | Both sources wrong together |
| T19 | Access-request flooding | Outsider with a leaked link | Rate limits; rotation; bulk reject by link | Nuisance |
| T20 | Private content read by staff | Insider | Role-based access; logged reads; encryption at rest | Trusted staff |
| T21 | Sybil creators | Applicant | X account age and followers; one X account per wallet; human approval; bond if adopted | Purchased X accounts |
| T22 | Fake evidence bundle served | Attacker on storage | On-chain hash; verification in the client | None if the client verifies |
| T23 | Substituted resolution record at settlement | Anyone | Markets program checks owner, stored address and state | None |
| T24 | Void exploited for profit | Trader anticipating a void | Capped cost-basis refund: nobody receives more than they paid | None by this route |

### 26.3 Privilege separation

- Seven authorities with distinct scopes (21.7). No single online key can move funds, post an outcome and grant access.
- Resolver and arbiter are held by different people where staffing allows, so one person cannot post and then confirm their own outcome.
- People who hold resolver or arbiter keys do not trade markets they may resolve. This is policy, logged and reviewed, not something the program can enforce.

### 26.4 Key management

| Key | Storage | Rotation |
|---|---|---|
| Upgrade authorities | Multisig with hardware wallets | By multisig vote |
| Governance, arbiter, application admin | Multisig with hardware wallets | By multisig vote |
| Resolver | Hardware-backed signing service with a policy that only signs `post_outcome` for the Resolution program | Add the new key on-chain, then remove the old; a standby key is registered in advance |
| Registrar, creator-admin | Managed secret store in the backend environment | On a schedule and on any suspicion; changed through configuration by multisig |
| Data provider and X credentials | Managed secret store | On a schedule |

### 26.5 Vault security

- One vault per market. A defect affecting one market's accounting cannot draw on another market's funds.
- The vault's authority is a program-derived address. No private key exists for it.
- Every outgoing transfer is one of: sale proceeds, redemption, refund, creator leftover, fee share. Each is bounded by recorded entitlements.
- The solvency assertion runs after every trade.

### 26.6 Pausing and emergency procedures

| Control | Scope | Does not affect |
|---|---|---|
| Application pause | New markets, funding, buying | Selling, redeeming, refunds, withdrawals |
| Resolver removal | One resolver key | Records already Final |
| Arbiter review | One posted outcome | Other markets |
| Template deprecation | New registrations on that version | Existing markets |
| Program upgrade | Everything | n/a |

The pause deliberately cannot stop selling. If a defect is found in the sale path itself, the only remedy is a program upgrade by the multisig. That trade-off follows from principle P9 and should be confirmed by the founder and by auditors.

### 26.7 Audit

Both programs should be audited by an independent firm before holding real funds. No audit has been arranged. Until then, any mainnet deployment carries unaudited-code risk and should say so.

### 26.8 Operational monitoring

- Vault balance against recorded reserve and fees for every market, continuously.
- Solvency margin per market.
- Resolution jobs overdue against their earliest resolution time and approaching their deadline.
- Outcomes posted outside the resolver worker's own job log, which would indicate key misuse.
- Disputes opened and their age.
- Indexer lag.
- Use of every privileged key.
- Unusual approval volumes or request floods.

---

## 27. Invariants and acceptance criteria

Each invariant is stated so it can be tested. Tests are program-level unless marked otherwise. "Rejected" means the transaction fails and no state changes.

### INV-1. The vault can always cover the largest possible payout

- **Statement.** After every instruction, for every market: reserve ≥ the largest share count across outcomes; and vault token balance ≥ reserve + accrued fees − amounts already paid out of them.
- **Accept.** Randomised sequences of buys and sells across outcomes, including extreme prices, never violate either condition. Settling on any outcome pays all winners in full and leaves a non-negative creator leftover.
- **Negative and adversarial.** Many minimum-size trades alternating buy and sell do not reduce reserve below the cost function. A trade that would push a price past the bound is rejected. A forced arithmetic overflow is rejected, not wrapped.
- **Boundary.** Two outcomes and the maximum outcome count; smallest and largest allowed funding; all shares on one outcome.

### INV-2. Market rules cannot change once the market is funded

- **Statement.** No instruction modifies a registration's template, version, parameter commitment, declared creator, outcome count or timing, or a market's visibility, channel, resolution address or liquidity parameter, after funding.
- **Accept.** Enumerate every instruction of both programs; for each, the listed fields are byte-identical before and after.
- **Negative.** A second `register_resolution` for the same integrator and market reference is rejected. No instruction exists that accepts new values for these fields.
- **Adversarial.** A creator attempts to create a second market pointing at the first market's registration: rejected, because the registration is created inside `create_market`.

### INV-3. The creator cannot submit their own market's resolution

- **Statement.** `post_outcome` fails if the signer equals the registration's declared creator, regardless of resolver-set membership.
- **Accept.** With the creator's key added to the resolver set in a test, submission on their own market is rejected; the same key succeeds on another creator's market.
- **Negative.** A non-resolver creator is rejected by the resolver-set check.
- **Adversarial.** The declared creator cannot be set to a different key than the `create_market` signer.

### INV-4. Unapproved wallets cannot trade private markets, even by direct program call

- **Statement.** `buy` on a private market succeeds only for the creator or a signer with an approved record for that market or its channel.
- **Accept.** Approved member buys successfully. The test client constructs transactions directly, with no interface.
- **Negative.** No approval account supplied; another wallet's approval; an approval for another market; an approval for another channel; a record with status removed or revoked; an account not owned by the program made to look like an approval. All rejected.
- **Boundary.** Approval granted in the same block as the purchase, after it in the same transaction: the purchase placed first fails, placed second succeeds.

### INV-5. No trading after market closure

- **Statement.** `buy` and `sell` fail when the clock is at or after the trading cut-off.
- **Accept.** A trade one second before the cut-off succeeds; at the cut-off, fails.
- **Negative.** No instruction changes the cut-off.

### INV-6. No payout before the outcome is final

- **Statement.** `redeem`, `claim_refund`, `withdraw_liquidity` and `claim_fees` fail unless the resolution record is Final, or for `withdraw_liquidity`, the market is cancelled.
- **Accept.** Each fails in states Registered, OutcomePosted and Disputed; each succeeds after Final as appropriate.
- **Adversarial.** A look-alike account not owned by the Resolution program, in state Final, is rejected. A Final record belonging to a different market is rejected.

### INV-7. Removed members can exit and be paid

- **Statement.** After removal, a holder can sell while the market trades, redeem after resolution, and claim a refund after a void.
- **Accept.** Remove a member holding a position; each of the three succeeds in the corresponding state; `buy` is rejected.
- **Boundary.** Removal while a sale is in flight; removal after the cut-off; removal and re-approval.
- **Interface test.** The removed member can still open the market page and resolution view for markets where they hold a position.

### INV-8. Backend systems cannot withdraw from vaults

- **Statement.** No key held by any backend service is accepted as the authority for any vault transfer.
- **Accept.** With the registrar and creator-admin keys, attempt every instruction: none moves vault funds to a destination of the signer's choosing.
- **Review.** Deployment inventory lists every key in backend environments; none is an upgrade authority, an admin, or a multisig member.

### INV-9. Resolver permissions cannot withdraw funds or alter markets

- **Statement.** A resolver key can only execute `post_outcome`.
- **Accept.** With a resolver key, every other instruction in both programs is rejected or has no privileged effect.
- **Adversarial.** A resolver posts an out-of-range outcome index: rejected. A resolver posts before the earliest resolution time: rejected. A removed resolver posts: rejected.

### INV-10. Resolution references the attached template version

- **Statement.** `post_outcome` fails unless the supplied template identifier and version equal those stored in the registration.
- **Accept.** Correct version succeeds; any other version of the same template, and any other template, is rejected.
- **Off-chain test.** The resolver worker loads its module by the registration's template version, not "latest". Deprecating a template does not change how existing markets resolve.

### INV-11. Rounding never creates a deficit

- **Statement.** For any trade, the amount credited to reserve is at least the exact cost; the amount paid out is at most the exact proceeds, payout or refund.
- **Accept.** Property tests comparing program results with a high-precision reference: every difference has the vault-favouring sign.
- **Boundary.** One-unit trades; trades at the price bounds; refund factor just below 1; the last claimant on a voided market can still be paid.

### INV-12. Duplicate or invalid resolution submissions are rejected

- **Statement.** A registration accepts exactly one `post_outcome`. Invalid submissions change nothing.
- **Accept.** Second submission rejected. Two submissions racing in the same slot: exactly one succeeds.
- **Negative.** Missing evidence hash; void with a reason code the template does not allow; submission on a Cancelled or Final record.

### INV-13. Public and private markets obey their own access policies

- **Statement.** Any signed-in wallet can buy in a public market. Only approved wallets can buy in a private one. Visibility never changes.
- **Accept.** A wallet with no approvals buys in a public market and is rejected in a private one.
- **Negative.** No instruction changes visibility. A public market cannot be assigned a channel.
- **Backend test.** Private markets never appear in discovery, search, public profiles or the explorer's content fields, for any caller without access. Unauthorised requests for a private market return "not found".

### INV-14. A market cannot exist without a registration, and rules are approved before trading

- **Statement.** Every Market account references a Resolution record created in the same instruction. `buy` is impossible before funding, and funding is impossible before the registration exists.
- **Accept.** No sequence of instructions yields an Open market whose resolution record is absent or not in state Registered.
- **Negative.** Registration with an expired or mismatched approval is rejected. Registration on a deprecated template is rejected.

### INV-15. Links never grant access

- **Statement.** No backend action changes on-chain approval state.
- **Accept.** Resolving a token, creating a request, rotating and revoking a link produce no transactions. Rotating or revoking leaves every approval record and pending request unchanged.
- **Negative.** A rotated or revoked token returns the generic invalid response with no market information.

### INV-16. Funds are never permanently stuck

- **Statement.** For any market, some sequence of permissionless or holder-signed instructions returns every holder's entitlement, even if Trayse's services are offline.
- **Accept.** With the backend, resolver and arbiter all stopped: after the resolve deadline anyone expires the record, and holders claim refunds. With a dispute opened and no ruling: after the maximum ruling period the record is voided and holders claim.

### INV-17. Private content is served only to those entitled

- **Statement.** Question text, rules, parameters and evidence of a private market are returned only to the creator, wallets with an approved record, wallets holding a position, and logged staff roles.
- **Accept.** Each role receives or is refused content as stated. A removed member with no position is refused; with a position, is served that market only.


---

## 28. Business model and incentives

**No fee, price or revenue arrangement is confirmed.** Everything in this section is **[Proposed]** or open.

### 28.1 Money flows

```mermaid
flowchart LR
  T[Traders] -- "trade amounts + trading fee" --> V[Market vault]
  C[Creator] -- "liquidity funding" --> V
  V -- "payouts / refunds" --> T
  V -- "leftover liquidity + creator fee share" --> C
  V -- "application fee share" --> A[Trayse application]
  A -- "resolution fee (proposed)" --> P[Trayse protocol]
  X[External integrators] -- "resolution fee (proposed)" --> P
  D[Disputers] -- "bond, forfeited if the outcome is confirmed" --> P
  P -- "data licences, resolver operations, reviewers" --> O[Operating costs]
```

### 28.2 Elements

| Element | Proposal | Status |
|---|---|---|
| Trading fee | A percentage of the USDC side of each trade in the application | Rate not set |
| Creator revenue share | A share of trading fees on the creator's markets, released when the market is final | Split not set. Reference point from research: the pm-AMM's 2% split equally |
| Application revenue | The remaining share of trading fees | Not set |
| Protocol resolution fee | A flat fee per registered market, varying with the template's resolver mode (on-chain verified, automatic, manual). Charged to integrators at registration; the application pays it from its fee share | Not decided. A percentage of an external integrator's volume is not proposed because the protocol cannot observe it reliably |
| Liquidity funding | The creator funds it and bears the loss | Proposed |
| Creator incentives | Fee share; recovery of unspent liquidity. Nothing further | Open |
| Liquidity provider incentives | None beyond the creator's fee share. Member-provided liquidity is not designed | Open |
| Sponsored liquidity | A sponsor, such as a community treasury or brand, pays for a stated depth on a market. The cost can be quoted in advance because the AMM's worst-case loss is known | Idea from research; no demand evidence |
| Dispute bonds | Forfeited bonds go to the protocol and offset review costs | Amount not set |
| Creator bond | Refundable deposit forfeited for rule breaches | Optional; amount not set |
| Developer integrations | Free access to documentation, SDK and devnet; fee per mainnet resolution | Open |

### 28.3 Costs the protocol must cover

- Data licences. Enterprise sports data providers publish no prices; this is likely the largest cost and it is unknown.
- A Pyth API key for price templates.
- Human reviewers for escalations, custom-rule markets and disputes.
- Signing infrastructure, RPC, storage.
- Audits.
- X API reads for creator verification (about $0.01 each).

### 28.4 The creator's economics, stated honestly

A creator's result on one market is: fee share, minus the liquidity loss, which is at most the funding. Under LMSR the loss tends to be largest when the market moved decisively, so a creator who funds a market that turns out one-sided will often lose most of the funding. Fees must exceed that for market creation to pay for itself. No modelling of typical volumes has been done. The research report notes that pitching creator markets on monetisation is weak; the supportable pitch is trusted resolution and community engagement.

### 28.5 Why the protocol does not depend on the application

- The registry, registration, outcome and evidence interfaces are usable by any Solana program.
- Revenue per resolution is independent of who runs the trading.
- The realistic first external users, per the research, are permissionless venues and builders who have no resolution layer today.
- The application remains valuable as proof that the interfaces carry real markets.

Whether any external builder will pay for resolution is unvalidated.

---

## 29. Operations and administration

### 29.1 Roles

| Role | Responsibilities | Tools |
|---|---|---|
| Template author | Write specifications and resolver modules | Authoring workspace; replay tests |
| Template reviewer | Check wording, edge cases, sources and licences; recommend approval | Review checklist |
| Protocol governance | Register and deprecate templates; manage resolver keys; set configuration | Multisig |
| Resolver operator | Watch the job queue; handle escalations; produce reasoned decisions with evidence | Admin console; signing requests |
| Arbiter | Rule on disputes with written reasons | Dispute case view; multisig |
| Market reviewer | Approve or return custom-rule markets | Review queue |
| Creator administrator | Decide creator applications; revoke status | Application queue |
| Application admin | Configuration; pause; abuse actions | Multisig; admin console |
| On-call engineer | Respond to alerts | Monitoring; runbooks |

At the start several roles will be held by the same few people. The separation that must hold from the first day: whoever resolves a market does not rule on its dispute, where staffing allows; and no one resolves or rules on a market they hold a position in.

### 29.2 Procedures

**Template approval.** Draft, internal review against the checklist, replay against past events, licence confirmation for each source, governance registration on-chain, publication on the website.

**Creator applications.** Automatic checks, human decision, on-chain grant, notification. Declines give the reason.

**Escalated resolutions.** The operator receives the collected data and the template's edge-case rule, consults official sources, writes the decision and reasoning, attaches documents, and requests the signature. A second person confirms before signing where staffing allows.

**Disputes.** Acknowledge, review within a stated period, rule with written reasons, publish reasons with the record.

**Abuse.** Remove a public market from discovery; revoke a creator; rate-limit or block request floods. None of these blocks holders from exiting. The list of prohibited market subjects is not defined and needs a decision.

**Incidents.**

| Incident | First response |
|---|---|
| Suspected program defect | Pause new activity; assess whether exit paths are affected; prepare an upgrade through the multisig; communicate |
| Resolver key compromise | Remove the key; open arbiter review on every outcome it posted that is not yet final; rotate to the standby key |
| Wrong outcome discovered before final | Arbiter review; correct or void |
| Wrong outcome discovered after final | No on-chain remedy. Final means final. Public post-mortem. Whether Trayse compensates is a policy decision not yet made |
| Data provider outage | Secondary source; escalation; template's source-unavailable rule |
| Backend breach | Rotate online keys; assess exposure of private content; notify affected creators |

### 29.3 Staff conduct rules **[Proposed]**

- Staff with resolver, arbiter or reviewer access do not trade markets they may act on.
- All privileged actions and all reads of private content are logged and reviewed.
- Written reasons accompany every manual resolution and every ruling.

---

## 30. Risks and limitations

### 30.1 Technical uncertainties

| # | Uncertainty | What resolves it |
|---|---|---|
| U1 | Whether any useful integration with Helius Privacy Rings is possible, and what it would hide given the analysis in 25.5 | The proof of concept in 25.7 |
| U2 | Whether Custom Rings reach mainnet as scheduled | Helius's release |
| U3 | **Answered 6 December 2026: yes.** LMSR in Q64.64 fixed point (`crates/trayse-lmsr`), with exp and ln rounded in a declared direction and no floating point, fits Solana's compute limits. Measured on SBF: the worst buy with 8 outcomes and every safety check costs 40,569 compute units, about 20% of the 200,000 per-instruction limit; the worst sell is 36,400. With 2 outcomes a buy costs about 17,900 and a sell about 14,600. Precision: against an 80-digit reference over 521,664 points, no exp or ln result lies on the wrong side of the true value; ln is within 1.2·10^-15 relative, e^x within 2.9·10^-18. Every quote errs in the vault's favour by at most about 2 base units (0.000002 USDC), and 29,581 reference trades show no violation. The browser build and the on-chain build return identical quotes. Proposed choices that came with it: a 1% / 99% price band on buys only (sells are never blocked, P9), and buys above 14·b are refused | Answered by the prototype; figures in `crates/trayse-lmsr/README.md` |
| U4 | **Answered 7 December 2026: yes, for the allowlisted crypto feeds.** Pyth's historical endpoint returned, for 18 of 18 requests (BTC, ETH, SOL; 1 hour to 7 days back; whole and odd seconds), the update with `prev_publish_time < T ≤ publish_time`, published at exactly `T`; these feeds publish every second (`docs/research/pyth-timestamp-proof.md`). The Resolution program's `resolve_with_pyth` checks the owner (Pyth Core or Core Compatible receiver), the discriminator, verification level Full, the feed, `expiry ≤ publish_time ≤ expiry + 300 s` and `prev_publish_time < expiry`, then compares `price × 10^exponent` with the strike exactly (13,889 compute units). Still to observe: posting a real update through the receiver on devnet (Phase 2.5.3). Non-crypto feeds remain blocked on U11 | Reading the SDK source and a prototype |
| U5 | How many outcomes a market can support | Account-size and compute measurements |
| U6 | Whether the capped cost-basis refund is acceptable to users when the factor falls below 1 | Simulation; founder decision |
| U7 | **Decided 8 December 2026 (founder): co-signature.** The registrar co-signs the `register_resolution` transaction (§21.2). Ed25519 signed approval messages stay a later option, to revisit when external integrators build their own transactions or approvals must be issued ahead of time | Closed |
| U8 | Cost of approvals at scale: each approval creates an account the creator pays for | Measurement; possibly a more compact membership structure for large channels |
| U9 | Whether evidence bundles may include raw provider data | Provider licence terms |
| U10 | Whether Polymarket rule text, clarifications and UMA dispute records can be retrieved completely, and on what terms they may be reused and republished, for the evaluation in 12.9 | Reading the data sources' documentation and terms; a trial retrieval |
| U11 | Partly answered 4 December 2026: equity and metal feeds follow market hours and Pyth publishes a machine-readable schedule (14.2). Still open: what Pyth Core feeds publish while a market is closed, and whether a carried-forward price can be told apart on-chain in `PriceUpdateV2`. Blocks templates on non-crypto feeds only | Pyth Core documentation or SDK source; observing a Core equity feed over a weekend |
| U12 | Whether the two permitted model uses at resolution in 12.10 add value: how often evidence gathering finds quotes that pass verbatim verification, and how often a blind second opinion catches a reviewer error versus raising false alarms. No model decides outcomes whatever the answer | A prototype scored against the 12.9 evaluation set |
| U13 | [Proposed] 8 December 2026, from Outcome's published price-market method: whether price templates should settle on a time-weighted average of Pyth prices over a short window before expiry (for example 60 s) instead of the first single update at or after expiry, so one brief wick cannot flip a short market. Needs: whether Pyth's Solana receiver can post and verify a TWAP update on-chain, a new template version (the averaging window becomes a registered term) and changes to `resolve_with_pyth`. Not for the hackathon build | Pyth documentation and receiver SDK source for TWAP updates; a devnet trial |

### 30.2 External dependencies

| Dependency | Risk |
|---|---|
| Sports data provider | None selected. Pricing unpublished for enterprise options. Licence terms for settlement and for republishing evidence unknown. API-Football's terms could not be read. Sofascore's position is not established |
| Pyth | The off-chain service needs a paid key since August 2026. Plan prices not found |
| Chainlink Data Streams | Availability and terms on Solana not verified |
| Helius | Likely RPC provider and the only identified privacy technology. Privacy endpoints are labelled beta |
| X API | Pay-per-use pricing that X states can change. Creator verification stops if access is lost |
| Solana network | Outages delay trading and resolution; cut-offs are clock-based and do not move |
| Wallets | Behaviour differences between wallets in message signing and transaction simulation |
| No external oracle network for non-price events on Solana | The research records Switchboard's wind-down. Decentralising the resolver means building a signer network, not adopting one |

### 30.3 Product validation gaps

- No community owner has been asked whether they want this. No creator has committed to run a market.
- No trader has been asked whether independent resolution changes their willingness to trade a creator's market.
- No builder has been asked whether they would integrate a shared resolution protocol. The research found no requests for one.
- Creator behaviour under manual approval is untested: whether creators with large audiences will approve wallets one by one.
- Liquidity economics are unmodelled: whether fee income offsets funding loss at realistic volumes.
- Template coverage is unproven: how much of what communities want to bet on can be expressed in templates with machine-readable sources. The evaluation in 12.9 would measure this for disputed public markets, not for what communities want.
- Competitors with funding exist in creator-run markets. What the other hackathon submissions are building is not visible.

### 30.4 Operational and regulatory risks

- **Centralised resolution.** In the initial model Trayse decides outcomes and rules on disputes. A wrong final outcome has no on-chain remedy.
- **Operational load.** Escalations, custom-market review and disputes need people. Volume beyond their capacity delays payouts.
- **Key compromise.** The upgrade authority is the root of trust.
- **Unaudited code** until an audit is completed.
- **Legal position.** The founder's view is that private markets among invited participants on a crypto platform face little regulation. The assessment recorded in planning disagrees: Trayse would run the pricing mechanism, hold collateral in its programs, take fees and decide outcomes, and regulators in several jurisdictions treat event contracts and wagering as regulated activities whatever the technology. A 2022 CFTC penalty against Polymarket of $1.4 million was cited from memory and has not been re-checked. Public markets, now in scope, are more exposed than private ones. The research report adds that approval gating may concentrate exposure on whoever approves participants; that is an inference needing legal review. **No legal research has been done.** Professional advice from a lawyer experienced in crypto and gaming is needed before real money is accepted. This is recorded once here and is not repeated elsewhere in the document.
- **Data licensing.** Using sports data without an appropriate licence is a contractual and legal risk separate from the above.

### 30.5 Limitations by design

- Rules cannot be fixed after funding, even when a mistake is found. The remedy is a void.
- Final outcomes cannot be changed.
- Liquidity cannot be added to a live market.
- Positions cannot be transferred.
- Privacy does not extend to trades, positions or membership.
- Automatic resolution exists only where a machine-readable source does.

---

## 31. Decision register

### 31.1 Confirmed decisions

| # | Decision |
|---|---|
| D1 | The product is named Trayse. Its domain is `trayse.tech`. |
| D2 | Trayse is built on Solana and submitted to the Solana Perps and Prediction Markets hackathon. |
| D3 | The target is the full product on mainnet with real users. No MVP framing; time is not a reason to cut scope. |
| D4 | The resolution protocol is the main product. The application is built on it as its first implementation and showcase. |
| D5 | Two surfaces: the protocol website at `trayse.tech`, with a route such as "Launch a Market" into the application; and the application. |
| D6 | Trayse builds its own Anchor program and its own AMM. The sponsor's pm-AMM is not used because it cannot restrict participants. |
| D7 | The protocol consists of a Solana program, a registry of pre-approved versioned templates, defined procedures and data sources per market category, an interface for markets to use it, a public resolution record, and integration tools for external builders. |
| D8 | Templates define the fields listed in 12.1. Different market types on the same event have different templates. |
| D9 | A market's rules are established and approved before it becomes active, and cannot change once it is funded. |
| D10 | The creator never submits or determines their market's outcome. An independent resolver does. The program rejects a submission signed by the creator. |
| D11 | The resolver's authority is limited to resolution. It cannot withdraw funds or arbitrarily manage markets. |
| D12 | Evidence is associated with each resolution and is independently inspectable. |
| D13 | The initial resolver is platform-operated and is described as such. |
| D14 | Every market in the application uses the protocol. |
| D15 | Third parties can create both public and private markets in the application. |
| D16 | The private access model in 10.3, all thirteen points. |
| D17 | One account type. Everyone starts as a trader with a wallet. Creator status is unlocked by eligibility, which includes Sign in with X. Traders never need X. Creator access is selective. |
| D18 | Creators may trade their own markets. |
| D19 | Question text, custom rules, link tokens and access requests are not placed on-chain. Template identifiers and versions, and the final outcome with an evidence reference, are. |
| D20 | The backend holds no key that can withdraw from vaults. |
| D21 | Restrictions never prevent legitimate selling, redemption or refund claims. |
| D22 | A privacy layer is to be added if integration is feasible. It is not claimed until demonstrated. |
| D23 | The primary user of the application is a creator running markets for their own community. |
| D24 | The $1,000 pm-AMM bounty is not pursued. |
| D25 | Development is authorised (4 Dec 2026). Build order: interfaces and invariant tests first, then one thin end-to-end path through every layer, then widen each layer to the full specification. This is an ordering, not a scope cut. |
| D26 | Two Solana programs: a Resolution program and a Markets program (was R1). |
| D27 | The AMM formula is LMSR (was R2). |
| D28 | Collateral is USDC (was R3). |
| D29 | Off-chain services (indexer, resolver worker, protocol API, signing service, application backend) are written in Rust. The web front ends are Next.js, React and TypeScript. PostgreSQL is the database. Replaces R30's TypeScript services. |
| D30 | First template set: crypto price at or above / below a level at a set time (Pyth, on-chain verified); football full-time match result; football total goals over/under; football both teams to score. Partly settles O6. |
| D31 | The hackathon submission runs on Solana mainnet, tested with real funds by the founder and a few friends. |
| D32 | The project runs on a zero budget: free tiers and self-hosting are preferred, and any unavoidable cost is stated before it is relied on. No X developer app exists yet. |
| D33 | Brand identity (6 December 2026, founder's direction; replaces the earlier "Tally" pick the same day). **Look:** clean, in the manner of Base, Kalshi and Polymarket: white space, ink text and one green. **Colour:** Trayse Green `#25C98F`; text on green is ink; green text uses `#0A7D57`. **Logo:** the word TRAYSE in Outfit Black, white on green or green on white; the T alone as the icon. **Type:** Outfit (display), Geist (interface), Geist Mono (numbers), Geist Pixel (accents), all SIL OFL. Satoshi is excluded because its licence forbids repository redistribution and subsetting; New Black is paid. Details: `docs/design/brand/guidelines.md`. |
| D34 | Colour system approved at brand gate B3 (7 December 2026). Trayse Green `#25C98F` with its green and neutral scales; Yes green and No red; warning amber and info blue; and eight outcome colours in fixed order (green, blue, magenta, amber, violet, cyan, lime, indigo) with dark-theme steps. Every text pair passes WCAG 2.2 contrast, and the outcome palette passes the `dataviz` colour-blind validator in both themes. Outcomes are always labelled by name. Values: `brand/tokens/trayse.css`; rules: `docs/design/brand/guidelines.md` §4. |

### 31.2 Recommended but not approved

| # | Topic | Recommendation | Section |
|---|---|---|---|
| R1 | Program structure | Two programs: Resolution and Markets. **Approved: D26** | 7.5 |
| R2 | AMM formula | LMSR. **Approved: D27** | 16.4 |
| R3 | Collateral | USDC. **Approved: D28** | 16.1 |
| R4 | Outcomes per market | Two to eight | 16.1 |
| R5 | Liquidity | Creator-funded, fixed for the market's life | 16.3 |
| R6 | Trading fee and split | Set a rate and a creator/application split; fees held until final | 16.7 |
| R7 | Protocol resolution fee | Flat per registration, by resolver mode | 28.2 |
| R8 | Void refunds | Cost basis, capped pro rata; fees join the refund pool | 16.9 |
| R9 | Positions | Non-transferable records | 16.10 |
| R10 | Rounding | Always in the vault's favour | 16.11 |
| R11 | Creator thresholds | X account ≥ 6 months, ≥ 1,000 followers, badge as a plus, human approval | 8.4 |
| R12 | Creator bond | Optional, refundable | 8.4 |
| R13 | Visibility | Fixed at funding | 10.5 |
| R14 | Channels | Private markets only; one channel per market; owner-only market creation | 10.4, 10.5 |
| R15 | Approval modes | Manual only for now; invite codes and follower auto-approval not adopted | 10.5 |
| R16 | Follows | In-application; notifications and quick requests only | 10.5 |
| R17 | Dispute window | 24 to 48 hours, per template | 13.5 |
| R18 | Who may dispute | Anyone with a bond at protocol level; offered to holders in the application | 13.5 |
| R19 | Dispute rounds | One ruling, then final | 13.5 |
| R20 | Liveness safeguards | Expiry to void after the resolve deadline; void after a maximum ruling period | 11.2, 17 (Flow 16) |
| R21 | Custom-rule markets | Supported through a reviewed template family, manual resolution | 12.7 |
| R22 | Registration approval | Registrar approval for templates needing off-chain validation; permissionless for on-chain-verifiable templates | 11.3 |
| R23 | Integrator registration | Open self-registration with rate limits | 21.2 |
| R24 | Draft and In review | Backend-only states | 16.2 |
| R25 | Cancellation | Only while no shares are outstanding | 15.4 |
| R26 | Redemption deadline | None | 16.9 |
| R27 | Evidence disclosure for private markets | Content to those who can see the market; hash public | 13.4 |
| R28 | Decentralisation path | The four stages in 13.8 | 13.8 |
| R29 | Privacy scope | Optional private funding of a trading wallet; no change to vaults | 25.6 |
| R30 | Application stack | Next.js, React, TypeScript, PostgreSQL, indexer, resolver worker. **Superseded by D29 (Rust services)** | 20.1 |
| R31 | Application address | A subdomain of `trayse.tech` | n/a |
| R32 | Staff conduct | No trading on markets staff may act on | 29.3 |
| R33 | Historical dispute evaluation | Replay the frozen template set and wording check against disputed Polymarket markets and a control set; publish the results and data | 12.9 |
| R34 | Question admission | Questions generated from fields; source capability declarations; compatibility check, on-chain for permissionless templates; edge-case pass; resolution tiers 0 to 3 with size caps on 2 and 3; declined questions given a reason; no model decides an outcome, with model use at resolution limited to verified evidence gathering and a blind second opinion | 12.10 |

### 31.3 Decisions still needed

| # | Decision | Blocks |
|---|---|---|
| O1 | Approve or change R1 to R34 | Most of the build |
| O2 | Fee rate, creator split, protocol resolution fee | Program configuration; creator-facing copy |
| O3 | Minimum liquidity funding and minimum trade size | Program configuration |
| O4 | Dispute bond amount, window length, maximum ruling period | Protocol configuration |
| O5 | Sports data provider and second source | Every sports template |
| O6 | First template set: which football market types, which other categories | Template authoring |
| O7 | Whether custom-rule markets are supported, and so whether tiers 2 and 3 in 12.10 exist | Review tooling; wording checker |
| O8 | Whether public markets need any review beyond template validation; the list of prohibited subjects | Abuse policy |
| O9 | Whether integrator registration is open or approved | Developer onboarding |
| O10 | Whether the protocol has its own name distinct from the application | Website and documentation |
| O11 | Where evidence and specifications are stored permanently | Evidence design |
| O12 | Notification channels beyond in-application | Notification service |
| O13 | Compensation policy for a wrong final outcome | Operations |
| O14 | Jurisdictions served and any eligibility checks on traders | Legal advice first |
| O15 | Audit firm and scope | Mainnet readiness |
| O16 | Whether "approved but unfunded" is shown as its own state | Interface |
| O17 | Whether the trading pause should be able to stop selling in an emergency | Security design |
| O18 | Open-interest caps for tiers 2 and 3 | Program configuration; tier 2 and 3 markets |
| O19 | Who may act as a named judge in tier 3, and how they are vetted | Tier 3 markets |

### 31.4 Superseded ideas

These were raised earlier and are **not** requirements. They are listed so they are not revived by accident.

| Idea | Replaced by |
|---|---|
| An application-first product with resolution as a feature | Protocol-first (D4) |
| All markets private | Public and private markets (D15) |
| Friend groups as the primary user | Creators running markets for their communities (D23) |
| The creator states the outcome and the platform approves it | The creator never states the outcome (D10) |
| A link grants access to anyone who opens it | A link allows a request only (D16) |
| Access for anyone who follows the creator on X | Not used. X has no direct follow check, the data is costly, and anyone can follow anyone |
| Separate account types for creators and traders | One account type (D17) |
| Using the sponsor's pm-AMM | Own AMM (D6) |
| Integrating Gloam's privacy directly | Gloam has no Solana program of its own; evaluate Helius Privacy Rings (section 25) |
| Sofascore as the default sports data provider | No provider selected; Sofascore's licensing is not established |
| Switchboard as a future resolution network | Removed after research recorded its wind-down |
| MVP or devnet-only framing | Full mainnet product (D3) |
| Refunding each trader's net payment on a void | Shown to be insolvent in some cases; capped cost-basis refund recommended (16.9) |

---

## 32. Recommended implementation sequence

Ordered by dependency. This is a sequence, not a schedule, and no item here is authorised to start; development begins only on the founder's instruction.

| Step | Work | Depends on | Outcome |
|---|---|---|---|
| 1 | Founder decisions on section 31.2 and 31.3, at least O1 to O7 | n/a | A fixed scope |
| 2 | Proofs of concept, in parallel: LMSR fixed-point arithmetic and compute cost (U3); on-chain Pyth verification at a timestamp (U4); Privacy Rings funding path (U1); sports data provider evaluation and licence terms (O5) | Step 1 | Each uncertainty resolved or the design adjusted |
| 3 | Template specification format, canonical hashing, and the first template set written and reviewed | O5, O6 | Approved specifications ready to register |
| 4 | Resolution program: registry, registrations, outcomes, disputes, finalisation, expiry; full invariant tests | Steps 1, 3 | The protocol on devnet |
| 5 | Markets program: creator status, channels, approvals, markets, AMM, settlement; full invariant tests including direct-call access attacks | Steps 2, 4 | The trading layer on devnet |
| 6 | Resolver worker, signing service, evidence storage, escalation tooling | Steps 3, 4 | Markets resolve end to end on devnet |
| 7 | Protocol API, TypeScript SDK, Rust crate, example integration | Step 4 | An external program can register and settle |
| 8 | Backend, database, indexer | Steps 4, 5 | Read model and private content |
| 9 | Application front end: trader and creator surfaces | Steps 5, 8 | Usable application on devnet |
| 10 | Protocol website: overview, template library, explorer, documentation | Steps 3, 7 | `trayse.tech` |
| 11 | Admin console: applications, review, escalations, disputes, audit log | Steps 6, 8 | Operable system |
| 12 | Security review and independent audit of both programs; fixes | Steps 4, 5 | Audit report |
| 13 | Key ceremonies: multisigs, resolver key, standby key | Step 12 | Production authorities |
| 14 | Legal advice on real-money operation and served jurisdictions | Can start at step 1 | A go or no-go and any required controls |
| 15 | Mainnet deployment of both programs; registration of templates | Steps 12, 13, 14 | Live protocol |
| 16 | First creators onboarded; first public and private markets with real participants | Step 15 | Evidence for the "real user" question |
| 17 | First external integrator | Steps 7, 15 | Evidence that the protocol stands apart from the application |
| 18 | Resolver independence, stages 2 onward | Step 15 | Reduced reliance on Trayse |

Steps 16 and 17 address the largest gaps named by the research: no real community owner and no demonstrated integrator. Finding candidates for both can begin immediately, since it needs no code.

The historical dispute evaluation (12.9, R33) needs no program code. Data collection and classification can start once U10 is checked. Scoring must wait until step 3 freezes the first template set and the wording check.

---

## 33. Glossary

| Term | Meaning |
|---|---|
| AMM | Automated market maker. A program that holds funds and always quotes a price to buy or sell each outcome. |
| Anchor | The standard framework for writing Solana programs in Rust. |
| Approval record | An on-chain record that a specific wallet may trade a specific private market or any market of a specific channel. |
| Arbiter | The protocol authority that rules on disputed outcomes. |
| Channel | A creator's standing list of approved wallets. Private markets assigned to it are tradable by all its members. |
| Collateral | The asset traders pay in and are paid out in. Proposed: USDC. |
| Commitment | A hash stored on-chain that fixes some content without revealing it. A salted commitment includes a random value so the content cannot be guessed. |
| Cost basis | What a holder paid for the shares they still hold. |
| Creator | An account that has passed eligibility and can create markets and channels. |
| Cut-off | The fixed time after which a market cannot be traded. |
| Dispute window | The period after an outcome is posted during which it can be challenged. |
| Evidence bundle | The data and reasoning behind an outcome, stored off-chain with its hash on-chain. |
| Final | The state of a resolution record whose result can no longer change. |
| Integrator | An application that registers markets with the protocol. The Trayse application is the first. |
| Invitation link | A URL carrying a secret token that lets its holder request access to a private market or channel. |
| Liquidity parameter (`b`) | The LMSR setting that determines how much prices move per trade and the funder's maximum loss. |
| LMSR | Logarithmic market scoring rule. The AMM formula recommended in this document. |
| Markets program | The proposed Solana program for the application's trading layer. |
| Outcome share | A position that pays 1 unit of collateral if its outcome wins and nothing otherwise. |
| Parameters | The values that turn a template into a specific market: a fixture, an asset, a level, a time. |
| Position | A wallet's holdings in one market. |
| Private market | A market only approved wallets can see and trade. |
| Program-derived address | A Solana address controlled by a program, with no private key. |
| Protocol | The Trayse resolution protocol: registry, registrations, resolver, record, interfaces. |
| Public market | A market anyone can see and any signed-in wallet can trade. |
| Registrar | The key that approves a market's registration after its parameters are validated. |
| Registration (resolution record) | The on-chain record binding a market to a template version and parameters, later holding its outcome. |
| Reserve | The collateral a market's vault holds against trader positions, excluding fees. |
| Resolver | A key authorised to submit outcomes; also the service that prepares them. |
| Resolution program | The proposed Solana program implementing the protocol. |
| Template | A pre-approved, versioned rule set for one market type. |
| Trader | Any signed-in account. |
| Vault | The program-controlled account holding one market's collateral. |
| Void | A market cancelled under its rules; holders are refunded. |

---

## 34. Sources

### 34.1 Project materials

- Planning conversations, 2–4 December 2026.
- `CONTEXT.md` (handoff context), project folder.
- `reports/Solana hackathon track ideas.md` and `research_notes/Solana hackathon track ideas/` (six files). Figures in section 4 and the competitive references in section 6 are quoted from this report and its cited sources; they were not re-opened for this document.
- Earlier spec: `https://claude.ai/artifact/RzyjokNSGMhmqTded84fYE` (3 December 2026).

### 34.2 External sources read directly

| Source | URL | Read | Used for |
|---|---|---|---|
| Hackathon page | https://hackathons.solana.com/hackathons/perps-and-prediction-markets | 2 Dec 2026 | 6.4 |
| Hackathon guide | https://hackathons.solana.com/how-it-works | 2 Dec 2026 | 6.4 |
| pm-AMM documentation | https://predict-pm-amm.dev/ | 2 Dec 2026 | 16.1, 16.7 |
| X API pricing | https://docs.x.com/x-api/getting-started/pricing | 2 Dec 2026 | 8.4 |
| Gloam | https://www.gloam.trade/ and https://www.gloam.trade/docs/chain | 2 Dec 2026 | 25.4 |
| Helius Privacy Rings: overview | https://www.helius.dev/docs/privacy | 4 Dec 2026 | 25.4 |
| Helius Privacy Rings: security | https://www.helius.dev/docs/privacy/security | 4 Dec 2026 | 25.4 |
| Helius Privacy Rings: concepts and architecture | https://www.helius.dev/docs/privacy/concepts/overview and https://www.helius.dev/docs/privacy/concepts/architecture | 4 Dec 2026 | 25.4 |
| Helius Privacy Rings: Custom Rings | https://www.helius.dev/docs/privacy/integration/custom-ring | 4 Dec 2026 | 25.4 |
| Helius Privacy Rings: SDK, endpoints, addresses | https://www.helius.dev/docs/privacy/sdk , /endpoints , /addresses | 4 Dec 2026 | 25.4 |
| Pyth: prices on Solana | https://docs.pyth.network/price-feeds/core/use-real-time-data/pull-integration/solana | 4 Dec 2026 | 14.2 |
| Pyth: Core upgrade and API key requirement | https://docs.pyth.network/price-feeds/core/upgrade/preparing/solana | 4 Dec 2026 | 14.2 |
| Pyth: historical price updates | https://docs.pyth.network/api-reference/hermes/price-updates-at-time | 4 Dec 2026 | 14.2 |
| Pyth: market hours (serves the Pyth Pro symbology page) | https://docs.pyth.network/price-feeds/core/market-hours | 4 Dec 2026 | 14.2, 12.10 |
| Pyth: best practices (serves the Pyth Pro page) | https://docs.pyth.network/price-feeds/core/best-practices | 4 Dec 2026 | 14.2 |
| Pyth Pro FAQ | https://docs.pyth.network/price-feeds/pro/faq | 4 Dec 2026 | 14.2 |
| Pyth: Hermes price-feed metadata | https://docs.pyth.network/api-reference/hermes/price-feeds | 4 Dec 2026 | 14.2, 12.10 |
| Pyth blog: US equity 23/5 trading | https://www.pyth.network/blog/23-5-trading-has-a-gap-the-8-to-9-pm-hour-explained | 4 Dec 2026 | 14.2 |
| Sportradar: prediction services | https://sportradar.com/betting-gaming/prediction-services/ | 4 Dec 2026 | 14.1 |
| Genius Sports: official data API | https://www.geniussports.com/engage/official-sports-data-api/ | 4 Dec 2026 | 14.1 |

### 34.3 Sources that could not be read

| Source | Result on 4 Dec 2026 | Consequence |
|---|---|---|
| API-Football pricing, terms and documentation | Access refused | Plans, permitted uses and data fields unverified |
| Sofascore | Page returned no readable content | API and licensing position unverified |
| Chainlink Data Streams documentation | Address returned "not found" | Solana availability and terms unverified |
| Helius example repositories (escrow, swap) | "Not found" | No worked example of a program calling Privacy Rings |
| Helius audit reports | Not opened | Audit findings unknown |

### 34.4 Sources cited through the research report

Finance Magnates (Polymarket arbitration; Kalshi "Khamenei out" market), a16z (committing resolution criteria at creation), arXiv 2610.29578 (dispute-risk study), crypto.news (Switchboard wind-down), Paradigm (pm-AMM design), Solana Compass and RootData (Melee). Links are given where each is cited.
