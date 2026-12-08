/* tslint:disable */
/* eslint-disable */

/**
 * `floor(C_down(q))`, a lower bound of the cost function.
 */
export function costFloor(q: BigUint64Array | bigint[], b: bigint): bigint;

/**
 * Funding needed for liquidity `b` with `n` outcomes, rounded up.
 */
export function fundingForLiquidity(b: bigint, n: number): bigint;

/**
 * Largest `b` that `funding` pays for with `n` outcomes.
 */
export function liquidityForFunding(funding: bigint, n: number): bigint;

/**
 * `[lo, hi]` bounds of the price of `outcome`, in parts per million.
 */
export function priceBoundsPpm(q: BigUint64Array | bigint[], b: bigint, outcome: number): Uint32Array;

/**
 * Buy by amount. Returns `[shares, amount, newReserve, dust]`.
 */
export function quoteBuy(q: BigUint64Array | bigint[], b: bigint, reserve: bigint, outcome: number, amount: bigint, min_ppm: number, max_ppm: number): BigUint64Array;

/**
 * Buy a number of shares. Returns `[shares, amount, newReserve, dust]`.
 */
export function quoteBuyShares(q: BigUint64Array | bigint[], b: bigint, reserve: bigint, outcome: number, shares: bigint, min_ppm: number, max_ppm: number): BigUint64Array;

/**
 * Sell shares. Returns `[shares, amount, newReserve, dust]`. No price band:
 * sales are never blocked by it (P9). `amount` may be 0 for a tiny sale.
 */
export function quoteSell(q: BigUint64Array | bigint[], b: bigint, reserve: bigint, outcome: number, shares: bigint): BigUint64Array;

/**
 * The reserve a state must hold, `ceil(C_up(q))`.
 */
export function reserve(q: BigUint64Array | bigint[], b: bigint): bigint;

/**
 * Void refund for one position (§16.9), rounded down.
 */
export function voidRefund(cost_basis: bigint, pool: bigint, total_cost_basis: bigint): bigint;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly costFloor: (a: number, b: number, c: bigint) => [bigint, number, number];
    readonly fundingForLiquidity: (a: bigint, b: number) => [bigint, number, number];
    readonly liquidityForFunding: (a: bigint, b: number) => [bigint, number, number];
    readonly priceBoundsPpm: (a: number, b: number, c: bigint, d: number) => [number, number, number, number];
    readonly quoteBuy: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint, g: number, h: number) => [number, number, number, number];
    readonly quoteBuyShares: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint, g: number, h: number) => [number, number, number, number];
    readonly quoteSell: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint) => [number, number, number, number];
    readonly reserve: (a: number, b: number, c: bigint) => [bigint, number, number];
    readonly voidRefund: (a: bigint, b: bigint, c: bigint) => [bigint, number, number];
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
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
