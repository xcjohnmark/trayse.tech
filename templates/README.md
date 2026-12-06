# Trayse resolution templates

Phase 1.3 of `phaseplan.md` covers the template specification format and the first five templates (D30). The specification is `product-detail.md` §12, §12.10, §13.3–13.4 and §14. The format here is **Proposed**: it follows §12.3's example, and everything that example leaves open is listed in `REVIEW.md`.

## Layout

```text
templates/
  <template_id>/<version>.json        library templates (the hashed documents)
  sources/<source_id>/<version>.json  source capability declarations (Proposed, R34 not approved)
  examples/*.example.json             the §12.3 and §12.4 examples, converted from the spec's YAML
  schema/template-spec.schema.json    JSON Schema (draft 2020-12) for template specifications
  schema/source-declaration.schema.json
  hashes.json                         id@version -> SHA-256, recomputed in CI
  REVIEW.md                           reviewer checklists and every Proposed choice
  tools/                              schema validator (Node, locked dependencies)
```

## Hashes

A template's hash is `trayse_commit::template_spec_hash`, which is SHA-256 over the RFC 8785 canonical form of the file. Files are stored pretty-printed, and reformatting a file does not change its hash. Any change to wording, outcomes, sources, timing or void rules does change it, and under §12.6 that change must be a new version. The question pattern, the outcome labels and the renderer version are all inside the hashed document, so the hash covers the rendered question too.

Numbers must survive canonicalisation exactly. Durations are integers, decimals (strikes, lines, bonds) are canonical decimal strings, and identifiers are strings.

```bash
# From WSL, in the repository root:
templates/tools/check-hashes.sh                 # recompute; exit 1 on any mismatch
cargo run -p trayse-templates --bin trayse-template-hashes -- write templates   # after an intended change
cargo test -p trayse-templates                  # includes the same check, and a test that an edited copy fails
```

## Schema validation

The validator is [Ajv](https://ajv.js.org/) 8 with draft 2020-12 and `ajv-formats`. `js-yaml` reads the §12 examples straight out of `product-detail.md`. Versions are pinned exactly in `tools/package.json` and locked in `tools/package-lock.json`.

```bash
cd templates/tools && npm ci && node validate.mjs   # add --write-examples to refresh examples/
```

The validator checks four things. The two §12 examples, as written in the specification, validate. All five templates validate under the stricter library rules. The Pyth declaration validates. And 21 deliberately broken documents are rejected.

Two kinds of document share one schema. A document with `"status": "illustrative"` (the §12 examples) needs only the core field groups. Every other document is a library template, and it must carry every §12.1 group. It also needs `spec_format`, `tier`, `question.renderer`, structured edge cases and void reasons, and the tier's resolver mode and registration path: tier 0 is on-chain verified and permissionless with a feed allowlist, and tier 1 is automatic with escalation, needs registrar approval, and has a secondary source.

`TemplateSpec::load` in `crates/trayse-templates` runs the checks JSON Schema cannot express. Every placeholder must name a declared parameter. Derivations must be consistent. Outcomes must be indexed 0..n. Timing expressions must use timestamp parameters, and on a shared anchor satisfy cutoff ≤ earliest < deadline. Every void reason used in an edge case must be listed.

## Field groups (§12.1) → JSON

| §12.1 group | JSON |
|---|---|
| Identity | `template_id`, `version`, `category`, `market_type`, `name` (+ `spec_format`) |
| Question structure | `question.pattern`, `question.parameters`, `question.renderer` |
| Outcomes | `outcomes[]` (labels may use placeholders) |
| Resolution criteria | `resolution_criteria.rule`, `fields_used`, `definitions`, `evaluation` |
| Data sources | `data_sources.primary`, `secondary`, `requirements`, `feed_allowlist` |
| Collection and verification | `collection_and_verification` |
| Timing | `timing.trading_cutoff`, `cutoff_follows_reschedule`, `earliest_resolution`, `resolution_deadline` |
| Time zones | `timing.reference_timezone`, `timing.local_date_conversion` |
| Edge cases | `edge_cases.*` (`scenario`, `disposition`, `void_reason`, `handling`) |
| Invalidation | `invalidation.reasons[]` (`code`, `when`) |
| Disputes | `disputes.window_hours`, `bond_usdc`, `required_evidence` |
| Resolver behaviour | `resolver_behaviour.mode`, `module`, `registration`, `escalate_when`, `unmapped_state` |
| Compatibility | `compatibility.replaces`, `parameter_schema_version`, `integration_changes` |
| §12.10 tier | `tier` (0–3) |
| §12.10 question pattern | `question.pattern` + `question.renderer` |
