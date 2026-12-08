'use client';

// Trust and evidence (D.4.6): tier badge, "Verify rules" (recomputes the
// template's spec hash in the browser and compares it with the chain), and
// the resolution timeline, and the settlement proof (the Pyth price a market
// resolved on, rechecked against the strike in the browser).
import { fetchMaybeTemplate, RulingKind } from '@trayse/clients/resolution';
import { ShieldCheck, ShieldX } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import { client } from '@/lib/client';
import { OUTCOME_LABELS, STATE_LABEL, expiryUtc, scaledDecimal, usd, type MarketContent, type PriceSettlement, type PriceTemplate } from '@/lib/chain';
import { explorerTx } from '@/lib/config';
import { cn } from '@/lib/utils';

import { AddressDisplay } from './data';
import { loadCommit, toHex } from '@/lib/wasm';

import type { markets as mkt, resolution as res } from '@trayse/clients';

const TIERS = [
  { name: 'Tier 0 · On-chain verified', short: 'On-chain verified', className: 'border-tier-0/40 text-tier-0' },
  { name: 'Tier 1 · Official source', short: 'Official source', className: 'border-tier-1/40 text-tier-1' },
  { name: 'Tier 2 · Documentary evidence', short: 'Documentary evidence', className: 'border-tier-2/40 text-tier-2' },
  { name: 'Tier 3 · Named judge', short: 'Named judge', className: 'border-tier-3/40 text-tier-3' },
];

export function TierBadge({ tier, compact = false }: { tier: number; compact?: boolean }) {
  const t = TIERS[tier] ?? TIERS[3];
  return (
    <Badge variant="outline" className={cn('gap-1 bg-transparent', t.className)}>
      <ShieldCheck className="size-3" aria-hidden />
      {compact ? t.short : t.name}
    </Badge>
  );
}

type Check = { state: 'idle' | 'running' | 'match' | 'mismatch' | 'error'; computed?: string; onChain?: string; note?: string };

/** Any template: the price templates and those in the protocol library. */
export type TemplateRef = { id: string; version: number; key: string };

export function VerifyRules({ template, templateAddress }: { template: TemplateRef; templateAddress: string }) {
  const [check, setCheck] = useState<Check>({ state: 'idle' });

  async function run() {
    setCheck({ state: 'running' });
    try {
      const [w, json, onChain] = await Promise.all([
        loadCommit(),
        fetch(`/templates/${template.id}/${template.version}.json`).then((r) => r.arrayBuffer()),
        fetchMaybeTemplate(client.rpc, templateAddress as never),
      ]);
      if (!onChain.exists) throw new Error('The template account was not found on chain.');
      const computed = toHex(w.templateSpecHash(new Uint8Array(json)));
      const stored = toHex(onChain.data.specHash);
      setCheck({ state: computed === stored ? 'match' : 'mismatch', computed, onChain: stored });
    } catch (e) {
      setCheck({ state: 'error', note: String((e as Error).message ?? e) });
    }
  }

  return (
    <Dialog onOpenChange={(open) => open && check.state === 'idle' && void run()}>
      <DialogTrigger render={<Button variant="outline" size="sm" />}>
        <ShieldCheck className="size-4" aria-hidden />
        Verify rules
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Verify the rules</DialogTitle>
          <DialogDescription>
            Your browser hashes the published template ({template.key}) with the protocol&apos;s own code (RFC 8785
            canonical JSON, SHA-256) and compares it with the hash stored on chain when the template was registered.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-3 text-sm">
          {check.state === 'running' && <p className="text-muted-foreground">Hashing…</p>}
          {(check.state === 'match' || check.state === 'mismatch') && (
            <>
              <div
                role="status"
                className={cn(
                  'flex items-center gap-2 rounded-lg border p-3 font-medium',
                  check.state === 'match' ? 'border-yes/40 bg-yes-soft text-yes-text' : 'border-no/40 bg-no-soft text-no-text',
                )}
              >
                {check.state === 'match' ? <ShieldCheck className="size-4" /> : <ShieldX className="size-4" />}
                {check.state === 'match' ? 'Match: these are the rules on chain.' : 'Mismatch: do not trust this page.'}
              </div>
              <dl className="space-y-2">
                <div>
                  <dt className="text-xs text-muted-foreground">Computed in your browser</dt>
                  <dd className="break-all font-mono text-xs">{check.computed}</dd>
                </div>
                <div>
                  <dt className="text-xs text-muted-foreground">Stored on chain</dt>
                  <dd className="break-all font-mono text-xs">{check.onChain}</dd>
                </div>
              </dl>
              <a className="text-brand-text underline-offset-4 hover:underline" href={`/templates/${template.id}/${template.version}.json`} target="_blank" rel="noreferrer">
                Read the full template
              </a>
            </>
          )}
          {check.state === 'error' && (
            <div className="space-y-2">
              <p className="text-no-text">Could not verify: {check.note}</p>
              <Button size="sm" variant="outline" onClick={() => void run()}>
                Try again
              </Button>
            </div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}

type MarketCheck = { state: 'idle' | 'running' | 'done' | 'error'; question?: [string, string]; params?: [string, string]; note?: string };

/**
 * "Verify market": the published question and parameters, hashed with their
 * salt in the browser, against the commitments stored on chain (the market's
 * question commitment and the resolution record's parameter commitment).
 */
export function VerifyMarket({ content, market, record }: { content: MarketContent; market: mkt.Market; record: res.Resolution }) {
  const [check, setCheck] = useState<MarketCheck>({ state: 'idle' });

  async function run() {
    setCheck({ state: 'running' });
    try {
      const w = await loadCommit();
      const salt = fromHex(content.salt);
      if (salt.length !== 32) throw new Error('The published salt is not 32 bytes.');
      const enc = new TextEncoder();
      const q = toHex(w.questionTextCommitment(enc.encode(content.question), salt));
      const pc = toHex(w.marketParamsCommitment(enc.encode(content.parameters_json), salt));
      setCheck({ state: 'done', question: [q, toHex(market.questionCommitment)], params: [pc, toHex(record.parameterCommitment)] });
    } catch (e) {
      setCheck({ state: 'error', note: String((e as Error).message ?? e) });
    }
  }

  const ok = check.state === 'done' && check.question![0] === check.question![1] && check.params![0] === check.params![1];
  return (
    <Dialog onOpenChange={(open) => open && check.state === 'idle' && void run()}>
      <DialogTrigger render={<Button variant="outline" size="sm" />}>
        <ShieldCheck className="size-4" aria-hidden />
        Verify market
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Verify this market</DialogTitle>
          <DialogDescription>
            Your browser hashes the published question and parameters with their salt, using the protocol&apos;s own code, and compares
            them with the commitments fixed on chain when the market was created. If they match, this page shows the market that was
            created, and the resolver must resolve these exact parameters.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-3 text-sm">
          {check.state === 'running' && <p className="text-muted-foreground">Hashing…</p>}
          {check.state === 'done' && (
            <>
              <div
                role="status"
                className={cn(
                  'flex items-center gap-2 rounded-lg border p-3 font-medium',
                  ok ? 'border-yes/40 bg-yes-soft text-yes-text' : 'border-no/40 bg-no-soft text-no-text',
                )}
              >
                {ok ? <ShieldCheck className="size-4" /> : <ShieldX className="size-4" />}
                {ok ? 'Match: this is the market on chain.' : 'Mismatch: do not trust this page.'}
              </div>
              {(
                [
                  ['Question', check.question!],
                  ['Parameters', check.params!],
                ] as const
              ).map(([label, [computed, stored]]) => (
                <dl key={label} className="space-y-1">
                  <dt className="text-xs font-medium">
                    {label}: {computed === stored ? 'match' : 'mismatch'}
                  </dt>
                  <dd className="break-all font-mono text-xs text-muted-foreground">Computed {computed}</dd>
                  <dd className="break-all font-mono text-xs text-muted-foreground">On chain {stored}</dd>
                </dl>
              ))}
              <a className="text-brand-text underline-offset-4 hover:underline" href={`/markets/${content.market}.json`} target="_blank" rel="noreferrer">
                Read the published content
              </a>
            </>
          )}
          {check.state === 'error' && (
            <div className="space-y-2">
              <p className="text-no-text">Could not verify: {check.note}</p>
              <Button size="sm" variant="outline" onClick={() => void run()}>
                Try again
              </Button>
            </div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}

const fromHex = (h: string) => new Uint8Array((h.match(/[0-9a-f]{2}/gi) ?? []).map((b) => parseInt(b, 16)));

const RULING_LABEL: Record<RulingKind, string> = {
  [RulingKind.None]: '',
  [RulingKind.Confirm]: 'Arbiter confirmed',
  [RulingKind.Correct]: 'Arbiter corrected',
  [RulingKind.Void]: 'Arbiter voided',
};

/** The record's own state names (guidelines §7), in order. */
export function ResolutionTimeline({ record }: { record: res.Resolution }) {
  const s = record.state;
  const steps = [
    { label: STATE_LABEL[0], done: true, at: record.registeredAt },
    { label: STATE_LABEL[1], done: s >= 1 && s !== 4, at: record.postedAt },
    ...(record.disputedAt > 0n || s === 2 ? [{ label: STATE_LABEL[2], done: s >= 2 && s !== 4, at: record.disputedAt }] : []),
    // The arbiter's ruling, once made: the record goes final with it.
    ...(record.ruling !== RulingKind.None ? [{ label: RULING_LABEL[record.ruling], done: true, at: 0n }] : []),
    { label: s === 4 ? STATE_LABEL[4] : STATE_LABEL[3], done: s === 3 || s === 4, at: 0n },
  ];
  return (
    <ol className="space-y-2">
      {steps.map((st, i) => (
        <li key={i} className="flex items-center gap-2 text-sm">
          <span className={cn('size-2.5 rounded-[2px]', st.done ? 'bg-yes' : 'bg-muted-foreground/30')} aria-hidden />
          <span className={cn('font-mono text-xs', !st.done && 'text-muted-foreground')}>{st.label}</span>
          {st.done && st.at > 0n && (
            <span className="ml-auto text-xs text-muted-foreground">{expiryUtc(st.at)}</span>
          )}
          <span className="sr-only">{st.done ? 'done' : 'not yet'}</span>
        </li>
      ))}
    </ol>
  );
}

/** Compare `a × 10^ea` with `b × 10^eb` exactly. */
function cmpScaled(a: bigint, ea: number, b: bigint, eb: number) {
  const e = Math.min(ea, eb);
  const x = a * 10n ** BigInt(ea - e);
  const y = b * 10n ** BigInt(eb - e);
  return x === y ? 0 : x > y ? 1 : -1;
}

/**
 * Settlement proof: the Pyth update the program resolved on, with the
 * transaction, and the rule rechecked here from the same numbers.
 */
export function SettlementProof({ proof, template }: { proof: PriceSettlement; template: PriceTemplate }) {
  const price = scaledDecimal(proof.price, proof.exponent);
  const conf = scaledDecimal(proof.conf, proof.exponent);
  const strike = scaledDecimal(proof.strikePrice, proof.strikeExpo);
  const c = cmpScaled(proof.price, proof.exponent, proof.strikePrice, proof.strikeExpo);
  const gte = template.id.endsWith('.gte');
  const yes = gte ? c >= 0 : c < 0;
  const expected = yes ? 0 : 1;
  const relation = c === 0 ? '=' : c > 0 ? '>' : '<';
  const matches = expected === proof.outcome;
  return (
    <div className="space-y-3">
      <dl className="grid gap-3 text-sm sm:grid-cols-2">
        <div className="space-y-0.5">
          <dt className="text-xs text-muted-foreground">Settlement price</dt>
          <dd className="num">
            {usd(price)} <span className="text-muted-foreground">± {usd(conf)}</span>
          </dd>
        </div>
        <div className="space-y-0.5">
          <dt className="text-xs text-muted-foreground">Pyth publish time</dt>
          <dd className="num">{new Date(Number(proof.publishTime) * 1000).toISOString().replace('T', ' ').slice(0, 19)} UTC</dd>
        </div>
        <div className="space-y-0.5">
          <dt className="text-xs text-muted-foreground">Resolve transaction</dt>
          <dd>
            <a className="font-mono text-xs text-brand-text underline-offset-4 hover:underline" href={explorerTx(proof.signature)} target="_blank" rel="noreferrer">
              {proof.signature.slice(0, 8)}…{proof.signature.slice(-8)}
            </a>
            {proof.blockTime !== null && <span className="ml-2 text-xs text-muted-foreground">{expiryUtc(proof.blockTime)}</span>}
          </dd>
        </div>
        <div className="space-y-0.5">
          <dt className="text-xs text-muted-foreground">Pyth price update account</dt>
          <dd>
            <AddressDisplay value={proof.priceUpdate} />
          </dd>
        </div>
      </dl>
      <p className={cn('flex items-start gap-2 rounded-[10px] border p-3 text-sm', matches ? 'border-yes/40' : 'border-no/40')}>
        {matches ? <ShieldCheck className="mt-0.5 size-4 shrink-0 text-yes" aria-hidden /> : <ShieldX className="mt-0.5 size-4 shrink-0 text-no" aria-hidden />}
        <span>
          Checked in your browser: <span className="num">{usd(price)} {relation} {usd(strike)}</span>, so the rule gives{' '}
          <strong>{OUTCOME_LABELS[expected]}</strong>.{' '}
          {matches ? 'This matches the outcome the program posted.' : `The program posted ${OUTCOME_LABELS[proof.outcome] ?? 'another outcome'}: this does not match.`}
        </span>
      </p>
    </div>
  );
}

/**
 * "Verify evidence" (5.2.2): hash an evidence file in the browser with the
 * protocol's content hash (RFC 8785 canonical JSON, then SHA-256; the same
 * for the resolver's bundle, §13.4, and a disputer's document, §13.5) and
 * say which on-chain hash it matches. Nothing is uploaded.
 */
export function VerifyEvidence({ hashes }: { hashes: { label: string; hash: ArrayLike<number> }[] }) {
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  async function check(file: File) {
    let c: Awaited<ReturnType<typeof loadCommit>>;
    try {
      c = await loadCommit();
    } catch {
      setResult({ ok: false, text: 'The hashing module did not load. Reload the page and try again.' });
      return;
    }
    try {
      const got = toHex(c.evidenceBundleHash(new Uint8Array(await file.arrayBuffer())));
      const match = hashes.find((h) => toHex(h.hash) === got);
      setResult(match ? { ok: true, text: `Matches ${match.label}.` } : { ok: false, text: `No match. This file hashes to ${got}.` });
    } catch {
      setResult({ ok: false, text: 'Not a JSON document, so it cannot be an evidence file.' });
    }
  }
  return (
    <div className="space-y-2 rounded-[10px] border border-dashed p-3">
      <label htmlFor="evidence-file" className="text-sm font-medium">
        Verify evidence
      </label>
      <p className="text-pretty text-xs text-muted-foreground">Choose an evidence file. It is hashed in your browser and compared with the chain; nothing is uploaded.</p>
      <input
        id="evidence-file"
        type="file"
        accept=".json,application/json"
        className="block w-full text-sm file:mr-3 file:rounded-md file:border file:bg-background file:px-3 file:py-1.5 file:text-sm"
        onChange={(e) => {
          const f = e.target.files?.[0];
          if (f) void check(f);
        }}
      />
      {result && (
        <p role="status" className={cn('flex items-start gap-1.5 break-all text-sm', result.ok ? 'text-yes-text' : 'text-no-text')}>
          {result.ok ? <ShieldCheck className="mt-0.5 size-4 shrink-0" aria-hidden /> : <ShieldX className="mt-0.5 size-4 shrink-0" aria-hidden />}
          {result.text}
        </p>
      )}
    </div>
  );
}
