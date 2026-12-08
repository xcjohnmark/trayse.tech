'use client';

// Resolution record (5.2.2): one market's resolution in full: template,
// timing, outcome, evidence, disputes and rulings, and its transactions.
// A private (restricted) record shows no question or parameters (§10).
import { type Address, getAddressDecoder, isAddress } from '@solana/kit';
import { resolution as res } from '@trayse/clients';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import useSWR from 'swr';

import { AddressDisplay, EmptyState, StatusBanner } from '@/components/trayse/data';
import { ResolutionTimeline, SettlementProof, VerifyEvidence } from '@/components/trayse/trust';
import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { FEEDS, PRICE_TEMPLATES, STATE_LABEL, expiryUtc, fetchMarketContent, fetchPriceSettlement, formatUsdc, scaledDecimal, usd } from '@/lib/chain';
import { client } from '@/lib/client';
import { APP_URL, explorerTx } from '@/lib/config';
import {
  DISPUTE_STATE,
  RULING,
  fetchDisputes,
  fetchRecord,
  fetchSignatures,
  hex,
  isZero,
  knownIntegrators,
  outcomeLabels,
  outcomeText,
  unpad,
} from '@/lib/protocol';

export function RecordView() {
  const { address } = useParams<{ address: string }>();
  if (!isAddress(address)) return <EmptyState title="Not a record address">Check the link and try again.</EmptyState>;
  return <RecordBody address={address} />;
}

function RecordBody({ address }: { address: Address }) {
  const { data: r, isLoading } = useSWR(['record', address], () => fetchRecord(client.rpc, address), { refreshInterval: 15_000 });
  const { data: names } = useSWR('known-integrators', knownIntegrators);
  const { data: disputes } = useSWR(r && r.disputeCount > 0 ? ['disputes', address, r.disputeCount] : null, () => fetchDisputes(client.rpc, address));
  const { data: sigs } = useSWR(['signatures', address, r?.state], () => fetchSignatures(client.rpc, address));
  const templateId = r ? unpad(r.templateId) : '';
  const templateKey = r ? `${templateId}@${r.templateVersion}` : '';
  const priceTemplate = PRICE_TEMPLATES.find((t) => t.key === templateKey) ?? null;
  const posted = !!r && r.postedAt > 0n && !r.postedVoid;
  const { data: proof } = useSWR(priceTemplate && posted && !r.restricted ? ['settlement', address, r.postedAt] : null, () =>
    fetchPriceSettlement(client.rpc, address),
  );
  // A public market's published question (a private record publishes none).
  const marketRef = r ? getAddressDecoder().decode(r.marketRef) : null;
  const { data: content } = useSWR(marketRef && !r?.restricted && !priceTemplate ? ['content', marketRef] : null, () =>
    fetchMarketContent(marketRef as Address),
  );

  if (isLoading) return <Skeleton className="h-96 rounded-[14px]" />;
  if (!r) return <EmptyState title="Record not found">No resolution record exists at this address on this network.</EmptyState>;

  const labels = content && content.template === templateKey && content.outcomes.length === r.outcomeCount ? content.outcomes : outcomeLabels(templateId);
  const integratorName = names?.get(r.integrator);
  const isTraysePublic = integratorName === 'Trayse app' && !r.restricted;
  const feed = FEEDS.find((f) => f.id === hex(r.price.feedId));
  // Hashes an evidence file can be checked against: the resolver's bundle (a
  // price record's evidence is the Pyth message, checked by the settlement
  // proof instead) and each disputer's document.
  const evidenceHashes = [
    ...(!priceTemplate && !isZero(r.evidenceHash) ? [{ label: "the resolver's evidence", hash: r.evidenceHash }] : []),
    ...(disputes ?? []).map((d) => ({ label: `the dispute by ${d.dispute.disputer.slice(0, 4)}…${d.dispute.disputer.slice(-4)}`, hash: d.dispute.evidenceHash })),
  ];

  return (
    <div className="grid gap-8 lg:grid-cols-[1fr_340px]">
      <div className="space-y-6">
        <section className="space-y-3">
          <Link href="/explorer" className="text-sm text-muted-foreground hover:text-foreground">
            ← Resolution explorer
          </Link>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="outline">{STATE_LABEL[r.state]}</Badge>
            {r.restricted && <Badge variant="outline">Private</Badge>}
            <Link href={`/templates/${encodeURIComponent(templateKey)}`} className="font-mono text-xs text-brand-text hover:underline">
              {templateKey}
            </Link>
          </div>
          <h1 className="font-heading text-3xl font-bold tracking-tight">Resolution record</h1>
          <AddressDisplay value={address} />
        </section>

        <Outcome r={r} labels={labels} />

        <section aria-labelledby="market" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="market" className="font-heading text-lg font-semibold">
            Market
          </h2>
          {r.restricted ? (
            <p className="text-sm text-muted-foreground">
              Private market: the question and parameters are not published. They are committed to below; people approved for the market
              can check them against the commitment in the application.
            </p>
          ) : (
            content?.template === templateKey && <p className="text-pretty font-medium">{content.question}</p>
          )}
          {isTraysePublic && (
              <a href={`${APP_URL}/markets/${marketRef}`} className="text-sm text-brand-text hover:underline">
                Open this market in the Trayse app →
              </a>
          )}
          <dl className="grid gap-3 text-sm sm:grid-cols-2">
            <Fact label="Integrator">
              {integratorName ?? 'Integrator'} <AddressDisplay value={r.integrator} />
            </Fact>
            <Fact label="Market reference">
              <AddressDisplay value={getAddressDecoder().decode(r.marketRef)} explorer={false} />
            </Fact>
            <Fact label="Declared creator">
              <AddressDisplay value={r.declaredCreator} />
            </Fact>
            <Fact label="Outcomes">{labels && labels.length === r.outcomeCount ? labels.join(', ') : r.outcomeCount}</Fact>
            {!r.restricted && feed && (
              <Fact label="Price rule">
                {feed.asset}/USD vs {usd(scaledDecimal(r.price.strikePrice, r.price.strikeExpo))} (Pyth)
              </Fact>
            )}
            <Fact label="Trading cut-off">{expiryUtc(r.tradingCutoff)}</Fact>
            <Fact label="Earliest resolution">{expiryUtc(r.earliestResolution)}</Fact>
            <Fact label="Resolve deadline">{expiryUtc(r.resolveDeadline)}</Fact>
            <Fact label="Parameter commitment">
              <span className="break-all font-mono text-xs">{hex(r.parameterCommitment)}</span>
            </Fact>
          </dl>
        </section>

        <section aria-labelledby="evidence" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="evidence" className="font-heading text-lg font-semibold">
            Outcome and evidence
          </h2>
          {r.postedAt === 0n ? (
            <p className="text-sm text-muted-foreground">No outcome posted yet. It can be posted from {expiryUtc(r.earliestResolution)}.</p>
          ) : (
            <dl className="grid gap-3 text-sm sm:grid-cols-2">
              <Fact label="Posted">{r.postedVoid ? `Void (reason ${r.postedVoidReason})` : (labels?.[r.postedOutcome] ?? `Outcome ${r.postedOutcome + 1}`)}</Fact>
              <Fact label="Posted at">{expiryUtc(r.postedAt)}</Fact>
              <Fact label="Posted by">
                {/* `resolve_with_pyth` records no poster: anyone may submit the proof. */}
                {r.postedBy === '11111111111111111111111111111111' ? 'Anyone, with the Pyth proof' : <AddressDisplay value={r.postedBy} />}
              </Fact>
              <Fact label="Dispute deadline">{expiryUtc(r.disputeDeadline)}</Fact>
              <Fact label="Evidence hash">
                <span className="break-all font-mono text-xs">{isZero(r.evidenceHash) ? '— (the Pyth update itself is the evidence)' : hex(r.evidenceHash)}</span>
              </Fact>
              {r.finalAt > 0n && <Fact label="Final at">{expiryUtc(r.finalAt)}</Fact>}
              {r.ruling !== res.RulingKind.None && (
                <>
                  <Fact label="Ruling">{RULING[r.ruling]}</Fact>
                  <Fact label="Ruling reasons hash">
                    <span className="break-all font-mono text-xs">{hex(r.rulingReasonsHash)}</span>
                  </Fact>
                </>
              )}
            </dl>
          )}
          {priceTemplate && posted && !r.restricted && (
            proof ? (
              <SettlementProof proof={proof} template={priceTemplate} />
            ) : proof === null ? (
              <p className="text-xs text-muted-foreground">The resolve transaction is no longer in this RPC&apos;s recent history.</p>
            ) : (
              <Skeleton className="h-24 rounded-[10px]" />
            )
          )}
          {evidenceHashes.length > 0 && <VerifyEvidence hashes={evidenceHashes} />}
        </section>

        {r.disputeCount > 0 && (
          <section aria-labelledby="disputes" className="space-y-3 rounded-[14px] border p-4">
            <h2 id="disputes" className="font-heading text-lg font-semibold">
              Disputes
            </h2>
            {!disputes ? (
              <Skeleton className="h-16 rounded-[10px]" />
            ) : (
              <ul className="space-y-3 text-sm">
                {disputes.map((d) => (
                  <li key={d.address} className="space-y-1 rounded-lg border p-3">
                    <p className="font-medium">{DISPUTE_STATE[d.dispute.state]}</p>
                    <p className="text-xs text-muted-foreground">
                      Filed {expiryUtc(d.dispute.filedAt)} by <AddressDisplay value={d.dispute.disputer} />, bond ${formatUsdc(d.dispute.bondAmount)}
                    </p>
                    <p className="break-all font-mono text-xs text-muted-foreground">Evidence {hex(d.dispute.evidenceHash)}</p>
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}
      </div>

      <aside className="space-y-4 lg:sticky lg:top-24 lg:self-start">
        <section aria-labelledby="timeline" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="timeline" className="font-heading text-lg font-semibold">
            Timeline
          </h2>
          <ResolutionTimeline record={r} />
        </section>
        <section aria-labelledby="txs" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="txs" className="font-heading text-lg font-semibold">
            Transactions
          </h2>
          {!sigs ? (
            <Skeleton className="h-24 rounded-[10px]" />
          ) : sigs.length === 0 ? (
            <p className="text-sm text-muted-foreground">None in this RPC&apos;s recent history.</p>
          ) : (
            <ul className="space-y-1.5 text-xs">
              {sigs.map((s) => (
                <li key={s.signature} className="flex items-center justify-between gap-2">
                  <a href={explorerTx(s.signature)} target="_blank" rel="noreferrer" className="font-mono text-brand-text hover:underline">
                    {s.signature.slice(0, 8)}…{s.signature.slice(-6)}
                  </a>
                  <span className="text-muted-foreground">{s.err ? 'failed' : s.blockTime ? expiryUtc(s.blockTime) : ''}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </aside>
    </div>
  );
}

function Outcome({ r, labels }: { r: res.Resolution; labels: string[] | null }) {
  const text = outcomeText(r, labels);
  if (r.state === res.ResolutionState.Final) {
    return (
      <StatusBanner tone={r.void ? 'warning' : 'yes'} title={`Final: ${text}`}>
        The outcome is final. Integrators settle from this record.
      </StatusBanner>
    );
  }
  if (r.state === res.ResolutionState.Disputed) return <StatusBanner tone="warning" title="Disputed">The posted outcome is under review.</StatusBanner>;
  if (r.state === res.ResolutionState.OutcomePosted) {
    return (
      <StatusBanner tone="info" title={`Posted, not final: ${text}`}>
        Final after the dispute window ({expiryUtc(r.disputeDeadline)}). Anyone can then finalise it.
      </StatusBanner>
    );
  }
  if (r.state === res.ResolutionState.Cancelled) return <StatusBanner tone="muted" title="Cancelled">The market was cancelled before trading closed.</StatusBanner>;
  return null;
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="space-y-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}
