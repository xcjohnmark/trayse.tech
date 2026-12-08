import type { ReactNode } from 'react';

/** Title block for the website's inner pages. */
export function PageIntro({ eyebrow, title, children }: { eyebrow: string; title: string; children?: ReactNode }) {
  return (
    <section className="space-y-3">
      <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">{eyebrow}</p>
      <h1 className="text-balance font-heading text-4xl font-extrabold tracking-tight sm:text-5xl">{title}</h1>
      {children && <p className="max-w-2xl text-pretty text-lg text-muted-foreground">{children}</p>}
    </section>
  );
}
