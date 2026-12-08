// Which network the operations scripts talk to, which key they sign with, and
// the public deployment record (deployments/<cluster>.json).
//
//   CLUSTER   devnet (default) or local
//   RPC_URL   defaults: devnet uses Helius when HELIUS_API_KEY is set (read
//             from the repository's .env.local, never printed), else the
//             public devnet endpoint; local uses http://127.0.0.1:8899
//   WS_URL    defaults to RPC_URL with ws(s):// and, for local, port 8900
//   KEYPAIR   the deployer, which holds every role until the Squads handover
//             (default ~/.config/solana/trayse-deployer.json; local:
//             ~/.config/solana/trayse/local-payer.json)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

import type { Address } from '@solana/kit';

import * as pda from '../src/pdas';
import { REPO } from './lib';

export const cluster = process.env.CLUSTER ?? 'devnet';
if (cluster !== 'devnet' && cluster !== 'local') throw new Error(`unknown CLUSTER ${cluster}`);

/** A value from the repository's .env.local (never printed). */
export function envFile(name: string): string | undefined {
  const p = join(REPO, '.env.local');
  if (!existsSync(p)) return undefined;
  const line = readFileSync(p, 'utf8')
    .split(/\r?\n/)
    .find((l) => l.startsWith(`${name}=`));
  const v = line?.slice(name.length + 1).trim().replace(/^"|"$/g, '');
  return v || undefined;
}

export function rpcUrl(): string {
  if (process.env.RPC_URL) return process.env.RPC_URL;
  if (cluster === 'local') return 'http://127.0.0.1:8899';
  const key = envFile('HELIUS_API_KEY');
  return key ? `https://devnet.helius-rpc.com/?api-key=${key}` : 'https://api.devnet.solana.com';
}

export function wsUrl(rpc: string): string {
  if (process.env.WS_URL) return process.env.WS_URL;
  const u = new URL(rpc);
  u.protocol = u.protocol === 'https:' ? 'wss:' : 'ws:';
  if (cluster === 'local') u.port = '8900';
  return u.toString();
}

export const expandHome = (p: string) => p.replace(/^~(?=\/)/, homedir());

export function keypairPath(): string {
  return expandHome(
    process.env.KEYPAIR ??
      (cluster === 'local' ? '~/.config/solana/trayse/local-payer.json' : '~/.config/solana/trayse-deployer.json'),
  );
}

export type Deployment = {
  cluster: string;
  resolutionProgram: Address;
  marketsProgram: Address;
  deployer?: Address;
  collateralMint?: Address;
  feeDestination?: Address;
  treasury?: Address;
  templates?: Record<string, Address>;
};

const deploymentPath = () => join(REPO, 'deployments', `${cluster}.json`);

export function loadDeployment(): Deployment {
  if (existsSync(deploymentPath())) return JSON.parse(readFileSync(deploymentPath(), 'utf8'));
  return { cluster, resolutionProgram: pda.RESOLUTION_ID, marketsProgram: pda.MARKETS_ID };
}

export function saveDeployment(d: Deployment) {
  mkdirSync(join(REPO, 'deployments'), { recursive: true });
  writeFileSync(deploymentPath(), `${JSON.stringify(d, null, 2)}\n`);
}
