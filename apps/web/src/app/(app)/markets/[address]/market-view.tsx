'use client';

// Market page (2.7.2, 2.7.5): question, outcomes and prices, rules with
// "Verify rules", liquidity, cut-off, creator, resolution status, the trade
// panel, and the holder's own position with redeem or refund.
import { type Address, address as toAddress, isAddress } from '@solana/kit';
import { findAssociatedTokenPda, getCreateAssociatedTokenIdempotentInstructionAsync, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';
import { markets as mkt, pdas, resolution as res } from '@trayse/clients';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useState } from 'react';
import useSWR from 'swr';

import { ActivityFeed, PriceChart, pricePoints } from '@/components/trayse/activity';
import { AddressDisplay, Countdown, EmptyState, OutcomePrices, StatusBanner, useNow } from '@/components/trayse/data';
import { TradePanel } from '@/components/trayse/trade-panel';
import { ResolutionTimeline, SettlementProof, type TemplateRef, TierBadge, VerifyMarket, VerifyRules } from '@/components/trayse/trust';
import { TxStatus, useTx } from '@/components/trayse/tx';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Skeleton } from '@/components/ui/skeleton';
import {
  APPROVALS_PER_TX,
  PHASE_LABEL,
  expiryUtc,
  fetchAppConfig,
  fetchApprovedTraders,
  fetchMarket,
  fetchMarketActivity,
  fetchPriceSettlement,
  formatShares,
  formatUsdc,
  hex,
  isPrivate,
  refundFactorPpm,
  usd,
} from '@/lib/chain';
import { client } from '@/lib/client';
import { loadCommit, prices } from '@/lib/wasm';

export function MarketView() {
  // Read the address on the client: waiting on the server's params promise
  // left a directly opened market page on its skeleton.
  const { address } = useParams<{ address: string }>();
  if (!isAddress(address)) return <EmptyState title="Not a market address">Check the link and try again.</EmptyState>;
  return <MarketBody address={address} />;
}

function MarketBody({ address }: { address: Address }) {
  const wallet = useWalletAddress();
  const { data: view, isLoading, mutate } = useSWR(['market', address], () => fetchMarket(client.rpc, address), { refreshInterval: 10_000 });
  const { data: config } = useSWR('app-config', () => fetchAppConfig(client.rpc));
  const { data: position, mutate: mutatePosition } = useSWR(wallet ? ['position', address, wallet] : null, async () => {
    const p = await mkt.fetchMaybePosition(client.rpc, await pdas.position(address, wallet!));
    return p.exists ? p.data : null;
  });
  // The record names its template account; the template's key comes from the app's list or the published content.
  const templateRef = view ? templateRefOf(view) : null;
  const templateAddress = view?.record?.template ?? null;
  const { data: templateWindow } = useSWR(templateAddress ? ['template-window', templateAddress] : null, async () => {
    const t = await res.fetchMaybeTemplate(client.rpc, templateAddress!);
    return t.exists ? t.data.disputeWindow : null;
  });

  // The Pyth update the market resolved on, once an outcome has been posted.
  const posted = !!view?.record && view.record.postedAt > 0n && !view.record.postedVoid;
  const { data: proof } = useSWR(posted && view?.template ? ['settlement', view!.market.resolution, view!.record!.postedAt] : null, () =>
    fetchPriceSettlement(client.rpc, view!.market.resolution),
  );

  // Price history and activity, refetched when the market's shares change.
  const { data: activity } = useSWR(view ? ['activity', address, view.market.q.join(','), view.market.phase, view.market.reserve, view.market.funding, view.market.totalCostBasis] : null, () =>
    fetchMarketActivity(client.rpc, address),
  );

  // Chain data loads only in the browser, after the clock is known.
  const now = BigInt(useNow() ?? 0);

  if (isLoading) return <Skeleton className="h-96 rounded-[14px]" />;
  if (!view) return <EmptyState title="Market not found">No market exists at this address on this network.</EmptyState>;

  const m = view.market;
  const r = view.record;
  const p = prices(m.q, m.b, m.outcomeCount);
  const tradingOpen = m.phase === mkt.MarketPhase.Open && now < m.tradingCutoff;
  const settled = m.phase === mkt.MarketPhase.SettledResolved || m.phase === mkt.MarketPhase.SettledVoided;
  const refresh = () => {
    void mutate();
    void mutatePosition();
  };

  return (
    <div className="grid gap-8 lg:grid-cols-[1fr_360px]">
      <div className="space-y-6">
        <div className="space-y-3">
          <Link href="/" className="text-sm text-muted-foreground hover:text-foreground">
            ← Markets
          </Link>
          <div className="flex flex-wrap items-center gap-2">
            {r && view.tier !== null && <TierBadge tier={view.tier} />}
            {isPrivate(m) && <span className="rounded-full border px-2 py-0.5 text-xs">Private</span>}
            <span className="rounded-full border px-2 py-0.5 text-xs">{PHASE_LABEL[m.phase]}</span>
            {view.template && <span className="font-mono text-xs text-muted-foreground">{view.template.key}</span>}
          </div>
          <h1 className="font-heading text-3xl font-bold tracking-tight">{view.question}</h1>
        </div>

        <MarketStatus view={view} now={now} />

        <section aria-labelledby="prices" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="prices" className="text-sm font-medium text-muted-foreground">
            {settled ? 'Last prices before settlement' : 'Current prices'}
          </h2>
          <OutcomePrices prices={p} labels={view.labels} />
          <p className="text-xs text-muted-foreground">
            {view.labels.length === 2
              ? `A price is the market's probability: a ${view.labels[0]} share costs about ${Math.round(p[0] * 100)}¢ and pays $1 if ${view.labels[0]} wins.`
              : `A price is the market's probability: a "${view.labels[0]}" share costs about ${Math.round(p[0] * 100)}¢ and pays $1 if that is the result.`}
          </p>
          {activity ? (
            <PriceChart
              points={pricePoints(activity.items, m.b, m.outcomeCount)}
              current={p}
              end={settled ? Number(activity.items[activity.items.length - 1]?.at ?? 0n) : Number(now)}
              labels={view.labels}
            />
          ) : (
            <Skeleton className="h-40 rounded-[10px]" />
          )}
        </section>

        <section aria-labelledby="rules" className="space-y-4 rounded-[14px] border p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 id="rules" className="font-heading text-lg font-semibold">
              Rules
            </h2>
            <div className="flex flex-wrap gap-2">
              {view.content && r && <VerifyMarket content={view.content} market={m} record={r} />}
              {templateRef && templateAddress && <VerifyRules template={templateRef} templateAddress={templateAddress} />}
            </div>
          </div>
          {view.template && r ? (
            <dl className="grid gap-3 text-sm sm:grid-cols-2">
              <Fact label="How it resolves">{view.template.rule}</Fact>
              <Fact label="Source">
                Pyth price feed {view.asset}/USD, the first update at or after expiry
                <span className="mt-1 flex items-center gap-1 text-xs text-muted-foreground">
                  Feed ID <AddressDisplay value={`0x${hex(r.price.feedId)}`} explorer={false} />
                </span>
              </Fact>
              <Fact label="Strike">{view.strike ? usd(view.strike) : '—'}</Fact>
              <Fact label="Exactly at the strike">{view.template.tie}</Fact>
              <Fact label="Expiry">{expiryUtc(r.earliestResolution)}</Fact>
              <Fact label="Trading closes">{expiryUtc(m.tradingCutoff)}</Fact>
              <Fact label="Dispute window">{formatWindow(r, templateWindow ?? null)}</Fact>
              <Fact label="Resolver">Anyone can submit the Pyth price; the program checks it (tier 0)</Fact>
              <Fact label="Fee">{(m.feeRateBps / 100).toFixed(2)}% per trade</Fact>
            </dl>
          ) : view.content && r ? (
            <ResolverRules view={view} record={r} templateWindow={templateWindow ?? null} />
          ) : (
            <p className="text-sm text-muted-foreground">This market uses a template this app does not display yet.</p>
          )}
        </section>

        {posted && view.template && (
          <section aria-labelledby="proof" className="space-y-3 rounded-[14px] border p-4">
            <h2 id="proof" className="font-heading text-lg font-semibold">
              Settlement proof
            </h2>
            {proof ? (
              <SettlementProof proof={proof} template={view.template} />
            ) : proof === null ? (
              <p className="text-sm text-muted-foreground">The resolve transaction is no longer in this RPC&apos;s recent history. The outcome is still on the resolution record below.</p>
            ) : (
              <Skeleton className="h-24 rounded-[10px]" />
            )}
          </section>
        )}

        <section aria-labelledby="activity" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="activity" className="font-heading text-lg font-semibold">
            Activity
          </h2>
          {activity ? (
            <>
              <ActivityFeed items={activity.items} labels={view.labels} you={wallet ?? null} />
              {!activity.complete && (
                <p className="text-xs text-muted-foreground">Showing the most recent transactions. Older activity is on the market&apos;s explorer page.</p>
              )}
            </>
          ) : (
            <Skeleton className="h-24 rounded-[10px]" />
          )}
        </section>

        <section aria-labelledby="details" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="details" className="font-heading text-lg font-semibold">
            Market details
          </h2>
          <dl className="grid gap-3 text-sm sm:grid-cols-2">
            <Fact label="Liquidity (creator funding)">
              <span className="num">${formatUsdc(m.funding)}</span>
            </Fact>
            {/* The program freezes the reserve at settlement to compute payouts. */}
            <Fact label={settled ? 'Reserve at settlement' : 'Reserve held for traders'}>
              <span className="num">${formatUsdc(m.reserve)}</span>
            </Fact>
            <Fact label="Creator">
              <AddressDisplay value={m.creator} />
            </Fact>
            <Fact label="Market account">
              <AddressDisplay value={address} />
            </Fact>
            <Fact label="Resolution record">
              <AddressDisplay value={m.resolution} />
            </Fact>
          </dl>
          {r && (
            <div className="space-y-2 pt-2">
              <h3 className="text-sm font-medium text-muted-foreground">Resolution</h3>
              <ResolutionTimeline record={r} />
            </div>
          )}
        </section>
      </div>

      <aside className="space-y-4 lg:sticky lg:top-24 lg:self-start">
        {tradingOpen && <Countdown label="Trading closes in" until={m.tradingCutoff} from={m.createdAt} />}
        {tradingOpen ? (
          <TradePanel key={wallet ?? 'none'} address={address} market={m} labels={view.labels} collateralMint={config?.collateralMint ?? null} position={position ?? null} onTraded={refresh} />
        ) : (
          <StatusBanner tone="muted" title={m.phase === mkt.MarketPhase.Open ? 'Trading has closed' : `Market ${PHASE_LABEL[m.phase].toLowerCase()}`}>
            {m.phase !== mkt.MarketPhase.Open
              ? null
              : view.record?.state === res.ResolutionState.Final
                ? view.record.void
                  ? 'The market is void. Holders can claim a refund; the first claim settles the market.'
                  : 'The outcome is final. Holders can now redeem; the first redeem settles the market.'
                : view.template
                  ? 'The outcome is decided from the Pyth price at expiry.'
                  : 'The resolver posts the result after the match, with its evidence.'}
          </StatusBanner>
        )}
        {view.record &&
          ((view.record.state === res.ResolutionState.OutcomePosted && now > 0n && now <= view.record.disputeDeadline) ||
            view.record.state === res.ResolutionState.Disputed) && <DisputeCard view={view} now={now} onDone={refresh} />}
        {wallet && position && <PositionCard address={address} view={view} position={position} collateralMint={config?.collateralMint ?? null} onDone={refresh} />}
        {wallet === m.creator && <CreatorCard address={address} view={view} collateralMint={config?.collateralMint ?? null} onDone={refresh} />}
        {wallet === m.creator && isPrivate(m) && !settled && m.phase !== mkt.MarketPhase.Cancelled && <ApprovalsCard address={address} />}
      </aside>
    </div>
  );
}

type View = NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
function templateRefOf(view: View): TemplateRef | null {
  if (view.template) return view.template;
  if (!view.content) return null;
  const [id, version] = view.content.template.split('@');
  return { id, version: Number(version), key: view.content.template };
}

/** Rules for a market resolved by the platform resolver (tier 1): read from the template, checked by Verify. */
function ResolverRules({ view, record: r, templateWindow }: { view: View; record: res.Resolution; templateWindow: bigint | null }) {
  const params = parseParams(view.content!.parameters_json);
  const kickoff = typeof params.scheduled_kickoff_utc === 'number' ? BigInt(params.scheduled_kickoff_utc) : null;
  return (
    <dl className="grid gap-3 text-sm sm:grid-cols-2">
      <Fact label="How it resolves">
        The score at the end of regulation time (90 minutes plus stoppage time). Extra time and penalties do not count.
      </Fact>
      <Fact label="Outcomes">{view.labels.join(' · ')}</Fact>
      {typeof params.competition === 'string' && <Fact label="Competition">{params.competition}</Fact>}
      {kickoff !== null && <Fact label="Kick-off">{expiryUtc(kickoff)}</Fact>}
      <Fact label="Sources">
        football-data.org (primary) and API-Football (second source), fixtures {String(params.fixture_id ?? '—')} and{' '}
        {String(params.secondary_fixture_id ?? '—')}
      </Fact>
      <Fact label="Trading closes">{expiryUtc(view.market.tradingCutoff)} (at kick-off)</Fact>
      <Fact label="Earliest result">{expiryUtc(r.earliestResolution)}</Fact>
      <Fact label="Dispute window">{formatWindow(r, templateWindow)}</Fact>
      <Fact label="Resolver">
        Trayse&apos;s resolver posts the result with a hash of its evidence; when the sources disagree it escalates to review instead (tier 1).
      </Fact>
      <Fact label="If the match is not played">Postponed beyond 48 hours, abandoned or cancelled: the market is voided and holders are refunded.</Fact>
      <Fact label="Fee">{(view.market.feeRateBps / 100).toFixed(2)}% per trade</Fact>
      {r.postedAt > 0n && (
        <Fact label="Evidence">
          <Link href={`/protocol/records/${view.market.resolution}`} className="text-brand-text hover:underline">
            Resolution record, with the evidence hash →
          </Link>
        </Fact>
      )}
    </dl>
  );
}

function parseParams(json: string): Record<string, unknown> {
  try {
    const v = JSON.parse(json) as { parameters?: Record<string, unknown> };
    return v.parameters ?? {};
  } catch {
    return {};
  }
}

function formatWindow(r: res.Resolution, templateWindow: bigint | null) {
  // Once posted, the record's own deadline minus its posting time is the
  // window in effect; before that, the template's.
  const s = r.disputeDeadline > 0n && r.postedAt > 0n ? Number(r.disputeDeadline - r.postedAt) : templateWindow === null ? null : Number(templateWindow);
  if (s === null) return 'Set by the template, from when the outcome is posted';
  const span = s >= 3600 ? `${Math.round(s / 3600)} h` : s >= 60 ? `${Math.round(s / 60)} min` : `${s} s`;
  return `${span} after the outcome is posted`;
}

function MarketStatus({ view, now }: { view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>; now: bigint }) {
  const r = view.record;
  const m = view.market;
  if (m.phase === mkt.MarketPhase.SettledVoided || (m.phase === mkt.MarketPhase.Open && r?.state === res.ResolutionState.Final && r.void)) {
    const factor = refundFactorPpm(m);
    return (
      <StatusBanner tone="warning" title="Voided">
        Every holder can claim a refund of their cost basis{factor < 1_000_000n ? `, scaled by ${(Number(factor) / 10_000).toFixed(2)}%` : ''}.
      </StatusBanner>
    );
  }
  if (!r) return null;
  if (r.state === res.ResolutionState.Final || m.phase === mkt.MarketPhase.SettledResolved) {
    const w = m.phase === mkt.MarketPhase.SettledResolved ? m.winningOutcome : r.outcome;
    return (
      <StatusBanner tone={view.labels.length === 2 && w === 1 ? 'no' : 'yes'} title={`Final: ${view.labels[w]}`}>
        The outcome is final. {view.labels[w]} shares redeem for $1 each.
      </StatusBanner>
    );
  }
  if (r.state === res.ResolutionState.Disputed) {
    return <StatusBanner tone="warning" title="Disputed">The posted outcome is under review. Redeeming waits for the ruling.</StatusBanner>;
  }
  if (r.state === res.ResolutionState.OutcomePosted) {
    return (
      <StatusBanner tone="info" title={`Posted, not final: ${r.postedVoid ? 'void' : view.labels[r.postedOutcome]}`}>
        The outcome becomes final when the dispute window ends{r.disputeDeadline > now ? ` (${expiryUtc(r.disputeDeadline)})` : ''}. Anyone can then finalise it.
      </StatusBanner>
    );
  }
  if (now >= m.tradingCutoff && m.phase === mkt.MarketPhase.Open) {
    return (
      <StatusBanner tone="muted" title="Waiting for the outcome">
        {view.template
          ? 'Trading has closed. Anyone can now submit the Pyth price to settle it.'
          : `Trading has closed. The resolver posts the result from ${expiryUtc(r.earliestResolution)}, with its evidence.`}
      </StatusBanner>
    );
  }
  return null;
}

/**
 * Dispute a posted outcome inside its window (Flow: dispute; INV: one dispute
 * per wallet per record). The disputer posts the configured bond with the
 * content hash of their statement. The arbiter rules; the bond goes to the treasury
 * if the outcome is confirmed and back to the disputer if it is corrected or
 * voided (`settle_bond`). The evidence store (protocol API) is not hosted yet,
 * so only the hash is published.
 */
function DisputeCard({ view, now, onDone }: { view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>; now: bigint; onDone: () => void }) {
  const wallet = useWalletAddress();
  const tx = useTx();
  const r = view.record!;
  const [statement, setStatement] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [evidence, setEvidence] = useState<string | null>(null);
  const { data: cfg } = useSWR('resolution-config', async () => {
    const c = await res.fetchMaybeProtocolConfig(client.rpc, await pdas.resolutionConfig());
    return c.exists ? c.data : null;
  });
  // One dispute per wallet per record: the Dispute account is a PDA of both.
  const { data: mine } = useSWR(
    wallet ? ['my-dispute', view.market.resolution, wallet, r.disputeCount] : null,
    async () => {
      const d = await res.fetchMaybeDispute(client.rpc, await pdas.dispute(view.market.resolution, wallet!));
      return d.exists;
    },
    { keepPreviousData: true },
  );
  const disputed = r.state === res.ResolutionState.Disputed;
  const windowOpen = now > 0n && now <= r.disputeDeadline;
  const canFile = windowOpen && !mine && tx.state.step !== 'confirmed';
  const { data: balance } = useSWR(wallet && cfg ? ['bond-balance', wallet, cfg.bondMint, tx.state.step] : null, async () => {
    const [ata] = await findAssociatedTokenPda({ owner: wallet!, mint: cfg!.bondMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
    try {
      return BigInt((await client.rpc.getTokenAccountBalance(ata).send()).value.amount);
    } catch {
      return 0n;
    }
  });
  const label = r.postedVoid ? 'Void' : (view.labels[r.postedOutcome] ?? `Outcome ${r.postedOutcome + 1}`);
  const bond = cfg ? formatUsdc(cfg.disputeBondAmount) : '…';
  const enough = cfg && balance !== undefined && balance >= cfg.disputeBondAmount;
  const ready = !!wallet && !!enough && statement.trim().length >= 20 && !tx.busy && canFile;

  async function file() {
    if (!cfg) return;
    setConfirming(false);
    const disputer = client.identity;
    // The disputer's evidence document (§13.5), hashed with the protocol's
    // content hash; the same bytes are offered for download afterwards.
    const text = JSON.stringify({ format: 'trayse.dispute-statement.v1', resolution: view.market.resolution, statement: statement.trim() });
    setEvidence(text);
    await tx.send(async () => {
      const evidenceHash = (await loadCommit()).disputeEvidenceHash(new TextEncoder().encode(text));
      const [ata] = await findAssociatedTokenPda({ owner: disputer.address, mint: cfg.bondMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      return [
        await res.getFileDisputeInstructionAsync({
          disputer,
          config: await pdas.resolutionConfig(),
          resolution: view.market.resolution,
          dispute: await pdas.dispute(view.market.resolution, disputer.address),
          bondMint: cfg.bondMint,
          disputerTokenAccount: ata,
          eventAuthority: await pdas.eventAuthority(pdas.RESOLUTION_ID),
          program: pdas.RESOLUTION_ID,
          evidenceHash,
        }),
      ];
    }, onDone);
  }

  return (
    <section aria-labelledby="dispute" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="dispute" className="font-heading text-lg font-semibold">
        {disputed ? 'Under dispute' : 'Dispute this outcome'}
      </h2>
      {disputed ? (
        <p className="text-pretty text-sm text-muted-foreground">
          {r.disputeCount === 0 ? (
            <>The arbiter is reviewing &ldquo;{label}&rdquo;.</>
          ) : mine && r.disputeCount === 1 ? (
            <>You disputed &ldquo;{label}&rdquo;.</>
          ) : (
            <>
              &ldquo;{label}&rdquo; has <span className="num">{r.disputeCount}</span> bonded {r.disputeCount === 1 ? 'dispute' : 'disputes'}
              {mine ? ', including yours' : ''}.
            </>
          )}{' '}
          The arbiter rules by {cfg ? expiryUtc(r.disputeDeadline + cfg.maxRulingPeriod) : '…'}; the market settles after the ruling.
        </p>
      ) : null}
      {canFile && (
        <p className="text-pretty text-sm text-muted-foreground">
          Think &ldquo;{label}&rdquo; is wrong? Post a <span className="num">{bond}</span> USDC bond before {expiryUtc(r.disputeDeadline)}. The bond comes back if
          the arbiter changes the outcome.
        </p>
      )}
      {canFile && (
        <>
          <label htmlFor="dispute-statement" className="text-sm font-medium">
            Your statement
          </label>
          <textarea
            id="dispute-statement"
            value={statement}
            onChange={(e) => setStatement(e.target.value)}
            rows={3}
            placeholder="What is wrong, and the source that shows it"
            className="w-full rounded-md border bg-background px-3 py-2 text-sm"
          />
          <p className="text-xs text-muted-foreground">Only a SHA-256 hash of your statement goes on chain. Keep a copy.</p>
          {!wallet ? (
            <p className="text-xs text-muted-foreground">Connect a wallet to dispute.</p>
          ) : cfg && balance !== undefined && !enough ? (
            <p className="text-xs text-muted-foreground">You need {bond} test USDC for the bond.</p>
          ) : null}
          <Button className="w-full" variant="outline" disabled={!ready} onClick={() => setConfirming(true)}>
            Dispute with a <span className="num">{bond}</span> USDC bond
          </Button>
        </>
      )}
      <TxStatus state={tx.state} />
      {tx.state.step === 'confirmed' && evidence && (
        <a
          className="block text-sm text-brand-text hover:underline"
          href={`data:application/json;charset=utf-8,${encodeURIComponent(evidence)}`}
          download="trayse-dispute-statement.json"
        >
          Download your statement file
        </a>
      )}
      <Dialog open={confirming} onOpenChange={setConfirming}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Post a {bond} USDC bond?</DialogTitle>
            <DialogDescription>
              If the arbiter confirms &ldquo;{label}&rdquo;, the bond goes to the treasury. If the outcome is corrected or voided, it comes back to you.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <Button onClick={() => void file()}>Post bond and dispute</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}

function PositionCard({
  address,
  view,
  position,
  collateralMint,
  onDone,
}: {
  address: Address;
  view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
  position: mkt.Position;
  collateralMint: Address | null;
  onDone: () => void;
}) {
  const tx = useTx();
  const m = view.market;
  const r = view.record;
  const final = r?.state === res.ResolutionState.Final;
  const voided = m.phase === mkt.MarketPhase.SettledVoided || (final && !!r?.void);
  const payout = final && !voided ? (position.shares[r!.outcome] ?? 0n) : 0n;
  // A redeem with no winning shares pays nothing; offer no transaction for it.
  const canRedeem = final && !voided && !position.claimed && payout > 0n;
  const lost = final && !voided && !position.claimed && payout === 0n;
  const canRefund = voided && !position.claimed;

  async function claim(kind: 'redeem' | 'refund') {
    if (!collateralMint) return;
    const owner = client.identity;
    await tx.send(async () => {
      const [ata] = await findAssociatedTokenPda({ owner: owner.address, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      const common = {
        owner,
        market: address,
        resolution: m.resolution,
        collateralMint,
        ownerTokenAccount: ata,
        eventAuthority: await pdas.eventAuthority(pdas.MARKETS_ID),
        program: pdas.MARKETS_ID,
      };
      const ix = kind === 'redeem' ? await mkt.getRedeemInstructionAsync(common) : await mkt.getClaimRefundInstructionAsync(common);
      return [await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: owner, owner: owner.address, mint: collateralMint }), ix];
    }, onDone);
  }

  return (
    <section aria-labelledby="your-position" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="your-position" className="font-heading text-lg font-semibold">
        Your position
      </h2>
      <dl className="space-y-1 text-sm">
        {view.labels.map((label, i) => (
          <div key={label} className="flex justify-between">
            <dt className="text-muted-foreground">{label} shares</dt>
            <dd className="num">{formatShares(position.shares[i])}</dd>
          </div>
        ))}
        <div className="flex justify-between">
          <dt className="text-muted-foreground">Cost basis</dt>
          <dd className="num">${formatUsdc(position.costBasis.slice(0, m.outcomeCount).reduce((a, b) => a + b, 0n))}</dd>
        </div>
      </dl>
      {position.claimed && <StatusBanner tone="muted" title="Claimed">This position has been paid out.</StatusBanner>}
      {canRedeem && (
        <Button className="w-full" disabled={tx.busy} onClick={() => void claim('redeem')}>
          {/* Winning shares pay 1 USDC each; the record's outcome is final. */}
          Redeem ${formatUsdc(payout)}
        </Button>
      )}
      {lost && <StatusBanner tone="muted" title="No payout">None of your shares are on the winning side.</StatusBanner>}
      {canRefund && (
        <Button className="w-full" disabled={tx.busy} onClick={() => void claim('refund')}>
          Claim refund
        </Button>
      )}
      {!final && !voided && r && r.state !== res.ResolutionState.Registered && (
        <p className="text-xs text-muted-foreground">Redeeming opens when the outcome is final.</p>
      )}
      <TxStatus state={tx.state} />
    </section>
  );
}

/**
 * The creator's leftover liquidity (Flow 11): once the outcome is final or
 * the market is voided, what is left of the funding after payouts goes back
 * to the creator. Settles the market first if no holder has redeemed yet.
 */
function CreatorCard({
  address,
  view,
  collateralMint,
  onDone,
}: {
  address: Address;
  view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
  collateralMint: Address | null;
  onDone: () => void;
}) {
  const tx = useTx();
  const m = view.market;
  const r = view.record;
  const settled = m.phase === mkt.MarketPhase.SettledResolved || m.phase === mkt.MarketPhase.SettledVoided;
  const settleable = !settled && r?.state === res.ResolutionState.Final;
  if (m.creatorWithdrawn) {
    return <StatusBanner tone="muted" title="Liquidity withdrawn">Your leftover funding has been returned.</StatusBanner>;
  }
  if (!settled && !settleable) return null;

  async function withdraw() {
    if (!collateralMint) return;
    const creator = client.identity;
    await tx.send(async () => {
      const [ata] = await findAssociatedTokenPda({ owner: creator.address, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
      return [
        await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: creator, owner: creator.address, mint: collateralMint }),
        ...(settleable
          ? [mkt.getSettleMarketInstruction({ market: address, resolution: m.resolution, eventAuthority, program: pdas.MARKETS_ID })]
          : []),
        await mkt.getWithdrawLiquidityInstructionAsync({
          creator,
          market: address,
          collateralMint,
          creatorTokenAccount: ata,
          eventAuthority,
          program: pdas.MARKETS_ID,
        }),
      ];
    }, onDone);
  }

  return (
    <section aria-labelledby="creator-liquidity" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="creator-liquidity" className="font-heading text-lg font-semibold">
        Your liquidity
      </h2>
      <p className="text-sm text-muted-foreground">
        {settled ? (
          <>
            Left after payouts: <span className="num text-foreground">${formatUsdc(m.creatorLeftover)}</span> of your{' '}
            <span className="num">${formatUsdc(m.funding)}</span> funding.
          </>
        ) : (
          'The outcome is final. Withdrawing settles the market and returns what is left of your funding.'
        )}
      </p>
      <Button className="w-full" variant="outline" disabled={tx.busy || !collateralMint} onClick={() => void withdraw()}>
        Withdraw liquidity
      </Button>
      <TxStatus state={tx.state} />
    </section>
  );
}

/**
 * Approved traders of a private market (Flow 5 in part; Phase 4.3): the
 * creator approves wallets by address, up to APPROVALS_PER_TX in one
 * transaction, and revokes them. Each approval is an on-chain record the
 * creator pays rent for. Revoking stops buying only; positions stay.
 */
function ApprovalsCard({ address }: { address: Address }) {
  const tx = useTx();
  const [text, setText] = useState('');
  const { data: approved, mutate } = useSWR(['approved-traders', address], () => fetchApprovedTraders(client.rpc, address), {
    refreshInterval: 15_000,
  });
  const entries = text.split(/[\s,]+/).filter(Boolean);
  const invalid = entries.filter((s) => !isAddress(s));
  const wallets = [...new Set(entries.filter((s) => isAddress(s)))];
  const tooMany = wallets.length > APPROVALS_PER_TX;
  const canApprove = wallets.length > 0 && invalid.length === 0 && !tooMany && !tx.busy;

  async function approve() {
    const creator = client.identity;
    await tx.send(
      async () => {
        const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
        return Promise.all(
          wallets.map((w) =>
            mkt.getApproveTraderInstructionAsync({ creator, market: address, eventAuthority, program: pdas.MARKETS_ID, wallet: toAddress(w) }),
          ),
        );
      },
      () => {
        setText('');
        void mutate();
      },
    );
  }

  async function revoke(access: Address) {
    const creator = client.identity;
    await tx.send(
      async () => [
        mkt.getRevokeTraderInstruction({
          creator,
          market: address,
          access,
          eventAuthority: await pdas.eventAuthority(pdas.MARKETS_ID),
          program: pdas.MARKETS_ID,
        }),
      ],
      () => void mutate(),
    );
  }

  return (
    <section aria-labelledby="approved-traders" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="approved-traders" className="font-heading text-lg font-semibold">
        Approved traders
      </h2>
      <p className="text-sm text-muted-foreground">
        Only wallets you approve can buy in this private market. Each approval is an account on Solana that you pay rent for (about
        0.0015 SOL). Revoking stops new buys; the wallet keeps its shares and can still sell or redeem.
      </p>
      <div className="space-y-1.5">
        <label htmlFor="approve-wallets" className="text-sm font-medium">
          Wallet addresses
        </label>
        <textarea
          id="approve-wallets"
          rows={3}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            tx.reset();
          }}
          placeholder="One address per line"
          aria-invalid={invalid.length > 0 || tooMany}
          className="w-full rounded-md border bg-background p-2 font-mono text-xs"
        />
        {invalid.length > 0 && <p className="text-xs text-no-text">Not a Solana address: {invalid[0]}</p>}
        {tooMany && <p className="text-xs text-no-text">Up to {APPROVALS_PER_TX} wallets per transaction.</p>}
      </div>
      <Button className="w-full" disabled={!canApprove} onClick={() => void approve()}>
        {wallets.length > 1 ? `Approve ${wallets.length} wallets` : 'Approve wallet'}
      </Button>
      <TxStatus state={tx.state} />
      {approved && approved.length > 0 ? (
        <ul className="space-y-1.5 text-sm" aria-label="Approved wallets">
          {approved.map((a) => (
            <li key={a.address} className="flex items-center justify-between gap-2">
              <AddressDisplay value={a.access.wallet} />
              <Button size="sm" variant="outline" disabled={tx.busy} onClick={() => void revoke(a.address)}>
                Revoke
              </Button>
            </li>
          ))}
        </ul>
      ) : approved ? (
        <p className="text-xs text-muted-foreground">No wallets approved yet.</p>
      ) : null}
    </section>
  );
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="space-y-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}
