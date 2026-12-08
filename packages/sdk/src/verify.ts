// Verification helpers (spec §23.5 steps 5 and 6): re-hash what was
// published and compare it with what the chain holds. The hashing is the
// protocol's own code (crates/trayse-commit) compiled to WebAssembly, so a
// match here is the same computation the programs and the resolver make.
import initCommit, * as commit from '../wasm/commit/trayse_commit_wasm.js';
import type { ReadonlyUint8Array } from '@solana/kit';

import type { ResolutionRecord, TemplateRecord } from './accounts';

type Commit = typeof commit;
let ready: Promise<Commit> | undefined;

/**
 * Loads the hashing module once. In Node it reads the packaged .wasm file;
 * in a browser pass its URL (or bytes), or let a bundler resolve the default.
 */
export function loadCommit(source?: URL | string | BufferSource): Promise<Commit> {
  ready ??= (async () => {
    let input = source;
    if (input === undefined) {
      const url = new URL('../wasm/commit/trayse_commit_wasm_bg.wasm', import.meta.url);
      if (typeof process !== 'undefined' && process.versions?.node) {
        const { readFile } = await import('node:fs/promises');
        input = await readFile(url);
      } else {
        input = url;
      }
    }
    await initCommit({ module_or_path: input });
    return commit;
  })();
  return ready;
}

const utf8 = (s: string | Uint8Array) => (typeof s === 'string' ? new TextEncoder().encode(s) : s);
export const toHex = (b: ReadonlyUint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
export function fromHex(s: string): Uint8Array {
  if (!/^([0-9a-fA-F]{2})*$/.test(s)) throw new Error('not hex');
  return Uint8Array.from(s.match(/../g) ?? [], (b) => parseInt(b, 16));
}
const same = (a: ReadonlyUint8Array, b: ReadonlyUint8Array) => toHex(a) === toHex(b);

export type Check = { ok: boolean; computed: string; onChain: string };
const check = (computed: ReadonlyUint8Array, onChain: ReadonlyUint8Array): Check => ({
  ok: same(computed, onChain),
  computed: toHex(computed),
  onChain: toHex(onChain),
});

/** SHA-256 of the RFC 8785 canonical specification, against the template account. */
export async function verifyTemplateSpec(spec: string | Uint8Array, template: Pick<TemplateRecord, 'specHash'>) {
  const c = await loadCommit();
  return check(c.templateSpecHash(utf8(spec)), template.specHash);
}

/**
 * The salted parameter commitment, against the record. `parametersJson` is
 * the exact parameter document the commitment was made over (the API's
 * `parameters_json`); `salt` is 32 bytes or 64 hex characters.
 */
export async function verifyParameters(
  parametersJson: string,
  salt: string | Uint8Array,
  record: Pick<ResolutionRecord, 'parameterCommitment'>,
) {
  const c = await loadCommit();
  const s = typeof salt === 'string' ? fromHex(salt) : salt;
  return check(c.marketParamsCommitment(utf8(parametersJson), s), record.parameterCommitment);
}

/**
 * The salted commitment an integrator registers for a parameter document it
 * builds itself (permissionless templates; approval templates get it from
 * the API's quote). Keep `parametersJson` and the salt: they are what
 * `verifyParameters` and a disclosure need later.
 */
export async function commitParameters(parametersJson: string, salt: Uint8Array) {
  if (salt.length !== 32) throw new Error('salt must be 32 bytes');
  const c = await loadCommit();
  return c.marketParamsCommitment(utf8(parametersJson), salt);
}

/** An evidence bundle (JSON text, bytes or object), against the record's evidence hash. */
export async function verifyEvidence(
  bundle: string | Uint8Array | Record<string, unknown>,
  record: Pick<ResolutionRecord, 'evidenceHash'>,
) {
  const c = await loadCommit();
  const bytes = bundle instanceof Uint8Array ? bundle : utf8(typeof bundle === 'string' ? bundle : JSON.stringify(bundle));
  return check(c.evidenceBundleHash(bytes), record.evidenceHash);
}

/** A Pyth-settled record: the 84-byte price message of the update it used. */
export async function verifyPythEvidence(priceMessage: Uint8Array, record: Pick<ResolutionRecord, 'evidenceHash'>) {
  const c = await loadCommit();
  return check(c.pythPriceEvidenceHash(priceMessage), record.evidenceHash);
}

/** A dispute document, against the hash a `Dispute` account holds. */
export async function verifyDisputeEvidence(document: string | Record<string, unknown>, evidenceHash: ReadonlyUint8Array) {
  const c = await loadCommit();
  return check(c.disputeEvidenceHash(utf8(typeof document === 'string' ? document : JSON.stringify(document))), evidenceHash);
}
