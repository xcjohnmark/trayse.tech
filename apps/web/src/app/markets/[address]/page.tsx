import { Suspense } from 'react';

import { Skeleton } from '@/components/ui/skeleton';

import { MarketView } from './market-view';

// The market view reads the address itself (useParams) inside <Suspense>,
// as Cache Components requires for request-time data.
export default function MarketPage() {
  return (
    <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>
      <MarketView />
    </Suspense>
  );
}
