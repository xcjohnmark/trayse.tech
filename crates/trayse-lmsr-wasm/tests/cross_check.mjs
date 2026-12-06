// Cross-check: the WebAssembly build of trayse-lmsr must give exactly the
// native Rust results (task 1.2.10): the same quotes, the same rejections
// (same error code), the same price bounds, cost floor and funding figures.
//
// Usage: node cross_check.mjs <wasm-bindgen nodejs pkg dir> <vectors.json>
// Run via crates/trayse-lmsr-wasm/scripts/cross-check.sh.

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const [pkgDir, vectorsPath] = process.argv.slice(2);
if (!pkgDir || !vectorsPath) {
  console.error("usage: node cross_check.mjs <pkgDir> <vectors.json>");
  process.exit(2);
}
const require = createRequire(import.meta.url);
const wasm = require(resolve(pkgDir, "trayse_lmsr_wasm.js"));
const vectors = JSON.parse(readFileSync(vectorsPath, "utf8"));

let checks = 0;
let failures = 0;
function expectEq(got, want, what) {
  checks++;
  if (got !== want) {
    failures++;
    if (failures <= 20) console.error(`MISMATCH ${what}\n  got:  ${got}\n  want: ${want}`);
  }
}

const fns = {
  buy: wasm.quoteBuy,
  buy_shares: wasm.quoteBuyShares,
  sell: (q, b, r, i, arg) => wasm.quoteSell(q, b, r, i, arg),
};

let quotes = 0;
let rejections = 0;
vectors.trades.forEach((t, k) => {
  const q = BigUint64Array.from(t.q.map(BigInt));
  const b = BigInt(t.b);
  const r = BigInt(t.r);
  let got;
  try {
    got = { ok: Array.from(fns[t.op](q, b, r, t.i, BigInt(t.arg), t.min, t.max), String) };
  } catch (e) {
    const m = /^LmsrError:(\d+):/.exec(e.message);
    got = { err: m ? Number(m[1]) : e.message };
  }
  if (t.ok) {
    quotes++;
    expectEq(JSON.stringify(got.ok), JSON.stringify(t.ok), `trade ${k} ${t.op}`);
  } else {
    rejections++;
    expectEq(got.err, t.err, `trade ${k} ${t.op} error code`);
  }
  expectEq(String(wasm.reserve(q, b)), t.r, `trade ${k} reserve`);
  expectEq(String(wasm.costFloor(q, b)), t.costFloor, `trade ${k} cost floor`);
  expectEq(JSON.stringify(Array.from(wasm.priceBoundsPpm(q, b, t.i))), JSON.stringify(t.price), `trade ${k} price`);
});

for (const f of vectors.funding) {
  expectEq(String(wasm.fundingForLiquidity(BigInt(f.b), f.n)), f.funding, `funding n=${f.n} b=${f.b}`);
  expectEq(String(wasm.liquidityForFunding(BigInt(f.funding), f.n)), f.back, `liquidity n=${f.n}`);
}

console.log(
  `trades: ${vectors.trades.length} (${quotes} quotes, ${rejections} rejections); checks: ${checks}; mismatches: ${failures}`,
);
if (failures > 0 || vectors.trades.length < 1000) {
  console.log("FAIL");
  process.exit(1);
}
console.log("PASS");
