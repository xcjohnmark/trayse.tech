'use client';

// Portfolio (2.7.5, 4.6.4), read directly from the chain until the indexer
// exists: each position's value now, profit or loss, and status, including
// final outcomes not yet settled and voided markets' refund factor.
import { markets as mkt, resolution as res } from '@trayse/clients';
import Link from 'next/link';
import useSWR from 'swr';

import { EmptyState } from '@/components/trayse/data';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { PHASE_LABEL, fetchMarket, fetchPositions, formatShares, formatUsdc, refundFactorPpm } from '@/lib/chain';
import { client } from '@/lib/client';
import { cn } from '@/lib/utils';
import { prices } from '@/lib/wasm';

type Row = {
  address: string;
  market: string;
  question: string;
  held: string;
  basis: bigint;
  /** In USDC base units; null once claimed. */
  value: bigint | null;
  status: string;
};

/** Signed USDC amount with a sign, so gains and losses never rely on colour. */
const signed = (v: bigint) => `${v > 0n ? '+' : v < 0n ? '−' : ''}$${formatUsdc(v < 0n ? -v : v)}`;

export default function PortfolioPage() {
  const wallet = useWalletAddress();
  const { data, isLoading } = useSWR(wallet ? ['portfolio', wallet] : null, async () => {
    const positions = await fetchPositions(client.rpc, wallet!);
    return Promise.all(positions.map(async (p) => ({ ...p, view: await fetchMarket(client.rpc, p.position.market) })));
  });

  if (!wallet) return <EmptyState title="Connect a wallet">Your positions appear here, read straight from the chain.</EmptyState>;

  const rows: Row[] = (data ?? []).map(({ address, position, view }) => {
    const m = view?.market;
    const r = view?.record ?? null;
    const n = m?.outcomeCount ?? 2;
    const labels = view?.labels ?? [];
    const name = (o: number) => labels[o] ?? `Outcome ${o + 1}`;
    const held = position.shares.slice(0, n).map((sh, o) => ({ o, sh })).filter((h) => h.sh > 0n);
    const basis = position.costBasis.slice(0, n).reduce((a, c) => a + c, 0n);
    const final = r?.state === res.ResolutionState.Final;
    const voided = m?.phase === mkt.MarketPhase.SettledVoided || (final && r?.void);

    let value: bigint | null = null;
    let status = m ? PHASE_LABEL[m.phase] : '—';
    if (position.claimed) {
      status = 'Claimed';
    } else if (m && voided) {
      // A voided market refunds cost basis, scaled by the refund factor (before
      // settlement, the one settle will set from the live pool).
      const factor = refundFactorPpm(m);
      value = (basis * factor) / 1_000_000n;
      status = factor < 1_000_000n ? `Voided: refund ${(Number(factor) / 10_000).toFixed(2)}%` : 'Voided: refund';
    } else if (m && (m.phase === mkt.MarketPhase.SettledResolved || final)) {
      const w = m.phase === mkt.MarketPhase.SettledResolved ? m.winningOutcome : r!.outcome;
      // Winning shares redeem for 1 USDC each (shares and USDC share 6 decimals).
      value = position.shares[w] ?? 0n;
      status = `Final: ${name(w)}`;
    } else if (m) {
      const p = prices(m.q, m.b, n);
      value = BigInt(Math.floor(held.reduce((a, h) => a + Number(h.sh) * (p[h.o] ?? 0), 0)));
      if (r?.state === res.ResolutionState.OutcomePosted) status = `Posted: ${r.postedVoid ? 'void' : name(r.postedOutcome)}`;
      else if (r?.state === res.ResolutionState.Disputed) status = 'Disputed';
    }
    return {
      address,
      market: position.market,
      question: view?.question ?? position.market,
      held: held.length === 0 ? '—' : held.map((h) => `${formatShares(h.sh)} ${name(h.o)}`).join(', '),
      basis,
      value,
      status,
    };
  });

  const open = rows.filter((r) => r.value !== null);
  const totalBasis = open.reduce((a, r) => a + r.basis, 0n);
  const totalValue = open.reduce((a, r) => a + (r.value ?? 0n), 0n);

  return (
    <div className="space-y-6">
      <h1 className="text-balance font-heading text-4xl font-extrabold tracking-tight">Portfolio</h1>
      {isLoading ? (
        <Skeleton className="h-48 rounded-[14px]" />
      ) : rows.length === 0 ? (
        <EmptyState title="No positions yet">Buy a share in any market and it shows up here.</EmptyState>
      ) : (
        <>
          <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-[14px] border bg-border md:grid-cols-4">
            {[
              { label: 'Positions', value: String(rows.length) },
              { label: 'Cost basis (unclaimed)', value: `$${formatUsdc(totalBasis)}` },
              { label: 'Value now', value: `$${formatUsdc(totalValue)}` },
              { label: 'Profit or loss', value: signed(totalValue - totalBasis) },
            ].map((s) => (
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
                  <TableHead>Shares</TableHead>
                  <TableHead className="text-right">Cost basis</TableHead>
                  <TableHead className="text-right">Value now</TableHead>
                  <TableHead className="text-right">Profit or loss</TableHead>
                  <TableHead>Status</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rows.map((r) => {
                  const pl = r.value === null ? null : r.value - r.basis;
                  return (
                    <TableRow key={r.address}>
                      <TableCell className="max-w-xs whitespace-normal">
                        <Link className="hover:underline" href={`/markets/${r.market}`}>
                          {r.question}
                        </Link>
                      </TableCell>
                      <TableCell className="num">{r.held}</TableCell>
                      <TableCell className="num text-right">${formatUsdc(r.basis)}</TableCell>
                      <TableCell className="num text-right">{r.value === null ? '—' : `$${formatUsdc(r.value)}`}</TableCell>
                      <TableCell className={cn('num text-right', pl !== null && pl > 0n && 'text-yes-text', pl !== null && pl < 0n && 'text-no-text')}>
                        {pl === null ? '—' : signed(pl)}
                      </TableCell>
                      <TableCell>{r.status}</TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          </div>
        </>
      )}
    </div>
  );
}
