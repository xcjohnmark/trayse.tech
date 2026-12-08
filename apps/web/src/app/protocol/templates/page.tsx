'use client';

// Template library (5.2.1): every template registered in the Resolution
// program, grouped by category, with its mode, tier and status.
import Link from 'next/link';
import { useState } from 'react';
import useSWR from 'swr';

import { EmptyState } from '@/components/trayse/data';
import { TierBadge } from '@/components/trayse/trust';
import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { client } from '@/lib/client';
import { REGISTRATION_MODE, RESOLVER_MODE, TEMPLATE_STATUS, fetchRecords, fetchTemplates, formatSeconds } from '@/lib/protocol';
import { cn } from '@/lib/utils';

export default function TemplatesPage() {
  const { data: templates, error, isLoading } = useSWR('protocol-templates', () => fetchTemplates(client.rpc));
  const { data: records } = useSWR('protocol-records', () => fetchRecords(client.rpc), { refreshInterval: 30_000 });
  const [category, setCategory] = useState<string | null>(null);
  const categories = [...new Set(templates?.map((t) => t.category) ?? [])].sort();
  const shown = templates?.filter((t) => category === null || t.category === category);
  const uses = (address: string) => records?.filter((r) => r.record.template === address).length;

  return (
    <div className="space-y-8">
      <section className="space-y-3">
        <Link href="/protocol" className="text-sm text-muted-foreground hover:text-foreground">
          ← Protocol
        </Link>
        <h1 className="font-heading text-4xl font-extrabold tracking-tight">Template library</h1>
        <p className="max-w-2xl text-muted-foreground">
          A template is the complete rule for one kind of market: sources, timing, edge cases, voiding and disputes. Each version is
          registered on chain with the hash of its specification, so a market&apos;s rules can be checked against it.
        </p>
      </section>

      {categories.length > 1 && (
        <div className="flex flex-wrap gap-1" role="group" aria-label="Filter by category">
          {[null, ...categories].map((c) => (
            <button
              key={c ?? 'all'}
              type="button"
              aria-pressed={category === c}
              onClick={() => setCategory(c)}
              className={cn('rounded-md border px-3 py-1 text-sm', category === c && 'border-brand-text bg-accent font-medium')}
            >
              {c ?? 'All'}
            </button>
          ))}
        </div>
      )}

      {error ? (
        <EmptyState title="Could not read the templates">{String((error as Error).message ?? error)}</EmptyState>
      ) : isLoading ? (
        <div className="grid gap-4 sm:grid-cols-2">
          {Array.from({ length: 4 }, (_, i) => (
            <Skeleton key={i} className="h-44 rounded-[14px]" />
          ))}
        </div>
      ) : !shown?.length ? (
        <EmptyState title="No templates registered">Templates appear here once registered on chain.</EmptyState>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2">
          {shown.map((t) => (
            <Link
              key={t.address}
              href={`/protocol/templates/${encodeURIComponent(t.key)}`}
              className="group space-y-3 rounded-[14px] border bg-card p-4 transition-colors hover:border-foreground/20"
            >
              <div className="flex flex-wrap items-center gap-2">
                <TierBadge tier={t.template.tier} compact />
                <Badge variant="outline">{TEMPLATE_STATUS[t.template.status]}</Badge>
              </div>
              <p className="font-mono text-sm font-medium group-hover:underline">{t.key}</p>
              <dl className="grid grid-cols-2 gap-2 text-xs">
                <Fact label="Category">{t.category}</Fact>
                <Fact label="Market type">{t.marketType}</Fact>
                <Fact label="Resolution">{RESOLVER_MODE[t.template.resolverMode]}</Fact>
                <Fact label="Registration">{REGISTRATION_MODE[t.template.registrationMode]}</Fact>
                <Fact label="Dispute window">{formatSeconds(t.template.disputeWindow)}</Fact>
                <Fact label="Markets using it">{uses(t.address) ?? '…'}</Fact>
              </dl>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}
