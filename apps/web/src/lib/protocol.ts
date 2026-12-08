// Protocol website data (Phase 5.2): the template registry, every resolution
// record and its disputes, read straight from the Resolution program. No
// indexer and no API: the explorer shows exactly what is on chain.
import {
  type Address,
  type Base58EncodedBytes,
  type ReadonlyUint8Array,
  type Rpc,
  type SolanaRpcApi,
  getAddressEncoder,
  getBase58Decoder,
  getBase64Encoder,
  getProgramDerivedAddress,
} from '@solana/kit';
import { pdas, resolution as res } from '@trayse/clients';

import { hex } from './chain';

const b58 = getBase58Decoder();
const enc = getBase64Encoder();

/** A zero-padded UTF-8 field (template id, category, URI) as text. */
export const unpad = (b: ReadonlyUint8Array) => {
  const end = b.indexOf(0);
  return new TextDecoder().decode(b.slice(0, end < 0 ? b.length : end));
};

async function programAccounts<T>(discriminator: ReadonlyUint8Array, decode: (data: ReadonlyUint8Array) => T, rpc: Rpc<SolanaRpcApi>) {
  const accounts = await rpc
    .getProgramAccounts(pdas.RESOLUTION_ID, {
      encoding: 'base64',
      filters: [{ memcmp: { offset: 0n, bytes: b58.decode(discriminator) as Base58EncodedBytes, encoding: 'base58' } }],
    })
    .send();
  return accounts.map((a) => ({ address: a.pubkey, data: decode(enc.encode(a.account.data[0])) }));
}

// ---------------------------------------------------------------------------
// Templates
// ---------------------------------------------------------------------------

export type TemplateView = {
  address: Address;
  template: res.Template;
  id: string;
  key: string;
  category: string;
  marketType: string;
  specUri: string;
  /** Published specification in this site's `/templates`, if there is one. */
  published: boolean;
};

/** Templates whose specification this site serves at `/templates/<id>/<version>.json`. */
const PUBLISHED = new Set([
  'crypto.price_at_time.gte@1',
  'crypto.price_at_time.lt@1',
  'football.match_result.ft@1',
  'football.btts@1',
  'football.total_goals.ou@1',
]);

export async function fetchTemplates(rpc: Rpc<SolanaRpcApi>): Promise<TemplateView[]> {
  const items = await programAccounts(res.getTemplateDiscriminatorBytes(), (d) => res.getTemplateDecoder().decode(d), rpc);
  return items
    .map(({ address, data }) => {
      const id = unpad(data.templateId);
      const key = `${id}@${data.templateVersion}`;
      return {
        address,
        template: data,
        id,
        key,
        category: unpad(data.category),
        marketType: unpad(data.marketType),
        specUri: unpad(data.specUri),
        published: PUBLISHED.has(key),
      };
    })
    .sort((a, b) => a.key.localeCompare(b.key));
}

export const specPath = (t: { id: string; template: { templateVersion: number } }) => `/templates/${t.id}/${t.template.templateVersion}.json`;

export const RESOLVER_MODE: Record<res.ResolverMode, string> = {
  [res.ResolverMode.OnChainVerified]: 'On-chain verified (anyone submits the proof)',
  [res.ResolverMode.AutomaticWithEscalation]: 'Automatic, with escalation to a person',
  [res.ResolverMode.Manual]: 'Manual',
};

export const REGISTRATION_MODE: Record<res.RegistrationMode, string> = {
  [res.RegistrationMode.Permissionless]: 'Permissionless',
  [res.RegistrationMode.Approval]: 'Registrar approval',
};

export const TEMPLATE_STATUS: Record<res.TemplateStatus, string> = {
  [res.TemplateStatus.Active]: 'Active',
  [res.TemplateStatus.Deprecated]: 'Deprecated',
};

export function formatSeconds(s: bigint | number) {
  const n = Number(s);
  if (n >= 86_400 && n % 86_400 === 0) return `${n / 86_400} d`;
  if (n >= 3600) return `${Math.round(n / 360) / 10} h`;
  if (n >= 60) return `${Math.round(n / 60)} min`;
  return `${n} s`;
}

// ---------------------------------------------------------------------------
// Resolution records and disputes
// ---------------------------------------------------------------------------

export type RecordView = { address: Address; record: res.Resolution };

export async function fetchRecords(rpc: Rpc<SolanaRpcApi>): Promise<RecordView[]> {
  const items = await programAccounts(res.getResolutionDiscriminatorBytes(), (d) => res.getResolutionDecoder().decode(d), rpc);
  return items.map(({ address, data }) => ({ address, record: data })).sort((a, b) => Number(b.record.registeredAt - a.record.registeredAt));
}

export async function fetchRecord(rpc: Rpc<SolanaRpcApi>, address: Address) {
  const r = await res.fetchMaybeResolution(rpc, address);
  return r.exists ? r.data : null;
}

export async function fetchDisputes(rpc: Rpc<SolanaRpcApi>, record: Address) {
  // Dispute: discriminator 8, version 1, bump 1, then the record (byte 10).
  const accounts = await rpc
    .getProgramAccounts(pdas.RESOLUTION_ID, {
      encoding: 'base64',
      filters: [
        { memcmp: { offset: 0n, bytes: b58.decode(res.getDisputeDiscriminatorBytes()) as Base58EncodedBytes, encoding: 'base58' } },
        { memcmp: { offset: 10n, bytes: b58.decode(getAddressEncoder().encode(record)) as Base58EncodedBytes, encoding: 'base58' } },
      ],
    })
    .send();
  return accounts
    .map((a) => ({ address: a.pubkey, dispute: res.getDisputeDecoder().decode(enc.encode(a.account.data[0])) }))
    .sort((a, b) => Number(a.dispute.filedAt - b.dispute.filedAt));
}

export async function fetchSignatures(rpc: Rpc<SolanaRpcApi>, address: Address) {
  return rpc.getSignaturesForAddress(address, { limit: 20 }).send();
}

export const DISPUTE_STATE: Record<res.DisputeState, string> = {
  [res.DisputeState.Open]: 'Open',
  [res.DisputeState.BondReturned]: 'Upheld: bond returned',
  [res.DisputeState.BondForfeited]: 'Rejected: bond forfeited',
};

export const RULING: Record<res.RulingKind, string> = {
  [res.RulingKind.None]: 'None',
  [res.RulingKind.Confirm]: 'Confirmed the posted outcome',
  [res.RulingKind.Correct]: 'Corrected the outcome',
  [res.RulingKind.Void]: 'Voided the market',
};

/** Known integrators, by their Integrator account. Others show their address. */
const EXAMPLE_INTEGRATOR_PROGRAM = '4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE' as Address;

let integratorNames: Promise<Map<string, string>> | undefined;
export function knownIntegrators() {
  integratorNames ??= (async () => {
    const [exampleAuthority] = await getProgramDerivedAddress({
      programAddress: EXAMPLE_INTEGRATOR_PROGRAM,
      seeds: [new TextEncoder().encode('authority')],
    });
    return new Map([
      [await pdas.appIntegrator(), 'Trayse app'],
      [await pdas.integrator(exampleAuthority), 'Example integrator'],
    ]);
  })();
  return integratorNames;
}

/**
 * Outcome labels by template, from each specification's `outcomes`, with the
 * market's own parameters (team names, line) left out: those are not public
 * on chain, only committed to.
 */
const OUTCOME_LABELS_BY_TEMPLATE: Record<string, string[]> = {
  'crypto.price_at_time.gte': ['Yes', 'No'],
  'crypto.price_at_time.lt': ['Yes', 'No'],
  'football.match_result.ft': ['Home win', 'Draw', 'Away win'],
  'football.btts': ['Yes', 'No'],
  'football.total_goals.ou': ['Over', 'Under'],
};

export const outcomeLabels = (templateId: string) => OUTCOME_LABELS_BY_TEMPLATE[templateId] ?? null;

/** Outcome as the record states it: final, posted, or not yet. */
export function outcomeText(r: res.Resolution, labels: string[] | null) {
  const label = (i: number) => labels?.[i] ?? `Outcome ${i}`;
  if (r.state === res.ResolutionState.Final) return r.void ? `Void (reason ${r.voidReason})` : label(r.outcome);
  if (r.state === res.ResolutionState.Cancelled) return 'Cancelled';
  if (r.postedAt > 0n) return r.postedVoid ? `Void posted (reason ${r.postedVoidReason})` : `${label(r.postedOutcome)} (posted)`;
  return '—';
}

export const isZero = (b: ReadonlyUint8Array) => b.every((x) => x === 0);
export { hex };
