#!/usr/bin/env bash
# Build trayse-lmsr for WebAssembly, generate Node bindings, emit native-Rust
# quote vectors and compare them exactly in Node (task 1.2.10).
#
# Needs: rustup target wasm32-unknown-unknown; wasm-bindgen-cli at exactly the
# wasm-bindgen crate version (0.2.130); Node 18+.
# Env: CASES (default 1000).
set -euo pipefail
cd "$(dirname "$0")/../../.."

OUT=target/trayse-lmsr-wasm
mkdir -p "$OUT"
cargo build -p trayse-lmsr-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target nodejs --out-dir "$OUT/pkg" \
  target/wasm32-unknown-unknown/release/trayse_lmsr_wasm.wasm
cargo run -q -p trayse-lmsr --example wasm_vectors -- "$OUT/vectors.json" "${CASES:-1000}"
node crates/trayse-lmsr-wasm/tests/cross_check.mjs "$OUT/pkg" "$OUT/vectors.json"
