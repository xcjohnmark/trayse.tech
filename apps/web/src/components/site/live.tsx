'use client';

// Live protocol data for the website: counts and a ticker of real
// resolution records, read from the chain in the browser.
import { resolution as res } from '@trayse/clients';
import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import useSWR from 'swr';

import { STATE_LABEL } from '@/lib/chain';
import { cn } from '@/lib/utils';
import { client } from '@/lib/client';
import { fetchRecords, fetchTemplates, outcomeLabels, outcomeText, unpad } from '@/lib/protocol';

export function useProtocolData() {
  const templates = useSWR('protocol-templates', () => fetchTemplates(client.rpc));
  const records = useSWR('protocol-records', () => fetchRecords(client.rpc), { refreshInterval: 30_000 });
  return { templates: templates.data, records: records.data };
}

export function ProtocolStats() {
  const { templates, records } = useProtocolData();
  const final = records?.filter((r) => r.record.state === res.ResolutionState.Final).length;
  const integrators = records ? new Set(records.map((r) => r.record.integrator)).size : undefined;
  const stats = [
    { label: 'Templates registered', value: templates?.length },
    { label: 'Resolution records', value: records?.length },
    { label: 'Final outcomes', value: final },
    { label: 'Integrators', value: integrators },
  ];
  return (
    <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-[14px] border bg-border md:grid-cols-4">
      {stats.map((s) => (
        <div key={s.label} className="space-y-1 bg-background p-5">
          <dt className="text-xs text-muted-foreground">{s.label}</dt>
          <dd className="num font-heading text-4xl font-bold tabular-nums">{s.value ?? '—'}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A strip of the latest records (brand "ticker": real data only; still when motion is reduced). */
export function RecordTicker() {
  const { records } = useProtocolData();
  const ref = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(true);
  // A looping animation stops while it is off-screen.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting));
    io.observe(el);
    return () => io.disconnect();
  }, [records]);
  const items = (records ?? []).slice(0, 12).map((r) => {
    const id = unpad(r.record.templateId);
    const state =
      r.record.state === res.ResolutionState.Final || r.record.state === res.ResolutionState.OutcomePosted
        ? `${STATE_LABEL[r.record.state]}: ${outcomeText(r.record, outcomeLabels(id))}`
        : STATE_LABEL[r.record.state];
    return { address: r.address, text: `${id}@${r.record.templateVersion}`, state };
  });
  if (items.length === 0) return <div className="h-11 border-y" aria-hidden />;
  const row = (hidden: boolean) =>
    items.map((it) => (
      <li key={`${hidden}-${it.address}`} aria-hidden={hidden || undefined} className="flex shrink-0 items-center gap-2 px-6">
        <Link href={`/explorer/${it.address}`} tabIndex={hidden ? -1 : undefined} className="font-mono text-xs hover:underline">
          {it.text}
        </Link>
        <span className="font-pixel text-[11px] uppercase tracking-wide text-brand-text">{it.state}</span>
      </li>
    ));
  return (
    <div ref={ref} className="overflow-hidden border-y bg-muted/40" aria-label="Latest resolution records">
      <ul
        className={cn(
          'flex w-max animate-[ticker_60s_linear_infinite] py-3 hover:[animation-play-state:paused] motion-reduce:animate-none',
          !visible && '[animation-play-state:paused]',
        )}
      >
        {row(false)}
        {row(true)}
      </ul>
    </div>
  );
}
