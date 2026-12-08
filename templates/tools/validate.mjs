// Schema validation for Trayse templates (phase 1.3, tasks 1.3.1-1.3.4).
//
// Usage (from templates/tools, after `npm ci`):
//   node validate.mjs                    validate everything; exit 1 on any failure
//   node validate.mjs --write-examples   also (re)write templates/examples/*.json
//
// Checks:
//  1. Both schemas compile under JSON Schema draft 2020-12 (Ajv strict mode).
//  2. The §12.3 and §12.4 examples, extracted verbatim from product-detail.md
//     and converted from YAML to JSON, validate; the committed copies in
//     templates/examples/ equal the fresh conversion.
//  3. Every library template templates/<template_id>/<version>.json validates,
//     its id and version match its path, and it is not 'illustrative'.
//  4. Every source declaration templates/sources/<source_id>/<version>.json
//     validates against the source declaration schema.
//  5. Negative cases: deliberately broken documents must be rejected.

import { existsSync, readFileSync, readdirSync, writeFileSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import yaml from "js-yaml";

const here = dirname(fileURLToPath(import.meta.url));
const templatesDir = join(here, "..");
const repoRoot = join(templatesDir, "..");
const writeExamples = process.argv.includes("--write-examples");

let failures = 0;
let checks = 0;
const ok = (msg) => {
  checks++;
  console.log(`ok    ${msg}`);
};
const fail = (msg, errors) => {
  checks++;
  failures++;
  console.log(`FAIL  ${msg}`);
  if (errors) console.log(JSON.stringify(errors, null, 2));
};

const readJson = (p) => JSON.parse(readFileSync(p, "utf8"));
// strictTypes and strictRequired are off: the conditional sub-schemas (if/then, libraryTemplate) refine
// objects already typed by the main schema and would otherwise need repeated
// "type": "object" and "properties". Unknown keywords and other strict checks
// stay on.
const ajv = new Ajv2020({ strict: true, strictTypes: false, strictRequired: false, allErrors: true });
addFormats(ajv);
const validateSpec = ajv.compile(readJson(join(templatesDir, "schema/template-spec.schema.json")));
const validateDecl = ajv.compile(readJson(join(templatesDir, "schema/source-declaration.schema.json")));
ok("schemas compile (draft 2020-12, strict)");

// 2. Examples from the specification.
function yamlBlockAfter(markdown, heading) {
  const start = markdown.indexOf(heading);
  if (start < 0) throw new Error(`heading not found: ${heading}`);
  const open = markdown.indexOf("```yaml\n", start);
  const close = markdown.indexOf("\n```", open + 8);
  return markdown.slice(open + 8, close + 1);
}
// The specification is kept out of the public repository. When it is present,
// the examples are re-extracted from it and compared with the committed copies;
// otherwise the committed copies are validated as they are.
const specPath = join(repoRoot, "product-detail.md");
const spec = existsSync(specPath) ? readFileSync(specPath, "utf8").replace(/\r\n/g, "\n") : null;
const examples = [
  ["### 12.3 Structure of a template specification", "football.match_result.ft.example.json"],
  ["### 12.4 Second illustrative example: crypto price", "crypto.price_at_time.gte.example.json"],
];
for (const [heading, file] of examples) {
  const path = join(templatesDir, "examples", file);
  if (spec === null) {
    const doc = readJson(path);
    if (validateSpec(doc)) ok(`committed example validates: examples/${file}`);
    else fail(`committed example: examples/${file}`, validateSpec.errors);
    continue;
  }
  const doc = yaml.load(yamlBlockAfter(spec, heading), { schema: yaml.CORE_SCHEMA });
  const text = JSON.stringify(doc, null, 2) + "\n";
  if (writeExamples) writeFileSync(path, text);
  if (validateSpec(doc)) ok(`§12 example validates: ${heading}`);
  else fail(`§12 example: ${heading}`, validateSpec.errors);
  let committed = null;
  try {
    committed = readFileSync(path, "utf8").replace(/\r\n/g, "\n");
  } catch {}
  if (committed === text) ok(`examples/${file} equals the conversion of the spec text`);
  else fail(`examples/${file} is missing or differs from the spec (run with --write-examples)`);
}

// 3. Library templates.
const templateDirs = readdirSync(templatesDir).filter(
  (d) => d.includes(".") && statSync(join(templatesDir, d)).isDirectory(),
);
const library = [];
for (const d of templateDirs.sort()) {
  for (const f of readdirSync(join(templatesDir, d)).sort()) {
    const doc = readJson(join(templatesDir, d, f));
    library.push(doc);
    const where = `${d}/${f}`;
    if (validateSpec(doc)) ok(`template validates: ${where}`);
    else fail(`template: ${where}`, validateSpec.errors);
    if (doc.template_id === d && `${doc.version}.json` === f) ok(`id and version match path: ${where}`);
    else fail(`id/version do not match path: ${where}`);
    if (doc.status === undefined) ok(`not illustrative: ${where}`);
    else fail(`library template must not carry status: ${where}`);
  }
}
if (library.length === 5) ok("five library templates found");
else fail(`expected 5 library templates, found ${library.length}`);

// 4. Source declarations.
const sourcesDir = join(templatesDir, "sources");
let pythDeclarations = 0;
for (const d of readdirSync(sourcesDir).sort()) {
  for (const f of readdirSync(join(sourcesDir, d)).sort()) {
    const doc = readJson(join(sourcesDir, d, f));
    const where = `sources/${d}/${f}`;
    if (validateDecl(doc)) ok(`source declaration validates: ${where}`);
    else fail(`source declaration: ${where}`, validateDecl.errors);
    if (doc.source_id === d && `${doc.version}.json` === f) ok(`id and version match path: ${where}`);
    else fail(`id/version do not match path: ${where}`);
    if (doc.kind === "price_feed" && doc.provider === "Pyth Network") pythDeclarations++;
  }
}
if (pythDeclarations >= 1) ok("a Pyth crypto feed declaration exists and validates");
else fail("no Pyth crypto feed declaration found");

// 5. Negative cases: each mutation of a valid document must be rejected.
const clone = (x) => structuredClone(x);
const firstError = (v) => `${v.errors[0].instancePath || "/"} ${v.errors[0].message}`;
const byId = Object.fromEntries(library.map((t) => [t.template_id, t]));
const crypto = byId["crypto.price_at_time.gte"];
const football = byId["football.match_result.ft"];
const decl = readJson(join(sourcesDir, "pyth.core.crypto_usd/1.json"));
const negatives = [
  ["library template without tier", crypto, (t) => delete t.tier],
  ["library template without edge cases", football, (t) => delete t.edge_cases],
  ["tier 0 with registrar approval", crypto, (t) => (t.resolver_behaviour.registration = "registrar_approval")],
  ["tier 0 without a feed allowlist", crypto, (t) => delete t.data_sources.primary.feed_allowlist],
  ["tier 1 without a secondary source", football, (t) => (t.data_sources.secondary = null)],
  ["tier 1 resolved on-chain", football, (t) => (t.resolver_behaviour.mode = "on_chain_verified")],
  ["void edge case without a reason", football, (t) => delete t.edge_cases.postponed.void_reason],
  ["edge case as bare text in a library template", football, (t) => (t.edge_cases.postponed = "Void.")],
  ["void reason as bare code in a library template", football, (t) => (t.invalidation.reasons[0] = "POSTPONED")],
  ["fractional duration", football, (t) => (t.collection_and_verification.confirmation_delay_minutes = 120.5)],
  ["non-canonical decimal in allowed values", byId["football.total_goals.ou"], (t) => (t.question.parameters.line.allowed_values[0] = "0.50")],
  ["stray brace in pattern", crypto, (t) => (t.question.pattern += " }")],
  ["unknown renderer", crypto, (t) => (t.question.renderer = "trayse.render.v2")],
  ["malformed time expression", crypto, (t) => (t.timing.resolution_deadline = "expiry_utc + 1.5 days")],
  ["unknown top-level field", crypto, (t) => (t.extra = 1)],
  ["feed id not 32-byte hex", crypto, (t) => (t.data_sources.primary.feed_allowlist[0].feed_id = "0x" + "a".repeat(64))],
  ["bond as a number", football, (t) => (t.disputes.bond_usdc = 5)],
  ["library template marked illustrative but missing core group", football, (t) => { t.status = "illustrative"; delete t.outcomes; }],
];
for (const [name, base, mutate] of negatives) {
  const doc = clone(base);
  mutate(doc);
  if (validateSpec(doc)) fail(`negative case accepted: ${name}`);
  else ok(`negative case rejected: ${name} [${firstError(validateSpec)}]`);
}
const declNegatives = [
  ["declaration without licence", (d) => delete d.licence],
  ["identifier without provenance", (d) => delete d.identifiers[0].provenance],
  ["deprecation scheduled without a date", (d) => (d.status = { state: "deprecation_scheduled" })],
];
for (const [name, mutate] of declNegatives) {
  const doc = clone(decl);
  mutate(doc);
  if (validateDecl(doc)) fail(`negative case accepted: ${name}`);
  else ok(`negative case rejected: ${name} [${firstError(validateDecl)}]`);
}

console.log(`\n${checks - failures}/${checks} checks passed`);
process.exit(failures === 0 ? 0 : 1);
