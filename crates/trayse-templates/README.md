# trayse-templates

This crate covers template specifications for phase 1.3 of `phaseplan.md` (spec `product-detail.md` §12, §12.10). It loads and checks a specification, renders the question deterministically for both native and WebAssembly targets, and maintains the hash manifest `templates/hashes.json`. The template files and their review are in [`templates/`](../../templates/README.md).

Its only dependencies are `trayse-commit` (JSON parsing and hashing) and, for `wasm32` only, `wasm-bindgen =0.2.130`.

## API

- `TemplateSpec::load(json)` parses the specification as strict I-JSON with exact numbers. It computes the hash with `trayse_commit::template_spec_hash`, then runs the semantic checks: placeholders, derivations (a derived parameter must come from a required creator parameter), outcome indices, timing expressions and their order, void reasons, the allowlist, and the renderer version.
- `TemplateSpec::render(params_json, derived_json)` returns `Rendered { question, outcomes }`. `params_json` holds the creator's parameters only. `derived_json` holds the provider-derived values, which the backend or resolver fills from the data source (`{}` when there are none).
- `render_to_canonical_json(spec, params, derived)` returns the RFC 8785 bytes of `{"outcomes","question","template","template_hash"}`. The WebAssembly function `renderQuestion(specBytes, paramsBytes, derivedBytes)` returns the same bytes.
- `manifest::{compute, read, diff, check}` and the binary `trayse-template-hashes check|write [dir]` handle the manifest.

## Rendering rules `trayse.render.v1` **[Proposed]**

| Type | JSON value | Rendered |
|---|---|---|
| `string` | string, 1–120 chars, no control chars, no braces, no leading/trailing whitespace, none of the invisible format characters U+200B–U+200F, U+202A–U+202E, U+2060–U+2064, U+2066–U+2069, U+FEFF | unchanged |
| `decimal` | canonical decimal string `^(0\|[1-9][0-9]*)(\.[0-9]*[1-9])?$`, ≤ 40 chars, > 0, within `allowed_values` if given | unchanged, with no rounding, digit grouping or currency symbol |
| `timestamp` | integer Unix seconds, 0 to 253402300799 | ISO 8601 UTC with seconds, e.g. `2026-12-31T16:00:00Z` |
| `pyth_feed_id` | 64 lower-case hex chars, no `0x`; on the allowlist if declared | unchanged |
| `provider_fixture_ref` | 1–64 chars from `[A-Za-z0-9._:-]` | unchanged |

Parameters come in three kinds:

| Kind | Declared as | Supplied in |
|---|---|---|
| Creator | no `derived_from` | `params_json`. `required: true` must be present. `required: false` may be absent, but rendering fails if a placeholder uses it |
| Provider-derived | `derived_from`, no `derived_field` | `derived_json`, filled by the backend or resolver from the data source |
| Allowlist-derived | `derived_from` and `derived_field` | nowhere: copied from the template's own feed allowlist |

- A derived name in `params_json` is rejected (§12.4: derived values are never typed). So is a creator or allowlist-derived name in `derived_json`, and so is any unknown name.
- **The renderer cannot verify provider-derived values.** It checks only their type and form. Whether `home_team` really is the home team of `fixture_id` is the responsibility of the backend that fetches it and of the resolver and evidence bundle (§13.4).
- Pattern text is copied byte for byte. There is no escaping and no Unicode normalisation.
- The viewer's local time is a display concern (§14.5) and is not part of the rendered text.

The pattern, the outcome labels and the renderer name all live inside the hashed specification. Changing any of them changes the template hash; this is tested in `tests/render.rs`.

When `trading_cutoff`, `earliest_resolution` and `resolution_deadline` share an anchor parameter, `load` requires cutoff ≤ earliest < deadline by offset.

## Checks

From WSL, in the repository root:

```bash
cargo test -p trayse-templates                     # unit tests, 46 render vectors, hash manifest, edited-copy detection
crates/trayse-templates/scripts/cross-check.sh     # WASM vs native: byte-identical output on every vector
templates/tools/check-hashes.sh                    # recompute templates/hashes.json
```
