import type { Metadata } from 'next';
import Link from 'next/link';

import { PageIntro } from '@/components/site/page-intro';
import {
  Timeline,
  TimelineContent,
  TimelineHeader,
  TimelineIndicator,
  TimelineItem,
  TimelineSeparator,
  TimelineTitle,
} from '@/components/reui/timeline';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';

// How resolution works (5.1.3): the lifecycle, who can do what, disputes,
// and what is centralised today (P12).
export const metadata: Metadata = { title: 'How it works' };

const STEPS = [
  { title: 'Registered', text: 'A market registers against a template. Its parameters are committed by hash. From here, the rules cannot change.' },
  { title: 'Outcome posted', text: 'After the earliest resolution time: a Pyth price proof (tier 0), or the resolver with an evidence hash (tier 1).' },
  { title: 'Dispute window', text: 'Anyone can dispute with a bond. A ruling confirms, corrects or voids, with its reasons hashed on chain.' },
  { title: 'Final', text: 'Once the window passes, anyone can finalise. Integrators settle their own markets from the record.' },
];

const ROLES = [
  { action: 'Register a market', who: 'An approved integrator, with the registrar’s co-signature where the template asks for it' },
  { action: 'Post a tier 0 outcome', who: 'Anyone with the Pyth price update; the program checks it' },
  { action: 'Post a tier 1 outcome', who: 'The resolver key, and only after the earliest resolution time' },
  { action: 'Decide the outcome of their own market', who: 'Nobody. Tier 0 is computed by the program; the resolver key is refused on a market its holder created' },
  { action: 'Dispute an outcome', who: 'Anyone, with a bond, inside the dispute window' },
  { action: 'Rule on a dispute', who: 'The arbiter' },
  { action: 'Open a review without a bond', who: 'The arbiter, inside the dispute window, once per record' },
  { action: 'Finalise', who: 'Anyone, once the window has passed' },
  { action: 'Move market funds', who: 'Only the integrator’s own program. The protocol holds none' },
];

const CENTRAL = [
  'Trayse operates the resolver. Tier 0 markets need no resolver at all.',
  'Trayse holds the arbiter, governance and upgrade keys. On devnet these are single keys; a multisig is planned before mainnet.',
  'The registrar approves which markets may use a template.',
];

export default function HowItWorks() {
  return (
    <div className="space-y-16">
      <PageIntro eyebrow="Protocol" title="How resolution works">
        One public record per market, from registration to a final outcome.
      </PageIntro>

      <section aria-labelledby="lifecycle" className="grid gap-10 lg:grid-cols-[1fr_1fr]">
        <div className="space-y-3">
          <h2 id="lifecycle" className="text-balance font-heading text-2xl font-bold tracking-tight">
            Lifecycle
          </h2>
          <p className="text-muted-foreground">Each step is a state on the record. Every state change is a Solana transaction anyone can inspect.</p>
          <Button variant="outline" nativeButton={false} render={<Link href="/explorer" />}>
            See live records
          </Button>
          <p className="text-sm">
            <Link href="/explorer/G8XqBwRgFoJ5TYcTMNbyKyBszyDfG7T5gkstxj4d9gjp" className="text-brand-text hover:underline">
              Example: a disputed outcome, confirmed by the arbiter →
            </Link>
          </p>
        </div>
        <Timeline defaultValue={STEPS.length}>
          {STEPS.map((s, i) => (
            <TimelineItem key={s.title} step={i + 1}>
              <TimelineHeader>
                <TimelineSeparator />
                <TimelineTitle className="font-mono">{s.title}</TimelineTitle>
                <TimelineIndicator />
              </TimelineHeader>
              <TimelineContent>{s.text}</TimelineContent>
            </TimelineItem>
          ))}
        </Timeline>
      </section>

      <section aria-labelledby="roles" className="space-y-4">
        <h2 id="roles" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Who can do what
        </h2>
        <div className="rounded-[14px] border">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="w-[38%]">Action</TableHead>
                <TableHead>Who</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {ROLES.map((r) => (
                <TableRow key={r.action}>
                  <TableCell className="font-medium whitespace-normal">{r.action}</TableCell>
                  <TableCell className="text-muted-foreground whitespace-normal">{r.who}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
        <p className="text-pretty text-sm text-muted-foreground">Each rule is enforced by the Resolution program, not by an interface.</p>
      </section>

      <section aria-labelledby="central" className="grid gap-6 rounded-[18px] border bg-muted/40 p-6 md:grid-cols-[1fr_2fr] md:p-8">
        <h2 id="central" className="text-balance font-heading text-2xl font-bold tracking-tight">
          What is centralised today
        </h2>
        <ul className="space-y-3 text-sm">
          {CENTRAL.map((c) => (
            <li key={c} className="flex gap-3">
              <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-foreground" aria-hidden />
              {c}
            </li>
          ))}
          <li>
            <Link href="/security" className="text-brand-text hover:underline">
              Keys, their limits and known gaps →
            </Link>
          </li>
        </ul>
      </section>
    </div>
  );
}
