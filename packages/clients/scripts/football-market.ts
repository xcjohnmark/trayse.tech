// Phase 3.4.7 / 3.5.2: create and fund a devnet market on a real football
// fixture through the protocol API's registrar approval.
//
//   CLUSTER=devnet npx tsx scripts/football-market.ts <template_id> <fd_fixture> [line]
//
// 1. POST /registrations/approve without a transaction: the API checks the
//    fixture at both providers and returns the salt, the commitments and the
//    timing.
// 2. Build `create_market` with those values; the registrar is a signer whose
//    signature the API supplies (the football templates register with
//    `registrar_approval`, decided as a co-signature, U7).
// 3. POST again with the message: the API checks it and co-signs.
// 4. Add the creator's signature, send, then fund the market.
//
// Writes deployments/football/<fixture>-<template>.json in the shape the
// resolver worker reads (`trayse-resolver resolve <file>`).
//
// Environment: TRAYSE_API (default http://127.0.0.1:8787/protocol/v1),
// TRAYSE_API_KEY (default: ~/.config/solana/trayse/api-key-app.txt; never
// printed), plus CLUSTER, RPC_URL, KEYPAIR as scripts/network.ts.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

import {
  address,
  appendTransactionMessageInstructions,
  assertIsFullySignedTransaction,
  assertIsTransactionWithBlockhashLifetime,
  createNoopSigner,
  createTransactionMessage,
  getBase58Encoder,
  getSignatureFromTransaction,
  partiallySignTransactionMessageWithSigners,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  type SignatureBytes,
} from '@solana/kit';

import * as mkt from '../src/generated/markets';
import * as pda from '../src/pdas';
import { REPO, USDC, connect, loadKeypair, sendIxs, tokenAccount } from './lib';
import { cluster, keypairPath, loadDeployment, rpcUrl, wsUrl } from './network';

const hex = (s: string) => Uint8Array.from(s.match(/../g)!.map((b) => parseInt(b, 16)));
const API = process.env.TRAYSE_API ?? 'http://127.0.0.1:8787/protocol/v1';

function apiKey(): string {
  if (process.env.TRAYSE_API_KEY) return process.env.TRAYSE_API_KEY;
  const p = join(homedir(), '.config/solana/trayse/api-key-app.txt');
  if (!existsSync(p)) throw new Error('no TRAYSE_API_KEY and no ~/.config/solana/trayse/api-key-app.txt');
  return readFileSync(p, 'utf8').trim();
}

async function approve(body: Record<string, unknown>) {
  const r = await fetch(`${API}/registrations/approve`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: `Bearer ${apiKey()}` },
    body: JSON.stringify(body),
  });
  const v = await r.json();
  if (!r.ok) throw new Error(`approve ${r.status}: ${JSON.stringify(v.error)}`);
  return v;
}

async function main() {
  const [templateId, fixture, line] = process.argv.slice(2);
  if (!templateId || !fixture) throw new Error('usage: football-market.ts <template_id> <fd_fixture> [line]');
  const outDir = join(REPO, 'deployments', 'football');
  const out = join(outDir, `${fixture}-${templateId.replace(/^football\./, '')}@1.json`);
  if (existsSync(out)) throw new Error(`${out} exists: a market was already created for it`);

  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const deployer = await loadKeypair(keypairPath());
  const d = loadDeployment();
  if (!d.collateralMint) throw new Error(`run npm run setup -- all on ${cluster} first`);
  const creatorAccount = await mkt.fetchCreator(net.rpc, await pda.creator(deployer.address));
  const market = await pda.market(deployer.address, creatorAccount.data.marketCount);
  const integrator = await pda.appIntegrator();

  const request = {
    integrator,
    market_ref: market,
    template_id: templateId,
    template_version: 1,
    parameters: line ? { fixture_id: fixture, line } : { fixture_id: fixture },
    declared_creator: deployer.address,
  };
  const q = await approve(request);
  console.log(`quote: ${q.question}`);

  const registrar = createNoopSigner(address((await res_registrar(net)) as string));
  const ix = await mkt.getCreateMarketInstructionAsync({
    creator: deployer,
    market,
    resolutionConfig: await pda.resolutionConfig(),
    integrator,
    template: await pda.template(pda.padded(templateId, 48), 1),
    registrar,
    resolutionEventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
    eventAuthority: await pda.eventAuthority(pda.MARKETS_ID),
    program: pda.MARKETS_ID,
    visibility: mkt.Visibility.Public,
    questionCommitment: hex(q.question_commitment),
    ruleCommitment: new Uint8Array(32),
    templateId: pda.padded(templateId, 48),
    templateVersion: 1,
    parameterCommitment: hex(q.parameter_commitment),
    outcomeCount: q.outcome_count,
    tradingCutoff: BigInt(q.trading_cutoff),
    earliestResolution: BigInt(q.earliest_resolution),
    resolveDeadline: BigInt(q.resolve_deadline),
    restricted: false,
    price: { feedId: new Uint8Array(32), strikePrice: 0n, strikeExpo: 0 },
  });
  const { value: blockhash } = await net.rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: 'legacy' }),
    (m) => setTransactionMessageFeePayerSigner(deployer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstructions([ix], m),
  );
  const partial = await partiallySignTransactionMessageWithSigners(message);
  const a = await approve({
    ...request,
    salt: q.salt,
    transaction: Buffer.from(partial.messageBytes).toString('base64'),
  });
  const tx = {
    ...partial,
    signatures: {
      ...partial.signatures,
      [registrar.address]: getBase58Encoder().encode(a.approval.signature) as SignatureBytes,
    },
  };
  assertIsFullySignedTransaction(tx);
  assertIsTransactionWithBlockhashLifetime(tx);
  const createSig = getSignatureFromTransaction(tx);
  await net.send(tx, { commitment: 'confirmed' });
  console.log(`create_market: ${createSig}`);

  const creatorTa = await tokenAccount(net, deployer, d.collateralMint, deployer.address, 200n * USDC);
  const fundSig = await sendIxs(net, deployer, [
    await mkt.getFundMarketInstructionAsync({
      creator: deployer, market, collateralMint: d.collateralMint, creatorTokenAccount: creatorTa,
      eventAuthority: await pda.eventAuthority(pda.MARKETS_ID), program: pda.MARKETS_ID, amount: 100n * USDC,
    }),
  ], 'fund_market');

  const p = q.parameters;
  const registration = {
    template_id: templateId,
    template_version: 1,
    params: {
      fixture_id: p.fixture_id,
      secondary_fixture_id: p.secondary_fixture_id,
      home_team: p.home_team,
      away_team: p.away_team,
      competition: p.competition,
      scheduled_kickoff_utc: p.scheduled_kickoff_utc,
      resolve_deadline: q.resolve_deadline,
      line_halves: line ? Number(line.split('.')[0]) * 2 + 1 : null,
    },
    parameters_json: q.parameters_json,
    question: q.question,
    outcomes: q.outcomes,
    salt: q.salt,
    parameter_commitment: q.parameter_commitment,
    question_commitment: q.question_commitment,
    trading_cutoff: q.trading_cutoff,
    earliest_resolution: q.earliest_resolution,
    resolve_deadline: q.resolve_deadline,
    approval: { registrar: a.approval.registrar, message_sha256: a.approval.message_sha256 },
    devnet: {
      cluster,
      market,
      resolution: q.resolution,
      signatures: { create_market: createSig, fund_market: fundSig },
    },
  };
  mkdirSync(outDir, { recursive: true });
  writeFileSync(out, `${JSON.stringify(registration, null, 2)}\n`);
  console.log(`market ${market}\nwrote ${out}`);
}

/** The registrar configured on-chain (the API refuses unless it holds that key). */
async function res_registrar(net: ReturnType<typeof connect>) {
  const { fetchProtocolConfig } = await import('../src/generated/resolution');
  return (await fetchProtocolConfig(net.rpc, await pda.resolutionConfig())).data.registrar;
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
