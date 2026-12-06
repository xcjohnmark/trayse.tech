#!/usr/bin/env bash
# Build trayse-templates for WebAssembly, generate Node bindings, emit native
# rendering results and compare them byte for byte in Node (task 1.3.5).
#
# Needs: rustup target wasm32-unknown-unknown; wasm-bindgen-cli at exactly the
# wasm-bindgen crate version (0.2.130); Node 18+.
set -euo pipefail
cd "$(dirname "$0")/../../.."

OUT=target/trayse-templates-wasm
mkdir -p "$OUT"
cargo build -p trayse-templates --lib --target wasm32-unknown-unknown --release
wasm-bindgen --target nodejs --out-dir "$OUT/pkg" \
  target/wasm32-unknown-unknown/release/trayse_templates.wasm
cargo run -q -p trayse-templates --example render_vectors -- "$OUT/native.json"
node crates/trayse-templates/tests/cross_check.mjs "$OUT/pkg" "$OUT/native.json" \
  crates/trayse-templates/tests/vectors/render.json templates
