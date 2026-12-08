import { ArrowRight, Check } from 'lucide-react';
import Link from 'next/link';

import { CodeBlock } from '@/components/site/code-block';
import { ProtocolStats, RecordTicker } from '@/components/site/live';
import { PixelGlyph } from '@/components/trayse/data';
import { TierBadge } from '@/components/trayse/trust';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { APP_URL } from '@/lib/config';

// trayse.tech home (5.1.1): what the protocol is, in one screen, then the
// problem, the four parts of the answer, the trust tiers and the entry points.

const PROBLEMS = [
  {
    title: 'Ambiguous rules',
    text: 'More than 1,150 Polymarket markets went to arbitration by mid-May 2026.',
    source: { label: 'Finance Magnates', href: 'https://financemagnates.com/fintech/polymarkets-arbitration-model-faces-conflict-of-interest-questions' },
  },
  { title: 'Conflicted creators', text: 'The creator often earns fees, may hold a position, and sometimes declares the result.' },
  { title: 'Rebuilt everywhere', text: 'Every venue writes its own rules, runs its own resolver and handles its own disputes.' },
];

const PARTS = [
  { n: '01', title: 'Templates', text: 'One published procedure per market type, its hash on chain.' },
  { n: '02', title: 'Commitments', text: 'Parameters are fixed when the market is created. Nobody edits them later.' },
  { n: '03', title: 'Separation', text: 'The creator cannot decide the outcome. Price markets need no resolver at all.' },
  { n: '04', title: 'Evidence and disputes', text: 'Every outcome carries its evidence and a dispute window before it is final.' },
];

const TIERS = [
  { tier: 0, how: 'The program checks a signed Pyth price. No resolver.', live: true },
  { tier: 1, how: 'The resolver reads two official sources and posts with evidence.', live: true },
  { tier: 2, how: 'A named reviewer decides from documentary evidence.', live: false },
  { tier: 3, how: 'The outcome is what a named judge declares.', live: false },
];

const SNIPPET = `import { resolutionAddress, fetchResolution, finalResult, verifyParameters } from '@trayse/sdk';

const address = await resolutionAddress(integrator, market);
const record = (await fetchResolution(rpc, address)).data;

if (finalResult(record)?.kind === 'outcome') {
  // settle your market from the public record
}

// anyone can check the rules did not change
(await verifyParameters(parametersJson, salt, record)).ok;`;

export default function SiteHome() {
  return (
    <>
      <section className="mx-auto grid max-w-[1200px] gap-10 px-4 pb-14 pt-16 md:pt-24 lg:grid-cols-[1.25fr_1fr] lg:items-end">
        <div className="space-y-6">
          <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">Resolution protocol · Solana</p>
          <h1 className="max-w-3xl text-balance font-heading text-5xl font-extrabold leading-[1.02] tracking-tight sm:text-6xl">
            Prediction markets that resolve by their rules.
          </h1>
          <p className="max-w-xl text-pretty text-lg text-muted-foreground">
            Rules, sources and resolver are fixed on chain before the first trade. Every outcome arrives with evidence and a dispute window.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button size="lg" className="h-11 px-5 text-base" nativeButton={false} render={<a href={APP_URL} />}>
              Launch app
            </Button>
            <Button size="lg" variant="outline" className="h-11 px-5 text-base" nativeButton={false} render={<Link href="/developers" />}>
              Build on Trayse
            </Button>
          </div>
        </div>
        <ul className="space-y-3 rounded-[18px] border bg-muted/40 p-6 text-sm">
          {['Rules hashed on chain before trading', 'Creators cannot decide outcomes', 'Evidence and a dispute window on every result', 'Any Solana program can settle from the record'].map(
            (t) => (
              <li key={t} className="flex items-start gap-3">
                <Check className="mt-0.5 size-4 shrink-0 text-brand-text" aria-hidden />
                {t}
              </li>
            ),
          )}
        </ul>
      </section>

      <RecordTicker />

      <section aria-label="Live on devnet" className="mx-auto max-w-[1200px] px-4 py-14">
        <ProtocolStats />
      </section>

      <section aria-labelledby="problem" className="mx-auto max-w-[1200px] space-y-8 px-4 py-14">
        <h2 id="problem" className="max-w-2xl text-balance font-heading text-3xl font-bold tracking-tight sm:text-4xl">
          Markets break at resolution.
        </h2>
        <div className="grid gap-4 md:grid-cols-3">
          {PROBLEMS.map((p) => (
            <div key={p.title} className="space-y-2 rounded-[14px] border p-6">
              <p className="font-heading text-lg font-semibold">{p.title}</p>
              <p className="text-pretty text-sm text-muted-foreground">{p.text}</p>
              {p.source && (
                <a href={p.source.href} target="_blank" rel="noreferrer" className="text-xs text-brand-text hover:underline">
                  Source: {p.source.label}
                </a>
              )}
            </div>
          ))}
        </div>
      </section>

      <section aria-labelledby="answer" className="bg-foreground text-background">
        <div className="mx-auto max-w-[1200px] space-y-10 px-4 py-16">
          <div className="flex flex-wrap items-end justify-between gap-4">
            <h2 id="answer" className="max-w-2xl text-balance font-heading text-3xl font-bold tracking-tight sm:text-4xl">
              Trayse fixes the rules before the money.
            </h2>
            <Link href="/how-it-works" className="inline-flex items-center gap-1 text-sm text-background/70 hover:text-background">
              How resolution works <ArrowRight className="size-4" aria-hidden />
            </Link>
          </div>
          <ol className="grid gap-px overflow-hidden rounded-[14px] bg-background/15 md:grid-cols-4">
            {PARTS.map((p) => (
              <li key={p.n} className="space-y-3 bg-foreground p-6">
                <p className="font-pixel text-sm text-primary">{p.n}</p>
                <p className="font-heading text-xl font-semibold">{p.title}</p>
                <p className="text-pretty text-sm text-background/70">{p.text}</p>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section aria-labelledby="tiers" className="mx-auto max-w-[1200px] space-y-8 px-4 py-16">
        <div className="space-y-2">
          <h2 id="tiers" className="text-balance font-heading text-3xl font-bold tracking-tight sm:text-4xl">
            Every market shows how it is decided.
          </h2>
          <p className="text-muted-foreground">The tier is set by the template, not by the creator.</p>
        </div>
        <ul className="divide-y rounded-[14px] border">
          {TIERS.map((t) => (
            <li key={t.tier} className="grid items-center gap-3 p-5 sm:grid-cols-[260px_1fr_auto]">
              <TierBadge tier={t.tier} />
              <p className="text-sm">{t.how}</p>
              <Badge variant={t.live ? 'secondary' : 'outline'}>{t.live ? 'Live on devnet' : 'Planned'}</Badge>
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby="builders" className="mx-auto grid max-w-[1200px] gap-10 px-4 py-16 lg:grid-cols-[1fr_1.3fr] lg:items-center">
        <div className="space-y-5">
          <PixelGlyph className="size-12" />
          <h2 id="builders" className="text-balance font-heading text-3xl font-bold tracking-tight sm:text-4xl">
            Add resolution to your market.
          </h2>
          <p className="text-pretty text-muted-foreground">Register against a template, read the final record, settle. Your program keeps the funds.</p>
          <div className="flex flex-wrap gap-2">
            <Button nativeButton={false} render={<Link href="/developers" />}>
              Developer docs
            </Button>
            <Button variant="outline" nativeButton={false} render={<Link href="/templates" />}>
              Browse templates
            </Button>
          </div>
        </div>
        <CodeBlock code={SNIPPET} label="TypeScript · @trayse/sdk" />
      </section>

      <section className="border-t bg-primary/10">
        <div className="mx-auto flex max-w-[1200px] flex-wrap items-center justify-between gap-6 px-4 py-12">
          <p className="max-w-xl text-balance font-heading text-2xl font-bold tracking-tight">Every outcome is public. Check one.</p>
          <div className="flex flex-wrap gap-2">
            <Button nativeButton={false} render={<Link href="/explorer" />}>
              Resolution explorer
            </Button>
            <Button variant="outline" className="bg-background" nativeButton={false} render={<a href={APP_URL} />}>
              Launch app
            </Button>
          </div>
        </div>
      </section>
    </>
  );
}
