'use client';

// Header of the protocol website (trayse.tech). "Launch a market" is on every page (§19.3).
// It opens market creation, which shows a creator the form, a wallet without
// creator access how to get it, and a visitor the connect prompt (§19.1) [Proposed].
import { Menu } from 'lucide-react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Suspense, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Sheet, SheetContent, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { APP_URL } from '@/lib/config';
import { cn } from '@/lib/utils';

export const SITE_NAV = [
  { href: '/how-it-works', label: 'How it works' },
  { href: '/templates', label: 'Templates' },
  { href: '/explorer', label: 'Explorer' },
  { href: '/developers', label: 'Developers' },
  { href: '/security', label: 'Security' },
];

export function SiteHeader() {
  const [menuOpen, setMenuOpen] = useState(false);
  return (
    <header className="sticky top-0 z-40 border-b bg-background/90 backdrop-blur">
      <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-3 focus:rounded focus:bg-background focus:px-3 focus:py-2">
        Skip to content
      </a>
      <div className="mx-auto flex h-16 max-w-[1200px] items-center gap-6 px-4">
        <Link href="/" className="flex items-center gap-2" aria-label="Trayse protocol home">
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src="/brand/trayse-icon-green-ink.svg" alt="" className="size-7" />
          <span className="font-heading text-xl font-black tracking-tight">TRAYSE</span>
        </Link>
        <nav aria-label="Main" className="hidden items-center gap-1 md:flex">
          <Suspense fallback={<NavLinks path={null} />}>
            <ActiveNavLinks />
          </Suspense>
        </nav>
        <div className="ml-auto flex items-center gap-2">
          <Button nativeButton={false} render={<a href={`${APP_URL}/create`} />}>
            Launch a market
          </Button>
          <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
            <SheetTrigger render={<Button variant="ghost" size="icon" className="md:hidden" aria-label="Open menu" />}>
              <Menu className="size-5" aria-hidden />
            </SheetTrigger>
            <SheetContent side="right" className="p-6">
              <SheetTitle className="font-heading">Menu</SheetTitle>
              <nav aria-label="Main" className="flex flex-col gap-1">
                <Suspense fallback={<NavLinks path={null} stacked onNavigate={() => setMenuOpen(false)} />}>
                  <ActiveNavLinks stacked onNavigate={() => setMenuOpen(false)} />
                </Suspense>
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
  // On trayse.tech the browser path has no /site prefix; on a direct /site URL it does.
  const current = path?.replace(/^\/site(?=\/|$)/, '') || '/';
  return SITE_NAV.map((n) => {
    const active = path !== null && (current === n.href || current.startsWith(`${n.href}/`));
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
