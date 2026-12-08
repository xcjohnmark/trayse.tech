'use client';

import Link from 'next/link';
import useSWR from 'swr';

import { EmptyState } from '@/components/trayse/data';
import { MarketCard } from '@/components/trayse/market-card';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { useWalletAddress } from '@/components/trayse/wallet';
import { fetchMarkets, isPrivate } from '@/lib/chain';
import { client } from '@/lib/client';

export default function MarketsPage() {
  const wallet = useWalletAddress();
  const { data: all, error, isLoading, mutate } = useSWR('markets', () => fetchMarkets(client.rpc), { refreshInterval: 15_000 });
  // Private markets are not listed (§10), except to their own creator. This is
  // discovery only: buying is enforced on chain by the approval records.
  const data = all?.filter((v) => !isPrivate(v.market) || v.market.creator === wallet);
  return (
    <div className="space-y-8">
      <section className="space-y-3">
        <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">Rules you can check</p>
        <h1 className="font-heading text-4xl font-extrabold tracking-tight sm:text-5xl">Markets</h1>
        <p className="max-w-2xl text-muted-foreground">
          Every market here settles from a published template and a Pyth price posted on chain. Open a market and press
          &ldquo;Verify rules&rdquo; to check it yourself.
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
      ) : !data?.length ? (
        <EmptyState title="No markets yet" action={<Button nativeButton={false} render={<Link href="/create" />}>Create the first market</Button>}>
          Markets appear here as soon as they are created on chain.
        </EmptyState>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {data.map((v) => (
            <MarketCard key={v.address} view={v} />
          ))}
        </div>
      )}
    </div>
  );
}
