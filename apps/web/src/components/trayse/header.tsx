'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Suspense } from 'react';

import { CLUSTER, SITE_URL } from '@/lib/config';
import { cn } from '@/lib/utils';

import { WalletButton } from './wallet';

const NAV = [
  { href: '/', label: 'Markets' },
  { href: '/create', label: 'Create' },
  { href: '/portfolio', label: 'Portfolio' },
];

export function AppHeader() {
  return (
    <header className="sticky top-0 z-40 border-b bg-background/90 backdrop-blur">
      <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-3 focus:rounded focus:bg-background focus:px-3 focus:py-2">
        Skip to content
      </a>
      <div className="mx-auto flex h-16 max-w-[1200px] items-center gap-6 px-4">
        <Link href="/" className="flex items-center gap-2" aria-label="Trayse home">
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src="/brand/trayse-icon-green-ink.svg" alt="" className="size-7" />
          <span className="font-heading text-xl font-black tracking-tight">TRAYSE</span>
        </Link>
        <nav aria-label="Main" className="flex items-center gap-1">
          {/* The URL is known only at request time; plain links until then. */}
          <Suspense fallback={<NavLinks path={null} />}>
            <ActiveNavLinks />
          </Suspense>
        </nav>
        <div className="ml-auto flex items-center gap-3">
          <span className="hidden rounded-full border border-warning/40 bg-warning-soft px-2 py-0.5 font-pixel text-[11px] uppercase tracking-wide text-warning-text sm:inline">
            {CLUSTER}
          </span>
          <a href={SITE_URL} className="hidden text-sm text-muted-foreground hover:text-foreground md:inline">
            Protocol
          </a>
          <WalletButton />
        </div>
      </div>
    </header>
  );
}

function ActiveNavLinks() {
  return <NavLinks path={usePathname()} />;
}

function NavLinks({ path }: { path: string | null }) {
  return NAV.map((n) => {
    const active = path !== null && (n.href === '/' ? path === '/' || path.startsWith('/markets') : path.startsWith(n.href));
    return (
      <Link
        key={n.href}
        href={n.href}
        aria-current={active ? 'page' : undefined}
        className={cn(
          'rounded-md px-3 py-1.5 text-sm text-muted-foreground transition-colors hover:text-foreground',
          active && 'bg-muted font-medium text-foreground',
        )}
      >
        {n.label}
      </Link>
    );
  });
}