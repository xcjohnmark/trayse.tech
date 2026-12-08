// [Proposed] Test wallets for networks with no value (localnet, devnet), so
// the browser pane and judges without a wallet extension can run the full
// path (phase 2.8.1 needs two wallets in the browser pane).
//
// Each wallet is a Wallet Standard wallet whose Ed25519 key lives in this
// browser's localStorage. That is unsafe for real funds, so the wallets are
// registered only when NEXT_PUBLIC_TEST_WALLETS=1 and never on mainnet.
import {
  createKeyPairFromPrivateKeyBytes,
  getAddressFromPublicKey,
  getBase58Encoder,
  getTransactionDecoder,
  getTransactionEncoder,
  partiallySignTransaction,
} from '@solana/kit';
import type { Wallet, WalletAccount } from '@wallet-standard/base';
import { registerWallet } from '@wallet-standard/wallet';

import { CHAIN } from './config';

const CHAINS = [CHAIN] as const;
const SIGN = 'solana:signTransaction';
const ICON =
  'data:image/svg+xml;base64,' +
  btoaSafe(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="8" fill="#0B0D0C"/><path d="M9 10h14v3h-5.5v11h-3V13H9z" fill="#22C55E"/></svg>',
  );

function btoaSafe(s: string) {
  return typeof btoa === 'function' ? btoa(s) : '';
}

type Listener = (props: { accounts?: readonly WalletAccount[] }) => void;

function hex(bytes: Uint8Array) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

function fromHex(s: string) {
  return Uint8Array.from(s.match(/../g) ?? [], (b) => parseInt(b, 16));
}

async function loadKey(slot: string) {
  const storageKey = `trayse.testWallet.${slot}`;
  let seed = localStorage.getItem(storageKey);
  if (!seed || seed.length !== 64) {
    seed = hex(crypto.getRandomValues(new Uint8Array(32)));
    localStorage.setItem(storageKey, seed);
  }
  const keyPair = await createKeyPairFromPrivateKeyBytes(fromHex(seed));
  const address = await getAddressFromPublicKey(keyPair.publicKey);
  return { keyPair, address };
}

function createTestWallet(slot: string): Wallet {
  let accounts: WalletAccount[] = [];
  let keyPair: CryptoKeyPair | null = null;
  const listeners = new Set<Listener>();
  const emit = () => listeners.forEach((l) => l({ accounts }));

  async function ensureAccount() {
    if (accounts.length) return;
    const k = await loadKey(slot);
    keyPair = k.keyPair;
    const account: WalletAccount = {
      address: k.address,
      publicKey: new Uint8Array(getBase58Encoder().encode(k.address)),
      chains: CHAINS,
      features: [SIGN],
      label: `Test wallet ${slot}`,
    };
    accounts = [account];
  }

  return {
    version: '1.0.0',
    name: `Trayse test wallet ${slot}`,
    icon: ICON as Wallet['icon'],
    chains: CHAINS,
    get accounts() {
      return accounts;
    },
    features: {
      'standard:connect': {
        version: '1.0.0',
        connect: async () => {
          await ensureAccount();
          emit();
          return { accounts };
        },
      },
      'standard:disconnect': {
        version: '1.0.0',
        disconnect: async () => {
          accounts = [];
          keyPair = null;
          emit();
        },
      },
      'standard:events': {
        version: '1.0.0',
        on: (_event: 'change', listener: Listener) => {
          listeners.add(listener);
          return () => listeners.delete(listener);
        },
      },
      [SIGN]: {
        version: '1.0.0',
        supportedTransactionVersions: ['legacy', 0],
        signTransaction: async (...inputs: { account: WalletAccount; transaction: Uint8Array }[]) => {
          if (!keyPair) throw new Error('Test wallet is not connected.');
          const decoder = getTransactionDecoder();
          const encoder = getTransactionEncoder();
          return Promise.all(
            inputs.map(async ({ account, transaction }) => {
              if (account.address !== accounts[0]?.address) throw new Error('Unknown test wallet account.');
              const signed = await partiallySignTransaction([keyPair!], decoder.decode(transaction));
              return { signedTransaction: new Uint8Array(encoder.encode(signed)) };
            }),
          );
        },
      },
    },
  };
}

let registered = false;

/** Registers test wallets A and B when NEXT_PUBLIC_TEST_WALLETS=1. */
export function registerTestWallets() {
  if (registered || typeof window === 'undefined' || process.env.NEXT_PUBLIC_TEST_WALLETS !== '1') return;
  registered = true;
  registerWallet(createTestWallet('A'));
  registerWallet(createTestWallet('B'));
}
