/* tslint:disable */
/* eslint-disable */
export const memory: WebAssembly.Memory;
export const costFloor: (a: number, b: number, c: bigint) => [bigint, number, number];
export const fundingForLiquidity: (a: bigint, b: number) => [bigint, number, number];
export const liquidityForFunding: (a: bigint, b: number) => [bigint, number, number];
export const priceBoundsPpm: (a: number, b: number, c: bigint, d: number) => [number, number, number, number];
export const quoteBuy: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint, g: number, h: number) => [number, number, number, number];
export const quoteBuyShares: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint, g: number, h: number) => [number, number, number, number];
export const quoteSell: (a: number, b: number, c: bigint, d: bigint, e: number, f: bigint) => [number, number, number, number];
export const reserve: (a: number, b: number, c: bigint) => [bigint, number, number];
export const voidRefund: (a: bigint, b: bigint, c: bigint) => [bigint, number, number];
export const __wbindgen_externrefs: WebAssembly.Table;
export const __wbindgen_malloc: (a: number, b: number) => number;
export const __wbindgen_free: (a: number, b: number, c: number) => void;
export const __externref_table_dealloc: (a: number) => void;
export const __wbindgen_start: () => void;
