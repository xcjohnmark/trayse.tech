'use client';

// Template details (5.2.1): the registry entry, the specification in full,
// "Verify rules" against the on-chain hash, and the records that use it.
import Link from 'next/link';
import { useParams } from 'next/navigation';
import useSWR from 'swr';

import { AddressDisplay, EmptyState } from '@/components/trayse/data';
import { TierBadge, VerifyRules } from '@/components/trayse/trust';
import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { FEEDS, STATE_LABEL, expiryUtc } from '@/lib/chain';
import { client } from '@/lib/client';
import {
  REGISTRATION_MODE,
  RESOLVER_MODE,
  TEMPLATE_STATUS,
  fetchRecords,
  fetchTemplates,
  formatSeconds,
  hex,
  outcomeLabels,
  outcomeText,
  specPath,
} from '@/lib/protocol';

type Spec = Record<string, unknown> & { name?: string; question?: { pattern?: string }; resolution_criteria?: { rule?: string } };

const SECTIONS: [string, string][] = [
  ['outcomes', 'Outcomes'],
  ['resolution_criteria', 'Resolution criteria'],
  ['data_sources', 'Data sources'],
  ['collection_and_verification', 'Collection and verification'],
  ['timing', 'Timing'],
  ['edge_cases', 'Edge cases'],
  ['invalidation', 'Voiding'],
  ['disputes', 'Disputes'],
  ['resolver_behaviour', 'Resolver behaviour'],
];

export function TemplateView() {
  const { key } = useParams<{ key: string }>();
  const decoded = decodeURIComponent(key);
  const { data: templates, isLoading } = useSWR('protocol-templates', () => fetchTemplates(client.rpc));
  const t = templates?.find((x) => x.key === decoded);
  const { data: spec } = useSWR(t?.published ? ['spec', t.key] : null, async () => (await fetch(specPath(t!)).then((r) => r.json())) as Spec);
  const { data: records } = useSWR('protocol-records', () => fetchRecords(client.rpc), { refreshInterval: 30_000 });

  if (isLoading) return <Skeleton className="h-96 rounded-[14px]" />;
  if (!t) return <EmptyState title="Template not found">No template {decoded} is registered on this network.</EmptyState>;

  const using = records?.filter((r) => r.record.template === t.address) ?? [];
  const feeds = t.template.feedAllowlist.slice(0, t.template.feedCount).map((f) => {
    const id = hex(f);
    return FEEDS.find((x) => x.id === id)?.symbol ?? `0x${id.slice(0, 8)}…`;
  });

  return (
    <div className="space-y-8">
      <section className="space-y-3">
        <Link href="/protocol/templates" className="text-sm text-muted-foreground hover:text-foreground">
          ← Template library
        </Link>
        <div className="flex flex-wrap items-center gap-2">
          <TierBadge tier={t.template.tier} />
          <Badge variant="outline">{TEMPLATE_STATUS[t.template.status]}</Badge>
        </div>
        <h1 className="font-heading text-3xl font-bold tracking-tight">{spec?.name ?? t.key}</h1>
        <div className="flex flex-wrap items-center gap-3">
          <span className="font-mono text-sm text-muted-foreground">{t.key}</span>
          {t.published && <VerifyRules template={{ id: t.id, version: t.template.templateVersion, key: t.key }} templateAddress={t.address} />}
        </div>
      </section>

      <section aria-labelledby="registry" className="space-y-3 rounded-[14px] border p-4">
        <h2 id="registry" className="font-heading text-lg font-semibold">
          On chain
        </h2>
        <dl className="grid gap-3 text-sm sm:grid-cols-2">
          <Fact label="Resolution">{RESOLVER_MODE[t.template.resolverMode]}</Fact>
          <Fact label="Registration">{REGISTRATION_MODE[t.template.registrationMode]}</Fact>
          <Fact label="Category / market type">
            {t.category} / {t.marketType}
          </Fact>
          <Fact label="Outcomes">
            {t.template.minOutcomes === t.template.maxOutcomes ? t.template.minOutcomes : `${t.template.minOutcomes}–${t.template.maxOutcomes}`}
          </Fact>
          <Fact label="Dispute window">{formatSeconds(t.template.disputeWindow)} after the outcome is posted</Fact>
          <Fact label="Void reasons">{t.template.voidReasonCount}</Fact>
          {feeds.length > 0 && <Fact label="Allowed Pyth feeds">{feeds.join(', ')}</Fact>}
          <Fact label="Registered">{expiryUtc(t.template.registeredAt)}</Fact>
          <Fact label="Specification hash (SHA-256, RFC 8785)">
            <span className="break-all font-mono text-xs">{hex(t.template.specHash)}</span>
          </Fact>
          <Fact label="Specification URI">
            <span className="break-all font-mono text-xs">{t.specUri || '—'}</span>
          </Fact>
          <Fact label="Template account">
            <AddressDisplay value={t.address} />
          </Fact>
        </dl>
      </section>

      <section aria-labelledby="spec" className="space-y-3">
        <div className="flex items-center justify-between gap-2">
          <h2 id="spec" className="font-heading text-lg font-semibold">
            Specification
          </h2>
          {t.published && (
            <a className="text-sm text-brand-text underline-offset-4 hover:underline" href={specPath(t)} target="_blank" rel="noreferrer">
              Raw JSON
            </a>
          )}
        </div>
        {!t.published ? (
          <p className="text-sm text-muted-foreground">This site does not publish this template&apos;s specification; its hash is above.</p>
        ) : !spec ? (
          <Skeleton className="h-40 rounded-[10px]" />
        ) : (
          <div className="space-y-3">
            {spec.question?.pattern && (
              <div className="rounded-lg border bg-muted p-3">
                <p className="text-xs text-muted-foreground">Question pattern</p>
                <p className="font-medium">{spec.question.pattern}</p>
              </div>
            )}
            {spec.resolution_criteria?.rule && (
              <div className="rounded-lg border p-3">
                <p className="text-xs text-muted-foreground">Rule</p>
                <p className="text-sm">{spec.resolution_criteria.rule}</p>
              </div>
            )}
            {SECTIONS.filter(([k]) => spec[k] !== undefined).map(([k, label]) => (
              <details key={k} className="rounded-lg border p-3">
                <summary className="cursor-pointer text-sm font-medium">{label}</summary>
                <pre className="mt-2 overflow-x-auto whitespace-pre-wrap break-words font-mono text-xs text-muted-foreground">
                  {JSON.stringify(spec[k], null, 2)}
                </pre>
              </details>
            ))}
          </div>
        )}
      </section>

      <section aria-labelledby="using" className="space-y-3">
        <h2 id="using" className="font-heading text-lg font-semibold">
          Records using this template
        </h2>
        {records === undefined ? (
          <Skeleton className="h-20 rounded-[10px]" />
        ) : using.length === 0 ? (
          <p className="text-sm text-muted-foreground">No markets registered against this template yet.</p>
        ) : (
          <ul className="divide-y rounded-[14px] border text-sm">
            {using.map((r) => (
              <li key={r.address}>
                <Link href={`/protocol/records/${r.address}`} className="flex flex-wrap items-center justify-between gap-2 p-3 hover:bg-muted">
                  <span className="font-mono text-xs">{r.address}</span>
                  <span className="text-muted-foreground">
                    {STATE_LABEL[r.record.state]} · {outcomeText(r.record, outcomeLabels(t.id))}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="space-y-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}
