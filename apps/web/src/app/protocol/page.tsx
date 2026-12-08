'use client';

// Protocol overview (5.1.1, 5.1.3 in short; 5.2 entry points): what the
// resolution protocol is, its lifecycle, and live counts read from devnet.
import { resolution as res } from '@trayse/clients';
import Link from 'next/link';
import useSWR from 'swr';

import { Button } from '@/components/ui/button';
import { client } from '@/lib/client';
import { fetchRecords, fetchTemplates } from '@/lib/protocol';

const STEPS = [
  {
    name: 'Registered',
    text: 'An application registers a market against a published template. The record stores the template hash and a commitment to the market’s parameters, so the rules cannot change afterwards.',
  },
  {
    name: 'Outcome posted',
    text: 'After the earliest resolution time, the outcome is posted: by anyone with a Pyth price proof (tier 0), or by the resolver with an evidence hash (tier 1).',
  },
  {
    name: 'Dispute window',
    text: 'Anyone can dispute with a bond during the template’s window. A dispute goes to a ruling that confirms, corrects or voids, with the reasons hashed on chain.',
  },
  {
    name: 'Final',
    text: 'When the window passes, anyone can finalise. Integrators read the final result from the record and settle their own markets; the protocol never holds market funds.',
  },
];

export default function ProtocolPage() {
  const { data: templates } = useSWR('protocol-templates', () => fetchTemplates(client.rpc));
  const { data: records } = useSWR('protocol-records', () => fetchRecords(client.rpc), { refreshInterval: 30_000 });
  const final = records?.filter((r) => r.record.state === res.ResolutionState.Final).length;

  return (
    <div className="space-y-10">
      <section className="space-y-3">
        <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">Trayse protocol</p>
        <h1 className="max-w-3xl font-heading text-4xl font-extrabold tracking-tight sm:text-5xl">
          Market resolution with rules you can check
        </h1>
        <p className="max-w-2xl text-muted-foreground">
          Every market registers against a published template whose hash is on chain. Outcomes are posted with evidence, can be
          disputed, and become final on a public record that any Solana program can read. The resolver is operated by Trayse today;
          tier 0 markets need no resolver at all.
        </p>
        <div className="flex flex-wrap gap-2 pt-2">
          <Button nativeButton={false} render={<Link href="/protocol/templates" />}>
            Template library
          </Button>
          <Button variant="outline" nativeButton={false} render={<Link href="/protocol/records" />}>
            Resolution explorer
          </Button>
          <Button variant="outline" nativeButton={false} render={<Link href="/" />}>
            Launch a market
          </Button>
        </div>
      </section>

      <section aria-label="Live counts on devnet" className="grid gap-3 sm:grid-cols-3">
        <Stat label="Templates registered" value={templates?.length} />
        <Stat label="Resolution records" value={records?.length} />
        <Stat label="Final outcomes" value={final} />
      </section>

      <section aria-labelledby="lifecycle" className="space-y-4">
        <h2 id="lifecycle" className="font-heading text-2xl font-bold">
          How resolution works
        </h2>
        <ol className="grid gap-3 md:grid-cols-4">
          {STEPS.map((s, i) => (
            <li key={s.name} className="space-y-2 rounded-[14px] border p-4">
              <p className="font-pixel text-xs text-brand-text">STEP {i + 1}</p>
              <p className="font-mono text-sm font-medium">{s.name}</p>
              <p className="text-sm text-muted-foreground">{s.text}</p>
            </li>
          ))}
        </ol>
      </section>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: number | undefined }) {
  return (
    <div className="rounded-[14px] border p-4">
      <p className="text-xs text-muted-foreground">{label}</p>
      <p className="num font-heading text-3xl font-bold">{value ?? '…'}</p>
      <p className="text-xs text-muted-foreground">Read from devnet just now</p>
    </div>
  );
}
