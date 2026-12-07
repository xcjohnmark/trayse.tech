// Phase 2.4.1 check: on a local network (Surfpool) with both programs
// deployed at their fixed addresses, run create -> fund -> buy -> sell through
// the generated clients.
//
//   PAYER=~/.config/solana/trayse/local-payer.json npm run local:path
//
// The payer must be the upgrade authority of both programs (it signs both
// `initialize` instructions). Locally it also holds every admin role;
// `scripts/local-network.sh` (repo root) starts Surfpool and deploys.
//
// Commitments here are placeholders (SHA-256 of a tagged string): the
// program stores them without reading the preimage. The app computes real
// ones with `trayse-commit` (Phase 2.7).
import { createHash } from 'node:crypto';
import { homedir } from 'node:os';

import { generateKeyPairSigner } from '@solana/kit';

import * as mkt from '../src/generated/markets';
import * as pda from '../src/pdas';
import {
  USDC,
  connect,
  createMint,
  fundSol,
  grantCreator,
  initApp,
  initProtocol,
  loadKeypair,
  registerTemplate,
  sendIxs,
  templateSpec,
  tokenAccount,
} from './lib';

const RPC = process.env.RPC_URL ?? 'http://127.0.0.1:8899';
const WS = process.env.WS_URL ?? 'ws://127.0.0.1:8900';
const PAYER = (process.env.PAYER ?? '~/.config/solana/trayse/local-payer.json').replace(/^~(?=\/)/, homedir());

const sha256 = (s: string) => new Uint8Array(createHash('sha256').update(s).digest());

async function main() {
  const net = connect(RPC, WS);
  const payer = await loadKeypair(PAYER);
  console.log(`payer ${payer.address} on ${RPC}`);
  await fundSol(net, payer.address, 100);

  // Test collateral and the protocol/app configuration.
  const mint = await createMint(net, payer);
  const payerTa = await tokenAccount(net, payer, mint, payer.address, 1_000n * USDC);
  const roles = {
    authority: payer,
    governance: payer,
    registrar: payer.address,
    arbiter: payer.address,
    admin: payer,
    creatorAdmin: payer,
  };
  await initProtocol(net, roles, mint, payerTa);
  const gte = templateSpec('crypto.price_at_time.gte', 1);
  await registerTemplate(net, roles, gte);
  const config = await mkt.fetchMaybeAppConfig(net.rpc, await pda.appConfig());
  if (config.exists && config.data.collateralMint !== mint) {
    // Re-run on a network that already has a configuration: use its mint.
    throw new Error(`app already initialised with mint ${config.data.collateralMint}; restart the local network`);
  }
  await initApp(net, roles, mint, payerTa);
  await grantCreator(net, roles, payer.address);

  // create_market: crypto.price_at_time.gte, BTC/USD >= 100,000, expiry in 1 h.
  const creator = await mkt.fetchCreator(net.rpc, await pda.creator(payer.address));
  const market = await pda.market(payer.address, creator.data.marketCount);
  const now = BigInt(Math.floor(Date.now() / 1000));
  const expiry = now + 3600n;
  const mktEv = await pda.eventAuthority(pda.MARKETS_ID);
  const create = await mkt.getCreateMarketInstructionAsync({
    creator: payer,
    market,
    resolutionConfig: await pda.resolutionConfig(),
    integrator: await pda.appIntegrator(),
    template: await pda.template(gte.id, gte.version),
    resolutionEventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
    eventAuthority: mktEv,
    program: pda.MARKETS_ID,
    visibility: mkt.Visibility.Public,
    questionCommitment: sha256(`trayse.local-path.question:${market}`),
    ruleCommitment: new Uint8Array(32),
    templateId: gte.id,
    templateVersion: gte.version,
    parameterCommitment: sha256(`trayse.local-path.parameters:${market}`),
    outcomeCount: 2,
    tradingCutoff: expiry,
    earliestResolution: expiry,
    resolveDeadline: expiry + 24n * 3600n,
    restricted: false,
    price: { feedId: gte.feeds[0], strikePrice: 100_000n * 100_000_000n, strikeExpo: -8 },
  });
  await sendIxs(net, payer, [create], 'create_market');

  const fund = await mkt.getFundMarketInstructionAsync({
    creator: payer,
    market,
    collateralMint: mint,
    creatorTokenAccount: payerTa,
    eventAuthority: mktEv,
    program: pda.MARKETS_ID,
    amount: 100n * USDC,
  });
  await sendIxs(net, payer, [fund], 'fund_market');

  // A separate trader buys 10 USDC of "yes" and sells half the shares back.
  const trader = await generateKeyPairSigner();
  await fundSol(net, trader.address, 2);
  const traderTa = await tokenAccount(net, payer, mint, trader.address, 100n * USDC);
  const buy = await mkt.getBuyInstructionAsync({
    trader,
    market,
    collateralMint: mint,
    traderTokenAccount: traderTa,
    eventAuthority: mktEv,
    program: pda.MARKETS_ID,
    outcome: 0,
    amount: 10n * USDC,
    minShares: 1n,
  });
  await sendIxs(net, trader, [buy], 'buy');
  const position = await mkt.fetchPosition(net.rpc, await pda.position(market, trader.address));
  const shares = position.data.shares[0];
  const sell = await mkt.getSellInstructionAsync({
    trader,
    market,
    collateralMint: mint,
    traderTokenAccount: traderTa,
    eventAuthority: mktEv,
    program: pda.MARKETS_ID,
    outcome: 0,
    shares: shares / 2n,
    minProceeds: 0n,
  });
  await sendIxs(net, trader, [sell], 'sell');

  const m = await mkt.fetchMarket(net.rpc, market);
  const vault = await net.rpc.getTokenAccountBalance(await pda.vault(market)).send();
  const traderBal = await net.rpc.getTokenAccountBalance(traderTa).send();
  console.log(
    JSON.stringify(
      {
        market,
        phase: mkt.MarketPhase[m.data.phase],
        b: m.data.b.toString(),
        q: m.data.q.slice(0, 2).map(String),
        reserve: m.data.reserve.toString(),
        accruedFees: m.data.accruedFees.toString(),
        totalCostBasis: m.data.totalCostBasis.toString(),
        boughtShares: shares.toString(),
        vault: vault.value.amount,
        trader: traderBal.value.amount,
      },
      null,
      2,
    ),
  );
  if (m.data.q[0] !== shares - shares / 2n) throw new Error('q[0] does not match the remaining shares');
  console.log('local path OK: create -> fund -> buy -> sell');
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
