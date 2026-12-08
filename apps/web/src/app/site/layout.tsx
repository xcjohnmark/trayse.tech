import type { Metadata } from 'next';
import { Suspense } from 'react';

import { SiteFooter } from '@/components/site/site-footer';
import { SiteHeader } from '@/components/site/site-header';
import { Skeleton } from '@/components/ui/skeleton';

// The protocol website (trayse.tech), served from these routes by src/proxy.ts.
export const metadata: Metadata = {
  title: { absolute: 'Trayse: the resolution protocol for prediction markets', template: '%s · Trayse protocol' },
  description: 'Rules fixed before trading, outcomes posted with evidence, a public record any Solana program can settle from.',
};

export default function SiteLayout({ children }: LayoutProps<'/site'>) {
  return (
    <>
      <SiteHeader />
      <main id="main" className="w-full flex-1">
        <Suspense fallback={<Skeleton className="mx-auto my-8 h-96 max-w-[1200px] rounded-[14px]" />}>{children}</Suspense>
      </main>
      <SiteFooter />
    </>
  );
}
