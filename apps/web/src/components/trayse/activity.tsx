'use client';

// Price history and activity for one market (4.6.2, first part), drawn from
// the Markets program's own events in the market's recent transactions.
// There is no indexer yet, so only the history the RPC still returns is shown.
import type { Address } from '@solana/kit';

import { AddressDisplay } from '@/components/trayse/data';
import { type ActivityItem, formatShares, formatUsdc } from '@/lib/chain';
import { explorerTx } from '@/lib/config';
import { prices } from '@/lib/wasm';

const BINARY = ['var(--yes)', 'var(--no)'];
const OUTCOMES = ['var(--outcome-1)', 'var(--outcome-2)', 'var(--outcome-3)', 'var(--outcome-4)', 'var(--outcome-5)', 'var(--outcome-6)', 'var(--outcome-7)', 'var(--outcome-8)'];

type Point = { at: number; p: number[] };

/** Prices after funding (equal), then after every trade. */
export function pricePoints(items: ActivityItem[], b: bigint, n: number): Point[] {
  const points: Point[] = [];
  for (const it of items) {
    if (it.kind === 'funded') points.push({ at: Number(it.at), p: Array.from({ length: n }, () => 1 / n) });
    else if (it.q) points.push({ at: Number(it.at), p: prices(it.q, b, n) });
  }
  return points;
}

export function PriceChart({ points, current, end, labels }: { points: Point[]; current: number[]; end: number; labels: string[] }) {
  const W = 640;
  const H = 180;
  const pad = { l: 36, r: 8, t: 8, b: 22 };
  if (points.length === 0) return <p className="text-sm text-muted-foreground">No trades in this market&apos;s recent history.</p>;
  // Extend the last price to now (or to settlement), so the line reaches the right edge.
  const series = [...points, { at: Math.max(end, points[points.length - 1].at), p: current }];
  const t0 = series[0].at;
  const t1 = Math.max(series[series.length - 1].at, t0 + 1);
  const x = (t: number) => pad.l + ((t - t0) / (t1 - t0)) * (W - pad.l - pad.r);
  const n = current.length;
  const LINE = n === 2 ? BINARY : OUTCOMES;
  // Fit the vertical scale to the prices shown (in 10-point steps), so small moves stay visible.
  const all = series.flatMap((pt) => pt.p);
  const lo = Math.max(0, Math.floor((Math.min(...all) - 0.02) * 10) / 10);
  const hi = Math.min(1, Math.ceil((Math.max(...all) + 0.02) * 10) / 10);
  const y = (p: number) => pad.t + (1 - (p - lo) / (hi - lo)) * (H - pad.t - pad.b);
  // Step lines: a price holds until the next trade.
  const path = (o: number) =>
    series.map((pt, i) => (i === 0 ? `M${x(pt.at)},${y(pt.p[o])}` : `H${x(pt.at)}V${y(pt.p[o])}`)).join('');
  const first = series[0].p[0];
  const last = current[0];
  const summary = `${labels[0] ?? 'Outcome 1'} price from ${Math.round(first * 100)}% to ${Math.round(last * 100)}% over ${points.length} price changes.`;
  return (
    <figure className="space-y-2">
      <svg viewBox={`0 0 ${W} ${H}`} className="h-auto w-full" role="img" aria-label={summary}>
        {[lo, (lo + hi) / 2, hi].map((g, gi) => (
          <g key={g}>
            <line x1={pad.l} x2={W - pad.r} y1={y(g)} y2={y(g)} stroke="var(--border)" strokeDasharray={gi === 1 ? '3 3' : undefined} />
            <text x={pad.l - 6} y={y(g) + 4} textAnchor="end" fontSize="11" fill="var(--muted-foreground)">
              {Math.round(g * 100)}%
            </text>
          </g>
        ))}
        {Array.from({ length: n }, (_, o) => n - 1 - o).map((o) => (
          <path key={o} d={path(o)} fill="none" stroke={LINE[o]} strokeWidth={o === 0 ? 2 : 1.5} strokeOpacity={o === 0 ? 1 : 0.6} />
        ))}
        <text x={pad.l} y={H - 6} fontSize="11" fill="var(--muted-foreground)">
          {shortTime(t0)}
        </text>
        <text x={W - pad.r} y={H - 6} textAnchor="end" fontSize="11" fill="var(--muted-foreground)">
          {shortTime(t1)}
        </text>
      </svg>
      <figcaption className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {current.map((p, o) => (
          <span key={o} className="inline-flex items-center gap-1.5">
            <span className="inline-block h-0.5 w-3 rounded" style={{ background: LINE[o] }} aria-hidden />
            {labels[o] ?? `Outcome ${o + 1}`} {(p * 100).toFixed(1)}%
          </span>
        ))}
      </figcaption>
    </figure>
  );
}

function shortTime(unix: number) {
  return new Date(unix * 1000).toISOString().slice(5, 16).replace('T', ' ') + ' UTC';
}

function describe(it: ActivityItem, labels: string[]) {
  const outcome = it.outcome === null ? '' : (labels[it.outcome] ?? `outcome ${it.outcome + 1}`);
  const usd = it.amount === null ? '' : `$${formatUsdc(it.amount)}`;
  switch (it.kind) {
    case 'funded':
      return `Funded with ${usd}`;
    case 'buy':
      return `Bought ${formatShares(it.shares ?? 0n)} ${outcome} for ${usd}`;
    case 'sell':
      return `Sold ${formatShares(it.shares ?? 0n)} ${outcome} for ${usd}`;
    case 'redeem':
      return `Redeemed ${formatShares(it.shares ?? 0n)} winning shares for ${usd}`;
    case 'refund':
      return `Claimed a refund of ${usd}`;
    case 'settled':
      return it.outcome === null ? 'Settled as void' : `Settled: ${outcome} won`;
    case 'withdraw':
      return `Creator withdrew ${usd}`;
    case 'cancelled':
      return `Cancelled; ${usd} returned to the creator`;
  }
}

export function ActivityFeed({ items, labels, you }: { items: ActivityItem[]; labels: string[]; you: Address | null }) {
  if (items.length === 0) return <p className="text-sm text-muted-foreground">No activity yet.</p>;
  return (
    <ol className="divide-y text-sm">
      {[...items].reverse().map((it, i) => (
        <li key={`${it.signature}-${i}`} className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 py-2">
          <span className="min-w-0">
            <span className={it.kind === 'buy' || it.kind === 'sell' ? 'font-medium' : undefined}>{describe(it, labels)}</span>
            {it.who && (
              <span className="ml-2 text-muted-foreground">
                {it.who === you ? 'you' : <AddressDisplay value={it.who} />}
              </span>
            )}
          </span>
          <a href={explorerTx(it.signature)} target="_blank" rel="noreferrer" className="num text-xs text-muted-foreground hover:text-foreground">
            {shortTime(Number(it.at))}
          </a>
        </li>
      ))}
    </ol>
  );
}
