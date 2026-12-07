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
//   resolver <address>      add a resolver
//   creator <address>       grant creator status
//   faucet <address> <usdc> mint test collateral to a wallet
//   all                     mint, init, templates, then add the deployer as
//                           resolver and grant it creator status
//
// Environment:
//   CLUSTER   devnet (default) or local
//   RPC_URL   defaults: devnet uses Helius when HELIUS_API_KEY is set (read
//             from the repository's .env.local, never printed), else the
//             public devnet endpoint; local uses http://127.0.0.1:8899
//   WS_URL    defaults to RPC_URL with ws(s):// and, for local, port 8900
//   KEYPAIR   the deployer, which holds every role until the Squads handover
//             (default ~/.config/solana/trayse-deployer.json; local:
//             ~/.config/solana/trayse/local-payer.json)
//   COLLATERAL_MINT  an existing 6-decimal mint to use instead of a new one
//   DISPUTE_WINDOW_SECONDS  [Proposed] test networks only: register the price
//             templates with this dispute window instead of the spec's 24 h
//
// Public addresses are recorded in deployments/<cluster>.json (committed:
// there are no secrets in it).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

import { type Address, address } from '@solana/kit';

import * as pda from '../src/pdas';
import {
  REPO,
  USDC,
  addResolver,
  connect,
  createMint,
  grantCreator,
  initApp,
  initProtocol,
  loadKeypair,
  registerTemplate,
  templateSpec,
  tokenAccount,
} from './lib';

const PRICE_TEMPLATES = ['crypto.price_at_time.gte', 'crypto.price_at_time.lt'];

const cluster = process.env.CLUSTER ?? 'devnet';
if (cluster !== 'devnet' && cluster !== 'local') throw new Error(`unknown CLUSTER ${cluster}`);

function envFile(name: string): string | undefined {
  const p = join(REPO, '.env.local');
  if (!existsSync(p)) return undefined;
  const line = readFileSync(p, 'utf8')
    .split(/\r?\n/)
    .find((l) => l.startsWith(`${name}=`));
  const v = line?.slice(name.length + 1).trim().replace(/^"|"$/g, '');
  return v || undefined;
}

function rpcUrl(): string {
  if (process.env.RPC_URL) return process.env.RPC_URL;
  if (cluster === 'local') return 'http://127.0.0.1:8899';
  const key = envFile('HELIUS_API_KEY');
  return key ? `https://devnet.helius-rpc.com/?api-key=${key}` : 'https://api.devnet.solana.com';
}

function wsUrl(rpc: string): string {
  if (process.env.WS_URL) return process.env.WS_URL;
  const u = new URL(rpc);
  u.protocol = u.protocol === 'https:' ? 'wss:' : 'ws:';
  if (cluster === 'local') u.port = '8900';
  return u.toString();
}

const expand = (p: string) => p.replace(/^~(?=\/)/, homedir());
const KEYPAIR = expand(
  process.env.KEYPAIR ??
    (cluster === 'local' ? '~/.config/solana/trayse/local-payer.json' : '~/.config/solana/trayse-deployer.json'),
);

type Deployment = {
  cluster: string;
  resolutionProgram: Address;
  marketsProgram: Address;
  deployer?: Address;
  collateralMint?: Address;
  feeDestination?: Address;
  treasury?: Address;
  templates?: Record<string, Address>;
};
const deploymentPath = join(REPO, 'deployments', `${cluster}.json`);
function loadDeployment(): Deployment {
  if (existsSync(deploymentPath)) return JSON.parse(readFileSync(deploymentPath, 'utf8'));
  return { cluster, resolutionProgram: pda.RESOLUTION_ID, marketsProgram: pda.MARKETS_ID };
}
function saveDeployment(d: Deployment) {
  mkdirSync(join(REPO, 'deployments'), { recursive: true });
  writeFileSync(deploymentPath, `${JSON.stringify(d, null, 2)}\n`);
}

async function main() {
  const [step, ...args] = process.argv.slice(2);
  if (!step) throw new Error('usage: npm run setup -- <mint|init|templates|resolver|creator|faucet|all> [args]');
  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const deployer = await loadKeypair(KEYPAIR);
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
