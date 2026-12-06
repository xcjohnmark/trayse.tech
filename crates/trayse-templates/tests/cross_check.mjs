// Cross-check (task 1.3.5): the WebAssembly build of trayse-templates must
// render byte-identical output to the native Rust build for the same
// specification and parameter bytes, and both must equal the hand-written
// expected text in tests/vectors/render.json.
//
// Usage: node cross_check.mjs <wasm-bindgen nodejs pkg dir> <native.json> <vectors.json> <templates dir>
// Run via crates/trayse-templates/scripts/cross-check.sh.

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve, join } from "node:path";

const [pkgDir, nativePath, vectorsPath, templatesDir] = process.argv.slice(2);
if (!pkgDir || !nativePath || !vectorsPath || !templatesDir) {
  console.error("usage: node cross_check.mjs <pkgDir> <native.json> <vectors.json> <templatesDir>");
  process.exit(2);
}
const require = createRequire(import.meta.url);
const wasm = require(resolve(pkgDir, "trayse_templates.js"));
const native = JSON.parse(readFileSync(nativePath, "utf8"));
const vectors = JSON.parse(readFileSync(vectorsPath, "utf8"));
const utf8 = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });
const toHex = (b) => Buffer.from(b).toString("hex");

let checks = 0;
let failures = 0;
function expect(cond, what) {
  checks++;
  if (!cond) {
    failures++;
    console.log(`FAIL  ${what}`);
  }
}

expect(wasm.rendererVersion() === "trayse.render.v1", "renderer version");
expect(native.length === vectors.length, "native results cover every vector");

for (let i = 0; i < vectors.length; i++) {
  const v = vectors[i];
  const n = native[i];
  expect(n.name === v.name, `vector order: ${v.name}`);
  const spec = readFileSync(join(templatesDir, v.template));
  const params = utf8.encode(v.params_json);
  const derived = utf8.encode(v.derived_json);
  let out = null;
  let err = null;
  try {
    out = wasm.renderQuestion(spec, params, derived);
  } catch (e) {
    err = e.message;
  }
  if (v.expect) {
    expect(out !== null, `${v.name}: WASM rendered (error: ${err})`);
    if (out === null) continue;
    expect(toHex(out) === n.output_hex, `${v.name}: WASM bytes equal native bytes`);
    const r = JSON.parse(decoder.decode(out));
    expect(r.question === v.expect.question, `${v.name}: question text`);
    expect(JSON.stringify(r.outcomes) === JSON.stringify(v.expect.outcomes), `${v.name}: outcome labels`);
    expect(/^[0-9a-f]{64}$/.test(r.template_hash), `${v.name}: template hash present`);
  } else {
    expect(err !== null, `${v.name}: WASM rejected`);
    expect(err === n.error, `${v.name}: same error natively and in WASM ("${err}" vs "${n.error}")`);
    expect(err !== null && err.includes(v.expect_error), `${v.name}: expected error text`);
  }
}

console.log(`${checks - failures}/${checks} checks passed over ${vectors.length} vectors`);
process.exit(failures === 0 ? 0 : 1);
