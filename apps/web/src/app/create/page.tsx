'use client';

// Creator flow for the price templates (2.7.4): choose a template → set
// parameters → preview the rendered question → choose funding, with a
// price-impact preview → sign (create_market + fund_market in one
// transaction).
//
// Commitments are computed in the browser with trayse-commit (WASM) over a
// random 32-byte salt. [Proposed] Until the off-chain store exists
// (Phase 3/4), the salt and the committed text are kept in this browser's
// localStorage; for price markets the question is also fully derivable from
// the on-chain parameters, which is what the market page shows.
import { findAssociatedTokenPda, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';
import { markets as mkt, pdas } from '@trayse/clients';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useState } from 'react';
import useSWR from 'swr';

import { Countdown, EmptyState, StatusBanner, useNow } from '@/components/trayse/data';
import { TierBadge } from '@/components/trayse/trust';
import { TxStatus, useTx } from '@/components/trayse/tx';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { FEEDS, PRICE_TEMPLATES, expiryUtc, fetchAppConfig, formatUsdc, parseUsdc, templateIdBytes, usd } from '@/lib/chain';
import { client } from '@/lib/client';
import { UNIT } from '@/lib/config';
import { cn } from '@/lib/utils';
import { liquidityForFunding, loadCommit, prices, quoteBuy } from '@/lib/wasm';

const DURATIONS = [
  { label: '15 minutes', seconds: 15 * 60 },
  { label: '1 hour', seconds: 3600 },
  { label: '1 day', seconds: 86400 },
  { label: '1 week', seconds: 7 * 86400 },
];

/** The question shows the expiry to the minute, so round it up to one. */
const wholeMinuteAfter = (unix: number) => BigInt(Math.ceil(unix / 60) * 60);

const fromHex = (h: string) => Uint8Array.from(h.match(/../g)!.map((b) => parseInt(b, 16)));

export default function CreatePage() {
  const wallet = useWalletAddress();
  const router = useRouter();
  const [templateKey, setTemplateKey] = useState(PRICE_TEMPLATES[0].key);
  const [feedId, setFeedId] = useState(FEEDS[0].id);
  const [strikeInput, setStrikeInput] = useState<string | null>(null);
  const [duration, setDuration] = useState(DURATIONS[1].seconds);
  const [fundingText, setFundingText] = useState('100');
  const [visibility, setVisibility] = useState<mkt.Visibility>(mkt.Visibility.Public);
  const tx = useTx();
  const template = PRICE_TEMPLATES.find((t) => t.key === templateKey)!;
  const feed = FEEDS.find((f) => f.id === feedId)!;
  const { data: config } = useSWR('app-config', () => fetchAppConfig(client.rpc));
  const { data: creator } = useSWR(wallet ? ['creator', wallet] : null, async () => {
    const c = await mkt.fetchMaybeCreator(client.rpc, await pdas.creator(wallet!));
    return c.exists ? c.data : null;
  });
  const { data: spot } = useSWR(['spot', feedId], async () => {
    const r = await fetch(`/api/spot?feed=${feedId}`);
    if (!r.ok) return null;
    return ((await r.json()) as { price: number }).price;
  }, {
    refreshInterval: 30_000,
    // The strike starts at the first price seen for the asset and then stays
    // put, so it does not drift under the creator while they read.
    onSuccess: (price) => setStrikeInput((s) => s ?? (price ? String(Math.round(price)) : null)),
  });

  const strikeText = strikeInput ?? '';
  const strikeValid = /^(0|[1-9][0-9]*)(\.[0-9]*[1-9])?$/.test(strikeText) && Number(strikeText) > 0 && strikeText.length <= 20;
  const funding = parseUsdc(fundingText);
  const minFunding = config?.minFunding ?? 10n * UNIT;
  const fundingValid = funding !== null && funding >= minFunding;
  // Preview only: the expiry is fixed again from the clock when signing.
  const now = useNow();
  const expiry = now === null ? null : wholeMinuteAfter(now + duration);
  const questionFor = (at: bigint | null) =>
    template.pattern
      .replace('{asset}', feed.asset)
      .replace('{strike}', strikeValid ? usd(strikeText) : '…')
      .replace('{expiry_utc}', at === null ? '…' : expiryUtc(at));
  const question = questionFor(expiry);

  // Price-impact preview: what a 10 USDC buy of Yes does to a fresh market.
  const { data: impact } = useSWR(
    fundingValid && config ? ['impact', String(funding), String(config.feeRateBps), String(config.priceMinPpm), String(config.priceMaxPpm)] : null,
    async () => {
      const b = await liquidityForFunding(funding!, 2);
      const m = { q: [0n, 0n], b, reserve: funding!, outcomeCount: 2, feeRateBps: config!.feeRateBps, priceMinPpm: config!.priceMinPpm, priceMaxPpm: config!.priceMaxPpm };
      const qv = await quoteBuy(m, 0, 10n * UNIT);
      const after = prices([qv.shares, 0n], b, 2)[0];
      return `A 10 USDC buy of Yes would move Yes from 50.0% to ${(after * 100).toFixed(1)}%.`;
    },
  );

  async function submit() {
    if (!wallet || !creator || !config || !strikeValid || !fundingValid) return;
    const signer = client.identity;
    const number = creator.marketCount;
    let marketAddress = '';
    await tx.send(
      async () => {
        const at = wholeMinuteAfter(Math.floor(Date.now() / 1000) + duration);
        const text = questionFor(at);
        const w = await loadCommit();
        const salt = crypto.getRandomValues(new Uint8Array(32));
        const market = await pdas.market(wallet, number);
        marketAddress = market;
        // Strike in the feed's units: expo −8 for these feeds.
        const [i, f = ''] = strikeText.split('.');
        const expo = -8;
        if (f.length > 8) throw new Error('Strike has too many decimals.');
        const strikePrice = BigInt(i) * 10n ** 8n + BigInt(f.padEnd(8, '0') || '0');
        const params = { template: template.key, feed_id: feed.id, strike: strikeText, expiry_utc: Number(at) };
        const questionCommitment = w.questionTextCommitment(new TextEncoder().encode(text), salt);
        const parameterCommitment = w.marketParamsCommitment(new TextEncoder().encode(JSON.stringify(params)), salt);
        localStorage.setItem(
          `trayse.commitment.${market}`,
          JSON.stringify({ question: text, params, salt: Array.from(salt) }),
        );
        const [ata] = await findAssociatedTokenPda({ owner: wallet, mint: config.collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
        const mktEv = await pdas.eventAuthority(pdas.MARKETS_ID);
        const create = await mkt.getCreateMarketInstructionAsync({
          creator: signer,
          market,
          resolutionConfig: await pdas.resolutionConfig(),
          integrator: await pdas.appIntegrator(),
          template: await pdas.template(templateIdBytes(template.id), template.version),
          resolutionEventAuthority: await pdas.eventAuthority(pdas.RESOLUTION_ID),
          eventAuthority: mktEv,
          program: pdas.MARKETS_ID,
          visibility,
          questionCommitment,
          ruleCommitment: new Uint8Array(32),
          templateId: templateIdBytes(template.id),
          templateVersion: template.version,
          parameterCommitment,
          outcomeCount: 2,
          tradingCutoff: at,
          earliestResolution: at,
          resolveDeadline: at + 24n * 3600n,
          // A private market must restrict its resolution evidence (§10, INV-13).
          restricted: visibility === mkt.Visibility.Private,
          price: { feedId: fromHex(feed.id), strikePrice, strikeExpo: expo },
        });
        const fund = await mkt.getFundMarketInstructionAsync({
          creator: signer,
          market,
          collateralMint: config.collateralMint,
          creatorTokenAccount: ata,
          eventAuthority: mktEv,
          program: pdas.MARKETS_ID,
          amount: funding!,
        });
        return [create, fund];
      },
      () => router.push(`/markets/${marketAddress}`),
    );
  }

  if (!wallet) {
    return <EmptyState title="Connect a wallet to create a market">Creating a market needs creator access on this app.</EmptyState>;
  }
  if (creator === null || (creator && creator.status !== mkt.CreatorStatus.Active)) {
    return (
      <EmptyState title="Creator access needed">
        Only approved creators can open markets on this app. Ask the Trayse team to grant your wallet creator access.
      </EmptyState>
    );
  }

  return (
    <div className="mx-auto max-w-2xl space-y-8">
      <div className="space-y-2">
        <h1 className="font-heading text-4xl font-extrabold tracking-tight">Create a price market</h1>
        <p className="text-muted-foreground">It settles automatically from Pyth: no one decides the outcome by hand.</p>
      </div>

      <Step n={1} title="Choose a template">
        <div className="grid gap-2 sm:grid-cols-2">
          {PRICE_TEMPLATES.map((t) => (
            <button
              key={t.key}
              type="button"
              aria-pressed={t.key === templateKey}
              onClick={() => setTemplateKey(t.key)}
              className={cn('space-y-2 rounded-lg border p-3 text-left', t.key === templateKey && 'border-brand-text bg-accent')}
            >
              <p className="font-medium">{t.name}</p>
              <p className="text-xs text-muted-foreground">{t.rule}</p>
              <TierBadge tier={0} compact />
            </button>
          ))}
        </div>
      </Step>

      <Step n={2} title="Set the parameters">
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label>Asset</Label>
            <div className="flex gap-1">
              {FEEDS.map((f) => (
                <Button key={f.id} type="button" variant={f.id === feedId ? 'default' : 'outline'} size="sm" aria-pressed={f.id === feedId} onClick={() => { setFeedId(f.id); setStrikeInput(null); }}>
                  {f.asset}
                </Button>
              ))}
            </div>
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="strike">Strike (USD)</Label>
            <Input id="strike" inputMode="decimal" className="num" value={strikeText} onChange={(e) => setStrikeInput(e.target.value)} aria-invalid={strikeText !== '' && !strikeValid} />
            <p className="text-xs text-muted-foreground">{spot
                ? `Now about ${usd(spot.toFixed(2))} (Pyth).`
                : spot === null
                  ? 'The current price is unavailable; enter the strike yourself.'
                  : 'Loading the current price…'}</p>
          </div>
          <div className="space-y-1.5 sm:col-span-2">
            <Label>Expiry (trading closes at the same moment)</Label>
            <div className="flex flex-wrap gap-1">
              {DURATIONS.map((d) => (
                <Button key={d.seconds} type="button" size="sm" variant={d.seconds === duration ? 'default' : 'outline'} aria-pressed={d.seconds === duration} onClick={() => setDuration(d.seconds)}>
                  {d.label}
                </Button>
              ))}
            </div>
          </div>
        </div>
      </Step>

      <Step n={3} title="Who can trade">
        <div className="grid gap-2 sm:grid-cols-2" role="group" aria-label="Who can trade">
          {[
            { v: mkt.Visibility.Public, name: 'Anyone', text: 'Listed on Trayse. Any wallet can buy.' },
            {
              v: mkt.Visibility.Private,
              name: 'Only wallets I approve',
              text: 'Private: only approved wallets can buy. You approve them on the market page after creating it.',
            },
          ].map((o) => (
            <button
              key={o.v}
              type="button"
              aria-pressed={visibility === o.v}
              onClick={() => setVisibility(o.v)}
              className={cn('space-y-1 rounded-lg border p-3 text-left', visibility === o.v && 'border-brand-text bg-accent')}
            >
              <p className="font-medium">{o.name}</p>
              <p className="text-xs text-muted-foreground">{o.text}</p>
            </button>
          ))}
        </div>
      </Step>

      <Step n={4} title="Preview">
        <div className="space-y-2 rounded-lg border bg-muted p-4">
          <p className="font-heading text-xl font-semibold">{question}</p>
          <p className="text-xs text-muted-foreground">Rendered from {template.key}. Outcomes: Yes, No.</p>
        </div>
        {expiry !== null && <Countdown label="Expiry in" until={expiry} />}
      </Step>

      <Step n={5} title="Fund the market">
        <div className="space-y-1.5">
          <Label htmlFor="funding">Funding (USDC)</Label>
          <Input id="funding" inputMode="decimal" className="num" value={fundingText} onChange={(e) => setFundingText(e.target.value)} aria-invalid={!fundingValid} />
          <p className="text-xs text-muted-foreground">
            Minimum ${formatUsdc(minFunding, 0)}. Funding sets how deep the market is; what is left after settlement returns to you.
          </p>
        </div>
        {impact && <StatusBanner tone="info" title="Price impact">{impact}</StatusBanner>}
      </Step>

      <div className="space-y-3">
        <Button className="h-11 w-full" disabled={!strikeValid || !fundingValid || tx.busy || !creator} onClick={() => void submit()}>
          {tx.busy ? 'Waiting for wallet…' : `Create and fund with $${fundingValid ? formatUsdc(funding!) : '…'}`}
        </Button>
        <TxStatus state={tx.state} />
        <p className="text-xs text-muted-foreground">
          One transaction creates the market, registers its resolution record and moves your funding into the market vault.{' '}
          <Link className="text-brand-text hover:underline" href="/">
            Back to markets
          </Link>
        </p>
      </div>
    </div>
  );
}

function Step({ n, title, children }: { n: number; title: string; children: React.ReactNode }) {
  return (
    <section className="space-y-3">
      <h2 className="flex items-center gap-2 font-heading text-lg font-semibold">
        <span className="font-pixel text-xs text-brand-text">STEP {n}</span>
        {title}
      </h2>
      {children}
    </section>
  );
}
