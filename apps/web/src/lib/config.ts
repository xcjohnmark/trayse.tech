// Network configuration. Public values only: the browser bundle must never
// carry an API key, so the default RPC is the public devnet endpoint.
//
//   NEXT_PUBLIC_SOLANA_CLUSTER   devnet (default) | localnet
//   NEXT_PUBLIC_SOLANA_RPC_URL   overrides the endpoint
//   NEXT_PUBLIC_SOLANA_WS_URL    overrides the websocket endpoint
export const CLUSTER = (process.env.NEXT_PUBLIC_SOLANA_CLUSTER ?? 'devnet') as 'devnet' | 'localnet';

export const RPC_URL =
  process.env.NEXT_PUBLIC_SOLANA_RPC_URL ??
  (CLUSTER === 'localnet' ? 'http://127.0.0.1:8899' : 'https://api.devnet.solana.com');

export const WS_URL =
  process.env.NEXT_PUBLIC_SOLANA_WS_URL ??
  (CLUSTER === 'localnet' ? 'ws://127.0.0.1:8900' : RPC_URL.replace(/^http/, 'ws'));

/** Wallet Standard chain id. Localnet wallets sign as devnet ([Proposed]). */
export const CHAIN = 'solana:devnet' as const;

export function explorerTx(signature: string) {
  const c = CLUSTER === 'localnet' ? `custom&customUrl=${encodeURIComponent(RPC_URL)}` : 'devnet';
  return `https://explorer.solana.com/tx/${signature}?cluster=${c}`;
}

export function explorerAddress(address: string) {
  const c = CLUSTER === 'localnet' ? `custom&customUrl=${encodeURIComponent(RPC_URL)}` : 'devnet';
  return `https://explorer.solana.com/address/${address}?cluster=${c}`;
}

/** Collateral decimals (USDC, D28). */
export const DECIMALS = 6;
export const UNIT = 10n ** BigInt(DECIMALS);
