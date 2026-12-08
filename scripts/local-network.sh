#!/usr/bin/env bash
# Starts an offline Surfpool network and deploys both Trayse programs at their
# fixed addresses, with a local throwaway payer as upgrade authority (it signs
# both programs' `initialize`). Run from WSL at the repository root after
# `anchor build`:
#
#   scripts/local-network.sh          # start + deploy (leaves Surfpool running)
#   scripts/local-network.sh stop     # stop it
#   FORK=devnet scripts/local-network.sh   # fork devnet instead of offline
#
# Then: cd packages/clients && npm run local:path
#
# Needs: surfpool (https://docs.surfpool.run), the Solana CLI, and the program
# keypairs in ~/.config/solana/trayse/ (never committed). Deploying both
# programs takes several minutes.
set -euo pipefail

export PATH="$HOME/.local/bin:$PATH"
REPO="$(cd "$(dirname "$0")/.." && pwd)"
KEYS="$HOME/.config/solana/trayse"
PAYER="$KEYS/local-payer.json"
URL="http://127.0.0.1:8899"
PIDFILE="/tmp/trayse-surfpool.pid"
LOG="/tmp/trayse-surfpool.log"

healthy() {
  curl -s -m 5 "$URL" -X POST -H 'content-type: application/json' \
    -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}' | grep -q ok
}

if [[ "${1:-}" == "stop" ]]; then
  if [[ -f "$PIDFILE" ]]; then kill "$(cat "$PIDFILE")" 2>/dev/null || true; fi
  rm -f "$PIDFILE"
  echo "surfpool stopped"
  exit 0
fi

for p in trayse_resolution trayse_markets; do
  [[ -f "$KEYS/$p-keypair.json" ]] || { echo "missing $KEYS/$p-keypair.json" >&2; exit 1; }
  [[ -f "$REPO/target/deploy/$p.so" ]] || { echo "missing target/deploy/$p.so: run anchor build" >&2; exit 1; }
done
[[ -f "$PAYER" ]] || solana-keygen new --no-bip39-passphrase --silent -o "$PAYER"
chmod 600 "$PAYER"

if ! healthy; then
  # Start from an empty directory so Surfpool finds no runbook to deploy, and
  # in its own session with no terminal so this script can exit.
  RUNDIR="$(mktemp -d)"
  pushd "$RUNDIR" >/dev/null
  # FORK=devnet clones missing accounts (the Pyth receiver, Wormhole) from
  # devnet on first use; the default is fully offline.
  if [[ -n "${FORK:-}" ]]; then SOURCE=(--network "$FORK"); else SOURCE=(--offline); fi
  setsid surfpool start "${SOURCE[@]}" --no-deploy --no-tui --no-studio --yes \
    </dev/null >"$LOG" 2>&1 &
  echo $! >"$PIDFILE"
  popd >/dev/null
  for _ in $(seq 1 60); do
    healthy && break
    sleep 1
  done
  healthy || { echo "surfpool did not become healthy; see $LOG" >&2; exit 1; }
fi
echo "surfpool up at $URL (log $LOG)"

solana airdrop 100 "$(solana-keygen pubkey "$PAYER")" --url "$URL" >/dev/null
for p in trayse_resolution trayse_markets; do
  solana program deploy --url "$URL" --keypair "$PAYER" \
    --upgrade-authority "$PAYER" \
    --program-id "$KEYS/$p-keypair.json" \
    "$REPO/target/deploy/$p.so"
done
for p in trayse_resolution trayse_markets; do
  solana program show --url "$URL" "$(solana-keygen pubkey "$KEYS/$p-keypair.json")"
done
