'use client';

// Landing and discovery (4.6.1): the public markets, with search, a status
// filter and sorting. Everything is read from the chain in the browser.
import { markets as mkt } from '@trayse/clients';
import { Search } from 'lucide-react';
import Link from 'next/link';
import { useMemo, useState } from 'react';
import useSWR from 'swr';

import { EmptyState, useNow } from '@/components/trayse/data';
import { MarketCard } from '@/components/trayse/market-card';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import { type MarketView, fetchMarkets, isPrivate } from '@/lib/chain';
import { client } from '@/lib/client';
import { cn } from '@/lib/utils';

const STATUSES = [
  { key: 'open', label: 'Open' },
  { key: 'closed', label: 'Awaiting result' },
  { key: 'settled', label: 'Settled' },
  { key: 'all', label: 'All' },
] as const;
type Status = (typeof STATUSES)[number]['key'];

const SORTS = [
  { key: 'closing', label: 'Closing soon' },
  { key: 'newest', label: 'Newest' },
  { key: 'liquidity', label: 'Most liquidity' },
] as const;
type Sort = (typeof SORTS)[number]['key'];

function statusOf(v: MarketView, now: number): Exclude<Status, 'all'> {
  if (v.market.phase !== mkt.MarketPhase.Open && v.market.phase !== mkt.MarketPhase.Unfunded) return 'settled';
  return BigInt(now) < v.market.tradingCutoff ? 'open' : 'closed';
}

const compare: Record<Sort, (a: MarketView, b: MarketView) => number> = {
  closing: (a, b) => Number(a.market.tradingCutoff - b.market.tradingCutoff),
  newest: (a, b) => Number(b.market.createdAt - a.market.createdAt),
  liquidity: (a, b) => Number(b.market.reserve - a.market.reserve),
};

export default function MarketsPage() {
  const wallet = useWalletAddress();
  const now = useNow();
  const { data: all, error, isLoading, mutate } = useSWR('markets', () => fetchMarkets(client.rpc), { refreshInterval: 15_000 });
  const [query, setQuery] = useState('');
  // Unset until the user picks: "Open" when any market is open, else "All".
  const [picked, setPicked] = useState<Status | null>(null);
  const [sort, setSort] = useState<Sort>('closing');

  // Private markets are not listed (§10), except to their own creator. This is
  // discovery only: buying is enforced on chain by the approval records.
  const listed = useMemo(() => all?.filter((v) => !isPrivate(v.market) || v.market.creator === wallet) ?? [], [all, wallet]);
  const t = now ?? 0;
  const counts = Object.fromEntries(STATUSES.map((s) => [s.key, s.key === 'all' ? listed.length : listed.filter((v) => statusOf(v, t) === s.key).length])) as Record<Status, number>;
  const status: Status = picked ?? (counts.open > 0 ? 'open' : 'all');
  const q = query.trim().toLowerCase();
  const shown = listed
    .filter((v) => status === 'all' || statusOf(v, t) === status)
    .filter((v) => !q || v.question.toLowerCase().includes(q) || v.labels.some((l) => l.toLowerCase().includes(q)))
    .sort(compare[sort]);

  return (
    <div className="space-y-8">
      <section className="space-y-3">
        <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">Rules you can check</p>
        <h1 className="text-balance font-heading text-4xl font-extrabold tracking-tight sm:text-5xl">Markets</h1>
        <p className="max-w-2xl text-pretty text-muted-foreground">
          Every market is fixed to a published template before trading. Open one and press &ldquo;Verify rules&rdquo; to check it yourself.
        </p>
      </section>

      {error ? (
        <EmptyState title="Could not load markets" action={<Button onClick={() => void mutate()}>Try again</Button>}>
          {String((error as Error).message ?? error)}
        </EmptyState>
      ) : isLoading ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {Array.from({ length: 6 }, (_, i) => (
            <Skeleton key={i} className="h-56 rounded-[14px]" />
          ))}
        </div>
      ) : listed.length === 0 ? (
        <EmptyState title="No markets yet" action={<Button nativeButton={false} render={<Link href="/create" />}>Create the first market</Button>}>
          Markets appear here as soon as they are created on chain.
        </EmptyState>
      ) : (
        <div className="space-y-5">
          <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
            <div role="group" aria-label="Status" className="flex flex-wrap gap-1.5">
              {STATUSES.map((s) => (
                <Button
                  key={s.key}
                  size="sm"
                  variant={status === s.key ? 'secondary' : 'ghost'}
                  aria-pressed={status === s.key}
                  onClick={() => setPicked(s.key)}
                  className={cn(status === s.key && 'font-semibold')}
                >
                  {s.label}
                  <span className="num text-xs text-muted-foreground tabular-nums">{counts[s.key]}</span>
                </Button>
              ))}
            </div>
            <div className="flex gap-2">
              <div className="relative flex-1 md:w-64">
                <Search className="pointer-events-none absolute left-2.5 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" aria-hidden />
                <Input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search markets" aria-label="Search markets" className="pl-8" />
              </div>
              <label htmlFor="sort" className="sr-only">
                Sort
              </label>
              <select id="sort" value={sort} onChange={(e) => setSort(e.target.value as Sort)} className="h-8 rounded-md border bg-background px-2 text-sm">
                {SORTS.map((s) => (
                  <option key={s.key} value={s.key}>
                    {s.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {shown.length === 0 ? (
            <EmptyState
              title={q ? 'No markets match your search' : 'No markets in this list'}
              action={
                <Button
                  variant="outline"
                  onClick={() => {
                    setQuery('');
                    setPicked('all');
                  }}
                >
                  Show all markets
                </Button>
              }
            />
          ) : (
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {shown.map((v) => (
                <MarketCard key={v.address} view={v} />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
