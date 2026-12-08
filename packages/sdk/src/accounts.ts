// Account and event decoders. Accounts decode with the Codama codecs
// generated from the committed IDL; events are emitted by CPI to the
// program itself (Anchor `emit_cpi!`), so they appear as inner instructions
// whose data is the event tag, the event discriminator and the event.
import { type Address, type GetAccountInfoApi, type Rpc, type ReadonlyUint8Array } from '@solana/kit';
import * as res from '@trayse/clients/resolution';

export type ResolutionRecord = res.Resolution;
export type TemplateRecord = res.Template;
export type DisputeRecord = res.Dispute;
export { ResolutionState, RulingKind, TemplateStatus } from '@trayse/clients/resolution';

export const fetchResolution = (rpc: Rpc<GetAccountInfoApi>, address: Address) => res.fetchResolution(rpc, address);
export const fetchMaybeResolution = (rpc: Rpc<GetAccountInfoApi>, address: Address) =>
  res.fetchMaybeResolution(rpc, address);
export const fetchTemplate = (rpc: Rpc<GetAccountInfoApi>, address: Address) => res.fetchTemplate(rpc, address);
export const fetchDispute = (rpc: Rpc<GetAccountInfoApi>, address: Address) => res.fetchDispute(rpc, address);

/** Decodes raw resolution account data (discriminator included). */
export function decodeResolutionData(data: ReadonlyUint8Array): ResolutionRecord {
  if (!startsWith(data, res.RESOLUTION_DISCRIMINATOR)) throw new Error('not a resolution record');
  return res.getResolutionDecoder().decode(data);
}

/** What a record settles on, or `null` before it is Final. */
export function finalResult(r: ResolutionRecord): { kind: 'outcome'; index: number } | { kind: 'void'; reason: number } | null {
  if (r.state !== res.ResolutionState.Final) return null;
  return r.void ? { kind: 'void', reason: r.voidReason } : { kind: 'outcome', index: r.outcome };
}

/** Anchor's tag before every event emitted by self-CPI: sha256("anchor:event")[..8]. */
export const EVENT_IX_TAG = new Uint8Array([0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d]);

type EventTable = { name: string; discriminator: ReadonlyUint8Array; decode: (d: ReadonlyUint8Array) => unknown }[];

// Every `<NAME>_EVENT_DISCRIMINATOR` of the generated client, with its decoder.
const EVENTS: EventTable = Object.entries(res)
  .filter(([k]) => k.endsWith('_EVENT_DISCRIMINATOR'))
  .map(([k, disc]) => {
    const name = k
      .replace(/_EVENT_DISCRIMINATOR$/, '')
      .toLowerCase()
      .replace(/(^|_)([a-z])/g, (_, __, c: string) => c.toUpperCase());
    const decoder = (res as Record<string, unknown>)[`get${name}EventDecoder`] as () => { decode: (d: ReadonlyUint8Array) => unknown };
    return { name, discriminator: disc as ReadonlyUint8Array, decode: (d) => decoder().decode(d) };
  });

export type DecodedEvent = { name: string; data: Record<string, unknown> };

/**
 * Decodes one Resolution-program event from inner instruction data (with the
 * event tag) or from event bytes alone; `null` if it is not an event.
 */
export function decodeEvent(data: ReadonlyUint8Array): DecodedEvent | null {
  const body = startsWith(data, EVENT_IX_TAG) ? data.slice(8) : data;
  for (const e of EVENTS) {
    if (startsWith(body, e.discriminator)) return { name: e.name, data: e.decode(body) as Record<string, unknown> };
  }
  return null;
}

/** Names of every event the decoder knows. */
export const eventNames = () => EVENTS.map((e) => e.name);

function startsWith(data: ReadonlyUint8Array, prefix: ReadonlyUint8Array) {
  if (data.length < prefix.length) return false;
  for (let i = 0; i < prefix.length; i++) if (data[i] !== prefix[i]) return false;
  return true;
}
