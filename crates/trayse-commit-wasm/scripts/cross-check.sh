#!/usr/bin/env bash
# Build trayse-commit for WebAssembly, generate Node bindings, emit native-Rust
# vectors and compare them byte for byte in Node (task 1.1.5).
#
# Needs: rustup target wasm32-unknown-unknown; wasm-bindgen-cli at exactly the
# wasm-bindgen crate version (0.2.130); Node 18+.
# Env: RANDOM_DOCS (default 500), RANDOM_NUMBERS (default 1000000).
set -euo pipefail
cd "$(dirname "$0")/../../.."

OUT=target/trayse-commit-wasm
mkdir -p "$OUT"
cargo build -p trayse-commit-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target nodejs --out-dir "$OUT/pkg" \
  target/wasm32-unknown-unknown/release/trayse_commit_wasm.wasm
cargo run -q -p trayse-commit --example cross_vectors -- "$OUT/vectors.json" "${RANDOM_DOCS:-500}"
node crates/trayse-commit-wasm/tests/cross_check.mjs "$OUT/pkg" "$OUT/vectors.json" "${RANDOM_NUMBERS:-1000000}"
