import { pdas } from '@trayse/clients';
import type { Metadata } from 'next';

import { REPO_URL } from '@/components/site/site-footer';
import { PageIntro } from '@/components/site/page-intro';
import { AddressDisplay } from '@/components/trayse/data';
import { Badge } from '@/components/ui/badge';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';

// Architecture and security (5.1.4): components, keys and their limits, the
// on-chain and off-chain boundary, audit status and known limitations (§21.7).
export const metadata: Metadata = { title: 'Architecture and security' };

const COMPONENTS = [
  { name: 'Resolution program', where: 'On chain', role: 'Templates, records, outcomes, disputes, rulings. Holds dispute bonds only.' },
  { name: 'Markets program', where: 'On chain', role: 'The Trayse app’s markets: LMSR trading, vaults, settlement from the record.' },
  { name: 'Resolver', where: 'Off chain', role: 'Reads two sources, builds the evidence bundle, asks the signer to post.' },
  { name: 'Signer', where: 'Off chain', role: 'Signs post_outcome and nothing else.' },
  { name: 'Protocol API', where: 'Off chain', role: 'Template catalogue, registration approval, evidence. Cannot move funds.' },
];

const KEYS = [
  { key: 'Program upgrade', scope: 'Deploys new program code', limit: 'The most powerful key. Multisig before mainnet.' },
  { key: 'Governance', scope: 'Configuration, templates, resolver set', limit: 'Cannot post an outcome itself or move market funds' },
  { key: 'Arbiter', scope: 'Dispute rulings', limit: 'Rules only on a record under dispute; can open a review only inside the dispute window' },
  { key: 'Resolver', scope: 'post_outcome', limit: 'Never on a market its holder created; never before the earliest time' },
  { key: 'Registrar', scope: 'Approves registrations', limit: 'Cannot post, rule or move funds' },
  { key: 'App admin', scope: 'Markets program configuration and pause', limit: 'A pause never blocks selling, redeeming or refunds' },
];

const REVIEWS = [
  { label: 'Security checklist review', path: 'docs/security/checklist.md' },
  { label: 'Threats T1–T24 and their tests', path: 'docs/security/threats.md' },
  { label: 'Keys and authorities', path: 'docs/security/authorities.md' },
  { label: 'Incident runbooks', path: 'docs/security/runbooks.md' },
];

const LIMITS = [
  'Not audited.',
  'Devnet only. Every authority is a single key held by Trayse today.',
  'The resolver and the arbiter are run by Trayse. Tier 0 price markets need neither.',
  'The protocol API and the resolver run on the team’s machine; api.trayse.tech is not live yet.',
  'Private markets restrict who can buy. Their content is not encrypted yet.',
  'Devnet uses a 10-minute dispute window for testing; the templates specify 24 hours.',
];

export default function Security() {
  return (
    <div className="space-y-16">
      <PageIntro eyebrow="Protocol" title="Architecture and security">
        What runs where, what each key can do, and what is not finished.
      </PageIntro>

      <section aria-labelledby="programs" className="space-y-4">
        <h2 id="programs" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Programs on devnet
        </h2>
        <dl className="grid gap-3 sm:grid-cols-2">
          {[
            { name: 'Resolution program', id: pdas.RESOLUTION_ID },
            { name: 'Markets program', id: pdas.MARKETS_ID },
          ].map((p) => (
            <div key={p.name} className="space-y-1 rounded-[14px] border p-4">
              <dt className="text-sm font-medium">{p.name}</dt>
              <dd>
                <AddressDisplay value={p.id} />
              </dd>
            </div>
          ))}
        </dl>
      </section>

      <section aria-labelledby="components" className="space-y-4">
        <h2 id="components" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Components
        </h2>
        <ul className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
          {COMPONENTS.map((c) => (
            <li key={c.name} className="space-y-2 rounded-[14px] border p-5">
              <div className="flex items-center justify-between gap-2">
                <p className="font-medium">{c.name}</p>
                <Badge variant={c.where === 'On chain' ? 'secondary' : 'outline'}>{c.where}</Badge>
              </div>
              <p className="text-pretty text-sm text-muted-foreground">{c.role}</p>
            </li>
          ))}
        </ul>
        <p className="text-pretty text-sm text-muted-foreground">
          The boundary: everything that decides who gets paid is checked on chain. Off-chain services prepare data; none can move funds.
        </p>
      </section>

      <section aria-labelledby="keys" className="space-y-4">
        <h2 id="keys" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Keys and their limits
        </h2>
        <div className="rounded-[14px] border">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Key</TableHead>
                <TableHead>Can</TableHead>
                <TableHead>Limit</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {KEYS.map((k) => (
                <TableRow key={k.key}>
                  <TableCell className="font-medium whitespace-normal">{k.key}</TableCell>
                  <TableCell className="whitespace-normal">{k.scope}</TableCell>
                  <TableCell className="text-muted-foreground whitespace-normal">{k.limit}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </section>

      <section aria-labelledby="checks" className="grid gap-6 md:grid-cols-3">
        <h2 id="checks" className="sr-only">
          How it is checked
        </h2>
        {[
          { n: '17', label: 'Safety invariants, each a test' },
          { n: '337', label: 'Rust tests passing, 8 Dec 2026' },
          { n: '1,010,586', label: 'Commitment checks agreeing across Rust, WebAssembly and JavaScript' },
        ].map((s) => (
          <div key={s.label} className="space-y-1 rounded-[14px] border p-5">
            <p className="num font-heading text-3xl font-bold">{s.n}</p>
            <p className="text-pretty text-sm text-muted-foreground">{s.label}</p>
          </div>
        ))}
      </section>

      <nav aria-label="Security documents" className="flex flex-wrap gap-x-6 gap-y-2 text-sm">
        {REVIEWS.map((r) => (
          <a key={r.path} href={`${REPO_URL}/blob/main/${r.path}`} className="text-brand-text hover:underline">
            {r.label} →
          </a>
        ))}
      </nav>

      <section aria-labelledby="limits" className="grid gap-6 rounded-[18px] border bg-muted/40 p-6 md:grid-cols-[1fr_2fr] md:p-8">
        <h2 id="limits" className="text-balance font-heading text-2xl font-bold tracking-tight">
          Known limitations
        </h2>
        <ul className="space-y-3 text-sm">
          {LIMITS.map((l) => (
            <li key={l} className="flex gap-3">
              <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-foreground" aria-hidden />
              {l}
            </li>
          ))}
          <li>
            <a href={REPO_URL} className="text-brand-text hover:underline">
              Read the code →
            </a>
          </li>
        </ul>
      </section>
    </div>
  );
}
