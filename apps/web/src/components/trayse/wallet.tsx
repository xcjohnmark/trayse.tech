'use client';

// Wallet button and account menu (D.4.6): Wallet Standard discovery through
// @solana/kit-plugin-wallet; no wallet-specific adapters.
import {
  WalletReadyGate,
  useConnect,
  useConnectedWallet,
  useDisconnect,
  useWallets,
} from '@solana/kit-plugin-wallet/react';
import { type Address, address } from '@solana/kit';
import { LogOut, Wallet } from 'lucide-react';
import { useSyncExternalStore } from 'react';

import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import { client } from '@/lib/client';

import { AddressDisplay } from './data';

function WalletMenu() {
  const wallets = useWallets(client);
  const connected = useConnectedWallet(client);
  const { dispatch: connect } = useConnect(client);
  const { dispatch: disconnect } = useDisconnect(client);

  if (connected) {
    return (
      <div className="flex items-center gap-1 rounded-lg border px-2 py-1">
        <AddressDisplay value={connected.account.address} />
        <Button variant="ghost" size="icon-sm" aria-label="Disconnect wallet" onClick={() => disconnect()}>
          <LogOut className="size-4" />
        </Button>
      </div>
    );
  }

  return (
    <Dialog>
      <DialogTrigger render={<Button />}>
        <Wallet className="size-4" aria-hidden />
        Connect wallet
      </DialogTrigger>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>Connect a wallet</DialogTitle>
          <DialogDescription>Trayse runs on Solana devnet. Use a wallet set to devnet; test funds have no value.</DialogDescription>
        </DialogHeader>
        {wallets.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            No Solana wallet found in this browser. Install Phantom, Solflare or Backpack, then reload.
          </p>
        ) : (
          <ul className="space-y-2">
            {wallets.map((w) => (
              <li key={w.name}>
                <Button variant="outline" className="h-11 w-full justify-start gap-3" onClick={() => connect(w)}>
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  {w.icon && <img src={w.icon} alt="" className="size-5 rounded" />}
                  {w.name}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </DialogContent>
    </Dialog>
  );
}

const noop = () => () => {};

export function WalletButton() {
  // Wallets are discovered only in the browser: render the placeholder on the
  // server and during hydration so both produce the same HTML.
  const hydrated = useSyncExternalStore(noop, () => true, () => false);
  const fallback = <Button disabled>Loading wallets…</Button>;
  if (!hydrated) return fallback;
  return (
    <WalletReadyGate client={client} fallback={fallback}>
      <WalletMenu />
    </WalletReadyGate>
  );
}

/**
 * The connected address, or null. Null on the server and during hydration
 * too, so a page that already has a connected wallet (after a client-side
 * navigation or a restored connection) hydrates to the same HTML.
 */
export function useWalletAddress(): Address | null {
  const hydrated = useSyncExternalStore(noop, () => true, () => false);
  const connected = useConnectedWallet(client);
  return hydrated && connected ? address(connected.account.address) : null;
}
