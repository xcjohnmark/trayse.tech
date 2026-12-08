import { Suspense } from 'react';

import { Skeleton } from '@/components/ui/skeleton';

import { RecordView } from './record-view';

// Reads the address itself (useParams) inside <Suspense>, as Cache
// Components requires for request-time data.
export default function RecordPage() {
  return (
    <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>
      <RecordView />
    </Suspense>
  );
}
