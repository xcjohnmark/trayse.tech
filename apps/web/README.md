# Trayse web app

The Trayse app: market list, market page with the trade panel and "Verify rules", the creator flow for price markets, and the portfolio. It reads the chain directly through `@solana/kit` and the generated clients in `packages/clients`. Wallets connect through Wallet Standard.

## Run it

```bash
npm install
npm run dev          # http://localhost:3000, devnet by default
```

Environment:

| Variable | Where | Purpose |
|---|---|---|
| `NEXT_PUBLIC_SOLANA_CLUSTER` | browser | `devnet` (default) or `localnet` (Surfpool at 127.0.0.1:8899) |
| `NEXT_PUBLIC_SOLANA_RPC_URL` | browser | Optional RPC override. Never put a keyed URL here: it ships to the browser |
| `NEXT_PUBLIC_TEST_WALLETS` | browser | `1` registers two in-browser test wallets (A and B) whose keys live in localStorage. Test networks only: for the browser pane and for anyone without a wallet extension [Proposed] |
| `PYTH_API_KEY` | server only | Hermes key for `/api/spot`, the creator form's "now about" price. Locally it is read from the repository's `.env.local` |

For a local network, run `scripts/local-network.sh` and `npm run setup -- all` in `packages/clients` (see its README), then put `NEXT_PUBLIC_SOLANA_CLUSTER=localnet` (and `NEXT_PUBLIC_TEST_WALLETS=1`) in `apps/web/.env.development.local`. Fund a test wallet with `solana airdrop` and `npm run setup -- faucet <address> <usdc>`; markets resolve with `npm run settle -- --all --watch`.

## Layout

- `src/app`: routes. `/design` is the design-system gallery, hidden in production.
- `src/components/ui`: shadcn components (Base UI), themed only with tokens.
- `src/components/trayse`: Trayse components (prices, trade panel, trust, transactions, wallet).
- `src/lib`: cluster configuration, chain reads, WASM quotes.
- `src/wasm`: generated WASM bindings; see its README.
- Tokens come from `packages/ui/tokens.css`.

## Deploy (Vercel)

The Vercel project `trayse-app` builds from this repository on every push:

| Setting | Value |
|---|---|
| Root directory | `apps/web` (files outside it are included) |
| Install command | `npm ci --omit=dev --prefix ../../packages/clients && npm install` |
| Framework, Node | Next.js, 24.x |
| Environment | `PYTH_API_KEY` (server only, set in the Vercel dashboard). Without it `/api/spot` answers 503 and the creator form asks for the strike without a "now about" price |

## Checks

```bash
npx tsc --noEmit
npx eslint .
npm run build
```
