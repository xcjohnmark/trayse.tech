# Generated WebAssembly bindings

These folders are `wasm-bindgen --target web` output. Do not edit them by hand.

| Folder | Built from | Used for |
|---|---|---|
| `lmsr/` | `crates/trayse-lmsr-wasm` | Buy and sell quotes and funding-to-liquidity, using the same fixed-point maths as the Markets program |
| `commit/` | `crates/trayse-commit-wasm` | Question, parameter and template-spec hashes, using the same functions as the programs |

The `.wasm` binaries are served from `public/wasm/` and loaded by `src/lib/wasm.ts`.

To rebuild after the Rust crates change, run this from the repository root in WSL:

```bash
for c in lmsr commit; do
  cargo build -p trayse-$c-wasm --target wasm32-unknown-unknown --release
  wasm-bindgen --target web --out-dir apps/web/src/wasm/$c \
    target/wasm32-unknown-unknown/release/trayse_${c}_wasm.wasm
  cp apps/web/src/wasm/$c/trayse_${c}_wasm_bg.wasm apps/web/public/wasm/$c.wasm
done
```

The `wasm-bindgen` CLI version must match the `wasm-bindgen` crate version in `Cargo.lock`.
