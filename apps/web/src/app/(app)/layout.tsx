import { Suspense } from 'react';

import { AppHeader } from '@/components/trayse/header';
import { Skeleton } from '@/components/ui/skeleton';
import { CLUSTER, SITE_URL } from '@/lib/config';

// The application (app.trayse.tech): markets, creation, portfolio.
export default function AppLayout({ children }: LayoutProps<'/'>) {
  return (
    <>
      <AppHeader />
      <main id="main" className="mx-auto w-full max-w-[1200px] flex-1 px-4 py-8">
        {/* Pages read the chain and the clock, so they render on request. */}
        <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>{children}</Suspense>
      </main>
      <footer className="border-t py-6 text-center text-xs text-muted-foreground">
        Trayse runs on Solana {CLUSTER}. Test funds only.{' '}
        <a className="text-brand-text hover:underline" href={SITE_URL}>
          The Trayse protocol
        </a>
        {process.env.VERCEL_ENV !== 'production' && (
          <>
            {' · '}
            <a className="text-brand-text hover:underline" href="/design">
              Design system
            </a>
          </>
        )}
      </footer>
    </>
  );
}
