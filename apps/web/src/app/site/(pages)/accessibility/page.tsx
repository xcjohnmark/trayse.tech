import type { Metadata } from 'next';

import { PageIntro } from '@/components/site/page-intro';
import { REPO_URL } from '@/components/site/site-footer';

// Accessibility statement (5.1.7, D.8.6): what is supported, known gaps, how to report.
export const metadata: Metadata = { title: 'Accessibility' };

const SUPPORTED = [
  'A skip link and keyboard access on every page of the website and the app.',
  'Dialogs and the mobile menu are built on Base UI primitives: focus stays inside while open and returns on close.',
  'Outcomes are named in text, never shown by colour alone.',
  'Price charts carry a text summary for screen readers.',
  'The record ticker stops when reduced motion is set.',
];

const GAPS = [
  'No automated accessibility tests in CI yet.',
  'Not yet reviewed with assistive-technology users.',
  'Signing prompts come from your wallet, not from Trayse.',
];

export default function Accessibility() {
  return (
    <div className="max-w-3xl space-y-12">
      <PageIntro eyebrow="Protocol" title="Accessibility">
        Trayse aims to meet WCAG 2.2 AA on the website and the app.
      </PageIntro>
      <List id="supported" title="Supported" items={SUPPORTED} />
      <List id="gaps" title="Known gaps" items={GAPS} />
      <section aria-labelledby="report" className="space-y-3">
        <h2 id="report" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Report a problem
        </h2>
        <p className="text-pretty text-muted-foreground">
          Open an issue on{' '}
          <a href={`${REPO_URL}/issues`} className="text-brand-text hover:underline">
            GitHub
          </a>{' '}
          with the page, what you were doing, and the browser or assistive technology you use.
        </p>
      </section>
    </div>
  );
}

function List({ id, title, items }: { id: string; title: string; items: string[] }) {
  return (
    <section aria-labelledby={id} className="space-y-4">
      <h2 id={id} className="text-balance font-heading text-2xl font-bold tracking-tight">
        {title}
      </h2>
      <ul className="space-y-3">
        {items.map((i) => (
          <li key={i} className="flex gap-3 text-pretty">
            <span className="mt-2 size-1.5 shrink-0 rounded-full bg-foreground" aria-hidden />
            {i}
          </li>
        ))}
      </ul>
    </section>
  );
}
