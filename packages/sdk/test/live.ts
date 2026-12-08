// Live check against the protocol API and devnet (not part of `npm test`):
//   TRAYSE_API=http://127.0.0.1:8787/protocol/v1 RPC_URL=... npm run test:live
// Read operations only: nothing is signed or sent.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { type Address, createSolanaRpc } from '@solana/kit';

import {
  ProtocolApi,
  ProtocolApiError,
  fetchResolution,
  fetchTemplate,
  finalResult,
  resolutionAddress,
  templateAddress,
  toHex,
  verifyParameters,
  verifyTemplateSpec,
} from '../src';

const api = new ProtocolApi(process.env.TRAYSE_API ?? 'http://127.0.0.1:8787/protocol/v1');
const rpc = createSolanaRpc(process.env.RPC_URL ?? 'https://api.devnet.solana.com');
const repo = new URL('../../../', import.meta.url);
const d = JSON.parse(readFileSync(new URL('deployments/football/575280-match_result.ft@1.json', repo), 'utf8'));

test('the API, the chain and the published files agree on a live registration', async () => {
  // API mirror of the record.
  const view = await api.resolution(d.devnet.resolution);
  assert.equal(view.address, d.devnet.resolution);
  assert.equal(view.template_id, 'football.match_result.ft');

  // Address derivation from the integrator and market reference.
  assert.equal(await resolutionAddress(view.integrator as Address, d.devnet.market), d.devnet.resolution);

  // The on-chain record, and the parameter commitment from the creator's salt.
  const record = (await fetchResolution(rpc, d.devnet.resolution)).data;
  assert.equal(toHex(record.parameterCommitment), view.parameter_commitment);
  assert.ok((await verifyParameters(d.parameters_json, d.salt, record)).ok);
  assert.equal(finalResult(record) === null, view.state !== 'final');

  // The template specification the API serves hashes to the template account.
  const t = await api.template('football.match_result.ft', 1);
  assert.equal(t.address, await templateAddress('football.match_result.ft', 1));
  const onChain = (await fetchTemplate(rpc, t.address as Address)).data;
  const spec = readFileSync(new URL('templates/football.match_result.ft/1.json', repo));
  const r = await verifyTemplateSpec(spec, onChain);
  assert.ok(r.ok, `${r.computed} != ${r.onChain}`);
  assert.equal(r.computed, t.spec_sha256);
});

test('the template list and the error contract', async () => {
  const list = await api.templates({ status: 'active' });
  assert.ok(list.items.some((t) => t.id === 'football.match_result.ft'));
  await assert.rejects(api.template('no.such.template', 1), (e: unknown) => e instanceof ProtocolApiError && e.status === 404);
});
