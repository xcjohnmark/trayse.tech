// Phase 2.5.3: the full scripted path with a real Pyth update:
// create -> fund -> buy -> sell -> expiry -> resolve_with_pyth -> finalize
// -> redeem (plus withdraw_liquidity), on a network prepared by
// `npm run setup -- all`.
//
//   CLUSTER=devnet npm run full:path
//   CLUSTER=local  npm run full:path   # Surfpool forked from devnet
//
// Two traders take opposite sides, so whichever way BTC moves one redemption
// pays out and the other is the losing side (paid nothing). The strike is
// the latest BTC/USD price rounded down to $10, so either outcome can happen.
//
// The Pyth update is the first one at or after expiry, fetched from Hermes's
// historical endpoint (needs PYTH_API_KEY in .env.local, sent as a bearer
// token, never printed). It is posted fully verified through Pyth's receiver
// program with Pyth's own SDK; `resolve_with_pyth` reads that account.
//
// The dispute window is the template's (24 h in the spec); a test network
// set up with DISPUTE_WINDOW_SECONDS finalises sooner. The script waits for
// it, so keep that override short.
//
// Phase 3.1: DISPUTE=confirm or DISPUTE=correct replaces the wait with the
// dispute path. A fresh wallet files a dispute with the configured bond, the
// arbiter (the deployer on test networks) rules, and `settle_bond` moves the
// bond: to the treasury on confirm, back to the disputer on correct (which
// also flips the winning outcome). The market then settles on the ruling.
import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { type Address, generateKeyPairSigner } from '@solana/kit';
import { getTransferSolInstruction } from '@solana-program/system';

import * as mkt from '../src/generated/markets';
import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';
import { REPO, USDC, connect, fundSol, loadKeypair, sendIxs, templateSpec, tokenAccount } from './lib';
import { cluster, keypairPath, loadDeployment, rpcUrl, wsUrl } from './network';
import { hermes, hexOf, postUpdate, updateAt } from './pyth';

const EXPIRY_SECONDS = BigInt(process.env.EXPIRY_SECONDS ?? '90');
const DISPUTE = process.env.DISPUTE;
if (DISPUTE && DISPUTE !== 'confirm' && DISPUTE !== 'correct') throw new Error('DISPUTE is confirm or correct');
const sha256 = (s: string) => new Uint8Array(createHash('sha256').update(s).digest());
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const signatures: Record<string, string> = {};
async function step(net: ReturnType<typeof connect>, payer: Parameters<typeof sendIxs>[1], ixs: Parameters<typeof sendIxs>[2], label: string) {
  signatures[label] = await sendIxs(net, payer, ixs, label);
}

async function main() {
  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const deployer = await loadKeypair(keypairPath());
  const d = loadDeployment();
  if (!d.collateralMint) throw new Error(`run npm run setup -- all on ${cluster} first`);
  const mint = d.collateralMint;
  const now = async () => {
    const slot = await net.rpc.getSlot().send();
    return BigInt((await net.rpc.getBlockTime(slot).send()) ?? Math.floor(Date.now() / 1000));
  };

  // Market: BTC/USD >= strike at expiry.
  const gte = templateSpec('crypto.price_at_time.gte', 1);
  const feed = gte.feeds[0];
  const latest = await hermes(`/v2/updates/price/latest?ids[]=${hexOf(feed)}&parsed=true`);
  const p = latest.parsed[0].price;
  const step10 = 10n * 10n ** BigInt(-p.expo);
  const strike = (BigInt(p.price) / step10) * step10;
  console.log(`BTC/USD now ${Number(p.price) * 10 ** p.expo}; strike ${Number(strike) * 10 ** p.expo}`);

  const creatorWallet = deployer;
  const creatorTa = await tokenAccount(net, deployer, mint, creatorWallet.address, 200n * USDC);
  const creator = await mkt.fetchCreator(net.rpc, await pda.creator(creatorWallet.address));
  const market = await pda.market(creatorWallet.address, creator.data.marketCount);
  const record = await pda.marketResolution(market);
  const vault = await pda.vault(market);
  const mktEv = await pda.eventAuthority(pda.MARKETS_ID);
  const resEv = await pda.eventAuthority(pda.RESOLUTION_ID);
  const expiry = (await now()) + EXPIRY_SECONDS;

  await step(net, deployer, [
    await mkt.getCreateMarketInstructionAsync({
      creator: creatorWallet,
      market,
      resolutionConfig: await pda.resolutionConfig(),
      integrator: await pda.appIntegrator(),
      template: await pda.template(gte.id, gte.version),
      resolutionEventAuthority: resEv,
      eventAuthority: mktEv,
      program: pda.MARKETS_ID,
      visibility: mkt.Visibility.Public,
      // Placeholder commitments: the app computes real ones (Phase 2.7).
      questionCommitment: sha256(`trayse.full-path.question:${market}`),
      ruleCommitment: new Uint8Array(32),
      templateId: gte.id,
      templateVersion: gte.version,
      parameterCommitment: sha256(`trayse.full-path.parameters:${market}`),
      outcomeCount: 2,
      tradingCutoff: expiry,
      earliestResolution: expiry,
      resolveDeadline: expiry + 24n * 3600n,
      restricted: false,
      price: { feedId: feed, strikePrice: strike, strikeExpo: p.expo },
    }),
  ], 'create_market');
  await step(net, deployer, [
    await mkt.getFundMarketInstructionAsync({
      creator: creatorWallet, market, collateralMint: mint, creatorTokenAccount: creatorTa,
      eventAuthority: mktEv, program: pda.MARKETS_ID, amount: 100n * USDC,
    }),
  ], 'fund_market');

  // Two traders on opposite sides; each sells a third back.
  const traders = [];
  for (const outcome of [0, 1]) {
    const kp = await generateKeyPairSigner();
    if (cluster === 'local') await fundSol(net, kp.address, 1);
    else await step(net, deployer, [transferSol(deployer, kp.address, 20_000_000n)], `fund trader ${outcome}`);
    const ta = await tokenAccount(net, deployer, mint, kp.address, 20n * USDC);
    await step(net, kp, [
      await mkt.getBuyInstructionAsync({
        trader: kp, market, collateralMint: mint, traderTokenAccount: ta,
        eventAuthority: mktEv, program: pda.MARKETS_ID, outcome, amount: 10n * USDC, minShares: 1n,
      }),
    ], `buy outcome ${outcome}`);
    const pos = await mkt.fetchPosition(net.rpc, await pda.position(market, kp.address));
    await step(net, kp, [
      await mkt.getSellInstructionAsync({
        trader: kp, market, collateralMint: mint, traderTokenAccount: ta,
        eventAuthority: mktEv, program: pda.MARKETS_ID, outcome, shares: pos.data.shares[outcome] / 3n, minProceeds: 0n,
      }),
    ], `sell outcome ${outcome}`);
    traders.push({ kp, ta, outcome });
  }

  // Expiry: wait until both the chain and Hermes are past it.
  console.log(`waiting for expiry ${expiry} ...`);
  while ((await now()) <= expiry || BigInt(Math.floor(Date.now() / 1000)) <= expiry + 5n) await sleep(5000);
  const update = await updateAt(feed, expiry);
  const u = update.parsed[0];
  console.log(`Pyth update: publish_time ${u.price.publish_time}, prev ${u.metadata.prev_publish_time}, price ${u.price.price}e${u.price.expo}`);

  // Post it fully verified through Pyth's receiver (Pyth's SDK, web3.js v1).
  const { priceUpdate, owner, signatures: posted } = await postUpdate(rpc, feed, update);
  posted.forEach((s, i) => (signatures[`pyth post ${i + 1}`] = s));
  console.log(`price update ${priceUpdate} owned by ${owner}`);

  await step(net, deployer, [
    res.getResolveWithPythInstruction({
      resolution: record, template: await pda.template(gte.id, gte.version), priceUpdate,
      eventAuthority: resEv, program: pda.RESOLUTION_ID,
    }),
  ], 'resolve_with_pyth');
  let r = await res.fetchResolution(net.rpc, record);
  console.log(`posted outcome ${r.data.postedOutcome}; dispute deadline ${r.data.disputeDeadline}`);

  let disputeSummary: Record<string, string> | undefined;
  if (DISPUTE) {
    const config = await res.fetchProtocolConfig(net.rpc, await pda.resolutionConfig());
    const bond = config.data.disputeBondAmount;
    const disputer = await generateKeyPairSigner();
    if (cluster === 'local') await fundSol(net, disputer.address, 1);
    else await step(net, deployer, [transferSol(deployer, disputer.address, 20_000_000n)], 'fund disputer');
    const dta = await tokenAccount(net, deployer, mint, disputer.address, bond);
    await step(net, disputer, [
      await res.getFileDisputeInstructionAsync({
        disputer, resolution: record, bondMint: mint, disputerTokenAccount: dta,
        eventAuthority: resEv, program: pda.RESOLUTION_ID,
        evidenceHash: sha256(`trayse.full-path.dispute:${record}`),
      }),
    ], 'dispute');
    const vaultBond = (await net.rpc.getTokenAccountBalance(await pda.bondVault()).send()).value.amount;
    const ruling = DISPUTE === 'confirm'
      ? res.rulingArg('Confirm')
      : res.rulingArg('Correct', { index: 1 - r.data.postedOutcome });
    await step(net, deployer, [
      await res.getRuleDisputeInstructionAsync({
        arbiter: deployer, resolution: record, template: await pda.template(gte.id, gte.version),
        eventAuthority: resEv, program: pda.RESOLUTION_ID,
        ruling, reasonsHash: sha256(`trayse.full-path.ruling:${record}:${DISPUTE}`),
      }),
    ], `rule_dispute ${DISPUTE}`);
    const treasuryBefore = BigInt((await net.rpc.getTokenAccountBalance(d.treasury!).send()).value.amount);
    await step(net, deployer, [
      await res.getSettleBondInstructionAsync({
        resolution: record, dispute: await pda.dispute(record, disputer.address), bondMint: mint,
        disputerTokenAccount: dta, treasury: d.treasury!, eventAuthority: resEv, program: pda.RESOLUTION_ID,
      }),
    ], 'settle_bond');
    const treasuryAfter = BigInt((await net.rpc.getTokenAccountBalance(d.treasury!).send()).value.amount);
    disputeSummary = {
      ruling: DISPUTE,
      bond: bond.toString(),
      bondVaultAfterDispute: vaultBond,
      disputerAfterSettle: (await net.rpc.getTokenAccountBalance(dta).send()).value.amount,
      treasuryGain: (treasuryAfter - treasuryBefore).toString(),
    };
    console.log(`dispute: ${JSON.stringify(disputeSummary)}`);
  } else {
    console.log('waiting for the dispute window ...');
    while ((await now()) <= r.data.disputeDeadline) await sleep(5000);
    await step(net, deployer, [
      res.getFinalizeInstruction({ resolution: record, eventAuthority: resEv, program: pda.RESOLUTION_ID }),
    ], 'finalize');
  }
  r = await res.fetchResolution(net.rpc, record);
  if (r.data.state !== res.ResolutionState.Final) throw new Error('record not final');

  // Redeem both sides (the first redeem settles the market), then withdraw.
  const balances: Record<string, string> = {};
  for (const t of traders) {
    await step(net, t.kp, [
      await mkt.getRedeemInstructionAsync({
        owner: t.kp, market, resolution: record, collateralMint: mint, ownerTokenAccount: t.ta,
        eventAuthority: mktEv, program: pda.MARKETS_ID,
      }),
    ], `redeem outcome ${t.outcome}`);
    balances[`trader ${t.outcome}`] = (await net.rpc.getTokenAccountBalance(t.ta).send()).value.amount;
  }
  await step(net, deployer, [
    await mkt.getWithdrawLiquidityInstructionAsync({
      creator: creatorWallet, market, collateralMint: mint, creatorTokenAccount: creatorTa,
      eventAuthority: mktEv, program: pda.MARKETS_ID,
    }),
  ], 'withdraw_liquidity');

  const m = await mkt.fetchMarket(net.rpc, market);
  const summary = {
    cluster,
    market,
    resolution: record,
    priceUpdate,
    priceUpdateOwner: owner,
    strike: `${strike}e${p.expo}`,
    settlementPrice: `${u.price.price}e${u.price.expo}`,
    publishTime: u.price.publish_time,
    prevPublishTime: u.metadata.prev_publish_time,
    expiry: expiry.toString(),
    postedOutcome: r.data.postedOutcome,
    winningOutcome: r.data.outcome,
    dispute: disputeSummary,
    phase: mkt.MarketPhase[m.data.phase],
    vaultAfter: (await net.rpc.getTokenAccountBalance(vault).send()).value.amount,
    accruedFees: m.data.accruedFees.toString(),
    balances,
    signatures,
  };
  console.log(JSON.stringify(summary, null, 2));
  if (cluster === 'devnet') writeFileSync(join(REPO, 'deployments', `devnet-path-${market}.json`), `${JSON.stringify(summary, null, 2)}\n`);
  console.log('full path OK');
}

function transferSol(from: Parameters<typeof getTransferSolInstruction>[0]['source'], to: Address, amount: bigint) {
  return getTransferSolInstruction({ source: from, destination: to, amount });
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
