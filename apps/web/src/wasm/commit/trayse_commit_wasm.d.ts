/* tslint:disable */
/* eslint-disable */

/**
 * RFC 8785 canonical form of a UTF-8 JSON document, rejecting numbers whose
 * value would change (exact mode, used by every Trayse hash).
 */
export function canonicalize(json: Uint8Array | number[]): Uint8Array;

/**
 * Plain RFC 8785 canonical form (numbers rounded to the nearest double).
 * For conformance checks only; not used by any Trayse hash.
 */
export function canonicalizeRfc8785(json: Uint8Array | number[]): Uint8Array;

/**
 * Low-level salted commitment, by domain tag (e.g. `"trayse:v1:market-params"`),
 * to content that is already in final form: RFC 8785 canonical bytes for
 * market parameters, exact UTF-8 for text. The content is hashed as given;
 * prefer the typed helpers.
 */
export function commitmentOfCanonical(tag: string, content: Uint8Array | number[], salt_bytes: Uint8Array | number[]): Uint8Array;

/**
 * Content hash of any JSON document: SHA-256 of its RFC 8785 canonical
 * bytes (no tag or framing).
 */
export function contentHash(json: Uint8Array | number[]): Uint8Array;

/**
 * Dispute evidence hash.
 */
export function disputeEvidenceHash(json: Uint8Array | number[]): Uint8Array;

/**
 * All commitment domain tags, in [`Domain::ALL`] order.
 */
export function domainTags(): string[];

/**
 * Evidence bundle hash.
 */
export function evidenceBundleHash(json: Uint8Array | number[]): Uint8Array;

/**
 * Format one double with the RFC 8785 / ECMAScript algorithm (for
 * cross-checking against the JS engine's `String(x)`).
 */
export function formatNumber(x: number): string;

/**
 * Salted commitment to market parameters (JSON).
 */
export function marketParamsCommitment(json: Uint8Array | number[], salt_bytes: Uint8Array | number[]): Uint8Array;

/**
 * Evidence hash of a Pyth-settled resolution record, from the 84-byte
 * price message of the update.
 */
export function pythPriceEvidenceHash(price_message: Uint8Array | number[]): Uint8Array;

/**
 * Salted commitment to question text (UTF-8 bytes).
 */
export function questionTextCommitment(text_bytes: Uint8Array | number[], salt_bytes: Uint8Array | number[]): Uint8Array;

/**
 * Salted commitment to custom rule text (UTF-8 bytes).
 */
export function ruleTextCommitment(text_bytes: Uint8Array | number[], salt_bytes: Uint8Array | number[]): Uint8Array;

/**
 * Plain SHA-256 (no framing).
 */
export function sha256(data: Uint8Array | number[]): Uint8Array;

/**
 * Source capability declaration hash.
 */
export function sourceDeclarationHash(json: Uint8Array | number[]): Uint8Array;

/**
 * Template specification hash.
 */
export function templateSpecHash(json: Uint8Array | number[]): Uint8Array;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly canonicalize: (a: number, b: number) => [number, number, number, number];
    readonly canonicalizeRfc8785: (a: number, b: number) => [number, number, number, number];
    readonly commitmentOfCanonical: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly contentHash: (a: number, b: number) => [number, number, number, number];
    readonly disputeEvidenceHash: (a: number, b: number) => [number, number, number, number];
    readonly domainTags: () => [number, number];
    readonly evidenceBundleHash: (a: number, b: number) => [number, number, number, number];
    readonly formatNumber: (a: number) => [number, number, number, number];
    readonly marketParamsCommitment: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly pythPriceEvidenceHash: (a: number, b: number) => [number, number, number, number];
    readonly questionTextCommitment: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly ruleTextCommitment: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sha256: (a: number, b: number) => [number, number];
    readonly sourceDeclarationHash: (a: number, b: number) => [number, number, number, number];
    readonly templateSpecHash: (a: number, b: number) => [number, number, number, number];
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
