'use client';

// Data-display components (D.4.6): addresses and hashes, countdown, outcome
// prices, status banners, empty states.
import { Check, Copy, ExternalLink } from 'lucide-react';
import { type ReactNode, useState, useSyncExternalStore } from 'react';

import { explorerAddress } from '@/lib/config';
import { cn } from '@/lib/utils';

/** Shortened, copyable, linked to the explorer; full value in the title. */
export function AddressDisplay({ value, explorer = true, className }: { value: string; explorer?: boolean; className?: string }) {
  const [copied, setCopied] = useState(false);
  const short = value.length > 12 ? `${value.slice(0, 4)}…${value.slice(-4)}` : value;
  return (
    <span className={cn('inline-flex items-center gap-1 font-mono text-xs', className)} title={value}>
      <span>{short}</span>
      <button
        type="button"
        aria-label={copied ? 'Copied' : `Copy ${value}`}
        className="rounded-sm p-1 text-muted-foreground hover:text-foreground"
        onClick={() => {
          void navigator.clipboard.writeText(value).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1200);
          });
        }}
      >
        {copied ? <Check className="size-3" /> : <Copy className="size-3" />}
      </button>
      {explorer && (
        <a
          href={explorerAddress(value)}
          target="_blank"
          rel="noreferrer"
          aria-label="Open in Solana Explorer"
          className="rounded-sm p-1 text-muted-foreground hover:text-foreground"
        >
          <ExternalLink className="size-3" />
        </a>
      )}
    </span>
  );
}

// One shared one-second clock. The server render and hydration see null, so
// the HTML matches; the browser then fills in the time.
const clock = { now: 0, timer: undefined as ReturnType<typeof setInterval> | undefined, listeners: new Set<() => void>() };
const seconds = () => Math.floor(Date.now() / 1000);
function subscribeClock(listener: () => void) {
  clock.listeners.add(listener);
  if (!clock.timer) {
    clock.now = seconds();
    clock.timer = setInterval(() => {
      clock.now = seconds();
      clock.listeners.forEach((l) => l());
    }, 1000);
  }
  return () => {
    clock.listeners.delete(listener);
    if (clock.listeners.size === 0) {
      clearInterval(clock.timer);
      clock.timer = undefined;
      clock.now = 0;
    }
  };
}
function clockSnapshot() {
  if (!clock.now) clock.now = seconds();
  return clock.now;
}

/** Wall-clock unix seconds, ticking; null before the page is interactive. */
export function useNow(): number | null {
  return useSyncExternalStore(subscribeClock, clockSnapshot, () => null);
}

export function formatDuration(seconds: number) {
  if (seconds <= 0) return '0s';
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (d) return `${d}d ${h}h`;
  if (h) return `${h}h ${m}m`;
  if (m) return `${m}m ${s}s`;
  return `${s}s`;
}

/** Cut-off countdown with a pixel-progress bar (guidelines §6). */
export function Countdown({ until, from, label }: { until: bigint; from?: bigint; label: string }) {
  const now = useNow();
  const left = now === null ? null : Number(until) - now;
  const total = from ? Number(until - from) : 0;
  const done = left === null ? 0 : total > 0 ? Math.min(1, Math.max(0, 1 - left / total)) : left <= 0 ? 1 : 0;
  const cells = 20;
  return (
    <div className="space-y-1.5">
      <div className="flex items-baseline justify-between text-xs">
        <span className="text-muted-foreground">{label}</span>
        <span className="num text-sm">{left === null ? '—' : left > 0 ? formatDuration(left) : 'Passed'}</span>
      </div>
      {total > 0 && (
        <div className="flex gap-0.5" role="img" aria-label={`${Math.round(done * 100)}% of the time elapsed`}>
          {Array.from({ length: cells }, (_, i) => (
            <span
              key={i}
              className={cn('h-1.5 flex-1 rounded-[1px]', i < Math.round(done * cells) ? 'bg-foreground/70' : 'bg-muted-foreground/20')}
            />
          ))}
        </div>
      )}
    </div>
  );
}

/** Seconds until a unix time, or null before the clock is known. */
export function useSecondsUntil(until: bigint | undefined) {
  const now = useNow();
  return until === undefined || now === null ? null : Number(until) - now;
}

/** Probability as a percentage; colour is never the only signal (label + %). */
export function OutcomePrices({ prices, labels, compact = false }: { prices: number[]; labels: string[]; compact?: boolean }) {
  // Yes and No for two outcomes; the outcome palette otherwise (a draw is not a "no").
  const binary = prices.length === 2;
  const colours = binary ? ['bg-yes', 'bg-no'] : ['bg-outcome-1', 'bg-outcome-2', 'bg-outcome-3', 'bg-outcome-4', 'bg-outcome-5', 'bg-outcome-6', 'bg-outcome-7', 'bg-outcome-8'];
  const text = binary ? ['text-yes-text', 'text-no-text'] : [];
  return (
    <div className={cn('space-y-2', compact && 'space-y-1.5')}>
      {prices.map((p, i) => (
        <div key={i} className="space-y-1">
          <div className="flex items-baseline justify-between text-sm">
            <span className={cn('font-medium', text[i])}>{labels[i] ?? `Outcome ${i + 1}`}</span>
            <span className="num">{(p * 100).toFixed(1)}%</span>
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-muted" aria-hidden>
            <div className={cn('h-full rounded-full transition-[width] duration-300', colours[i])} style={{ width: `${p * 100}%` }} />
          </div>
        </div>
      ))}
    </div>
  );
}

export function StatusBanner({ tone, title, children }: { tone: 'info' | 'warning' | 'yes' | 'no' | 'muted'; title: string; children?: ReactNode }) {
  const tones = {
    info: 'border-info/30 bg-info-soft',
    warning: 'border-warning/40 bg-warning-soft',
    yes: 'border-yes/40 bg-yes-soft',
    no: 'border-no/40 bg-no-soft',
    muted: 'border-border bg-muted',
  };
  return (
    <div role="status" className={cn('rounded-lg border p-3 text-sm', tones[tone])}>
      <p className="font-medium">{title}</p>
      {children && <div className="mt-1 text-muted-foreground">{children}</div>}
    </div>
  );
}

export function EmptyState({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-3 rounded-lg border border-dashed px-6 py-12 text-center">
      <PixelGlyph />
      <p className="font-heading text-lg font-semibold">{title}</p>
      {children && <p className="max-w-sm text-sm text-muted-foreground">{children}</p>}
      {action}
    </div>
  );
}

/** A 12 × 12 pixel mark (the "Market" glyph idea), drawn with crisp edges. */
export function PixelGlyph({ className }: { className?: string }) {
  const rows = ['000000000000', '011111111110', '010000000010', '010011110010', '010010010010', '010011110010', '010000000010', '011111111110', '000001100000', '000001100000', '000111111000', '000000000000'];
  return (
    <svg viewBox="0 0 12 12" className={cn('size-9 text-brand-text', className)} shapeRendering="crispEdges" aria-hidden>
      {rows.flatMap((r, y) => [...r].map((c, x) => (c === '1' ? <rect key={`${x}-${y}`} x={x} y={y} width="1" height="1" fill="currentColor" /> : null)))}
    </svg>
  );
}
