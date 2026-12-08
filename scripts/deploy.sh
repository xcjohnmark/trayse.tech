#!/usr/bin/env bash
# Phase 2.5.1/2.5.2: deploy (or upgrade) both Trayse programs at their fixed
# addresses on devnet. Run from WSL at the repository root after
# `anchor build`:
#
#   scripts/deploy.sh                 # deploy or upgrade both programs
#   scripts/deploy.sh show            # `solana program show` for both
#   ONLY=trayse_markets scripts/deploy.sh   # upgrade one program
#
# Then: cd packages/clients && npm run setup -- all
#
# The deployer (~/.config/solana/trayse-deployer.json, never committed) pays
# for the deploy and is the upgrade authority until the Squads handover
# (docs/setup/services-setup.md §13). It needs about 4 devnet SOL for the
# first deploy and about 7 to leave room for an upgrade buffer (§12). The RPC is Helius
# devnet when HELIUS_API_KEY is in .env.local (the key is never printed),
# otherwise the public endpoint; RPC_URL overrides both.
set -euo pipefail

export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
REPO="$(cd "$(dirname "$0")/.." && pwd)"
KEYS="$HOME/.config/solana/trayse"
DEPLOYER="${KEYPAIR:-$HOME/.config/solana/trayse-deployer.json}"

if [[ -z "${RPC_URL:-}" ]]; then
  KEY="$(grep -s '^HELIUS_API_KEY=' "$REPO/.env.local" | cut -d= -f2- | tr -d '\r" ' || true)"
  if [[ -n "$KEY" ]]; then RPC_URL="https://devnet.helius-rpc.com/?api-key=$KEY"; else RPC_URL="https://api.devnet.solana.com"; fi
fi

# CLI errors can echo the URL: never let the API key reach the output.
exec > >(sed -u 's/api-key=[^&" )]*/api-key=REDACTED/g') 2>&1

# ONLY=trayse_markets limits a run to one program (e.g. an upgrade of one).
read -r -a PROGRAMS <<< "${ONLY:-trayse_resolution trayse_markets}"
show() {
  for p in "${PROGRAMS[@]}"; do
    solana program show --url "$RPC_URL" "$(solana-keygen pubkey "$KEYS/$p-keypair.json")"
  done
}
if [[ "${1:-}" == "show" ]]; then show; exit 0; fi

[[ -f "$DEPLOYER" ]] || { echo "missing deployer key $DEPLOYER" >&2; exit 1; }
for p in "${PROGRAMS[@]}"; do
  [[ -f "$KEYS/$p-keypair.json" ]] || { echo "missing $KEYS/$p-keypair.json" >&2; exit 1; }
  [[ -f "$REPO/target/deploy/$p.so" ]] || { echo "missing target/deploy/$p.so: run anchor build" >&2; exit 1; }
done
echo "deployer $(solana-keygen pubkey "$DEPLOYER"): $(solana balance --url "$RPC_URL" "$(solana-keygen pubkey "$DEPLOYER")")"

for p in "${PROGRAMS[@]}"; do
  echo "deploying $p ($(stat -c %s "$REPO/target/deploy/$p.so") bytes)"
  solana program deploy --url "$RPC_URL" --keypair "$DEPLOYER" \
    --upgrade-authority "$DEPLOYER" \
    --program-id "$KEYS/$p-keypair.json" \
    --with-compute-unit-price 1000 --max-sign-attempts 50 \
    "$REPO/target/deploy/$p.so"
done
show
