'use client';

// Trade panel (D.4.6, 2.7.3): buy and sell with WebAssembly quotes from the
// protocol's own maths, a slippage setting, every transaction state, and a
// re-quote when the market moved since the quote was shown.
import type { Address } from '@solana/kit';
import { findAssociatedTokenPda, getCreateAssociatedTokenIdempotentInstructionAsync, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';
import { markets as mkt, pdas } from '@trayse/clients';
import { useMemo, useState } from 'react';
import useSWR from 'swr';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { buyAccess, formatShares, formatUsdc, isPrivate, parseUsdc } from '@/lib/chain';
import { client } from '@/lib/client';
import { cn } from '@/lib/utils';
import { prices, quoteBuy, quoteSell } from '@/lib/wasm';

import { TxStatus, useTx } from './tx';
import { useWalletAddress } from './wallet';

type Props = {
  address: Address;
  market: mkt.Market;
  /** One label per outcome. */
  labels: string[];
  collateralMint: Address | null;
  position: mkt.Position | null;
  onTraded: () => void;
};

type QuoteView = { shares: bigint; amount: bigint; fee: bigint; net: bigint; priceAfter: number };

const snapshotOf = (m: mkt.Market) => `${m.q.join(',')}:${m.reserve}`;

function describeQuoteError(e: unknown) {
  const msg = String((e as Error)?.message ?? e);
  if (/band|bound/i.test(msg)) return 'This trade would push the price outside the allowed range (1%–99%).';
  if (/small|minimum/i.test(msg)) return 'Amount too small.';
  return msg;
}

export function TradePanel({ address, market, labels, collateralMint, position, onTraded }: Props) {
  const wallet = useWalletAddress();
  const [side, setSide] = useState<'buy' | 'sell'>('buy');
  const [outcome, setOutcome] = useState(0);
  const [input, setInput] = useState('10');
  const [slippage, setSlippage] = useState('1');
  // The market data the user last typed against; if the market moves after
  // that, the quote below re-computes and a notice says so.
  const [typedAt, setTypedAt] = useState<string | null>(null);
  const tx = useTx();
  const p = prices(market.q, market.b, market.outcomeCount);
  const held = position?.shares[outcome] ?? 0n;
  const amount = parseUsdc(input);
  const slip = Number(slippage);
  const slipValid = Number.isFinite(slip) && slip >= 0 && slip <= 50;
  const snapshot = snapshotOf(market);
  const overHolding = side === 'sell' && amount !== null && amount > held;
  // Private market: which approval record this wallet buys with, if any.
  const { data: access } = useSWR(wallet && isPrivate(market) ? ['buy-access', String(address), wallet] : null, () =>
    buyAccess(client.rpc, address, market, wallet!),
  );
  const buyBlocked = side === 'buy' && isPrivate(market) && !!wallet && access?.allowed !== true;

  const { data: quote, error } = useSWR(
    amount && amount > 0n && !overHolding ? ['quote', String(address), side, outcome, String(amount), snapshot] : null,
    async (): Promise<QuoteView> => {
      const q2 = [...market.q];
      if (side === 'buy') {
        const qv = await quoteBuy(market, outcome, amount!);
        q2[outcome] += qv.shares;
        return { shares: qv.shares, amount: amount!, fee: qv.fee, net: qv.amount, priceAfter: prices(q2, market.b, market.outcomeCount)[outcome] };
      }
      const qv = await quoteSell(market, outcome, amount!);
      q2[outcome] -= amount!;
      return { shares: amount!, amount: qv.amount, fee: qv.fee, net: qv.proceeds, priceAfter: prices(q2, market.b, market.outcomeCount)[outcome] };
    },
    { shouldRetryOnError: false },
  );
  const quoteError = overHolding ? `You hold ${formatShares(held)} shares.` : error ? describeQuoteError(error) : null;
  const shown = quoteError ? null : (quote ?? null);
  const stale = shown !== null && typedAt !== null && typedAt !== snapshot;
  const avg = shown && shown.shares > 0n ? Number(side === 'buy' ? shown.amount : shown.net) / Number(shown.shares) : 0;
  const typed = (fn: () => void) => {
    fn();
    setTypedAt(snapshot);
    tx.reset();
  };

  const minOut = useMemo(() => {
    if (!shown || !slipValid) return 0n;
    const keep = BigInt(Math.floor((100 - slip) * 100));
    return ((side === 'buy' ? shown.shares : shown.net) * keep) / 10_000n;
  }, [shown, slip, slipValid, side]);

  async function submit() {
    const quote = shown;
    if (!quote || !wallet || !collateralMint) return;
    const trader = client.identity;
    await tx.send(
      async () => {
        const [ata] = await findAssociatedTokenPda({ owner: wallet, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
        const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
        if (side === 'buy') {
          return [
            await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: trader, owner: wallet, mint: collateralMint }),
            await mkt.getBuyInstructionAsync({
              trader,
              market: address,
              collateralMint,
              traderTokenAccount: ata,
              eventAuthority,
              program: pdas.MARKETS_ID,
              outcome,
              amount: quote.amount,
              minShares: minOut > 0n ? minOut : 1n,
              marketAccess: access?.marketAccess,
              channelMember: access?.channelMember,
            }),
          ];
        }
        return [
          await mkt.getSellInstructionAsync({
            trader,
            market: address,
            collateralMint,
            traderTokenAccount: ata,
            eventAuthority,
            program: pdas.MARKETS_ID,
            outcome,
            shares: quote.shares,
            minProceeds: minOut,
          }),
        ];
      },
      () => {
        setTypedAt(null);
        onTraded();
      },
    );
  }

  return (
    <div className="space-y-4 rounded-[14px] border bg-card p-4">
      <div role="tablist" aria-label="Trade side" className="grid grid-cols-2 gap-1 rounded-lg bg-muted p-1">
        {(['buy', 'sell'] as const).map((s) => (
          <button
            key={s}
            role="tab"
            aria-selected={side === s}
            onClick={() => typed(() => setSide(s))}
            className={cn('rounded-md py-1.5 text-sm font-medium capitalize text-muted-foreground', side === s && 'bg-background text-foreground shadow-sm')}
          >
            {s}
          </button>
        ))}
      </div>

      <fieldset className={cn('grid gap-2', labels.length === 2 ? 'grid-cols-2' : 'grid-cols-1')}>
        <legend className="sr-only">Outcome</legend>
        {labels.map((label, i) => (
          <button
            key={label}
            type="button"
            aria-pressed={outcome === i}
            aria-label={`${label}, ${Math.round(p[i] * 100)} cents`}
            onClick={() => typed(() => setOutcome(i))}
            className={cn(
              'flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm font-medium transition-colors',
              outcome === i && labels.length === 2 && i === 0 && 'border-yes bg-yes-soft text-yes-text',
              outcome === i && labels.length === 2 && i === 1 && 'border-no bg-no-soft text-no-text',
              outcome === i && labels.length !== 2 && 'border-foreground/60 bg-muted',
            )}
          >
            <span>{label}</span>
            <span className="num">{Math.round(p[i] * 100)}¢</span>
          </button>
        ))}
      </fieldset>

      <div className="space-y-1.5">
        <Label htmlFor="trade-amount">{side === 'buy' ? 'Amount (USDC, fee included)' : 'Shares to sell'}</Label>
        <Input id="trade-amount" inputMode="decimal" className="num h-10" value={input} onChange={(e) => typed(() => setInput(e.target.value))} />
        {side === 'sell' && (
          <p className="text-xs text-muted-foreground">
            You hold <span className="num">{formatShares(held)}</span> {labels[outcome]} shares.{' '}
            {held > 0n && (
              <button type="button" className="text-brand-text hover:underline" onClick={() => typed(() => setInput(formatShares(held).replace(/,/g, '')))}>
                Sell all
              </button>
            )}
          </p>
        )}
      </div>

      <dl className="space-y-1.5 rounded-lg bg-muted p-3 text-sm" aria-live="polite">
        {quoteError ? (
          <p className="text-no-text">{quoteError}</p>
        ) : shown ? (
          <>
            <Row label={side === 'buy' ? 'Shares you get' : 'Shares you sell'} value={formatShares(shown.shares)} />
            <Row label="Average price" value={`${(avg * 100).toFixed(1)}¢`} />
            <Row label="Fee" value={`$${formatUsdc(shown.fee)}`} />
            <Row label="Price after" value={`${(shown.priceAfter * 100).toFixed(1)}%`} />
            <Row
              label={side === 'buy' ? 'Pays out if right' : 'You receive'}
              value={`$${formatUsdc(side === 'buy' ? shown.shares : shown.net)}`}
              strong
            />
          </>
        ) : (
          <p className="text-muted-foreground">Enter an amount to see a quote.</p>
        )}
      </dl>

      <div className="flex items-center gap-2 text-xs">
        <Label htmlFor="slippage" className="text-xs text-muted-foreground">
          Slippage limit
        </Label>
        <Input id="slippage" inputMode="decimal" className="num h-7 w-16 text-xs" value={slippage} onChange={(e) => setSlippage(e.target.value)} aria-invalid={!slipValid} />
        <span className="text-muted-foreground">%</span>
        {shown && slipValid && (
          <span className="ml-auto text-muted-foreground">
            Min {side === 'buy' ? 'shares' : 'USDC'} <span className="num">{formatShares(minOut)}</span>
          </span>
        )}
      </div>

      {stale && (
        <p role="status" className="rounded-md border border-warning/40 bg-warning-soft p-2 text-xs">
          The market moved since you entered this. The numbers above are updated; check them before you sign.
        </p>
      )}

      {buyBlocked && access && (
        <p role="status" className="rounded-md border p-2 text-xs text-muted-foreground">
          This market is private. Only wallets the creator approves can buy. Selling, redeeming and refunds stay open to anyone
          holding shares.
        </p>
      )}

      {!wallet ? (
        <p className="text-center text-sm text-muted-foreground">Connect a wallet to trade.</p>
      ) : (
        <Button className="h-10 w-full" disabled={!shown || !slipValid || tx.busy || !collateralMint || buyBlocked} onClick={() => void submit()}>
          {tx.busy ? 'Waiting for wallet…' : side === 'buy' ? `Buy ${labels[outcome]}` : `Sell ${labels[outcome]}`}
        </Button>
      )}
      <TxStatus state={tx.state} />
    </div>
  );
}

function Row({ label, value, strong }: { label: string; value: string; strong?: boolean }) {
  return (
    <div className="flex justify-between">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className={cn('num', strong && 'font-semibold')}>{value}</dd>
    </div>
  );
}
