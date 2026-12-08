import { pdas } from '@trayse/clients';
import type { Metadata } from 'next';
import Link from 'next/link';

import { CodeBlock } from '@/components/site/code-block';
import { PageIntro } from '@/components/site/page-intro';
import { REPO_URL } from '@/components/site/site-footer';
import { AddressDisplay } from '@/components/trayse/data';
import { Badge } from '@/components/ui/badge';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';

// Developer documentation (5.3): quick start, concepts, API, SDK, programs,
// examples and changelog, on one page. Names are [Proposed] in the specification.
export const metadata: Metadata = { title: 'Developers' };

const SECTIONS = [
  { id: 'quick-start', label: 'Quick start' },
  { id: 'concepts', label: 'Concepts' },
  { id: 'api', label: 'Protocol API' },
  { id: 'sdk', label: 'SDK' },
  { id: 'programs', label: 'Programs' },
  { id: 'examples', label: 'Examples' },
  { id: 'changelog', label: 'Changelog' },
];

const STEP_APPROVE = `import { ProtocolApi } from '@trayse/sdk';

const api = new ProtocolApi(API_BASE, API_KEY);

// The API checks the parameters against the template and co-signs as registrar.
const quote = await api.approve({
  integrator,                     // your integrator account
  market_ref: market,             // your market's address
  template_id: 'football.match_result.ft',
  template_version: 1,
  parameters,                     // e.g. { fixture_id, home_team, away_team, ... }
  declared_creator: creator,
});`;

const STEP_REGISTER = `import { registerResolutionFromApproval } from '@trayse/sdk';

// One instruction, sent with your own market's creation.
const ix = await registerResolutionFromApproval(quote, { authority, payer, registrar });`;

const STEP_SETTLE = `use trayse_resolution_reader::{read_final, FinalResult};

// Checks owner, address, account type and state Final before you pay out.
match read_final(&ctx.accounts.resolution, &integrator, &market.key().to_bytes())? {
    FinalResult::Outcome(i) => market.winning_outcome = i,
    FinalResult::Void { .. } => market.void = true,
}`;

const STEP_VERIFY = `import { verifyParameters, verifyTemplateSpec } from '@trayse/sdk';

(await verifyTemplateSpec(specJson, template)).ok;        // the rules are the registered ones
(await verifyParameters(parametersJson, salt, record)).ok; // the market's parameters did not change`;

const CONCEPTS = [
  { term: 'Template', def: 'The resolution procedure for one market type: question pattern, sources, timing, edge cases, void reasons. Hashed on chain.' },
  { term: 'Resolution record', def: 'One per market. Holds the template, the parameter commitment, the times, the outcome and its evidence hash.' },
  { term: 'Integrator', def: 'An application registered with the protocol. Only it can register records for its markets.' },
  { term: 'Tier', def: 'How an outcome is decided: 0 a checked Pyth price, 1 the resolver from official sources, 2 and 3 reviewed (planned).' },
  { term: 'Commitment', def: 'SHA-256 over canonical JSON and a salt. Fixes the parameters without publishing them, for private markets.' },
  { term: 'Final', def: 'The record state integrators settle from. Reached after the dispute window, or after a ruling.' },
];

const ENDPOINTS = [
  ['GET', '/templates', 'List templates'],
  ['GET', '/templates/{id}/{version}', 'One template and its specification'],
  ['GET', '/templates/{id}/{version}/options', 'Valid parameter options, e.g. fixtures'],
  ['POST', '/registrations/approve', 'Check parameters and co-sign a registration'],
  ['POST', '/registrations/{address}/disclose', 'Disclose a private market’s parameters'],
  ['GET', '/resolutions', 'List resolution records'],
  ['GET', '/resolutions/{address}', 'One record'],
  ['GET', '/resolutions/{address}/evidence', 'The evidence bundle behind an outcome'],
  ['POST', '/resolutions/{address}/dispute-evidence', 'Store evidence for a dispute'],
];

const SDK = [
  ['ProtocolApi', 'Typed client for every endpoint above'],
  ['resolutionAddress, templateAddress, …', 'Program-derived addresses'],
  ['registerResolution, fileDispute, finalize', 'Instruction builders'],
  ['fetchResolution, finalResult, decodeEvent', 'Read records and events'],
  ['verifyTemplateSpec, verifyParameters, verifyEvidence', 'Recompute hashes with the programs’ own code (WebAssembly)'],
  ['watchResolution', 'Subscribe to a record’s changes'],
];

const RESOLUTION_IX = 'register_resolution post_outcome resolve_with_pyth dispute rule_dispute finalize expire cancel_resolution open_review settle_bond register_template set_template_status register_integrator add_resolver remove_resolver set_config initialize';

const CHANGELOG = [
  { date: '8 Dec 2026', text: 'This website. Private markets: creator approvals checked on every buy.' },
  { date: '8 Dec 2026', text: 'Football resolver, protocol API, SDK and the example integrator on devnet.' },
  { date: '8 Dec 2026', text: 'Both programs deployed to devnet; price markets settle end to end; disputes run on devnet.' },
  { date: '7 Dec 2026', text: 'Trustless settlement from Pyth prices; generated clients.' },
];

export default function Developers() {
  return (
    <div className="space-y-12">
      <PageIntro eyebrow="Developers" title="Build on Trayse">
        Register your markets against published templates, settle from the public record, keep your own funds.
      </PageIntro>

      <div className="grid gap-12 lg:grid-cols-[180px_1fr]">
        <nav aria-label="On this page" className="hidden lg:block">
          <ul className="sticky top-24 space-y-1 border-l text-sm">
            {SECTIONS.map((s) => (
              <li key={s.id}>
                <a href={`#${s.id}`} className="-ml-px block border-l border-transparent py-1 pl-4 text-muted-foreground hover:border-foreground hover:text-foreground">
                  {s.label}
                </a>
              </li>
            ))}
          </ul>
        </nav>

        <div className="min-w-0 space-y-16">
          <Section id="quick-start" title="Quick start">
            <p className="text-pretty text-sm text-muted-foreground">
              The SDK is in the repository (<code className="font-mono text-xs">packages/sdk</code>); it is not on npm yet.
            </p>
            <ol className="space-y-6">
              {[
                { t: 'Get an approval', c: STEP_APPROVE, l: 'TypeScript' },
                { t: 'Register the record', c: STEP_REGISTER, l: 'TypeScript' },
                { t: 'Settle from the record, in your program', c: STEP_SETTLE, l: 'Rust · trayse-resolution-reader' },
                { t: 'Let anyone verify', c: STEP_VERIFY, l: 'TypeScript' },
              ].map((s, i) => (
                <li key={s.t} className="space-y-2">
                  <p className="font-medium">
                    <span className="mr-2 font-pixel text-xs text-brand-text">{String(i + 1).padStart(2, '0')}</span>
                    {s.t}
                  </p>
                  <CodeBlock code={s.c} label={s.l} />
                </li>
              ))}
            </ol>
          </Section>

          <Section id="concepts" title="Concepts">
            <dl className="grid gap-3 sm:grid-cols-2">
              {CONCEPTS.map((c) => (
                <div key={c.term} className="space-y-1 rounded-[14px] border p-4">
                  <dt className="font-medium">{c.term}</dt>
                  <dd className="text-sm text-muted-foreground">{c.def}</dd>
                </div>
              ))}
            </dl>
          </Section>

          <Section id="api" title="Protocol API">
            <p className="text-pretty text-sm text-muted-foreground">
              Base path <code className="font-mono text-xs">/protocol/v1</code>. Runs locally today; <code className="font-mono text-xs">api.trayse.tech</code> is
              not live yet. Full schema:{' '}
              <a className="text-brand-text hover:underline" href={`${REPO_URL}/blob/main/openapi/protocol-v1.json`}>
                OpenAPI document
              </a>
              .
            </p>
            <div className="rounded-[14px] border">
              <Table>
                <TableBody>
                  {ENDPOINTS.map(([m, p, d]) => (
                    <TableRow key={`${m} ${p}`}>
                      <TableCell className="w-16">
                        <Badge variant={m === 'GET' ? 'secondary' : 'outline'} className="font-mono">
                          {m}
                        </Badge>
                      </TableCell>
                      <TableCell className="font-mono text-xs">{p}</TableCell>
                      <TableCell className="text-muted-foreground whitespace-normal">{d}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          </Section>

          <Section id="sdk" title="SDK">
            <div className="rounded-[14px] border">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Export</TableHead>
                    <TableHead>Does</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {SDK.map(([e, d]) => (
                    <TableRow key={e}>
                      <TableCell className="font-mono text-xs whitespace-normal">{e}</TableCell>
                      <TableCell className="text-muted-foreground whitespace-normal">{d}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          </Section>

          <Section id="programs" title="Programs">
            <dl className="grid gap-3 sm:grid-cols-2">
              {[
                { name: 'Resolution program (devnet)', id: pdas.RESOLUTION_ID },
                { name: 'Markets program (devnet)', id: pdas.MARKETS_ID },
              ].map((p) => (
                <div key={p.name} className="space-y-1 rounded-[14px] border p-4">
                  <dt className="text-sm font-medium">{p.name}</dt>
                  <dd>
                    <AddressDisplay value={p.id} />
                  </dd>
                </div>
              ))}
            </dl>
            <p className="text-sm font-medium">Resolution program instructions</p>
            <ul className="flex flex-wrap gap-1.5">
              {RESOLUTION_IX.split(' ').map((ix) => (
                <li key={ix}>
                  <code className="rounded-md border bg-muted/40 px-2 py-0.5 font-mono text-xs">{ix}</code>
                </li>
              ))}
            </ul>
            <p className="text-pretty text-sm text-muted-foreground">
              Interface:{' '}
              <a className="text-brand-text hover:underline" href={`${REPO_URL}/blob/main/idls/trayse_resolution.json`}>
                IDL
              </a>{' '}
              ·{' '}
              <a className="text-brand-text hover:underline" href={`${REPO_URL}/blob/main/docs/protocol/accounts.md`}>
                account layouts
              </a>
              . Events are emitted by self-CPI, so another program cannot forge them.
            </p>
          </Section>

          <Section id="examples" title="Examples">
            <ul className="grid gap-3 sm:grid-cols-2">
              <li className="space-y-1 rounded-[14px] border p-4">
                <a className="font-medium hover:underline" href={`${REPO_URL}/tree/main/examples/integrator`}>
                  Example integrator →
                </a>
                <p className="text-pretty text-sm text-muted-foreground">A separate Anchor program that registers, watches and settles a market on devnet using only the public interface.</p>
              </li>
              <li className="space-y-1 rounded-[14px] border p-4">
                <Link className="font-medium hover:underline" href="/explorer">
                  Live records →
                </Link>
                <p className="text-pretty text-sm text-muted-foreground">Every record from every integrator, with its outcome, evidence and transactions.</p>
              </li>
            </ul>
          </Section>

          <Section id="changelog" title="Changelog">
            <ol className="space-y-3">
              {CHANGELOG.map((c) => (
                <li key={c.text} className="grid gap-1 text-sm sm:grid-cols-[120px_1fr]">
                  <span className="num text-muted-foreground">{c.date}</span>
                  <span>{c.text}</span>
                </li>
              ))}
            </ol>
          </Section>
        </div>
      </div>
    </div>
  );
}

function Section({ id, title, children }: { id: string; title: string; children: React.ReactNode }) {
  return (
    <section id={id} aria-labelledby={`${id}-h`} className="scroll-mt-24 space-y-4">
      <h2 id={`${id}-h`} className="text-balance font-heading text-2xl font-bold tracking-tight">
        {title}
      </h2>
      {children}
    </section>
  );
}
