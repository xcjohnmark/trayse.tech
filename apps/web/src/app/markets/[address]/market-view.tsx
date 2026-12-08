'use client';

// Market page (2.7.2, 2.7.5): question, outcomes and prices, rules with
// "Verify rules", liquidity, cut-off, creator, resolution status, the trade
// panel, and the holder's own position with redeem or refund.
import { type Address, address as toAddress, isAddress } from '@solana/kit';
import { findAssociatedTokenPda, getCreateAssociatedTokenIdempotentInstructionAsync, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';
import { markets as mkt, pdas, resolution as res } from '@trayse/clients';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useState } from 'react';
import useSWR from 'swr';

import { AddressDisplay, Countdown, EmptyState, OutcomePrices, StatusBanner, useNow } from '@/components/trayse/data';
import { TradePanel } from '@/components/trayse/trade-panel';
import { ResolutionTimeline, SettlementProof, TierBadge, VerifyRules } from '@/components/trayse/trust';
import { TxStatus, useTx } from '@/components/trayse/tx';
import { useWalletAddress } from '@/components/trayse/wallet';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import {
  APPROVALS_PER_TX,
  OUTCOME_LABELS,
  PHASE_LABEL,
  expiryUtc,
  fetchAppConfig,
  fetchApprovedTraders,
  fetchMarket,
  fetchPriceSettlement,
  formatShares,
  formatUsdc,
  hex,
  isPrivate,
  templateIdBytes,
  usd,
} from '@/lib/chain';
import { client } from '@/lib/client';
import { prices } from '@/lib/wasm';

export function MarketView() {
  // Read the address on the client: waiting on the server's params promise
  // left a directly opened market page on its skeleton.
  const { address } = useParams<{ address: string }>();
  if (!isAddress(address)) return <EmptyState title="Not a market address">Check the link and try again.</EmptyState>;
  return <MarketBody address={address} />;
}

function MarketBody({ address }: { address: Address }) {
  const wallet = useWalletAddress();
  const { data: view, isLoading, mutate } = useSWR(['market', address], () => fetchMarket(client.rpc, address), { refreshInterval: 10_000 });
  const { data: config } = useSWR('app-config', () => fetchAppConfig(client.rpc));
  const { data: position, mutate: mutatePosition } = useSWR(wallet ? ['position', address, wallet] : null, async () => {
    const p = await mkt.fetchMaybePosition(client.rpc, await pdas.position(address, wallet!));
    return p.exists ? p.data : null;
  });
  const { data: templateWindow } = useSWR(templateAddressKey(view), async () => {
    const t = await res.fetchMaybeTemplate(client.rpc, await templateAddressOf(view!));
    return t.exists ? t.data.disputeWindow : null;
  });
  const { data: templateAddress } = useSWR(view?.template ? ['template-address', view.template.key] : null, () =>
    pdas.template(templateIdBytes(view!.template!.id), view!.template!.version),
  );

  // The Pyth update the market resolved on, once an outcome has been posted.
  const posted = !!view?.record && view.record.postedAt > 0n && !view.record.postedVoid;
  const { data: proof } = useSWR(posted ? ['settlement', view!.market.resolution, view!.record!.postedAt] : null, () =>
    fetchPriceSettlement(client.rpc, view!.market.resolution),
  );

  // Chain data loads only in the browser, after the clock is known.
  const now = BigInt(useNow() ?? 0);

  if (isLoading) return <Skeleton className="h-96 rounded-[14px]" />;
  if (!view) return <EmptyState title="Market not found">No market exists at this address on this network.</EmptyState>;

  const m = view.market;
  const r = view.record;
  const p = prices(m.q, m.b, m.outcomeCount);
  const tradingOpen = m.phase === mkt.MarketPhase.Open && now < m.tradingCutoff;
  const settled = m.phase === mkt.MarketPhase.SettledResolved || m.phase === mkt.MarketPhase.SettledVoided;
  const refresh = () => {
    void mutate();
    void mutatePosition();
  };

  return (
    <div className="grid gap-8 lg:grid-cols-[1fr_360px]">
      <div className="space-y-6">
        <div className="space-y-3">
          <Link href="/" className="text-sm text-muted-foreground hover:text-foreground">
            ← Markets
          </Link>
          <div className="flex flex-wrap items-center gap-2">
            {r && <TierBadge tier={0} />}
            {isPrivate(m) && <span className="rounded-full border px-2 py-0.5 text-xs">Private</span>}
            <span className="rounded-full border px-2 py-0.5 text-xs">{PHASE_LABEL[m.phase]}</span>
            {view.template && <span className="font-mono text-xs text-muted-foreground">{view.template.key}</span>}
          </div>
          <h1 className="font-heading text-3xl font-bold tracking-tight">{view.question}</h1>
        </div>

        <MarketStatus view={view} now={now} />

        <section aria-labelledby="prices" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="prices" className="text-sm font-medium text-muted-foreground">
            {settled ? 'Last prices before settlement' : 'Current prices'}
          </h2>
          <OutcomePrices prices={p} labels={OUTCOME_LABELS} />
          <p className="text-xs text-muted-foreground">
            A price is the market&apos;s probability: a Yes share costs about {Math.round(p[0] * 100)}¢ and pays $1 if Yes wins.
            Price history arrives with the indexer (Phase 4).
          </p>
        </section>

        <section aria-labelledby="rules" className="space-y-4 rounded-[14px] border p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 id="rules" className="font-heading text-lg font-semibold">
              Rules
            </h2>
            {view.template && templateAddress && <VerifyRules template={view.template} templateAddress={templateAddress} />}
          </div>
          {view.template && r ? (
            <dl className="grid gap-3 text-sm sm:grid-cols-2">
              <Fact label="How it resolves">{view.template.rule}</Fact>
              <Fact label="Source">
                Pyth price feed {view.asset}/USD, the first update at or after expiry
                <span className="mt-1 flex items-center gap-1 text-xs text-muted-foreground">
                  Feed ID <AddressDisplay value={`0x${hex(r.price.feedId)}`} explorer={false} />
                </span>
              </Fact>
              <Fact label="Strike">{view.strike ? usd(view.strike) : '—'}</Fact>
              <Fact label="Exactly at the strike">{view.template.tie}</Fact>
              <Fact label="Expiry">{expiryUtc(r.earliestResolution)}</Fact>
              <Fact label="Trading closes">{expiryUtc(m.tradingCutoff)}</Fact>
              <Fact label="Dispute window">{formatWindow(r, templateWindow ?? null)}</Fact>
              <Fact label="Resolver">Anyone can submit the Pyth price; the program checks it (tier 0)</Fact>
              <Fact label="Fee">{(m.feeRateBps / 100).toFixed(2)}% per trade</Fact>
            </dl>
          ) : (
            <p className="text-sm text-muted-foreground">This market uses a template this app does not display yet.</p>
          )}
        </section>

        {posted && view.template && (
          <section aria-labelledby="proof" className="space-y-3 rounded-[14px] border p-4">
            <h2 id="proof" className="font-heading text-lg font-semibold">
              Settlement proof
            </h2>
            {proof ? (
              <SettlementProof proof={proof} template={view.template} />
            ) : proof === null ? (
              <p className="text-sm text-muted-foreground">The resolve transaction is no longer in this RPC&apos;s recent history. The outcome is still on the resolution record below.</p>
            ) : (
              <Skeleton className="h-24 rounded-[10px]" />
            )}
          </section>
        )}

        <section aria-labelledby="details" className="space-y-3 rounded-[14px] border p-4">
          <h2 id="details" className="font-heading text-lg font-semibold">
            Market details
          </h2>
          <dl className="grid gap-3 text-sm sm:grid-cols-2">
            <Fact label="Liquidity (creator funding)">
              <span className="num">${formatUsdc(m.funding)}</span>
            </Fact>
            {/* The program freezes the reserve at settlement to compute payouts. */}
            <Fact label={settled ? 'Reserve at settlement' : 'Reserve held for traders'}>
              <span className="num">${formatUsdc(m.reserve)}</span>
            </Fact>
            <Fact label="Creator">
              <AddressDisplay value={m.creator} />
            </Fact>
            <Fact label="Market account">
              <AddressDisplay value={address} />
            </Fact>
            <Fact label="Resolution record">
              <AddressDisplay value={m.resolution} />
            </Fact>
          </dl>
          {r && (
            <div className="space-y-2 pt-2">
              <h3 className="text-sm font-medium text-muted-foreground">Resolution</h3>
              <ResolutionTimeline record={r} />
            </div>
          )}
        </section>
      </div>

      <aside className="space-y-4 lg:sticky lg:top-24 lg:self-start">
        {tradingOpen && <Countdown label="Trading closes in" until={m.tradingCutoff} from={m.createdAt} />}
        {tradingOpen ? (
          <TradePanel key={wallet ?? 'none'} address={address} market={m} collateralMint={config?.collateralMint ?? null} position={position ?? null} onTraded={refresh} />
        ) : (
          <StatusBanner tone="muted" title={m.phase === mkt.MarketPhase.Open ? 'Trading has closed' : `Market ${PHASE_LABEL[m.phase].toLowerCase()}`}>
            {m.phase === mkt.MarketPhase.Open ? 'The outcome is decided from the Pyth price at expiry.' : null}
          </StatusBanner>
        )}
        {wallet && position && <PositionCard address={address} view={view} position={position} collateralMint={config?.collateralMint ?? null} onDone={refresh} />}
        {wallet === m.creator && <CreatorCard address={address} view={view} collateralMint={config?.collateralMint ?? null} onDone={refresh} />}
        {wallet === m.creator && isPrivate(m) && !settled && m.phase !== mkt.MarketPhase.Cancelled && <ApprovalsCard address={address} />}
      </aside>
    </div>
  );
}

type View = NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
const templateAddressKey = (view: View | null | undefined) => (view?.template ? ['template-window', view.template.key] : null);
const templateAddressOf = (view: View) => pdas.template(templateIdBytes(view.template!.id), view.template!.version);

function formatWindow(r: res.Resolution, templateWindow: bigint | null) {
  // Once posted, the record's own deadline minus its posting time is the
  // window in effect; before that, the template's.
  const s = r.disputeDeadline > 0n && r.postedAt > 0n ? Number(r.disputeDeadline - r.postedAt) : templateWindow === null ? null : Number(templateWindow);
  if (s === null) return 'Set by the template, from when the outcome is posted';
  const span = s >= 3600 ? `${Math.round(s / 3600)} h` : s >= 60 ? `${Math.round(s / 60)} min` : `${s} s`;
  return `${span} after the outcome is posted`;
}

function MarketStatus({ view, now }: { view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>; now: bigint }) {
  const r = view.record;
  const m = view.market;
  if (m.phase === mkt.MarketPhase.SettledVoided || r?.postedVoid) {
    return (
      <StatusBanner tone="warning" title="Voided">
        Every holder can claim a refund of their cost basis{m.refundFactorPpm < 1_000_000 ? `, scaled by ${(m.refundFactorPpm / 10_000).toFixed(2)}%` : ''}.
      </StatusBanner>
    );
  }
  if (!r) return null;
  if (r.state === res.ResolutionState.Final || m.phase === mkt.MarketPhase.SettledResolved) {
    const w = m.phase === mkt.MarketPhase.SettledResolved ? m.winningOutcome : r.postedOutcome;
    return (
      <StatusBanner tone={w === 0 ? 'yes' : 'no'} title={`Final: ${OUTCOME_LABELS[w]}`}>
        The outcome is final. {OUTCOME_LABELS[w]} shares redeem for $1 each.
      </StatusBanner>
    );
  }
  if (r.state === res.ResolutionState.Disputed) {
    return <StatusBanner tone="warning" title="Disputed">The posted outcome is under review. Redeeming waits for the ruling.</StatusBanner>;
  }
  if (r.state === res.ResolutionState.OutcomePosted) {
    return (
      <StatusBanner tone="info" title={`Posted, not final: ${OUTCOME_LABELS[r.postedOutcome]}`}>
        The outcome becomes final when the dispute window ends{r.disputeDeadline > now ? ` (${expiryUtc(r.disputeDeadline)})` : ''}. Anyone can then finalise it.
      </StatusBanner>
    );
  }
  if (now >= m.tradingCutoff && m.phase === mkt.MarketPhase.Open) {
    return <StatusBanner tone="muted" title="Waiting for the outcome">Trading has closed. Anyone can now submit the Pyth price to settle it.</StatusBanner>;
  }
  return null;
}

function PositionCard({
  address,
  view,
  position,
  collateralMint,
  onDone,
}: {
  address: Address;
  view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
  position: mkt.Position;
  collateralMint: Address | null;
  onDone: () => void;
}) {
  const tx = useTx();
  const m = view.market;
  const r = view.record;
  const final = r?.state === res.ResolutionState.Final;
  const voided = m.phase === mkt.MarketPhase.SettledVoided || (final && r?.postedVoid);
  const canRedeem = final && !voided && !position.claimed;
  const canRefund = voided && !position.claimed;

  async function claim(kind: 'redeem' | 'refund') {
    if (!collateralMint) return;
    const owner = client.identity;
    await tx.send(async () => {
      const [ata] = await findAssociatedTokenPda({ owner: owner.address, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      const common = {
        owner,
        market: address,
        resolution: m.resolution,
        collateralMint,
        ownerTokenAccount: ata,
        eventAuthority: await pdas.eventAuthority(pdas.MARKETS_ID),
        program: pdas.MARKETS_ID,
      };
      const ix = kind === 'redeem' ? await mkt.getRedeemInstructionAsync(common) : await mkt.getClaimRefundInstructionAsync(common);
      return [await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: owner, owner: owner.address, mint: collateralMint }), ix];
    }, onDone);
  }

  return (
    <section aria-labelledby="your-position" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="your-position" className="font-heading text-lg font-semibold">
        Your position
      </h2>
      <dl className="space-y-1 text-sm">
        {OUTCOME_LABELS.slice(0, m.outcomeCount).map((label, i) => (
          <div key={label} className="flex justify-between">
            <dt className="text-muted-foreground">{label} shares</dt>
            <dd className="num">{formatShares(position.shares[i])}</dd>
          </div>
        ))}
        <div className="flex justify-between">
          <dt className="text-muted-foreground">Cost basis</dt>
          <dd className="num">${formatUsdc(position.costBasis.slice(0, m.outcomeCount).reduce((a, b) => a + b, 0n))}</dd>
        </div>
      </dl>
      {position.claimed && <StatusBanner tone="muted" title="Claimed">This position has been paid out.</StatusBanner>}
      {canRedeem && (
        <Button className="w-full" disabled={tx.busy} onClick={() => void claim('redeem')}>
          {/* Winning shares pay 1 USDC each; the record's outcome is final. */}
          Redeem ${formatUsdc(position.shares[r!.outcome] ?? 0n)}
        </Button>
      )}
      {canRefund && (
        <Button className="w-full" disabled={tx.busy} onClick={() => void claim('refund')}>
          Claim refund
        </Button>
      )}
      {!final && !voided && r && r.state !== res.ResolutionState.Registered && (
        <p className="text-xs text-muted-foreground">Redeeming opens when the outcome is final.</p>
      )}
      <TxStatus state={tx.state} />
    </section>
  );
}

/**
 * The creator's leftover liquidity (Flow 11): once the outcome is final or
 * the market is voided, what is left of the funding after payouts goes back
 * to the creator. Settles the market first if no holder has redeemed yet.
 */
function CreatorCard({
  address,
  view,
  collateralMint,
  onDone,
}: {
  address: Address;
  view: NonNullable<Awaited<ReturnType<typeof fetchMarket>>>;
  collateralMint: Address | null;
  onDone: () => void;
}) {
  const tx = useTx();
  const m = view.market;
  const r = view.record;
  const settled = m.phase === mkt.MarketPhase.SettledResolved || m.phase === mkt.MarketPhase.SettledVoided;
  const settleable = !settled && r?.state === res.ResolutionState.Final;
  if (m.creatorWithdrawn) {
    return <StatusBanner tone="muted" title="Liquidity withdrawn">Your leftover funding has been returned.</StatusBanner>;
  }
  if (!settled && !settleable) return null;

  async function withdraw() {
    if (!collateralMint) return;
    const creator = client.identity;
    await tx.send(async () => {
      const [ata] = await findAssociatedTokenPda({ owner: creator.address, mint: collateralMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
      const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
      return [
        await getCreateAssociatedTokenIdempotentInstructionAsync({ payer: creator, owner: creator.address, mint: collateralMint }),
        ...(settleable
          ? [mkt.getSettleMarketInstruction({ market: address, resolution: m.resolution, eventAuthority, program: pdas.MARKETS_ID })]
          : []),
        await mkt.getWithdrawLiquidityInstructionAsync({
          creator,
          market: address,
          collateralMint,
          creatorTokenAccount: ata,
          eventAuthority,
          program: pdas.MARKETS_ID,
        }),
      ];
    }, onDone);
  }

  return (
    <section aria-labelledby="creator-liquidity" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="creator-liquidity" className="font-heading text-lg font-semibold">
        Your liquidity
      </h2>
      <p className="text-sm text-muted-foreground">
        {settled ? (
          <>
            Left after payouts: <span className="num text-foreground">${formatUsdc(m.creatorLeftover)}</span> of your{' '}
            <span className="num">${formatUsdc(m.funding)}</span> funding.
          </>
        ) : (
          'The outcome is final. Withdrawing settles the market and returns what is left of your funding.'
        )}
      </p>
      <Button className="w-full" variant="outline" disabled={tx.busy || !collateralMint} onClick={() => void withdraw()}>
        Withdraw liquidity
      </Button>
      <TxStatus state={tx.state} />
    </section>
  );
}

/**
 * Approved traders of a private market (Flow 5 in part; Phase 4.3): the
 * creator approves wallets by address, up to APPROVALS_PER_TX in one
 * transaction, and revokes them. Each approval is an on-chain record the
 * creator pays rent for. Revoking stops buying only; positions stay.
 */
function ApprovalsCard({ address }: { address: Address }) {
  const tx = useTx();
  const [text, setText] = useState('');
  const { data: approved, mutate } = useSWR(['approved-traders', address], () => fetchApprovedTraders(client.rpc, address), {
    refreshInterval: 15_000,
  });
  const entries = text.split(/[\s,]+/).filter(Boolean);
  const invalid = entries.filter((s) => !isAddress(s));
  const wallets = [...new Set(entries.filter((s) => isAddress(s)))];
  const tooMany = wallets.length > APPROVALS_PER_TX;
  const canApprove = wallets.length > 0 && invalid.length === 0 && !tooMany && !tx.busy;

  async function approve() {
    const creator = client.identity;
    await tx.send(
      async () => {
        const eventAuthority = await pdas.eventAuthority(pdas.MARKETS_ID);
        return Promise.all(
          wallets.map((w) =>
            mkt.getApproveTraderInstructionAsync({ creator, market: address, eventAuthority, program: pdas.MARKETS_ID, wallet: toAddress(w) }),
          ),
        );
      },
      () => {
        setText('');
        void mutate();
      },
    );
  }

  async function revoke(access: Address) {
    const creator = client.identity;
    await tx.send(
      async () => [
        mkt.getRevokeTraderInstruction({
          creator,
          market: address,
          access,
          eventAuthority: await pdas.eventAuthority(pdas.MARKETS_ID),
          program: pdas.MARKETS_ID,
        }),
      ],
      () => void mutate(),
    );
  }

  return (
    <section aria-labelledby="approved-traders" className="space-y-3 rounded-[14px] border p-4">
      <h2 id="approved-traders" className="font-heading text-lg font-semibold">
        Approved traders
      </h2>
      <p className="text-sm text-muted-foreground">
        Only wallets you approve can buy in this private market. Each approval is an account on Solana that you pay rent for (about
        0.0015 SOL). Revoking stops new buys; the wallet keeps its shares and can still sell or redeem.
      </p>
      <div className="space-y-1.5">
        <label htmlFor="approve-wallets" className="text-sm font-medium">
          Wallet addresses
        </label>
        <textarea
          id="approve-wallets"
          rows={3}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            tx.reset();
          }}
          placeholder="One address per line"
          aria-invalid={invalid.length > 0 || tooMany}
          className="w-full rounded-md border bg-background p-2 font-mono text-xs"
        />
        {invalid.length > 0 && <p className="text-xs text-no-text">Not a Solana address: {invalid[0]}</p>}
        {tooMany && <p className="text-xs text-no-text">Up to {APPROVALS_PER_TX} wallets per transaction.</p>}
      </div>
      <Button className="w-full" disabled={!canApprove} onClick={() => void approve()}>
        {wallets.length > 1 ? `Approve ${wallets.length} wallets` : 'Approve wallet'}
      </Button>
      <TxStatus state={tx.state} />
      {approved && approved.length > 0 ? (
        <ul className="space-y-1.5 text-sm" aria-label="Approved wallets">
          {approved.map((a) => (
            <li key={a.address} className="flex items-center justify-between gap-2">
              <AddressDisplay value={a.access.wallet} />
              <Button size="sm" variant="outline" disabled={tx.busy} onClick={() => void revoke(a.address)}>
                Revoke
              </Button>
            </li>
          ))}
        </ul>
      ) : approved ? (
        <p className="text-xs text-muted-foreground">No wallets approved yet.</p>
      ) : null}
    </section>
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
