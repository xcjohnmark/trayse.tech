// Phase 2.5.1: operations steps for a deployed network (devnet or local).
// Every step is idempotent: it reads the chain first and skips work already
// done.
//
//   npm run setup -- <step> [args]
//
// Steps:
//   mint                    create the test collateral mint (devnet: [Proposed]
//                           a Trayse test-USDC, 6 decimals; skipped when
//                           COLLATERAL_MINT is set or one is already recorded)
//   init                    Resolution and Markets `initialize`, plus the
//                           application's `register_integrator`
//   templates               register both price templates
//   template <id> [version] register one template from templates/<id>/
//                           (phase 3.4.7: the football templates)
//   resolver <address>      add a resolver
//   registrar <address>     set_config with only the registrar changed (phase
//                           3.5: the protocol API holds its own registrar key)
//   creator <address>       grant creator status
//   faucet <address> <usdc> mint test collateral to a wallet
//   all                     mint, init, templates, then add the deployer as
//                           resolver and grant it creator status
//
// Environment:
//   CLUSTER, RPC_URL, WS_URL, KEYPAIR: see scripts/network.ts
//   COLLATERAL_MINT  an existing 6-decimal mint to use instead of a new one
//   DISPUTE_WINDOW_SECONDS  [Proposed] test networks only: register the price
//             templates with this dispute window instead of the spec's 24 h
//
// Public addresses are recorded in deployments/<cluster>.json (committed:
// there are no secrets in it).
import { address } from '@solana/kit';

import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';
import {
  USDC,
  addResolver,
  connect,
  createMint,
  grantCreator,
  initApp,
  initProtocol,
  loadKeypair,
  registerTemplate,
  sendIxs,
  templateSpec,
  tokenAccount,
} from './lib';
import { cluster, keypairPath, loadDeployment, rpcUrl, saveDeployment, wsUrl } from './network';

const PRICE_TEMPLATES = ['crypto.price_at_time.gte', 'crypto.price_at_time.lt'];


async function main() {
  const [step, ...args] = process.argv.slice(2);
  if (!step) throw new Error('usage: npm run setup -- <mint|init|templates|resolver|creator|faucet|all> [args]');
  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const deployer = await loadKeypair(keypairPath());
  const d = loadDeployment();
  d.deployer = deployer.address;
  console.log(`${cluster}: deployer ${deployer.address}`);
  const roles = {
    authority: deployer,
    governance: deployer,
    registrar: deployer.address,
    arbiter: deployer.address,
    admin: deployer,
    creatorAdmin: deployer,
  };

  const steps: Record<string, () => Promise<void>> = {
    mint: async () => {
      if (process.env.COLLATERAL_MINT) d.collateralMint = address(process.env.COLLATERAL_MINT);
      if (!d.collateralMint) d.collateralMint = await createMint(net, deployer);
      else console.log(`collateral mint ${d.collateralMint}: skip`);
      // The deployer's own accounts double as treasury and fee destination
      // until the Squads handover.
      d.treasury = await tokenAccount(net, deployer, d.collateralMint, deployer.address);
      d.feeDestination = d.treasury;
      saveDeployment(d);
    },
    init: async () => {
      if (!d.collateralMint || !d.treasury || !d.feeDestination) throw new Error('run the mint step first');
      await initProtocol(net, roles, d.collateralMint, d.treasury);
      await initApp(net, roles, d.collateralMint, d.feeDestination);
    },
    templates: async () => {
      d.templates ??= {};
      for (const id of PRICE_TEMPLATES) {
        const t = templateSpec(id, 1);
        // [Proposed] devnet only: a shorter dispute window so a demo market
        // can finalise the same day. The spec value (24 h) is the default.
        const override = process.env.DISPUTE_WINDOW_SECONDS;
        if (override) {
          if (cluster !== 'devnet' && cluster !== 'local') throw new Error('override is for test networks only');
          t.args.disputeWindow = BigInt(override);
          console.log(`${t.key}: dispute window ${override} s (spec: ${24 * 3600} s)`);
        }
        await registerTemplate(net, roles, t);
        d.templates[t.key] = await pda.template(t.id, t.version);
      }
      saveDeployment(d);
    },
    template: async () => {
      const [id, version = '1'] = args;
      if (!id) throw new Error('usage: template <id> [version]');
      const t = templateSpec(id, Number(version));
      await registerTemplate(net, roles, t);
      d.templates ??= {};
      d.templates[t.key] = await pda.template(t.id, t.version);
      saveDeployment(d);
    },
    registrar: async () => {
      if (!args[0]) throw new Error('usage: registrar <address>');
      const config = await pda.resolutionConfig();
      const c = (await res.fetchProtocolConfig(net.rpc, config)).data;
      const next = address(args[0]);
      if (c.registrar === next) return console.log(`registrar is already ${next}: skip`);
      const ix = await res.getSetConfigInstructionAsync({
        governance: roles.governance,
        config,
        treasury: c.treasury,
        eventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
        program: pda.RESOLUTION_ID,
        params: {
          governance: c.governance,
          registrar: next,
          arbiter: c.arbiter,
          defaultDisputeWindow: c.defaultDisputeWindow,
          maxRulingPeriod: c.maxRulingPeriod,
          disputeBondAmount: c.disputeBondAmount,
          integratorRegistrationOpen: c.integratorRegistrationOpen,
        },
      });
      await sendIxs(net, deployer, [ix], `set registrar ${next}`);
    },
    resolver: async () => addResolver(net, roles, address(args[0] ?? deployer.address)),
    creator: async () => grantCreator(net, roles, address(args[0] ?? deployer.address)),
    faucet: async () => {
      if (!d.collateralMint) throw new Error('run the mint step first');
      const [to, amount] = args;
      if (!to || !amount) throw new Error('usage: faucet <address> <usdc>');
      const ta = await tokenAccount(net, deployer, d.collateralMint, address(to), BigInt(amount) * USDC);
      console.log(`${amount} test USDC to ${to} (${ta})`);
    },
  };
  steps.all = async () => {
    for (const s of ['mint', 'init', 'templates', 'resolver', 'creator']) await steps[s]();
  };

  const run = steps[step];
  if (!run) throw new Error(`unknown step ${step}`);
  await run();
  console.log(`${step}: done`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
