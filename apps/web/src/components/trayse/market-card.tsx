'use client';

import { markets as mkt } from '@trayse/clients';
import Link from 'next/link';

import { Badge } from '@/components/ui/badge';
import { PHASE_LABEL, formatUsdc, isPrivate, type MarketView } from '@/lib/chain';
import { prices } from '@/lib/wasm';

import { formatDuration, OutcomePrices, useSecondsUntil } from './data';
import { TierBadge } from './trust';

export function MarketCard({ view }: { view: MarketView }) {
  const m = view.market;
  const left = useSecondsUntil(m.tradingCutoff);
  const p = prices(m.q, m.b, m.outcomeCount);
  const open = m.phase === mkt.MarketPhase.Open && left !== null && left > 0;
  return (
    <Link
      href={`/markets/${view.address}`}
      className="group flex flex-col gap-4 rounded-[14px] border bg-card p-4 transition-colors hover:border-foreground/20 focus-visible:outline-2"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="flex items-center gap-1.5">
          {view.record && view.tier !== null && <TierBadge tier={view.tier} compact />}
          {isPrivate(m) && <Badge variant="outline">Private</Badge>}
        </span>
        <Badge variant={open ? 'secondary' : 'outline'}>
          {open ? `Closes in ${formatDuration(left!)}` : m.phase === mkt.MarketPhase.Open ? 'Trading closed' : PHASE_LABEL[m.phase]}
        </Badge>
      </div>
      <p className="font-heading text-lg font-semibold leading-snug group-hover:underline">{view.question}</p>
      <OutcomePrices prices={p} labels={view.labels} compact />
      <div className="flex justify-between text-xs text-muted-foreground">
        <span>
          Liquidity <span className="num text-foreground">${formatUsdc(m.funding, 0)}</span>
        </span>
        <span>
          Volume basis <span className="num text-foreground">${formatUsdc(m.totalCostBasis, 0)}</span>
        </span>
      </div>
    </Link>
  );
}
