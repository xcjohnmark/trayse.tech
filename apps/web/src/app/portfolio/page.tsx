'use client';

// Portfolio (2.7.5), read directly from the chain until the indexer exists.
import { markets as mkt } from '@trayse/clients';
import Link from 'next/link';
import useSWR from 'swr';

import { EmptyState } from '@/components/trayse/data';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { PHASE_LABEL, fetchMarket, fetchPositions, formatShares, formatUsdc } from '@/lib/chain';
import { client } from '@/lib/client';
import { prices } from '@/lib/wasm';

export default function PortfolioPage() {
  const wallet = useWalletAddress();
  const { data, isLoading } = useSWR(wallet ? ['portfolio', wallet] : null, async () => {
    const positions = await fetchPositions(client.rpc, wallet!);
    return Promise.all(positions.map(async (p) => ({ ...p, view: await fetchMarket(client.rpc, p.position.market) })));
  });

  if (!wallet) return <EmptyState title="Connect a wallet">Your positions appear here, read straight from the chain.</EmptyState>;

  return (
    <div className="space-y-6">
      <h1 className="font-heading text-4xl font-extrabold tracking-tight">Portfolio</h1>
      {isLoading ? (
        <Skeleton className="h-48 rounded-[14px]" />
      ) : !data?.length ? (
        <EmptyState title="No positions yet">Buy a share in any market and it shows up here.</EmptyState>
      ) : (
        <div className="overflow-x-auto rounded-[14px] border">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Market</TableHead>
                <TableHead>Shares</TableHead>
                <TableHead className="text-right">Cost basis</TableHead>
                <TableHead className="text-right">Value now</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.map(({ address, position, view }) => {
                const m = view?.market;
                const n = m?.outcomeCount ?? 2;
                const p = m ? prices(m.q, m.b, n) : [];
                const labels = view?.labels ?? [];
                const held = position.shares.slice(0, n).map((sh, o) => ({ o, sh })).filter((h) => h.sh > 0n);
                const value =
                  m?.phase === mkt.MarketPhase.SettledResolved
                    ? Number(position.shares[m.winningOutcome])
                    : held.reduce((a, h) => a + Number(h.sh) * (p[h.o] ?? 0), 0);
                const basis = position.costBasis.slice(0, n).reduce((a, c) => a + c, 0n);
                return (
                  <TableRow key={address}>
                    <TableCell className="max-w-xs">
                      <Link className="hover:underline" href={`/markets/${position.market}`}>
                        {view?.question ?? position.market}
                      </Link>
                    </TableCell>
                    <TableCell className="num">
                      {held.length === 0 ? '—' : held.map((h) => `${formatShares(h.sh)} ${labels[h.o] ?? `outcome ${h.o + 1}`}`).join(', ')}
                    </TableCell>
                    <TableCell className="num text-right">${formatUsdc(basis)}</TableCell>
                    <TableCell className="num text-right">{position.claimed ? '—' : `$${formatUsdc(BigInt(Math.floor(value)))}`}</TableCell>
                    <TableCell>
                      {position.claimed
                        ? 'Claimed'
                        : m?.phase === mkt.MarketPhase.SettledResolved
                          ? `Final: ${labels[m.winningOutcome] ?? `outcome ${m.winningOutcome + 1}`}`
                          : m
                            ? PHASE_LABEL[m.phase]
                            : '—'}
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </div>
      )}
    </div>
  );
}
