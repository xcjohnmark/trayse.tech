// Reads straight from the chain (no indexer yet: Phase 4.1), plus the price
// templates' metadata and plain-language error messages.
import {
  type Address,
  type Base58EncodedBytes,
  type ReadonlyUint8Array,
  type Rpc,
  type SolanaRpcApi,
  getAddressEncoder,
  getBase58Decoder,
  getBase58Encoder,
  getBase64Encoder,
} from '@solana/kit';
import { markets as mkt, pdas, resolution as res } from '@trayse/clients';

import { UNIT } from './config';

// ---------------------------------------------------------------------------
// Price templates (templates/crypto.price_at_time.*@1; feeds from the
// allowlist in the template JSON, served from /templates for "Verify rules").
// ---------------------------------------------------------------------------

export type PriceTemplate = {
  key: string;
  id: string;
  version: number;
  name: string;
  /** Question pattern from the template. */
  pattern: string;
  rule: string;
  /** What a price exactly at the strike resolves to, stated up front. */
  tie: string;
};

export const PRICE_TEMPLATES: PriceTemplate[] = [
  {
    key: 'crypto.price_at_time.gte@1',
    id: 'crypto.price_at_time.gte',
    version: 1,
    name: 'At or above a price',
    pattern: 'Will {asset}/USD be at or above {strike} at {expiry_utc}?',
    rule: 'Yes if the first Pyth price at or after expiry is greater than or equal to the strike.',
    tie: 'A price exactly at the strike resolves Yes.',
  },
  {
    key: 'crypto.price_at_time.lt@1',
    id: 'crypto.price_at_time.lt',
    version: 1,
    name: 'Strictly below a price',
    pattern: 'Will {asset}/USD be strictly below {strike} at {expiry_utc}?',
    rule: 'Yes if the first Pyth price at or after expiry is strictly below the strike.',
    tie: 'A price exactly at the strike resolves No.',
  },
];

export const FEEDS: { id: string; asset: string; symbol: string }[] = [
  { id: 'e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43', asset: 'BTC', symbol: 'Crypto.BTC/USD' },
  { id: 'ff61491a931112ddf1bd8147cd1b641375f79f5825126d665480874634fd0ace', asset: 'ETH', symbol: 'Crypto.ETH/USD' },
  { id: 'ef0d8b6fda2ceba41da15d4095d1da392a0d2f8ed0c6c7bc0f4cfac8c280b56d', asset: 'SOL', symbol: 'Crypto.SOL/USD' },
];

export const hex = (b: ArrayLike<number>) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
export const templateIdBytes = (id: string) => pdas.padded(id, 48);

let templateAddresses: Promise<Map<string, PriceTemplate>> | undefined;
/** Template account address -> template, for the price templates. */
export function priceTemplatesByAddress() {
  templateAddresses ??= Promise.all(
    PRICE_TEMPLATES.map(async (t) => [await pdas.template(templateIdBytes(t.id), t.version), t] as const),
  ).then((e) => new Map(e));
  return templateAddresses;
}

/** `price × 10^expo` as a plain decimal string (no rounding). */
export function scaledDecimal(value: bigint, expo: number): string {
  const neg = value < 0n;
  let s = (neg ? -value : value).toString();
  if (expo >= 0) return (neg ? '-' : '') + s + '0'.repeat(expo);
  const d = -expo;
  s = s.padStart(d + 1, '0');
  const int = s.slice(0, s.length - d);
  const frac = s.slice(s.length - d).replace(/0+$/, '');
  return (neg ? '-' : '') + int + (frac ? `.${frac}` : '');
}

export const usd = (decimal: string) => {
  const [i, f] = decimal.split('.');
  return `$${Number(i).toLocaleString('en-US')}${f ? `.${f}` : ''}`;
};

export function expiryUtc(unix: bigint) {
  return `${new Date(Number(unix) * 1000).toISOString().slice(0, 16).replace('T', ' ')} UTC`;
}

// ---------------------------------------------------------------------------
// Markets
// ---------------------------------------------------------------------------

export type MarketView = {
  address: Address;
  market: mkt.Market;
  record: res.Resolution | null;
  template: PriceTemplate | null;
  asset: string | null;
  strike: string | null;
  question: string;
  /** One label per outcome. */
  labels: string[];
  /** Published question and parameters, for markets the app does not render itself. */
  content: MarketContent | null;
  /** 0 for the Pyth price templates, 1 for resolver templates, null when unknown. */
  tier: 0 | 1 | null;
};

/**
 * A public market's question, outcomes and committed parameters, published
 * as a static file until the backend's content store exists (4.1) [Proposed].
 * Nothing here is trusted: VerifyMarket recomputes both commitments.
 */
export type MarketContent = {
  format: 'trayse.market-content.v1';
  market: string;
  /** Template key, `id@version`. */
  template: string;
  question: string;
  outcomes: string[];
  parameters_json: string;
  /** Hex, 32 bytes. */
  salt: string;
};

const contentCache = new Map<string, Promise<MarketContent | null>>();

export function fetchMarketContent(address: Address): Promise<MarketContent | null> {
  let hit = contentCache.get(address);
  if (!hit) {
    hit = fetch(`/markets/${address}.json`)
      .then((r) => (r.ok ? (r.json() as Promise<MarketContent>) : null))
      .then((c) => (c && c.market === address && Array.isArray(c.outcomes) ? c : null))
      .catch(() => {
        // A network failure is retried on the next read; a 404 stays cached.
        contentCache.delete(address);
        return null;
      });
    contentCache.set(address, hit);
  }
  return hit;
}

const b58 = getBase58Decoder();

function renderQuestion(t: PriceTemplate | null, record: res.Resolution | null): Pick<MarketView, 'asset' | 'strike' | 'question'> {
  if (!t || !record) return { asset: null, strike: null, question: 'Market (template not shown in this app yet)' };
  const feed = FEEDS.find((f) => f.id === hex(record.price.feedId));
  const strike = scaledDecimal(record.price.strikePrice, record.price.strikeExpo);
  const question = t.pattern
    .replace('{asset}', feed?.asset ?? 'Unknown feed')
    .replace('{strike}', usd(strike))
    .replace('{expiry_utc}', expiryUtc(record.earliestResolution));
  return { asset: feed?.asset ?? null, strike, question };
}

async function withRecords(rpc: Rpc<SolanaRpcApi>, items: { address: Address; market: mkt.Market }[]): Promise<MarketView[]> {
  if (items.length === 0) return [];
  const templates = await priceTemplatesByAddress();
  const records = await res.fetchAllMaybeResolution(rpc, items.map((i) => i.market.resolution));
  return Promise.all(
    items.map(async (i, k) => {
      const r = records[k];
      const record = r.exists ? r.data : null;
      const template = record ? (templates.get(record.template) ?? null) : null;
      const n = i.market.outcomeCount;
      if (template) return { ...i, record, template, ...renderQuestion(template, record), labels: OUTCOME_LABELS, content: null, tier: 0 as const };
      const content = await fetchMarketContent(i.address);
      const fallback = renderQuestion(null, record);
      return {
        ...i,
        record,
        template: null,
        ...fallback,
        question: content?.question ?? fallback.question,
        labels: content && content.outcomes.length === n ? content.outcomes : Array.from({ length: n }, (_, o) => `Outcome ${o + 1}`),
        content,
        // The only non-price templates registered so far are the football ones (tier 1).
        tier: content ? (1 as const) : null,
      };
    }),
  );
}

export async function fetchMarkets(rpc: Rpc<SolanaRpcApi>): Promise<MarketView[]> {
  const disc = b58.decode(mkt.getMarketDiscriminatorBytes()) as Base58EncodedBytes;
  const accounts = await rpc
    .getProgramAccounts(pdas.MARKETS_ID, {
      encoding: 'base64',
      filters: [{ memcmp: { offset: 0n, bytes: disc, encoding: 'base58' } }],
    })
    .send();
  const enc = getBase64Encoder();
  const items = accounts.map((a) => ({
    address: a.pubkey,
    market: mkt.getMarketDecoder().decode(enc.encode(a.account.data[0])),
  }));
  items.sort((x, y) => Number(y.market.createdAt - x.market.createdAt));
  return withRecords(rpc, items);
}

export async function fetchMarket(rpc: Rpc<SolanaRpcApi>, address: Address): Promise<MarketView | null> {
  const m = await mkt.fetchMaybeMarket(rpc, address);
  if (!m.exists) return null;
  const [view] = await withRecords(rpc, [{ address, market: m.data }]);
  return view;
}

/** Positions of `owner` (owner sits at byte 42: disc 8, version 1, bump 1, market 32). */
// ---------------------------------------------------------------------------
// Settlement proof: the PriceSettled event from the resolve transaction
// ---------------------------------------------------------------------------

/** Anchor's `emit_cpi!` tag: the first 8 bytes of every event self-CPI. */
const EVENT_IX_TAG = [0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];

export type PriceSettlement = res.PriceSettledEvent & { signature: string; blockTime: bigint | null };

/**
 * The Pyth update a price market resolved on, read from the
 * `resolve_with_pyth` transaction (no indexer yet). Only a self-CPI by the
 * Resolution program counts, so another program cannot forge the event.
 * Newest first: if a record was resolved more than once, the latest wins.
 */
export async function fetchPriceSettlement(rpc: Rpc<SolanaRpcApi>, record: Address): Promise<PriceSettlement | null> {
  const b58 = getBase58Encoder();
  const decoder = res.getPriceSettledEventDecoder();
  const disc = res.PRICE_SETTLED_EVENT_DISCRIMINATOR;
  const sigs = await rpc.getSignaturesForAddress(record, { limit: 25 }).send();
  for (const s of sigs) {
    if (s.err) continue;
    const tx = await rpc
      .getTransaction(s.signature, { encoding: 'json', maxSupportedTransactionVersion: 0, commitment: 'confirmed' })
      .send();
    if (!tx?.meta?.innerInstructions) continue;
    const keys: string[] = [
      ...tx.transaction.message.accountKeys,
      ...(tx.meta.loadedAddresses?.writable ?? []),
      ...(tx.meta.loadedAddresses?.readonly ?? []),
    ];
    for (const group of tx.meta.innerInstructions) {
      for (const ix of group.instructions) {
        if (keys[ix.programIdIndex] !== pdas.RESOLUTION_ID) continue;
        const data = b58.encode(ix.data);
        if (data.length < 16 || !EVENT_IX_TAG.every((b, i) => data[i] === b)) continue;
        if (!disc.every((b, i) => data[8 + i] === b)) continue;
        const event = decoder.decode(data.slice(8));
        if (event.resolution !== record) continue;
        return { ...event, signature: s.signature, blockTime: tx.blockTime === null ? null : BigInt(tx.blockTime) };
      }
    }
  }
  return null;
}

export async function fetchPositions(rpc: Rpc<SolanaRpcApi>, owner: Address) {
  const disc = b58.decode(mkt.getPositionDiscriminatorBytes()) as Base58EncodedBytes;
  const ownerB58 = b58.decode(getAddressEncoder().encode(owner)) as Base58EncodedBytes;
  const accounts = await rpc
    .getProgramAccounts(pdas.MARKETS_ID, {
      encoding: 'base64',
      filters: [
        { memcmp: { offset: 0n, bytes: disc, encoding: 'base58' } },
        { memcmp: { offset: 42n, bytes: ownerB58, encoding: 'base58' } },
      ],
    })
    .send();
  const enc = getBase64Encoder();
  return accounts.map((a) => ({
    address: a.pubkey,
    position: mkt.getPositionDecoder().decode(enc.encode(a.account.data[0])),
  }));
}

// ---------------------------------------------------------------------------
// Private markets (Phase 4.3): approvals are on-chain records
// ---------------------------------------------------------------------------

/** The default key: a market with no channel stores it in `channel`. */
const NO_CHANNEL = '11111111111111111111111111111111';

export const isPrivate = (m: mkt.Market) => m.visibility === mkt.Visibility.Private;

/**
 * A voided market's refund factor in ppm: the one stored at settlement or,
 * before it, the one `settle` will store (pool = reserve + fees, capped at
 * 100% of total cost basis; `trayse_lmsr::refund_factor_ppm`).
 */
export function refundFactorPpm(m: mkt.Market): bigint {
  if (m.phase === mkt.MarketPhase.SettledVoided) return BigInt(m.refundFactorPpm);
  const pool = m.reserve + m.accruedFees;
  return m.totalCostBasis <= pool ? 1_000_000n : (pool * 1_000_000n) / m.totalCostBasis;
}

export type BuyAccess = { allowed: boolean; marketAccess?: Address; channelMember?: Address };

/**
 * Whether `wallet` may buy, and which approval record `buy` needs (§21.5):
 * public market or creator, no record; otherwise an approved
 * `MarketAccess`, or an approved `ChannelMember` of the market's channel.
 * The program re-checks all of this; this only picks the account to pass.
 */
export async function buyAccess(rpc: Rpc<SolanaRpcApi>, address: Address, m: mkt.Market, wallet: Address): Promise<BuyAccess> {
  if (!isPrivate(m) || wallet === m.creator) return { allowed: true };
  const accessAddress = await pdas.marketAccess(address, wallet);
  const access = await mkt.fetchMaybeMarketAccess(rpc, accessAddress);
  if (access.exists && access.data.status === mkt.AccessStatus.Approved) return { allowed: true, marketAccess: accessAddress };
  if (m.channel !== NO_CHANNEL) {
    const memberAddress = await pdas.channelMember(m.channel, wallet);
    const member = await mkt.fetchMaybeChannelMember(rpc, memberAddress);
    if (member.exists && member.data.status === mkt.MemberStatus.Approved) return { allowed: true, channelMember: memberAddress };
  }
  return { allowed: false };
}

/** Wallets with an approved `MarketAccess` for `market` (market sits at byte 10: disc 8, version 1, bump 1). */
export async function fetchApprovedTraders(rpc: Rpc<SolanaRpcApi>, market: Address) {
  const disc = b58.decode(mkt.getMarketAccessDiscriminatorBytes()) as Base58EncodedBytes;
  const marketB58 = b58.decode(getAddressEncoder().encode(market)) as Base58EncodedBytes;
  const accounts = await rpc
    .getProgramAccounts(pdas.MARKETS_ID, {
      encoding: 'base64',
      filters: [
        { memcmp: { offset: 0n, bytes: disc, encoding: 'base58' } },
        { memcmp: { offset: 10n, bytes: marketB58, encoding: 'base58' } },
      ],
    })
    .send();
  const enc = getBase64Encoder();
  return accounts
    .map((a) => ({ address: a.pubkey, access: mkt.getMarketAccessDecoder().decode(enc.encode(a.account.data[0])) }))
    .filter((a) => a.access.status === mkt.AccessStatus.Approved)
    .sort((x, y) => Number(y.access.updatedAt - x.access.updatedAt));
}

/** Approvals per transaction from the app: 11 fit in one packet (4.3.4); one is kept spare. */
export const APPROVALS_PER_TX = 10;

export async function fetchAppConfig(rpc: Rpc<SolanaRpcApi>) {
  const c = await mkt.fetchMaybeAppConfig(rpc, await pdas.appConfig());
  return c.exists ? c.data : null;
}

/** Collateral balance (base units) of `owner`'s associated token account. */
export async function collateralBalance(rpc: Rpc<SolanaRpcApi>, ata: Address): Promise<bigint> {
  try {
    const b = await rpc.getTokenAccountBalance(ata).send();
    return BigInt(b.value.amount);
  } catch {
    return 0n;
  }
}

// ---------------------------------------------------------------------------
// Display
// ---------------------------------------------------------------------------

export function formatUsdc(base: bigint, digits = 2) {
  const neg = base < 0n;
  const v = neg ? -base : base;
  const whole = v / UNIT;
  const frac = (v % UNIT).toString().padStart(6, '0').slice(0, digits);
  return `${neg ? '−' : ''}${whole.toLocaleString('en-US')}${digits ? `.${frac}` : ''}`;
}

export function parseUsdc(text: string): bigint | null {
  const t = text.trim();
  if (!/^\d+(\.\d{0,6})?$/.test(t)) return null;
  const [i, f = ''] = t.split('.');
  return BigInt(i) * UNIT + BigInt(f.padEnd(6, '0'));
}

/** Shares are 6-decimal units too (1 share pays 1 USDC). */
export const formatShares = (s: bigint) => formatUsdc(s, 2);

export const PHASE_LABEL: Record<mkt.MarketPhase, string> = {
  [mkt.MarketPhase.Unfunded]: 'Unfunded',
  [mkt.MarketPhase.Open]: 'Open',
  [mkt.MarketPhase.SettledResolved]: 'Resolved',
  [mkt.MarketPhase.SettledVoided]: 'Voided',
  [mkt.MarketPhase.Cancelled]: 'Cancelled',
};

export const STATE_LABEL: Record<res.ResolutionState, string> = {
  [res.ResolutionState.Registered]: 'Registered',
  [res.ResolutionState.OutcomePosted]: 'Outcome posted',
  [res.ResolutionState.Disputed]: 'Disputed',
  [res.ResolutionState.Final]: 'Final',
  [res.ResolutionState.Cancelled]: 'Cancelled',
};

export const OUTCOME_LABELS = ['Yes', 'No'];

// ---------------------------------------------------------------------------
// Errors in plain language
// ---------------------------------------------------------------------------

const PLAIN: Record<number, string> = {
  6009: 'New activity is paused on this app right now.',
  6020: 'This market is not in the right state for that.',
  6025: 'Trading has closed for this market.',
  6026: 'Funding is below the minimum.',
  6029: 'The result is not final yet. Redeeming opens when it is.',
  6031: 'The amount is below the minimum trade.',
  6032: 'The price moved past your slippage limit. Nothing moved.',
  6033: 'You do not hold that many shares.',
  6034: 'You do not have access to this market.',
  6035: 'This trade would push the price outside the allowed range.',
  6037: 'Already claimed.',
  6042: 'Funding is above the maximum for this market.',
};

type ErrorLike = { message?: unknown; cause?: unknown; context?: { code?: unknown; cause?: unknown; logs?: unknown } };

// Kit wraps failures: the real error and the transaction logs sit on
// `cause` or `context.cause` and `context.logs`, several levels down.
function errorChain(e: unknown): ErrorLike[] {
  const out: ErrorLike[] = [];
  for (let x = e as ErrorLike | undefined, i = 0; x && typeof x === 'object' && i < 8; i++) {
    out.push(x);
    const next = (x.cause ?? x.context?.cause) as ErrorLike | undefined;
    x = next === x ? undefined : next;
  }
  return out;
}

function errorText(e: unknown) {
  return errorChain(e)
    .flatMap((x) => [String(x.message ?? ''), ...(Array.isArray(x.context?.logs) ? x.context.logs.map(String) : [])])
    .join('\n');
}

/** A Trayse program error code (6000 and up) anywhere in the chain. */
function customCode(e: unknown): number | null {
  for (const x of errorChain(e)) {
    if (typeof x.context?.code === 'number' && x.context.code >= 6000) return x.context.code;
  }
  const m = /custom program error: (?:0x([0-9a-f]+)|#(\d+))/i.exec(errorText(e));
  if (m) {
    const code = m[1] ? parseInt(m[1], 16) : Number(m[2]);
    if (code >= 6000) return code;
  }
  return null;
}

export function explainError(e: unknown): { message: string; nothingMoved: boolean } {
  const text = errorText(e) || String(e);
  if (/user rejected|reject|denied|cancel/i.test(text) && !/program/i.test(text)) {
    return { message: 'You cancelled the request in your wallet. Nothing moved.', nothingMoved: true };
  }
  const code = customCode(e);
  if (code !== null) {
    const msg =
      PLAIN[code] ??
      (code < 6100 ? mkt.getTrayseMarketsErrorMessage(code as mkt.TrayseMarketsError) : `Program error ${code}`);
    const sentence = /[.!?]$/.test(msg) ? msg : `${msg}.`;
    return { message: `${sentence}${/Nothing moved/.test(msg) ? '' : ' Nothing moved.'}`, nothingMoved: true };
  }
  if (/insufficient (funds|lamports)/i.test(text)) {
    return { message: 'Not enough balance for this transaction. Nothing moved.', nothingMoved: true };
  }
  if (/blockhash/i.test(text)) return { message: 'The network took too long. Try again.', nothingMoved: true };
  // Anything else that failed in simulation never reached the chain.
  if (/simulat/i.test(text)) return { message: 'The network rejected this transaction before it ran. Nothing moved.', nothingMoved: true };
  return { message: String((e as Error)?.message ?? e).slice(0, 240), nothingMoved: false };
}

// ---------------------------------------------------------------------------
// Activity and price history, read from the market's own transactions
// ---------------------------------------------------------------------------

export type ActivityItem = {
  kind: 'funded' | 'buy' | 'sell' | 'redeem' | 'refund' | 'settled' | 'withdraw' | 'cancelled';
  /** The wallet that acted (the creator for funding and withdrawals). */
  who: Address | null;
  outcome: number | null;
  shares: bigint | null;
  /** USDC moved: paid for a buy, received for a sell, redeem, refund or withdrawal. */
  amount: bigint | null;
  /** Shares outstanding per outcome after a trade (to price the history). */
  q: bigint[] | null;
  at: bigint;
  signature: string;
};

/** Transactions never change once confirmed, so each is decoded once per market and session. */
const txCache = new Map<string, ActivityItem[]>();

function decodeMarketEvents(tx: NonNullable<Awaited<ReturnType<ReturnType<Rpc<SolanaRpcApi>['getTransaction']>['send']>>>, market: Address, signature: string) {
  const out: ActivityItem[] = [];
  if (!tx.meta?.innerInstructions) return out;
  const keys: string[] = [
    ...tx.transaction.message.accountKeys,
    ...(tx.meta.loadedAddresses?.writable ?? []),
    ...(tx.meta.loadedAddresses?.readonly ?? []),
  ];
  const b58 = getBase58Encoder();
  const is = (data: ReadonlyUint8Array, disc: ReadonlyUint8Array) => disc.every((b, i) => data[8 + i] === b);
  for (const group of tx.meta.innerInstructions) {
    for (const ix of group.instructions) {
      // Only a self-CPI by the Markets program counts: no other program can forge it.
      if (keys[ix.programIdIndex] !== pdas.MARKETS_ID) continue;
      const data = b58.encode(ix.data);
      if (data.length < 16 || !EVENT_IX_TAG.every((b, i) => data[i] === b)) continue;
      const body = data.slice(8);
      if (is(data, mkt.BOUGHT_EVENT_DISCRIMINATOR)) {
        const e = mkt.getBoughtEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'buy', who: e.trader, outcome: e.outcome, shares: e.shares, amount: e.amount, q: e.q, at: e.tradedAt, signature });
      } else if (is(data, mkt.SOLD_EVENT_DISCRIMINATOR)) {
        const e = mkt.getSoldEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'sell', who: e.trader, outcome: e.outcome, shares: e.shares, amount: e.proceeds, q: e.q, at: e.tradedAt, signature });
      } else if (is(data, mkt.MARKET_FUNDED_EVENT_DISCRIMINATOR)) {
        const e = mkt.getMarketFundedEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'funded', who: null, outcome: null, shares: null, amount: e.funding, q: null, at: e.fundedAt, signature });
      } else if (is(data, mkt.REDEEMED_EVENT_DISCRIMINATOR)) {
        const e = mkt.getRedeemedEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'redeem', who: e.owner, outcome: null, shares: e.shares, amount: e.amount, q: null, at: e.redeemedAt, signature });
      } else if (is(data, mkt.REFUND_CLAIMED_EVENT_DISCRIMINATOR)) {
        const e = mkt.getRefundClaimedEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'refund', who: e.owner, outcome: null, shares: null, amount: e.amount, q: null, at: e.claimedAt, signature });
      } else if (is(data, mkt.MARKET_SETTLED_EVENT_DISCRIMINATOR)) {
        const e = mkt.getMarketSettledEventDecoder().decode(body);
        const voided = e.phase === mkt.MarketPhase.SettledVoided;
        if (e.market === market) out.push({ kind: 'settled', who: null, outcome: voided ? null : e.winningOutcome, shares: null, amount: null, q: null, at: e.settledAt, signature });
      } else if (is(data, mkt.LIQUIDITY_WITHDRAWN_EVENT_DISCRIMINATOR)) {
        const e = mkt.getLiquidityWithdrawnEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'withdraw', who: e.creator, outcome: null, shares: null, amount: e.amount, q: null, at: e.withdrawnAt, signature });
      } else if (is(data, mkt.MARKET_CANCELLED_EVENT_DISCRIMINATOR)) {
        const e = mkt.getMarketCancelledEventDecoder().decode(body);
        if (e.market === market) out.push({ kind: 'cancelled', who: null, outcome: null, shares: null, amount: e.returned, q: null, at: e.cancelledAt, signature });
      }
    }
  }
  return out;
}

/**
 * The market's activity, oldest first, from its most recent transactions
 * (`limit`, newest first from the RPC). There is no indexer yet, so history
 * older than the limit, or than the RPC keeps, is not shown.
 */
export async function fetchMarketActivity(rpc: Rpc<SolanaRpcApi>, market: Address, limit = 60): Promise<{ items: ActivityItem[]; complete: boolean }> {
  const sigs = await rpc.getSignaturesForAddress(market, { limit }).send();
  const keyOf = (sig: string) => `${market}:${sig}`;
  const todo = sigs.filter((s) => !s.err && !txCache.has(keyOf(s.signature))).map((s) => s.signature);
  // A few at a time: the public devnet endpoint rate-limits bursts.
  for (let i = 0; i < todo.length; i += 4) {
    await Promise.all(
      todo.slice(i, i + 4).map(async (sig) => {
        const tx = await rpc.getTransaction(sig, { encoding: 'json', maxSupportedTransactionVersion: 0, commitment: 'confirmed' }).send();
        if (tx) txCache.set(keyOf(sig), decodeMarketEvents(tx, market, sig));
      }),
    );
  }
  // Oldest transaction first; the sort is stable, so events in the same second keep chain order.
  const items = [...sigs].reverse().flatMap((s) => txCache.get(keyOf(s.signature)) ?? []).sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
  return { items, complete: sigs.length < limit };
}
