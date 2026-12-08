'use client';

import { Menu } from 'lucide-react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Suspense, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Sheet, SheetContent, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { CLUSTER, SITE_URL } from '@/lib/config';
import { cn } from '@/lib/utils';

import { WalletButton } from './wallet';

const NAV = [
  { href: '/', label: 'Markets' },
  { href: '/create', label: 'Create' },
  { href: '/portfolio', label: 'Portfolio' },
  { href: '/creator', label: 'My markets' },
];

export function AppHeader() {
  const [menuOpen, setMenuOpen] = useState(false);
  const close = () => setMenuOpen(false);
  return (
    <header className="sticky top-0 z-40 border-b bg-background/90 backdrop-blur">
      <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-3 focus:rounded focus:bg-background focus:px-3 focus:py-2">
        Skip to content
      </a>
      <div className="mx-auto flex h-16 max-w-[1200px] items-center gap-3 px-4 md:gap-6">
        <Link href="/" className="flex shrink-0 items-center gap-2" aria-label="Trayse home">
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src="/brand/trayse-icon-green-ink.svg" alt="" className="size-7" />
          <span className="hidden font-heading text-xl font-black tracking-tight sm:inline">TRAYSE</span>
        </Link>
        <nav aria-label="Main" className="hidden items-center gap-1 md:flex">
          {/* The URL is known only at request time; plain links until then. */}
          <Suspense fallback={<NavLinks path={null} />}>
            <ActiveNavLinks />
          </Suspense>
        </nav>
        <div className="ml-auto flex min-w-0 items-center gap-2 md:gap-3">
          <span className="hidden rounded-full border border-warning/40 bg-warning-soft px-2 py-0.5 font-pixel text-[11px] uppercase tracking-wide text-warning-text sm:inline">
            {CLUSTER}
          </span>
          <a href={SITE_URL} className="hidden text-sm text-muted-foreground hover:text-foreground md:inline">
            Protocol
          </a>
          <WalletButton />
          {/* Below md the navigation moves into a menu so the header never overflows. */}
          <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
            <SheetTrigger render={<Button variant="ghost" size="icon" className="shrink-0 md:hidden" aria-label="Open menu" />}>
              <Menu className="size-5" aria-hidden />
            </SheetTrigger>
            <SheetContent side="right" className="p-6">
              <SheetTitle className="font-heading">Menu</SheetTitle>
              <nav aria-label="Main" className="flex flex-col gap-1">
                <Suspense fallback={<NavLinks path={null} stacked onNavigate={close} />}>
                  <ActiveNavLinks stacked onNavigate={close} />
                </Suspense>
                <a href={SITE_URL} className="rounded-md px-3 py-2.5 text-base text-muted-foreground hover:text-foreground">
                  Protocol
                </a>
              </nav>
            </SheetContent>
          </Sheet>
        </div>
      </div>
    </header>
  );
}

function ActiveNavLinks({ stacked = false, onNavigate }: { stacked?: boolean; onNavigate?: () => void }) {
  return <NavLinks path={usePathname()} stacked={stacked} onNavigate={onNavigate} />;
}

function NavLinks({ path, stacked = false, onNavigate }: { path: string | null; stacked?: boolean; onNavigate?: () => void }) {
  return NAV.map((n) => {
    const active = path !== null && (n.href === '/' ? path === '/' || path.startsWith('/markets') : path.startsWith(n.href));
    return (
      <Link
        key={n.href}
        href={n.href}
        aria-current={active ? 'page' : undefined}
        onClick={onNavigate}
        className={cn(
          'rounded-md px-3 py-1.5 text-sm text-muted-foreground transition-colors hover:text-foreground',
          stacked && 'py-2.5 text-base',
          active && 'bg-muted font-medium text-foreground',
        )}
      >
        {n.label}
      </Link>
    );
  });
}
