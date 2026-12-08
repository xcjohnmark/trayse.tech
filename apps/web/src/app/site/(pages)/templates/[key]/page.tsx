import { Suspense } from 'react';

import { Skeleton } from '@/components/ui/skeleton';

import { TemplateView } from './template-view';

// Reads the key itself (useParams) inside <Suspense>, as Cache Components
// requires for request-time data.
export default function TemplatePage() {
  return (
    <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>
      <TemplateView />
    </Suspense>
  );
}
