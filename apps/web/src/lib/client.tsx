'use client';

// One Kit client for the app: Wallet Standard discovery (the connected wallet
// is payer and identity) plus RPC and transaction sending.
//
// [Proposed] Transactions are version 0: every instruction on the price path
// fits in 1,232 bytes, and v0 is signed by every current wallet; v1 is not
// yet (frontend guidance: check supportedTransactionVersions before v1).
import { createClient } from '@solana/kit';
import { solanaRpc } from '@solana/kit-plugin-rpc';
import { walletSigner } from '@solana/kit-plugin-wallet';
import { ClientProvider } from '@solana/react';
import type { ReactNode } from 'react';

import { CHAIN, RPC_URL, WS_URL } from './config';
import { registerTestWallets } from './test-wallet';

// Before the client starts discovery, so autoConnect can find them.
registerTestWallets();

export const client = createClient()
  .use(walletSigner({ chain: CHAIN, autoConnect: true }))
  .use(
    solanaRpc({
      rpcUrl: RPC_URL,
      rpcSubscriptionsUrl: WS_URL,
      transactionConfig: { version: 0 },
    }),
  );

export type AppClient = typeof client;

export function Providers({ children }: { children: ReactNode }) {
  return <ClientProvider client={client}>{children}</ClientProvider>;
}
