# Template review: first template set (phase 1.3, D30)

Reviewer checklists for the five library templates, following the In review stage of §12.5 and the edge-case pass of §12.10 (principle 4).

**Who did this review.** The checklists were completed by the Claude agent that wrote the templates, on 6 December 2026. That is a self-review against the specification. It is not the independent review §12.5 requires, which is done by Trayse template reviewers (a person). The §12.5 checks for replaying the rule against historical events and for checking each data source's licence have **not** been done. No template here is approved or Active.

| Template | File | Tier | Hash (SHA-256, RFC 8785) |
|---|---|---|---|
| `crypto.price_at_time.gte@1` | `crypto.price_at_time.gte/1.json` | 0 | see `hashes.json` |
| `crypto.price_at_time.lt@1` | `crypto.price_at_time.lt/1.json` | 0 | see `hashes.json` |
| `football.match_result.ft@1` | `football.match_result.ft/1.json` | 1 | see `hashes.json` |
| `football.total_goals.ou@1` | `football.total_goals.ou/1.json` | 1 | see `hashes.json` |
| `football.btts@1` | `football.btts/1.json` | 1 | see `hashes.json` |

Status words used below: **Spec** means the choice comes from `product-detail.md`. **Proposed** means this review chose it because the specification does not settle it; it needs the founder's approval. **Unverified** means a fact that has not been checked.

---

## Checklist used for every template

1. **Completeness rule (§12.10).** Every state of the world at the resolution deadline maps to an outcome, a void with a listed reason, or the arbiter. Anything unmapped goes to the arbiter (`resolver_behaviour.unmapped_state = escalate_to_arbiter`). If the arbiter does not rule within the maximum ruling period, the market voids (R20). If nothing at all is posted by the deadline, anyone can expire the record, which voids it (§11.2, §13.3 step 7). Expiry is a record state, not a template void reason, so it is not listed in `invalidation`.
2. **Every world state mapped.** The state table for the template is complete, and each row names its disposition.
3. **Timing.** Cut-off, earliest resolution and deadline are stated, use a timestamp parameter, and are in UTC. What happens if the event moves is stated.
4. **Void conditions.** Each void has a reason code with a "when" sentence, and every reason used by an edge case is listed (checked by `TemplateSpec::load`).
5. **Sources.** Primary and secondary sources (or a reason there is none), their role, and the requirements they must meet. What is verified about them and what is not.
6. **Edge cases.** The per-category list below has been walked through, and each case is in the specification with a disposition.
7. **Question wording.** The question is generated from fields and states every term explicitly (§12.10 principle 1). Checked by rendering the test vectors in `crates/trayse-templates/tests/vectors/render.json`.

---

## Crypto price templates

`crypto.price_at_time.gte@1` and `crypto.price_at_time.lt@1` are identical except for the comparison, the question wording, and which outcome an exact tie produces. They are reviewed together; each line applies to both unless it says otherwise.

### World states at the deadline

| State | gte | lt |
|---|---|---|
| A provably first update for an allowlisted feed exists in [expiry, expiry + 300 s], verification Full, price > strike | Yes | No |
| Same, price = strike | Yes | No |
| Same, price < strike | No | Yes |
| Same, price ≤ 0 | No (strike > 0) | Yes |
| Updates exist in the window but none satisfies `prev_publish_time < expiry ≤ publish_time` | void `NO_PRICE_IN_WINDOW` | same |
| No update in the window | void `NO_PRICE_IN_WINDOW` | same |
| Feed deprecated or stopped, so no update for the window exists | void `FEED_DEPRECATED` | same |
| Feed deprecated after an update for the window exists | resolves normally | same |
| Only a Partial-verification update was submitted | rejected; a Full update must be submitted | same |
| A later, more favourable update was submitted | rejected by the first-update check | same |
| An outcome was posted but a trader believes it is wrong | dispute, arbiter rules (§13.5) | same |
| Nothing posted by the deadline | record expires, void | same |
| Anything else | arbiter (`unmapped_state`) | same |

### Checklist

- [x] **Completeness.** Every row above ends in an outcome, a listed void or the arbiter. The price comparison is total: every exact price is either ≥ strike or < strike.
- [x] **Every world state mapped.** See the table. Each row is an `edge_cases` entry or follows from the rule.
- [x] **Timing.** Cut-off and earliest resolution are `expiry_utc`, deadline is `expiry_utc + 24 hours` (Spec, §12.4). There is no event that can move. `price_window_seconds = 300` matches the historical endpoint's five-minute search (Spec, §14.2).
- [x] **Void conditions.** `NO_PRICE_IN_WINDOW` and `FEED_DEPRECATED` (Spec, §12.4), each with a "when" sentence.
- [x] **Sources.** Primary: Pyth Core price feed through `PriceUpdateV2` (Spec, §12.4). No secondary source, because the program checks the signed update itself (tier 0). Feed allowlist: BTC/USD, ETH/USD and SOL/USD, with IDs verified from Pyth's Hermes metadata on 6 Dec 2026 (provenance recorded in each entry). **Unverified:** each feed's exponent (the latest-price endpoint returned HTTP 401 without an API key), how far back historical updates can be fetched, and Pyth's licence terms for settlement.
- [x] **Edge cases.** Tie at the strike, no update, unprovable first update, deprecated feed, partial verification, cherry-picked later update, wide confidence, non-positive price, challenged outcome.
- [x] **Question wording.** "Will BTC/USD be at or above 100000 at 2026-12-31T16:00:00Z?" and "Will ETH/USD be strictly below 3500.5 at 2027-01-15T20:00:00Z?". "At or above" and "strictly below" are explicit about the tie.

### Decisions and open points

- **Proposed: identifying the first update on-chain.** The rule (Spec) says "the first update whose publish time is at or after expiry_utc". §14.2 left open whether the program can prove "first". The Pyth SDK source (`pythnet_sdk/src/messages.rs`, `PriceFeedMessage.prev_publish_time`, read 6 Dec 2026) says the unique update for a time t is the one with `prev_publish_time < t ≤ publish_time`, and warns that such an update may be missing and that `prev_publish_time` can equal `publish_time`. The template therefore requires that check on-chain and voids with `NO_PRICE_IN_WINDOW` when no such update exists. This has not been validated in program code.
- **Proposed: only Full verification.** `PriceUpdateV2.verification_level` must be `Full`. The SDK source documents `Partial` as dangerous.
- **Proposed: "strictly below"** in the `lt` question, rather than "below", to make the tie explicit (§12.10 asks that every term be stated).
- **Proposed: allowlist contents.** BTC, ETH and SOL only, all quoted in USD.
- **Proposed: dispute window 24 hours**, the lower end of §13.5's 24–48 hour range. **Bond not set** (`null`): §13.5 says the amount is not set.
- **Gap: who posts a void on a permissionless template.** The program cannot prove that an update is absent, so a `NO_PRICE_IN_WINDOW` or `FEED_DEPRECATED` void needs the resolver key (with the endpoint's 404 as evidence) or the Expired path. Tier 0 is permissionless only for outcomes, not for voids. `escalate_when` lists these two cases.
- **Admission checks outside the template** (protocol API and registration, §12.10 principle 3): the strike must fit the feed's exponent (the exponents are unverified, see above); the expiry must be after registration; the feed must be active through the deadline.

---

## Football templates

The three football templates share their sources, timing, status handling and void reasons. Each is reviewed separately below. The shared parts are written out once here and apply to all three.

### Shared: sources

- **Primary: football-data.org. Secondary: API-Football.** **Proposed.** §14.1 and §14.3 say no football provider has been selected. phaseplan 0.3.6 records free keys for both. Neither provider's licence for settling real-money markets, its field names, nor its status values have been verified, and neither API was called for this work. Naming them in version 1 means that replacing either one later makes a new version (§12.6).
- `fields_used` names abstract fields (`status`, `kickoff_time`, `score.fulltime.home`, `score.fulltime.away`). The resolver module maps each provider's response to them. That mapping is phase 3.4 work.
- **Proposed: `secondary_fixture_id`.** The two providers number fixtures differently, so the secondary provider's identifier is matched by the protocol API at creation and committed with the parameters. A wrong match is `FIXTURE_MISIDENTIFIED`.
- **Proposed: single-source policy.** If the secondary source is missing, a reviewer may confirm the primary's result against an official competition or club source and post. Without that by the deadline, the market voids with `SOURCE_UNAVAILABLE`. §14.4 asks the template to state this.

### Shared: timing

- Cut-off at `scheduled_kickoff_utc`, which does not follow a reschedule. Earliest resolution at kick-off + 110 minutes. Deadline at kick-off + 7 days. Confirmation delay 120 minutes. 48-hour postponement window. All from §12.3 (Spec). Times are UTC Unix seconds (§14.5). The rule uses no calendar dates.
- Kick-off + 48 hours + about 2 hours of play + a 120-minute confirmation delay is well inside the 7-day deadline.

### Shared: world states at the deadline

| Match state (official) | Disposition |
|---|---|
| Finished in regulation time | resolve on the full-time score |
| Finished after extra time or penalties | resolve on the regulation-time score |
| Kick-off delayed but within 48 h of schedule (any venue) | stands; resolve as played |
| Not kicked off within 48 h (postponed) | void `POSTPONED` |
| Kicked off before the cut-off (brought forward) | void `EARLY_START` |
| Suspended, regulation time completed within 48 h | escalate; resolve on the completed score |
| Suspended, not completed within 48 h | treated as abandoned |
| Abandoned, score declared final by the competition within the deadline | escalate; resolve on the declared score |
| Abandoned, match awarded | void `AWARDED` |
| Abandoned, neither | void `ABANDONED` |
| Awarded, walkover or forfeit | void `AWARDED` |
| Cancelled | void `CANCELLED` |
| Result changed after the first official result (appeal, replay) | first official result stands |
| Fixture identifiers wrong, or match not 2 × 45 min | void `FIXTURE_MISIDENTIFIED` |
| Sources disagree | escalate; reviewer uses official sources; else void `SOURCE_UNAVAILABLE` |
| Primary changed its score during the confirmation delay | escalate |
| Secondary missing | single-source policy |
| Primary unavailable | retry until deadline − 24 h, escalate; else void `SOURCE_UNAVAILABLE` |
| Status not final by deadline − 24 h | escalate; reviewer applies the matching row |
| Teams listed the other way round later, renamed, or spelt differently | resolve; teams identified by name as recorded and by fixture |
| Leg of a two-legged tie | resolve on this match only |
| Nothing posted by the deadline | record expires, void |
| Anything else | arbiter (`unmapped_state`) |

### Shared: per-category edge-case checklist for football

Postponement · delayed kick-off · brought forward · venue change · suspension and resumption · abandonment · awarded result, walkover, forfeit · cancellation · extra time · penalty shoot-out · result changed after the fact (appeal, disciplinary, replay) · provider correction within the confirmation delay · sources disagree · secondary missing · primary unavailable · status not final near the deadline · fixture misidentified · non-standard match length · home and away designation swapped · team renamed · two-legged ties · own goals · disallowed goals.

### `football.match_result.ft@1`

- [x] **Completeness.** The shared table covers every match state. For a finished match, the comparison of two goal counts is total: home ahead, level, or away ahead.
- [x] **Every world state mapped.** Shared table. All 21 `edge_cases` entries have a disposition.
- [x] **Timing.** Shared timing.
- [x] **Void conditions.** The seven reasons from §12.3 (Spec), each with a "when" sentence.
- [x] **Sources.** Shared sources (Proposed, Unverified).
- [x] **Edge cases.** The shared football list. Own goals and disallowed goals need no separate case here, because the result depends only on the official full-time score.
- [x] **Question wording.** "Arsenal v Chelsea, Premier League, kick-off 2026-12-26T15:00:00Z: result at full time (90 minutes plus stoppage time, extra time and penalties excluded)". Outcomes: "Arsenal win", "Draw", "Chelsea win".
- **Proposed:** outcome labels name the teams ("{home_team} win") rather than "Home win", so a later swap of the home and away designation cannot change what a position means.

### `football.total_goals.ou@1`

- [x] **Completeness.** `line` can only be one of 0.5, 1.5, …, 6.5, so a whole-number total is always strictly over or strictly under it. There is no push.
- [x] **Every world state mapped.** Shared table, plus own goal and disallowed goal.
- [x] **Timing.** Shared timing.
- [x] **Void conditions.** The same seven reasons.
- [x] **Sources.** Shared sources.
- [x] **Edge cases.** The shared list, plus: own goals count (Spec, §12.2); disallowed goals do not count; goals in extra time do not count.
- [x] **Question wording.** "…: total goals over or under 2.5 at full time (90 minutes plus stoppage time, extra time and penalties excluded, own goals included)". Outcomes: "Over 2.5", "Under 2.5".
- **Proposed:** the line range 0.5–6.5, and half-goal lines only.
- **Proposed:** an abandoned match follows the same rule as the match result (void unless the competition declares the score final). §12.2 does not say whether a total already passed at abandonment settles.

### `football.btts@1`

- [x] **Completeness.** For a finished match, each team either has at least one goal or has none.
- [x] **Every world state mapped.** Shared table, plus own goal, disallowed goal, and a goal scored only in extra time.
- [x] **Timing.** Shared timing.
- [x] **Void conditions.** The same seven reasons.
- [x] **Sources.** Shared sources.
- [x] **Edge cases.** The shared list, plus: an own goal counts for the team credited with it (Spec, §12.2); disallowed goals do not count; a team's only goal coming in extra time does not count.
- [x] **Question wording.** "…: will both teams score at full time (90 minutes plus stoppage time, extra time and penalties excluded, own goals counted for the team credited)?". Outcomes: "Yes", "No".

### Football decisions and open points

- **Proposed: question patterns.** §12.3's pattern ends "{kickoff_date}: full-time result". The library version uses the full kick-off timestamp in UTC, because a date needs a time zone, and writes "90 minutes plus stoppage time, extra time and penalties excluded" into the question (§12.10: state every term).
- **Proposed: suspension and resumption.** A suspended match counts if regulation time is completed within the same 48-hour window as a postponement. Otherwise it is treated as abandoned. The specification does not cover resumption.
- **Proposed: non-standard match length.** The protocol API admits only fixtures scheduled for 2 × 45 minutes. One admitted in error is voided with `FIXTURE_MISIDENTIFIED`. There is no dedicated reason code. A new code would need a decision.
- **Proposed: "first official full-time result"** is defined as the post-delay primary read matched by the secondary, or as confirmed by the reviewer.
- **Proposed: `EARLY_START` detection** uses the primary source's reported kick-off time. Whether either provider reports an actual (not scheduled) kick-off time is unverified. This is listed in `data_sources.requirements`.
- **Proposed: dispute window 24 hours** (Spec example) and **bond `null`** (not set, §13.5).
- Disputes, bonds and the arbiter's maximum ruling period are protocol configuration that these templates rely on but do not set.

---

## Format-level choices (all Proposed)

- JSON field names follow the §12.3 example. Additions: `spec_format`, `tier`, `question.renderer`, `parameters.*.derived_field`, `parameters.*.allowlist`, `parameters.*.allowed_values`, `data_sources.*.selection`, `data_sources.*.source_declaration`, `data_sources.primary.feed_allowlist`, `resolution_criteria.definitions`, `resolution_criteria.evaluation`, `collection_and_verification.price_window_seconds`, `required_verification_level`, `single_source_policy`, `timing.local_date_conversion`, structured `edge_cases` (`scenario`, `disposition`, `void_reason`, `handling`), structured void reasons (`code`, `when`), `resolver_behaviour.unmapped_state`, `compatibility.integration_changes`.
- The §12.1 group "Time zones" is `timing.reference_timezone` plus `timing.local_date_conversion`. The group "Compatibility" is `compatibility`.
- Lifecycle status (§12.5) is kept out of the hashed document, so approving a template does not change its hash. `status` is allowed only as `"illustrative"`, for the §12 examples, which must never be registered.
- Timing expressions are strings of the form `param [+|- N unit]` with integer N. Durations are integers. Decimals are canonical strings. There are no floating-point numbers anywhere.
- Rendering rules `trayse.render.v1`: see `crates/trayse-templates/README.md`.
- Source capability declarations (`sources/`) follow R34, which is not approved. Templates name their declaration, but nothing depends on it being registered on-chain.
- **Derived values are a separate input.** `render(params_json, derived_json)`. The creator's parameters may not contain a derived name (§12.4: derived values are never typed). Provider-derived values (`derived_from` without `derived_field`, such as `home_team` or `scheduled_kickoff_utc`) are filled by the backend or resolver from the data source. Allowlist-derived values (`asset`) are computed by the renderer from the template. **The renderer cannot verify provider-derived values.** It checks their type and form only. That they match the fixture is the job of the backend that fetches them and of the resolver and evidence bundle (§13.4). A derived parameter must be derived from a required creator parameter.
- **`required: false` is honoured.** An optional creator parameter may be absent. If a placeholder uses it and it is absent, rendering fails. None of the five templates declares one.
- **Invisible format characters are rejected** in text values: U+200B–U+200F, U+202A–U+202E, U+2060–U+2064, U+2066–U+2069 and U+FEFF, so that a provider string cannot make the displayed question read differently from its bytes.
- **Timing order.** When the cut-off, earliest resolution and deadline share an anchor, cutoff ≤ earliest < deadline is checked at load.

## Specification gaps found

- **The §12.3 example's pattern uses undeclared parameters.** `"{home_team} v {away_team}, {competition}, {kickoff_date}: full-time result"` uses `{competition}` and `{kickoff_date}`, but the example declares neither (it declares `scheduled_kickoff_utc`). The example passes the JSON Schema, which cannot cross-check placeholders, but `TemplateSpec::load` rejects it (test `spec_12_3_example_has_undeclared_placeholders`). The library template declares `competition` and uses `{scheduled_kickoff_utc}` in place of a date, because a date needs a time zone.
- **Who posts a void on a permissionless (tier 0) template.** The program cannot prove that an update is absent, so `NO_PRICE_IN_WINDOW` and `FEED_DEPRECATED` voids need the resolver key or the Expired path.
- **Expiry has no reason code.** Expired is a record state (§11.2), not a template void reason.
- **Abandonment for totals and BTTS.** §12.2 does not say whether a total already passed at abandonment settles. The match-result rule was applied.
- **No reason code for a non-standard match length.** `FIXTURE_MISIDENTIFIED` is used instead.
- **Tiers and source declarations depend on R34**, which is not approved.
- **Dispute bond amount** is not set (§13.5). Templates carry `bond_usdc: null`.
