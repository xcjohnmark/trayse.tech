import Link from 'next/link';

import { APP_URL, CLUSTER } from '@/lib/config';

export const REPO_URL = 'https://github.com/xcjohnmark/trayse.tech';

const COLUMNS = [
  {
    title: 'Protocol',
    links: [
      { href: '/how-it-works', label: 'How it works' },
      { href: '/templates', label: 'Template library' },
      { href: '/explorer', label: 'Resolution explorer' },
      { href: '/security', label: 'Architecture and security' },
      { href: '/accessibility', label: 'Accessibility' },
    ],
  },
  {
    title: 'Build',
    links: [
      { href: '/developers', label: 'Developer docs' },
      { href: '/developers#sdk', label: 'SDK' },
      { href: '/developers#programs', label: 'Programs' },
      { href: REPO_URL, label: 'Source code' },
    ],
  },
  {
    title: 'Use',
    links: [
      { href: APP_URL, label: 'Trayse app' },
      { href: `${APP_URL}/create`, label: 'Create a market' },
    ],
  },
];

export function SiteFooter() {
  return (
    <footer className="border-t">
      <div className="mx-auto grid max-w-[1200px] gap-8 px-4 py-10 sm:grid-cols-[1.5fr_repeat(3,1fr)]">
        <div className="space-y-2">
          <p className="font-heading text-lg font-black tracking-tight">TRAYSE</p>
          <p className="max-w-xs text-sm text-muted-foreground">The resolution protocol for prediction markets on Solana.</p>
          <p className="font-pixel text-[11px] uppercase tracking-wide text-warning-text">Live on {CLUSTER} · test funds only</p>
        </div>
        {COLUMNS.map((c) => (
          <nav key={c.title} aria-label={c.title} className="space-y-2 text-sm">
            <p className="font-medium">{c.title}</p>
            <ul className="space-y-1.5">
              {c.links.map((l) => (
                <li key={l.href}>
                  {l.href.startsWith('/') ? (
                    <Link href={l.href} className="text-muted-foreground hover:text-foreground">
                      {l.label}
                    </Link>
                  ) : (
                    <a href={l.href} className="text-muted-foreground hover:text-foreground">
                      {l.label}
                    </a>
                  )}
                </li>
              ))}
            </ul>
          </nav>
        ))}
      </div>
    </footer>
  );
}
