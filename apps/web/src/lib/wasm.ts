// The protocol's own maths and hashing, compiled to WebAssembly from
// crates/trayse-lmsr and crates/trayse-commit: the browser quotes and verifies
// with the same code as the program and the tests. The .wasm binaries are
// served from /wasm (rebuild: see src/wasm/README.md).
import initCommit, * as commit from '@/wasm/commit/trayse_commit_wasm.js';
import initLmsr, * as lmsr from '@/wasm/lmsr/trayse_lmsr_wasm.js';

let lmsrReady: Promise<typeof lmsr> | undefined;
let commitReady: Promise<typeof commit> | undefined;

export function loadLmsr() {
  lmsrReady ??= initLmsr({ module_or_path: '/wasm/lmsr.wasm' }).then(() => lmsr);
  return lmsrReady;
}

export function loadCommit() {
  commitReady ??= initCommit({ module_or_path: '/wasm/commit.wasm' }).then(() => commit);
  return commitReady;
}

export type Quote = { shares: bigint; amount: bigint; newReserve: bigint; dust: bigint };

const toQuote = (v: BigUint64Array | bigint[]): Quote => ({
  shares: BigInt(v[0]),
  amount: BigInt(v[1]),
  newReserve: BigInt(v[2]),
  dust: BigInt(v[3]),
});

/** Ceil fee, as the program charges it. */
export const feeOf = (amount: bigint, bps: number) => (amount * BigInt(bps) + 9_999n) / 10_000n;

type MarketMath = {
  q: bigint[];
  b: bigint;
  reserve: bigint;
  outcomeCount: number;
  feeRateBps: number;
  priceMinPpm: number;
  priceMaxPpm: number;
};

const qOf = (m: MarketMath) => BigUint64Array.from(m.q.slice(0, m.outcomeCount));

/** `buy` with `amount` (fee included): mirrors the program's order. */
export async function quoteBuy(m: MarketMath, outcome: number, amount: bigint) {
  const w = await loadLmsr();
  const fee = feeOf(amount, m.feeRateBps);
  const quote = toQuote(w.quoteBuy(qOf(m), m.b, m.reserve, outcome, amount - fee, m.priceMinPpm, m.priceMaxPpm));
  return { ...quote, fee, total: amount };
}

/** `sell` of `shares`: gross from the curve, then the ceil fee. */
export async function quoteSell(m: MarketMath, outcome: number, shares: bigint) {
  const w = await loadLmsr();
  const quote = toQuote(w.quoteSell(qOf(m), m.b, m.reserve, outcome, shares));
  const fee = feeOf(quote.amount, m.feeRateBps);
  return { ...quote, fee, proceeds: quote.amount - fee };
}

export async function liquidityForFunding(funding: bigint, n: number) {
  const w = await loadLmsr();
  return BigInt(w.liquidityForFunding(funding, n));
}

/** Display prices (floating point; quotes use the exact WASM maths). */
export function prices(q: bigint[], b: bigint, n: number): number[] {
  if (b === 0n) return Array.from({ length: n }, () => 1 / n);
  const x = q.slice(0, n).map((v) => Number(v) / Number(b));
  const max = Math.max(...x);
  const e = x.map((v) => Math.exp(v - max));
  const s = e.reduce((a, c) => a + c, 0);
  return e.map((v) => v / s);
}

export const toHex = (b: Uint8Array | ArrayLike<number>) =>
  Array.from(b as ArrayLike<number>, (x) => x.toString(16).padStart(2, '0')).join('');
