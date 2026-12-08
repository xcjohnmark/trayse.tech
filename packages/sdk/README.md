# @trayse/sdk

What an external application needs to use the Trayse resolution protocol
(product-detail.md §23.4; names are **[Proposed]**). TypeScript, `@solana/kit` 8.

| Area | Exports |
|---|---|
| Protocol API client | `ProtocolApi` (`templates`, `template`, `options`, `approve`, `disclose`, `resolutions`, `resolution`, `evidence`, `disputeEvidence`), `ProtocolApiError`. Types are generated from `openapi/protocol-v1.json` (`src/openapi.ts`). |
| Addresses | `resolutionAddress(integrator, marketRef)`, `templateAddress(id, version)`, `disputeAddress(resolution, disputer)`, `integratorAddress(authority)`, `configAddress`, `bondVaultAddress` |
| Builders | `registerResolution`, `registerResolutionFromApproval` (from an API quote), `fileDispute`, `finalize` |
| Decoders | `fetchResolution`, `fetchTemplate`, `fetchDispute`, `decodeResolutionData`, `finalResult`, `decodeEvent` (self-CPI events, with or without Anchor's event tag) |
| Verification (§23.5) | `verifyTemplateSpec`, `verifyParameters`, `commitParameters`, `verifyEvidence`, `verifyPythEvidence`, `verifyDisputeEvidence`. The hashing is `crates/trayse-commit` compiled to WebAssembly (`wasm/commit`, the same build as the app's), so it is the programs' own computation. |
| Subscriptions | `watchResolution(subscriptions, address, onChange)` |

The account and instruction codecs come from `@trayse/clients` (Codama,
generated from the committed IDLs).

```ts
import { ProtocolApi, resolutionAddress, fetchResolution, finalResult, verifyParameters } from '@trayse/sdk';

const api = new ProtocolApi('https://api.trayse.tech/protocol/v1', process.env.TRAYSE_API_KEY);
const record = (await fetchResolution(rpc, await resolutionAddress(integrator, market))).data;
if (finalResult(record)?.kind === 'outcome') { /* settle */ }
(await verifyParameters(parametersJson, salt, record)).ok; // the rules did not change
```

In a browser, call `loadCommit(urlOfTheWasm)` once (or let a bundler resolve
`wasm/commit/trayse_commit_wasm_bg.wasm`); in Node the packaged file is read.

## Tests

```bash
npm test            # offline: template hashes, a devnet commitment, addresses, codecs, events, builders, API errors
npm run test:live   # read-only, against TRAYSE_API (default http://127.0.0.1:8787/protocol/v1) and devnet
```

`examples/integrator` uses this package for a full run on devnet.
