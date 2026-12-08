'use client';

// Resolution explorer (5.2.2): every resolution record in the protocol,
// with filters by template, state and integrator. Records are never deleted.
import { resolution as res } from '@trayse/clients';
import Link from 'next/link';
import { useState } from 'react';
import useSWR from 'swr';

import { EmptyState } from '@/components/trayse/data';
import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { STATE_LABEL, expiryUtc } from '@/lib/chain';
import { client } from '@/lib/client';
import { fetchRecords, knownIntegrators, outcomeLabels, outcomeText, unpad } from '@/lib/protocol';

const short = (a: string) => `${a.slice(0, 4)}…${a.slice(-4)}`;

export default function RecordsPage() {
  const { data: records, error, isLoading } = useSWR('protocol-records', () => fetchRecords(client.rpc), { refreshInterval: 30_000 });
  const { data: names } = useSWR('known-integrators', knownIntegrators);
  const [template, setTemplate] = useState('');
  const [state, setState] = useState('');
  const [integrator, setIntegrator] = useState('');

  const rows = (records ?? []).map((r) => ({
    ...r,
    templateId: unpad(r.record.templateId),
    templateKey: `${unpad(r.record.templateId)}@${r.record.templateVersion}`,
    integratorName: names?.get(r.record.integrator) ?? short(r.record.integrator),
  }));
  const templates = [...new Set(rows.map((r) => r.templateKey))].sort();
  const integrators = [...new Set(rows.map((r) => r.integratorName))].sort();
  const shown = rows.filter(
    (r) =>
      (!template || r.templateKey === template) &&
      (!state || String(r.record.state) === state) &&
      (!integrator || r.integratorName === integrator),
  );

  return (
    <div className="space-y-6">
      <section className="space-y-3">
        <Link href="/protocol" className="text-sm text-muted-foreground hover:text-foreground">
          ← Protocol
        </Link>
        <h1 className="font-heading text-4xl font-extrabold tracking-tight">Resolution explorer</h1>
        <p className="max-w-2xl text-muted-foreground">
          Every market registered with the protocol, by any integrator, read from devnet. Private markets show their record without
          the question or parameters.
        </p>
      </section>

      <div className="flex flex-wrap gap-3 text-sm">
        <Filter label="Template" value={template} onChange={setTemplate} options={templates.map((t) => [t, t])} />
        <Filter
          label="State"
          value={state}
          onChange={setState}
          options={Object.entries(STATE_LABEL).map(([k, v]) => [k, v])}
        />
        <Filter label="Integrator" value={integrator} onChange={setIntegrator} options={integrators.map((i) => [i, i])} />
        {records && (
          <p className="self-end text-muted-foreground" aria-live="polite">
            {shown.length} of {records.length} records
          </p>
        )}
      </div>

      {error ? (
        <EmptyState title="Could not read the records">{String((error as Error).message ?? error)}</EmptyState>
      ) : isLoading ? (
        <Skeleton className="h-64 rounded-[14px]" />
      ) : shown.length === 0 ? (
        <EmptyState title="No records match">Change the filters to see more.</EmptyState>
      ) : (
        <div className="overflow-x-auto rounded-[14px] border">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Record</TableHead>
                <TableHead>Template</TableHead>
                <TableHead>Integrator</TableHead>
                <TableHead>State</TableHead>
                <TableHead>Outcome</TableHead>
                <TableHead>Registered</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {shown.map((r) => (
                <TableRow key={r.address}>
                  <TableCell>
                    <Link href={`/protocol/records/${r.address}`} className="font-mono text-xs text-brand-text hover:underline">
                      {short(r.address)}
                    </Link>
                    {r.record.restricted && (
                      <Badge variant="outline" className="ml-2">
                        Private
                      </Badge>
                    )}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{r.templateKey}</TableCell>
                  <TableCell className="text-xs">{r.integratorName}</TableCell>
                  <TableCell className="text-xs">{STATE_LABEL[r.record.state]}</TableCell>
                  <TableCell className="text-xs">
                    {r.record.state === res.ResolutionState.Registered ? '—' : outcomeText(r.record, outcomeLabels(r.templateId))}
                  </TableCell>
                  <TableCell className="whitespace-nowrap text-xs text-muted-foreground">{expiryUtc(r.record.registeredAt)}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}
    </div>
  );
}

function Filter({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  options: [string, string][];
}) {
  const id = `filter-${label.toLowerCase()}`;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-xs text-muted-foreground">
        {label}
      </label>
      <select id={id} value={value} onChange={(e) => onChange(e.target.value)} className="h-8 rounded-md border bg-background px-2 text-sm">
        <option value="">All</option>
        {options.map(([v, l]) => (
          <option key={v} value={v}>
            {l}
          </option>
        ))}
      </select>
    </div>
  );
}
