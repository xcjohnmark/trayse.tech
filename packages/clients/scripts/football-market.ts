// Phase 3.4.7: create and fund a devnet market on a real football fixture,
// from the file `trayse-resolver prepare` wrote:
//
//   trayse-resolver prepare football.match_result.ft@1 <fd_fixture> \
//     > deployments/football/<fixture>-<template>.json
//   CLUSTER=devnet npx tsx scripts/football-market.ts deployments/football/<file>.json
//
// The football templates register with `registrar_approval`, so the
// registrar co-signs `create_market` (on devnet the deployer holds creator
// and registrar). The parameter and question commitments are the prepared
// file's: the resolver checks them against the parameters it resolves on.
// Writes the market address and signatures back into the prepared file's
// `devnet` field.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

import * as mkt from '../src/generated/markets';
import * as pda from '../src/pdas';
import { USDC, connect, exists, loadKeypair, sendIxs, templateSpec, tokenAccount } from './lib';
import { cluster, keypairPath, loadDeployment, rpcUrl, wsUrl } from './network';

const hex = (s: string) => Uint8Array.from(s.match(/../g)!.map((b) => parseInt(b, 16)));

async function main() {
  const file = process.argv[2];
  if (!file) throw new Error('usage: football-market.ts <prepared.json>');
  const path = resolve(file);
  const p = JSON.parse(readFileSync(path, 'utf8'));
  if (p.devnet?.market) throw new Error(`market already created: ${p.devnet.market}`);

  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const deployer = await loadKeypair(keypairPath());
  const d = loadDeployment();
  if (!d.collateralMint) throw new Error(`run npm run setup -- all on ${cluster} first`);
  const t = templateSpec(p.template_id, p.template_version);
  const template = await pda.template(t.id, t.version);
  if (!(await exists(net, template))) {
    throw new Error(`template ${t.key} not registered: npm run setup -- template ${p.template_id}`);
  }
  const now = Math.floor(Date.now() / 1000);
  if (now >= p.trading_cutoff) throw new Error('kick-off has passed: the trading cut-off is in the past');

  const creatorTa = await tokenAccount(net, deployer, d.collateralMint, deployer.address, 200n * USDC);
  const creator = await mkt.fetchCreator(net.rpc, await pda.creator(deployer.address));
  const market = await pda.market(deployer.address, creator.data.marketCount);
  const mktEv = await pda.eventAuthority(pda.MARKETS_ID);
  const sigs: Record<string, string> = {};

  sigs.create_market = await sendIxs(net, deployer, [
    await mkt.getCreateMarketInstructionAsync({
      creator: deployer,
      market,
      resolutionConfig: await pda.resolutionConfig(),
      integrator: await pda.appIntegrator(),
      template,
      registrar: deployer,
      resolutionEventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
      eventAuthority: mktEv,
      program: pda.MARKETS_ID,
      visibility: mkt.Visibility.Public,
      questionCommitment: hex(p.question_commitment),
      ruleCommitment: new Uint8Array(32),
      templateId: t.id,
      templateVersion: t.version,
      parameterCommitment: hex(p.parameter_commitment),
      outcomeCount: p.outcomes.length,
      tradingCutoff: BigInt(p.trading_cutoff),
      earliestResolution: BigInt(p.earliest_resolution),
      resolveDeadline: BigInt(p.resolve_deadline),
      restricted: false,
      price: { feedId: new Uint8Array(32), strikePrice: 0n, strikeExpo: 0 },
    }),
  ], 'create_market');
  sigs.fund_market = await sendIxs(net, deployer, [
    await mkt.getFundMarketInstructionAsync({
      creator: deployer, market, collateralMint: d.collateralMint, creatorTokenAccount: creatorTa,
      eventAuthority: mktEv, program: pda.MARKETS_ID, amount: 100n * USDC,
    }),
  ], 'fund_market');

  p.devnet = { cluster, market, resolution: await pda.marketResolution(market), signatures: sigs };
  writeFileSync(path, `${JSON.stringify(p, null, 2)}\n`);
  console.log(`market ${market}`);
  for (const [k, v] of Object.entries(sigs)) console.log(`${k} ${v}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
