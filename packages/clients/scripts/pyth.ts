// Pyth helpers for the operations scripts: Hermes reads (PYTH_API_KEY from
// .env.local, sent as a bearer token, never printed) and posting an update
// fully verified through Pyth's receiver program with Pyth's own SDK.
import { readFileSync } from 'node:fs';

import { Wallet } from '@coral-xyz/anchor';
import { PythSolanaReceiver } from '@pythnetwork/pyth-solana-receiver';
import { type Address, address } from '@solana/kit';
import { Connection, Keypair as Web3Keypair, PublicKey } from '@solana/web3.js';

import { envFile, keypairPath } from './network';

const HERMES = 'https://hermes.pyth.network';

export type HermesUpdate = {
  binary: { encoding: string; data: string[] };
  parsed: { price: { price: string; expo: number; publish_time: number }; metadata: { prev_publish_time: number } }[];
};

export const hexOf = (b: Uint8Array) => Buffer.from(b).toString('hex');

export async function hermes(path: string): Promise<HermesUpdate> {
  const key = envFile('PYTH_API_KEY');
  if (!key) throw new Error('PYTH_API_KEY missing from .env.local');
  const r = await fetch(`${HERMES}${path}`, {
    headers: { Authorization: `Bearer ${key}`, 'User-Agent': 'trayse-ops/0.1' },
  });
  if (!r.ok) throw new Error(`Hermes ${r.status} for ${path.split('?')[0]}`);
  return r.json() as Promise<HermesUpdate>;
}

/** The first update at or after `at` (unix seconds) for one feed. */
export function updateAt(feed: Uint8Array, at: bigint) {
  return hermes(`/v2/updates/price/${at}?ids[]=${hexOf(feed)}&encoding=base64&parsed=true`);
}

/**
 * Posts the update through Pyth's receiver, paid by the operations keypair,
 * and returns the price-update account and the transaction signatures. The
 * account is kept (not closed) so the program can read it afterwards.
 */
export async function postUpdate(rpc: string, feed: Uint8Array, update: HermesUpdate) {
  const secret = Uint8Array.from(JSON.parse(readFileSync(keypairPath(), 'utf8')));
  const connection = new Connection(rpc, 'confirmed');
  const receiver = new PythSolanaReceiver({ connection, wallet: new Wallet(Web3Keypair.fromSecretKey(secret)) });
  const builder = receiver.newTransactionBuilder({ closeUpdateAccounts: false });
  await builder.addPostPriceUpdates(update.binary.data);
  const priceUpdate: Address = address(builder.getPriceUpdateAccount(`0x${hexOf(feed)}`).toBase58());
  const signatures = await receiver.provider.sendAll(
    await builder.buildVersionedTransactions({ computeUnitPriceMicroLamports: 1000 }),
    { skipPreflight: true },
  );
  const info = await connection.getAccountInfo(new PublicKey(priceUpdate));
  return { priceUpdate, owner: info?.owner.toBase58(), signatures };
}
