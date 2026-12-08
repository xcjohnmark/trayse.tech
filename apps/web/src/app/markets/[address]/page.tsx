import { Suspense } from 'react';

import { Skeleton } from '@/components/ui/skeleton';

import { MarketView } from './market-view';

// The page passes the params promise into a client component inside
// <Suspense>, as Cache Components requires for request-time data.
export default function MarketPage({ params }: PageProps<'/markets/[address]'>) {
  return (
    <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>
      <MarketView params={params} />
    </Suspense>
  );
}
