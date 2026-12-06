// Cross-check: the WebAssembly build of trayse-commit must produce
// byte-identical results to the native Rust build for the same inputs.
//
// Usage: node cross_check.mjs <wasm-bindgen nodejs pkg dir> <vectors.json> [random_numbers]
// Run via crates/trayse-commit-wasm/scripts/cross-check.sh.
//
// Three independent comparisons:
//  1. WASM vs native Rust: canonical bytes, content hashes and every salted
//     commitment from the vectors file written by the Rust `cross_vectors`
//     example.
//  2. A plain JavaScript reference (V8 JSON.parse/JSON.stringify with keys
//     sorted by UTF-16 code units, node:crypto SHA-256 of the canonical bytes
//     for content hashes, and over the documented framing for commitments)
//     vs the Rust results.
//  3. RFC 8785 number formatting in WASM vs V8's String(x) for random doubles.

import { readFileSync } from "node:fs";
import { createHash, randomBytes } from "node:crypto";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const [pkgDir, vectorsPath, nNumbersArg] = process.argv.slice(2);
if (!pkgDir || !vectorsPath) {
  console.error("usage: node cross_check.mjs <pkgDir> <vectors.json> [random_numbers]");
  process.exit(2);
}
const require = createRequire(import.meta.url);
const wasm = require(resolve(pkgDir, "trayse_commit_wasm.js"));
const vectors = JSON.parse(readFileSync(vectorsPath, "utf8"));

const fromHex = (h) => Uint8Array.from(Buffer.from(h, "hex"));
const toHex = (b) => Buffer.from(b).toString("hex");
const utf8 = new TextEncoder();
const strictDecoder = new TextDecoder("utf-8", { fatal: true });

let checks = 0;
let failures = 0;
function expectEq(got, want, what) {
  checks++;
  if (got !== want) {
    failures++;
    if (failures <= 20) console.error(`MISMATCH ${what}\n  got:  ${got}\n  want: ${want}`);
  }
}

// Reference JCS in plain JavaScript (RFC 8785 Appendix A approach).
function jcs(v) {
  if (v === null || typeof v !== "object") return JSON.stringify(v);
  if (Array.isArray(v)) return "[" + v.map(jcs).join(",") + "]";
  return (
    "{" +
    Object.keys(v)
      .sort()
      .map((k) => JSON.stringify(k) + ":" + jcs(v[k]))
      .join(",") +
    "}"
  );
}

// Reference framing: u8 tag_len | tag | u64le content_len | content | u8 salt_len | salt
function jsFramedDigest(tag, content, salt) {
  const t = utf8.encode(tag);
  const len = Buffer.alloc(8);
  len.writeBigUInt64LE(BigInt(content.length));
  return createHash("sha256")
    .update(Uint8Array.of(t.length))
    .update(t)
    .update(len)
    .update(content)
    .update(Uint8Array.of(salt.length))
    .update(salt)
    .digest("hex");
}

// Domain tags must agree between the native build and WASM.
expectEq(JSON.stringify(wasm.domainTags()), JSON.stringify(vectors.domains.map((d) => d.tag)), "domain tags");

// Content hashes: plain SHA-256 of the canonical bytes, no tag or framing.
const contentHelpers = {
  contentHash: (input) => wasm.contentHash(input),
  templateSpecHash: (input) => wasm.templateSpecHash(input),
  sourceDeclarationHash: (input) => wasm.sourceDeclarationHash(input),
  evidenceBundleHash: (input) => wasm.evidenceBundleHash(input),
  disputeEvidenceHash: (input) => wasm.disputeEvidenceHash(input),
};
// Salted commitments, in Domain::ALL order (market params, question, rule).
const commitmentHelpers = [
  (input, salt) => wasm.marketParamsCommitment(input, salt),
  (_input, salt, canonical) => wasm.questionTextCommitment(canonical, salt),
  (_input, salt, canonical) => wasm.ruleTextCommitment(canonical, salt),
];

// Expect `f()` to throw; count a failure if it returns.
function expectThrows(f, what) {
  checks++;
  try {
    f();
    failures++;
    if (failures <= 20) console.error(`MISMATCH ${what}: expected an error`);
  } catch {
    /* expected */
  }
}

let lossyCases = 0;
for (const c of vectors.cases) {
  const input = fromHex(c.input);
  const canonical = fromHex(c.canonical);
  const salt = fromHex(c.salt);

  // 1. WASM plain RFC 8785 canonical form vs Rust.
  expectEq(toHex(wasm.canonicalizeRfc8785(input)), c.canonical, `${c.label} canonicalizeRfc8785 (wasm)`);
  // 2. JS reference (plain RFC 8785, V8 doubles) vs Rust.
  const jsCanonical = utf8.encode(jcs(JSON.parse(strictDecoder.decode(input))));
  expectEq(toHex(jsCanonical), c.canonical, `${c.label} canonicalize (js reference)`);
  expectEq(createHash("sha256").update(canonical).digest("hex"), c.content_hash, `${c.label} content hash (js reference)`);

  if (c.exact) {
    // Exact mode (every Trayse hash): same canonical bytes and hashes.
    expectEq(toHex(wasm.canonicalize(input)), c.canonical, `${c.label} canonicalize (wasm)`);
    for (const [name, f] of Object.entries(contentHelpers)) {
      expectEq(toHex(f(input)), c.content_hash, `${c.label} ${name} (wasm)`);
    }
  } else {
    // A number would change value: exact mode must refuse to hash it.
    lossyCases++;
    expectThrows(() => wasm.canonicalize(input), `${c.label} canonicalize (wasm, lossy)`);
    for (const [name, f] of Object.entries(contentHelpers)) {
      expectThrows(() => f(input), `${c.label} ${name} (wasm, lossy)`);
    }
    expectThrows(() => wasm.marketParamsCommitment(input, salt), `${c.label} marketParamsCommitment (wasm, lossy)`);
  }

  vectors.domains.forEach((d, i) => {
    expectEq(toHex(wasm.commitmentOfCanonical(d.tag, canonical, salt)), c.commitments[i], `${c.label} ${d.tag} commitmentOfCanonical (wasm)`);
    expectEq(jsFramedDigest(d.tag, canonical, salt), c.commitments[i], `${c.label} ${d.tag} framing (js reference)`);
    if (c.exact || !vectors.domains[i].json) {
      expectEq(toHex(commitmentHelpers[i](input, salt, canonical)), c.commitments[i], `${c.label} ${d.tag} helper (wasm)`);
    }
  });
}

// Error paths must agree too: invalid documents are rejected, not repaired.
for (const bad of ['{"a":1,"a":2}', '"\\ud800"', "1e400", "[1,]", "{", "9007199254740993", "1.00000000000000001"]) {
  checks++;
  try {
    wasm.canonicalize(utf8.encode(bad));
    failures++;
    console.error(`MISMATCH accepted invalid JSON ${bad}`);
  } catch {
    /* expected */
  }
}
checks++;
try {
  wasm.marketParamsCommitment(utf8.encode("{}"), new Uint8Array(31));
  failures++;
  console.error("MISMATCH accepted a 31-byte salt");
} catch {
  /* expected */
}

// 3. Number formatting vs V8.
const nNumbers = Number(nNumbersArg ?? 1_000_000);
const specials = [0, -0, 5e-324, -5e-324, Number.MAX_VALUE, -Number.MAX_VALUE, 2 ** 53, 2 ** 53 + 2, 1e21, 1e21 - 65536, 1e-6, 1e-7, 0.1, 123e-20];
for (let e = -324; e <= 308; e++) specials.push(Number(`1e${e}`), Number(`9.999999999999999e${e}`), Number(`1.5e${e}`));
for (const x of specials) if (Number.isFinite(x)) expectEq(wasm.formatNumber(x), String(x), `formatNumber(${x})`);
const buf = randomBytes(8 * nNumbers);
const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
let tested = 0;
for (let i = 0; i < nNumbers; i++) {
  const x = view.getFloat64(i * 8, true);
  if (!Number.isFinite(x)) continue;
  tested++;
  expectEq(wasm.formatNumber(x), String(x), `formatNumber(bits ${view.getBigUint64(i * 8, true).toString(16)})`);
}

console.log(
  `cases=${vectors.cases.length} lossy_cases=${lossyCases} random_doubles=${tested} checks=${checks} failures=${failures}`,
);
if (failures > 0) process.exit(1);
console.log("OK: WASM, native Rust and the JS reference agree byte for byte");
