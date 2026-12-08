#!/usr/bin/env bash
# Setup script for a Claude Code cloud environment (Ubuntu 24.04, runs as root).
# Paste this file's contents into the environment's "Setup script" field.
#
# Installs the toolchain pinned by the repository:
#   Rust 1.89.0 (rust-toolchain.toml) with rustfmt and clippy
#   Agave 4.1.2 and Anchor 1.2.2 (Anchor.toml, .github/workflows/programs.yml)
#   the platform-tools that cargo-build-sbf 4.1.2 uses by default
#
# Release binaries are downloaded from the official GitHub releases and checked
# against SHA-256 digests pinned below (GitHub's published asset digests, read
# 7 Dec 2026; the Anchor digest also matches a local avm install that passed
# avm's build-provenance attestation check). A mismatch stops the script.
#
# Everything here is a download, not a compile, so it should finish inside the
# roughly five minutes the cloud environment needs to cache the result.

set -euo pipefail

AGAVE_VERSION="4.1.2"
AGAVE_SHA256="5991d027a686eb419a709a479178b33eb83501e8a2bfbf599a81a286bfcbf770"
ANCHOR_VERSION="1.2.2"
ANCHOR_SHA256="e2c35a973bcfe476f3a89b120e99820f917229faf33d3e71f6625bd94199e741"
RUST_VERSION="1.89.0"

AGAVE_DIR="/opt/agave-${AGAVE_VERSION}"
BIN_DIR="/usr/local/bin"
START=$(date +%s)
step() { echo "[$(( $(date +%s) - START ))s] $*"; }

download() { # url dest sha256
  curl -sSfL --retry 3 -o "$2" "$1"
  echo "$3  $2" | sha256sum -c --quiet - || { echo "Checksum mismatch for $1" >&2; exit 1; }
}

# 1. Rust: rustup with the pinned toolchain.
step "Rust ${RUST_VERSION}"
if ! command -v rustup >/dev/null 2>&1; then
  curl -sSf --retry 3 https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
  for b in "$HOME"/.cargo/bin/*; do ln -sf "$b" "$BIN_DIR/$(basename "$b")"; done
fi
rustup toolchain install "$RUST_VERSION" --profile minimal --component rustfmt --component clippy
rustup default "$RUST_VERSION"

# 2. Agave (Solana CLI, cargo-build-sbf).
step "Agave ${AGAVE_VERSION}"
if [ ! -x "$AGAVE_DIR/bin/solana" ]; then
  tmp=$(mktemp -d)
  download "https://github.com/anza-xyz/agave/releases/download/v${AGAVE_VERSION}/solana-release-x86_64-unknown-linux-gnu.tar.bz2" \
    "$tmp/agave.tar.bz2" "$AGAVE_SHA256"
  mkdir -p "$AGAVE_DIR"
  tar -xjf "$tmp/agave.tar.bz2" -C "$AGAVE_DIR" --strip-components=1
  rm -rf "$tmp"
fi
for b in "$AGAVE_DIR"/bin/*; do ln -sf "$b" "$BIN_DIR/$(basename "$b")"; done

# 3. Anchor CLI (prebuilt binary; no avm needed).
step "Anchor ${ANCHOR_VERSION}"
if [ ! -x "$BIN_DIR/anchor" ] || ! "$BIN_DIR/anchor" --version 2>/dev/null | grep -q "$ANCHOR_VERSION"; then
  download "https://github.com/otter-sec/anchor/releases/download/v${ANCHOR_VERSION}/anchor-${ANCHOR_VERSION}-x86_64-unknown-linux-gnu" \
    "$BIN_DIR/anchor" "$ANCHOR_SHA256"
  chmod +x "$BIN_DIR/anchor"
fi

# 4. Platform-tools, so the first build does not have to download them.
step "platform-tools"
cargo-build-sbf --install-only

# 5. A Solana keypair at the path Anchor.toml names. Local-only, never funded.
if [ ! -f "$HOME/.config/solana/id.json" ]; then
  mkdir -p "$HOME/.config/solana"
  solana-keygen new --no-bip39-passphrase --silent --outfile "$HOME/.config/solana/id.json" >/dev/null
fi

step "Versions"
rustc --version
solana --version
anchor --version
cargo-build-sbf --version
step "Done"
