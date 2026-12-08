'use client';

// Design-system gallery (D.4.7): every token and every component in its
// states, so a reviewer can check them on one page in light and dark.
import { useState } from 'react';

import { AddressDisplay, Countdown, EmptyState, OutcomePrices, PixelGlyph, StatusBanner, useNow } from '@/components/trayse/data';
import { TierBadge } from '@/components/trayse/trust';
import { TxStatus } from '@/components/trayse/tx';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Progress } from '@/components/ui/progress';
import { Separator } from '@/components/ui/separator';
import { Skeleton } from '@/components/ui/skeleton';

// Literal class names, so Tailwind generates them.
const COLOURS = [
  ['background', 'bg-background'],
  ['foreground', 'bg-foreground'],
  ['card', 'bg-card'],
  ['muted', 'bg-muted'],
  ['muted-foreground', 'bg-muted-foreground'],
  ['border', 'bg-border'],
  ['primary', 'bg-primary'],
  ['brand-text', 'bg-brand-text'],
  ['yes', 'bg-yes'],
  ['yes-soft', 'bg-yes-soft'],
  ['yes-text', 'bg-yes-text'],
  ['no', 'bg-no'],
  ['no-soft', 'bg-no-soft'],
  ['no-text', 'bg-no-text'],
  ['warning', 'bg-warning'],
  ['warning-soft', 'bg-warning-soft'],
  ['warning-text', 'bg-warning-text'],
  ['info', 'bg-info'],
  ['info-soft', 'bg-info-soft'],
  ['destructive', 'bg-destructive'],
  ['outcome-1', 'bg-outcome-1'],
  ['outcome-2', 'bg-outcome-2'],
  ['outcome-3', 'bg-outcome-3'],
  ['outcome-4', 'bg-outcome-4'],
  ['outcome-5', 'bg-outcome-5'],
  ['outcome-6', 'bg-outcome-6'],
  ['outcome-7', 'bg-outcome-7'],
  ['outcome-8', 'bg-outcome-8'],
  ['tier-0', 'bg-tier-0'],
  ['tier-1', 'bg-tier-1'],
  ['tier-2', 'bg-tier-2'],
  ['tier-3', 'bg-tier-3'],
] as const;
const TIERS = [0, 1, 2, 3];

export function DesignGallery() {
  const [dark, setDark] = useState(false);
  const clock = useNow();
  const now = BigInt(clock ?? 0);
  return (
    <div className={dark ? 'dark' : undefined}>
      <div className="space-y-10 rounded-[18px] bg-background p-6 text-foreground">
        <header className="flex items-center justify-between gap-4">
          <div>
            <h1 className="font-heading text-4xl font-extrabold tracking-tight">Design system</h1>
            <p className="text-muted-foreground">Tokens from packages/ui/tokens.css and the components built on them.</p>
          </div>
          <Button variant="outline" onClick={() => setDark((d) => !d)} aria-pressed={dark}>
            {dark ? 'Light' : 'Dark'} preview
          </Button>
        </header>

        <Section title="Colour">
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 lg:grid-cols-6">
            {COLOURS.map(([name, className]) => (
              <Swatch key={name} name={name} className={className} />
            ))}
          </div>
        </Section>

        <Section title="Type">
          <p className="font-heading text-5xl font-extrabold tracking-tight">Will BTC close above $100,000?</p>
          <p className="text-lg">Body text in Geist. Prices and amounts use the mono numerals below.</p>
          <p className="num text-2xl">$1,234.56 · 61.2¢ · 10,000.000000</p>
          <p className="font-pixel text-xl">TRAYSE PIXEL</p>
        </Section>

        <Section title="Buttons">
          <div className="flex flex-wrap gap-2">
            <Button>Primary</Button>
            <Button variant="secondary">Secondary</Button>
            <Button variant="outline">Outline</Button>
            <Button variant="ghost">Ghost</Button>
            <Button variant="destructive">Destructive</Button>
            <Button variant="link">Link</Button>
            <Button disabled>Disabled</Button>
          </div>
        </Section>

        <Section title="Badges and trust">
          <div className="flex flex-wrap gap-2">
            <Badge>Open</Badge>
            <Badge variant="secondary">Trading closed</Badge>
            <Badge variant="outline">Outline</Badge>
            <Badge variant="destructive">Voided</Badge>
            {TIERS.map((t) => (
              <TierBadge key={t} tier={t} />
            ))}
            <TierBadge tier={0} compact />
          </div>
        </Section>

        <Section title="Inputs">
          <div className="grid max-w-sm gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="g-amount">Amount (USDC)</Label>
              <Input id="g-amount" className="num" defaultValue="25.00" />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="g-bad">Invalid</Label>
              <Input id="g-bad" aria-invalid defaultValue="-1" />
            </div>
            <Input disabled placeholder="Disabled" />
          </div>
        </Section>

        <Section title="Market data">
          <div className="grid gap-6 md:grid-cols-2">
            <OutcomePrices prices={[0.62, 0.38]} labels={['Yes', 'No']} />
            <OutcomePrices prices={[0.5, 0.5]} labels={['Yes', 'No']} compact />
            {clock !== null && (
              <>
                <Countdown label="Trading closes in" until={now + 3_725n} from={now - 3_600n} />
                <Countdown label="Expired" until={now - 10n} from={now - 3_600n} />
              </>
            )}
            <AddressDisplay value="375QS4KYMQsHnmkxuBBgiLVcGtchJF5dpRivYxyrbkws" />
            <Progress value={62} aria-label="Example progress" />
          </div>
        </Section>

        <Section title="Status">
          <div className="grid gap-3 md:grid-cols-2">
            <StatusBanner tone="info" title="Waiting for the price">
              Anyone can post the Pyth price once the market expires.
            </StatusBanner>
            <StatusBanner tone="warning" title="Disputed">
              A named judge decides.
            </StatusBanner>
            <StatusBanner tone="yes" title="Final: Yes">
              Winning shares redeem for $1 each.
            </StatusBanner>
            <StatusBanner tone="no" title="Voided">
              Every position can claim a refund of its cost.
            </StatusBanner>
            <StatusBanner tone="muted" title="Trading closed" />
          </div>
        </Section>

        <Section title="Transaction states">
          <div className="grid gap-4 md:grid-cols-3">
            <TxStatus state={{ step: 'signing' }} />
            <TxStatus state={{ step: 'confirmed', signature: '5'.repeat(88) }} />
            <TxStatus state={{ step: 'failed', message: 'The price moved past your slippage limit. Nothing moved.', nothingMoved: true }} />
          </div>
        </Section>

        <Section title="Loading and empty">
          <div className="grid gap-4 md:grid-cols-2">
            <div className="space-y-2">
              <Skeleton className="h-6 w-2/3" />
              <Skeleton className="h-24 rounded-[14px]" />
            </div>
            <EmptyState title="No markets yet" action={<Button size="sm">Create one</Button>}>
              Markets appear here as soon as they open.
            </EmptyState>
          </div>
          <PixelGlyph className="size-8" />
        </Section>
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="space-y-4">
      <h2 className="font-heading text-xl font-bold">{title}</h2>
      <Separator />
      {children}
    </section>
  );
}

function Swatch({ name, className }: { name: string; className: string }) {
  return (
    <div className="space-y-1">
      <div className={`h-12 rounded-[10px] border ${className}`} />
      <p className="font-mono text-xs text-muted-foreground">{name}</p>
    </div>
  );
}
