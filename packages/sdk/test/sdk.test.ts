// Offline tests: every vector comes from the repository (template hashes,
// a devnet registration) or from the generated encoders.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { type Address, generateKeyPairSigner } from '@solana/kit';
import * as res from '@trayse/clients/resolution';

import {
  EVENT_IX_TAG,
  ProtocolApi,
  ProtocolApiError,
  decodeEvent,
  decodeResolutionData,
  eventNames,
  finalResult,
  finalize,
  fromHex,
  integratorAddress,
  registerResolution,
  resolutionAddress,
  templateAddress,
  verifyEvidence,
  verifyParameters,
  verifyTemplateSpec,
} from '../src';

const repo = new URL('../../../', import.meta.url);
const json = (p: string) => JSON.parse(readFileSync(new URL(p, repo), 'utf8'));
const deployment = json('deployments/football/575280-match_result.ft@1.json');
// The app's integrator: Integrator PDA of the Markets program's authority PDA.
const APP_INTEGRATOR = '5xG6TBUW2YEFkFvh1ZhSw8QUyFNHbFwY2Gxn1uyYWnyd' as Address;

test('every committed template specification matches its published hash', async () => {
  const hashes = json('templates/hashes.json').templates as Record<string, string>;
  assert.ok(Object.keys(hashes).length >= 5);
  for (const [key, hash] of Object.entries(hashes)) {
    const [id, version] = key.split('@');
    const spec = readFileSync(new URL(`templates/${id}/${version}.json`, repo));
    const r = await verifyTemplateSpec(spec, { specHash: fromHex(hash) });
    assert.ok(r.ok, `${key}: ${r.computed} != ${r.onChain}`);
  }
  const tampered = await verifyTemplateSpec('{"id":"x"}', { specHash: fromHex(hashes['football.btts@1']) });
  assert.equal(tampered.ok, false);
});

test('the devnet registration commitment re-derives from its parameters and salt', async () => {
  const record = { parameterCommitment: fromHex(deployment.parameter_commitment) };
  assert.ok((await verifyParameters(deployment.parameters_json, deployment.salt, record)).ok);
  // Another salt, or another parameter document, does not match.
  assert.equal((await verifyParameters(deployment.parameters_json, '00'.repeat(32), record)).ok, false);
  const changed = deployment.parameters_json.replace('Arsenal FC', 'Arsenal');
  assert.equal((await verifyParameters(changed, deployment.salt, record)).ok, false);
});

test('addresses match the devnet registration', async () => {
  assert.equal(await resolutionAddress(APP_INTEGRATOR, deployment.devnet.market), deployment.devnet.resolution);
  for (const [key, address] of Object.entries(json('deployments/devnet.json').templates as Record<string, string>)) {
    const [id, version] = key.split('@');
    assert.equal(await templateAddress(id, Number(version)), address, key);
  }
});

test('evidence bundles hash canonically: key order does not matter, content does', async () => {
  const a = { schema: 'trayse.evidence@1', result: { kind: 'outcome', index: 0 }, n: 1 };
  const b = { n: 1, result: { index: 0, kind: 'outcome' }, schema: 'trayse.evidence@1' };
  const { loadCommit } = await import('../src/verify');
  const c = await loadCommit();
  const h = c.evidenceBundleHash(new TextEncoder().encode(JSON.stringify(a)));
  assert.ok((await verifyEvidence(b, { evidenceHash: h })).ok);
  assert.equal((await verifyEvidence({ ...a, n: 2 }, { evidenceHash: h })).ok, false);
});

function record(over: Partial<res.ResolutionArgs> = {}): Uint8Array {
  const zero32 = new Uint8Array(32);
  const base: res.ResolutionArgs = {
    layoutVersion: 1, bump: 255, integrator: APP_INTEGRATOR, marketRef: zero32,
    template: APP_INTEGRATOR, templateId: new Uint8Array(48), templateVersion: 1,
    parameterCommitment: zero32, declaredCreator: APP_INTEGRATOR, outcomeCount: 3,
    tradingCutoff: 1n, earliestResolution: 2n, resolveDeadline: 3n, restricted: false,
    price: { feedId: zero32, strikePrice: 0n, strikeExpo: 0 }, registeredAt: 0n,
    state: res.ResolutionState.Registered, postedOutcome: 0, postedVoid: false, postedVoidReason: 0,
    evidenceHash: zero32, postedBy: APP_INTEGRATOR, postedAt: 0n, disputeDeadline: 0n,
    disputedAt: 0n, disputeCount: 0, arbiterReview: false, ruling: res.RulingKind.None,
    rulingReasonsHash: zero32, outcome: 0, void: false, voidReason: 0, finalAt: 0n,
  };
  return new Uint8Array(res.getResolutionEncoder().encode({ ...base, ...over }));
}

test('records decode, and only a Final record has a result', () => {
  assert.equal(finalResult(decodeResolutionData(record())), null);
  assert.equal(finalResult(decodeResolutionData(record({ state: res.ResolutionState.OutcomePosted, postedOutcome: 2 }))), null);
  assert.deepEqual(finalResult(decodeResolutionData(record({ state: res.ResolutionState.Final, outcome: 2 }))), { kind: 'outcome', index: 2 });
  assert.deepEqual(
    finalResult(decodeResolutionData(record({ state: res.ResolutionState.Final, void: true, voidReason: 3 }))),
    { kind: 'void', reason: 3 },
  );
  const other = record();
  other[0] ^= 1;
  assert.throws(() => decodeResolutionData(other), /not a resolution record/);
});

test('events decode from inner instruction data', () => {
  assert.ok(eventNames().length >= 17, eventNames().join(','));
  const ev = res.getFinalizedEventEncoder().encode({
    resolution: APP_INTEGRATOR, outcome: 1, void: false, voidReason: 0, finalAt: 99n,
  } as res.FinalizedEventArgs);
  const inner = new Uint8Array([...EVENT_IX_TAG, ...ev]);
  const d = decodeEvent(inner);
  assert.equal(d?.name, 'Finalized');
  assert.equal(d?.data.finalAt, 99n);
  assert.equal(decodeEvent(new Uint8Array(16)), null);
});

test('builders fill every derived account', async () => {
  const authority = await generateKeyPairSigner();
  const ix = await registerResolution({
    authority, payer: authority, marketRef: authority.address,
    templateId: 'crypto.price_at_time.gte', templateVersion: 1,
    parameterCommitment: new Uint8Array(32).fill(1), declaredCreator: authority.address,
    outcomeCount: 2, tradingCutoff: 10n, earliestResolution: 20n, resolveDeadline: 30n,
  });
  assert.deepEqual([...ix.data.slice(0, 8)], [3, 43, 189, 186, 125, 5, 75, 243]);
  const integrator = await integratorAddress(authority.address);
  const keys = ix.accounts.map((a) => a.address);
  assert.ok(keys.includes(integrator));
  assert.ok(keys.includes(await resolutionAddress(integrator, authority.address)));
  assert.ok(keys.includes(await templateAddress('crypto.price_at_time.gte', 1)));

  const f = await finalize(APP_INTEGRATOR);
  assert.equal(f.accounts[0].address, APP_INTEGRATOR);
  assert.equal(f.accounts.length, 3);
});

test('API errors carry the stable code and field reasons', async () => {
  const fake = (async () =>
    new Response(JSON.stringify({
      error: { code: 'validation_failed', message: 'the request failed validation',
        fields: [{ field: 'parameters.fixture_id', reason: 'unknown fixture' }], funds_could_have_moved: false },
    }), { status: 422 })) as typeof fetch;
  const api = new ProtocolApi('http://x/protocol/v1', 'k', fake);
  await assert.rejects(
    api.approve({ integrator: 'a', market_ref: 'b', template_id: 't', template_version: 1, parameters: {}, declared_creator: 'c' }),
    (e: unknown) => e instanceof ProtocolApiError && e.status === 422 && e.body.fields[0].field === 'parameters.fixture_id',
  );
  // Writes refuse to run without a key, before any request.
  await assert.rejects(new ProtocolApi('http://x', undefined, fake).disputeEvidence('a', {}), /needs an integrator key/);
});
