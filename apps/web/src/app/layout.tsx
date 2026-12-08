import type { Metadata } from 'next';
import localFont from 'next/font/local';
import { Suspense } from 'react';

import { SiteHeader } from '@/components/trayse/header';
import { Skeleton } from '@/components/ui/skeleton';
import { Toaster } from '@/components/ui/sonner';
import { TooltipProvider } from '@/components/ui/tooltip';
import { Providers } from '@/lib/client';
import { CLUSTER } from '@/lib/config';

import './globals.css';

// Brand fonts (SIL OFL 1.1; licences in src/fonts).
const geist = localFont({ src: '../fonts/Geist-Variable.woff2', variable: '--font-geist', weight: '100 900' });
const geistMono = localFont({ src: '../fonts/GeistMono-Variable.woff2', variable: '--font-geist-mono', weight: '100 900' });
const geistPixel = localFont({ src: '../fonts/GeistPixel-Square.woff2', variable: '--font-geist-pixel' });
const outfit = localFont({ src: '../fonts/Outfit-Variable.woff2', variable: '--font-outfit', weight: '100 900' });

export const metadata: Metadata = {
  title: { default: 'Trayse: prediction markets with verifiable rules', template: '%s · Trayse' },
  description:
    'Create and trade prediction markets on Solana. Every outcome traces back to its rule and its evidence.',
  icons: { icon: [{ url: '/brand/favicon.svg', type: 'image/svg+xml' }, { url: '/favicon.ico' }] },
};

export default function RootLayout({ children }: LayoutProps<'/'>) {
  return (
    <html lang="en" className={`${geist.variable} ${geistMono.variable} ${geistPixel.variable} ${outfit.variable} h-full antialiased`}>
      <body className="flex min-h-full flex-col">
        <Providers>
          <TooltipProvider>
            <SiteHeader />
            <main id="main" className="mx-auto w-full max-w-[1200px] flex-1 px-4 py-8">
              {/* Pages read the chain and the clock, so they render on request. */}
              <Suspense fallback={<Skeleton className="h-96 rounded-[14px]" />}>{children}</Suspense>
            </main>
            <footer className="border-t py-6 text-center text-xs text-muted-foreground">
              Trayse runs on Solana {CLUSTER}. Test funds only.
              {process.env.VERCEL_ENV !== 'production' && (
                <>
                  {' '}
                  <a className="text-brand-text hover:underline" href="/design">
                    Design system
                  </a>
                </>
              )}
            </footer>
            <Toaster />
          </TooltipProvider>
        </Providers>
      </body>
    </html>
  );
}
