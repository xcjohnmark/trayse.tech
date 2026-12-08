'use client';

// Creator dashboard (4.7.1, 4.7.5, 4.7.6 in part), read from the chain: the
// connected wallet's markets, where each stands in resolution, its funding
// and liquidity, the creator's fee share, and claiming it once settled.
import { type Address } from '@solana/kit';
import { findAssociatedTokenPda, getCreateAssociatedTokenIdempotentInstructionAsync, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';
import { markets as mkt, pdas, resolution as res } from '@trayse/clients';
import Link from 'next/link';
import useSWR from 'swr';

import { EmptyState, useNow } from '@/components/trayse/data';
import { useTx } from '@/components/trayse/tx';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { type MarketView, PHASE_LABEL, fetchAppConfig, fetchMarkets, formatUsdc, isPrivate } from '@/lib/chain';
import { client } from '@/lib/client';
import { explorerTx } from '@/lib/config';

/** The creator's floor share of the market's fees, as `claim_fees` pays it. */
const creatorFees = (m: mkt.Market) => (m.accruedFees * BigInt(m.creatorFeeShareBps)) / 10_000n;

/** Void, or final and void: fees go into the refund pool, so there is no creator share to claim. */
const isVoided = (v: MarketView) =>
  v.market.phase === mkt.MarketPhase.SettledVoided || (v.record?.state === res.ResolutionState.Final && v.record.void);

function statusOf(v: MarketView, now: bigint): string {
  const m = v.market;
  const r = v.record;
  const name = (o: number) => v.labels[o] ?? `Outcome ${o + 1}`;
  if (m.phase === mkt.MarketPhase.SettledResolved) return `Resolved: ${name(m.winningOutcome)}`;
  if (m.phase !== mkt.MarketPhase.Open) return PHASE_LABEL[m.phase];
  if (now > 0n && now < m.tradingCutoff) return 'Open';
  if (!r || r.state === res.ResolutionState.Registered) return 'Awaiting result';
  if (r.state === res.ResolutionState.OutcomePosted) return `Posted: ${r.postedVoid ? 'void' : name(r.postedOutcome)}`;
  if (r.state === res.ResolutionState.Disputed) return 'Disputed';
  if (r.state === res.ResolutionState.Final) return r.void ? 'Final: void' : `Final: ${name(r.outcome)}`;
  return 'Expired';
}

export default function CreatorPage() {
  const wallet = useWalletAddress();
  const now = BigInt(useNow() ?? 0);
  // Same key as the markets list, so the two pages share one fetch.
  const { data: all, isLoading, mutate } = useSWR('markets', () => fetchMarkets(client.rpc), { refreshInterval: 15_000 });
  const { data: config } = useSWR('app-config', () => fetchAppConfig(client.rpc));

  if (!wallet) return <EmptyState title="Connect a wallet">The markets you created appear here.</EmptyState>;

  const mine = (all ?? []).filter((v) => v.market.creator === wallet);
  const unclaimed = mine.filter((v) => !v.market.creatorFeesClaimed && !isVoided(v)).reduce((a, v) => a + creatorFees(v.market), 0n);
  const toWithdraw = mine
    .filter((v) => v.market.phase !== mkt.MarketPhase.Open && v.market.phase !== mkt.MarketPhase.Unfunded && !v.market.creatorWithdrawn)
    .reduce((a, v) => a + v.market.creatorLeftover, 0n);
  const stats = [
    { label: 'Markets', value: String(mine.length) },
    { label: 'Funding provided', value: `$${formatUsdc(mine.reduce((a, v) => a + v.market.funding, 0n))}` },
    { label: 'Your fees, unclaimed', value: `$${formatUsdc(unclaimed)}` },
    { label: 'Liquidity to withdraw', value: `$${formatUsdc(toWithdraw)}` },
  ];

  return (
    <div className="space-y-6">
      <div className="space-y-2">
        <h1 className="text-balance font-heading text-4xl font-extrabold tracking-tight">My markets</h1>
        <p className="text-pretty text-muted-foreground">Fees and leftover liquidity become yours to claim once a market settles.</p>
      </div>
      {isLoading ? (
        <Skeleton className="h-48 rounded-[14px]" />
      ) : mine.length === 0 ? (
        <EmptyState title="No markets yet" action={<Button nativeButton={false} render={<Link href="/create" />}>Create a market</Button>}>
          Markets you create with this wallet show up here.
        </EmptyState>
      ) : (
        <>
          <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-[14px] border bg-border md:grid-cols-4">
            {stats.map((s) => (
              <div key={s.label} className="space-y-1 bg-background p-4">
                <dt className="text-xs text-muted-foreground">{s.label}</dt>
                <dd className="num font-heading text-2xl font-bold tabular-nums">{s.value}</dd>
              </div>
            ))}
          </dl>
          <div className="overflow-x-auto rounded-[14px] border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Market</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead className="text-right">Funding</TableHead>
                  <TableHead className="text-right">Liquidity now</TableHead>
                  <TableHead className="text-right">Your fees</TableHead>
                  <TableHead className="text-right">Action</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {mine.map((v) => (
                  <CreatorRow key={v.address} view={v} status={statusOf(v, now)} collateralMint={config?.collateralMint ?? null} onDone={() => void mutate()} />
                ))}
              </TableBody>
            </Table>
          </div>
        </>
      )}
    </div>
  );
}

function CreatorRow({ view, status, collateralMint, onDone }: { view: MarketView; status: string; collateralMint: Address | null; onDone: () => void }) {
  const tx = useTx();
  const m = view.market;
  const fees = creatorFees(m);
  // claim_fees accepts a settled-resolved or cancelled market, once per share.
  // A market whose record is final (not void) but not yet settled is settled
  // first in the same transaction (settle_market is permissionless).
  const settleFirst = m.phase === mkt.MarketPhase.Open && view.record?.state === res.ResolutionState.Final && !view.record.void;
  const claimable =
    (m.phase === mkt.MarketPhase.SettledResolved || m.phase === mkt.MarketPhase.Cancelled || settleFirst) && !m.creatorFeesClaimed && fees > 0n;

  async function claim() {
    if (!collateralMint) return;
    const creator = client.identity;
    await tx.send(async () => {
      const [ata] = await findAssociatedTokenPda({ owner: creator.address, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
      return [
        await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: creator, owner: creator.address, mint: collateralMint }),
        ...(settleFirst ? [mkt.getSettleMarketInstruction({ market: view.address, resolution: m.resolution, eventAuthority, program: pdas.MARKETS_ID })] : []),
        await mkt.getClaimFeesInstructionAsync({
          claimant: creator,
          market: view.address,
          collateralMint,
          destination: ata,
          eventAuthority,
          program: pdas.MARKETS_ID,
          share: mkt.FeeShare.Creator,
        }),
      ];
    }, onDone);
  }

  return (
    <TableRow>
      <TableCell className="max-w-xs whitespace-normal">
        <Link className="hover:underline" href={`/markets/${view.address}`}>
          {view.question}
        </Link>
        {isPrivate(m) && (
          <Badge variant="outline" className="ml-2 align-middle">
            Private
          </Badge>
        )}
      </TableCell>
      <TableCell>{status}</TableCell>
      <TableCell className="num text-right">${formatUsdc(m.funding)}</TableCell>
      <TableCell className="num text-right">{m.phase === mkt.MarketPhase.Open ? `$${formatUsdc(m.reserve)}` : '—'}</TableCell>
      <TableCell className="num text-right">
        {isVoided(view) ? (
          <span className="text-xs text-muted-foreground">refunded to holders</span>
        ) : (
          <>
            ${formatUsdc(fees)}
            {m.creatorFeesClaimed && <span className="block text-xs text-muted-foreground">claimed</span>}
          </>
        )}
      </TableCell>
      <TableCell className="text-right">
        {claimable && tx.state.step !== 'confirmed' ? (
          <div className="flex flex-col items-end gap-1">
            <Button size="sm" variant="outline" disabled={tx.busy || !collateralMint} onClick={() => void claim()}>
              {tx.busy ? 'Claiming…' : 'Claim fees'}
            </Button>
            {tx.state.step === 'failed' && <span className="max-w-48 text-xs text-destructive">{tx.state.message}</span>}
          </div>
        ) : tx.state.step === 'confirmed' ? (
          <a className="text-sm text-brand-text hover:underline" href={explorerTx(tx.state.signature)} target="_blank" rel="noreferrer">
            Claimed: view transaction
          </a>
        ) : (
          <Link className="text-sm text-brand-text hover:underline" href={`/markets/${view.address}`}>
            Open
          </Link>
        )}
      </TableCell>
    </TableRow>
  );
}
