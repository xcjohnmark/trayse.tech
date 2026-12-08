/* @ts-self-types="./trayse_lmsr_wasm.d.ts" */

/**
 * `floor(C_down(q))`, a lower bound of the cost function.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @returns {bigint}
 */
export function costFloor(q, b) {
    const val2 = BigInt.asIntN(64, b);
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.costFloor(ptr0, len0, val2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return BigInt.asUintN(64, ret[0]);
}

/**
 * Funding needed for liquidity `b` with `n` outcomes, rounded up.
 * @param {bigint} b
 * @param {number} n
 * @returns {bigint}
 */
export function fundingForLiquidity(b, n) {
    const ret = wasm.fundingForLiquidity(b, n);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return BigInt.asUintN(64, ret[0]);
}

/**
 * Largest `b` that `funding` pays for with `n` outcomes.
 * @param {bigint} funding
 * @param {number} n
 * @returns {bigint}
 */
export function liquidityForFunding(funding, n) {
    const ret = wasm.liquidityForFunding(funding, n);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return BigInt.asUintN(64, ret[0]);
}

/**
 * `[lo, hi]` bounds of the price of `outcome`, in parts per million.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @param {number} outcome
 * @returns {Uint32Array}
 */
export function priceBoundsPpm(q, b, outcome) {
    const val2 = BigInt.asIntN(64, b);
    const val3 = +outcome;
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.priceBoundsPpm(ptr0, len0, val2, val3);
    if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
    }
    var v4 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v4;
}

/**
 * Buy by amount. Returns `[shares, amount, newReserve, dust]`.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @param {bigint} reserve
 * @param {number} outcome
 * @param {bigint} amount
 * @param {number} min_ppm
 * @param {number} max_ppm
 * @returns {BigUint64Array}
 */
export function quoteBuy(q, b, reserve, outcome, amount, min_ppm, max_ppm) {
    const val2 = BigInt.asIntN(64, b);
    const val3 = BigInt.asIntN(64, reserve);
    const val4 = +outcome;
    const val5 = BigInt.asIntN(64, amount);
    const val6 = +min_ppm;
    const val7 = +max_ppm;
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.quoteBuy(ptr0, len0, val2, val3, val4, val5, val6, val7);
    if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
    }
    var v8 = getArrayU64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v8;
}

/**
 * Buy a number of shares. Returns `[shares, amount, newReserve, dust]`.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @param {bigint} reserve
 * @param {number} outcome
 * @param {bigint} shares
 * @param {number} min_ppm
 * @param {number} max_ppm
 * @returns {BigUint64Array}
 */
export function quoteBuyShares(q, b, reserve, outcome, shares, min_ppm, max_ppm) {
    const val2 = BigInt.asIntN(64, b);
    const val3 = BigInt.asIntN(64, reserve);
    const val4 = +outcome;
    const val5 = BigInt.asIntN(64, shares);
    const val6 = +min_ppm;
    const val7 = +max_ppm;
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.quoteBuyShares(ptr0, len0, val2, val3, val4, val5, val6, val7);
    if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
    }
    var v8 = getArrayU64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v8;
}

/**
 * Sell shares. Returns `[shares, amount, newReserve, dust]`. No price band:
 * sales are never blocked by it (P9). `amount` may be 0 for a tiny sale.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @param {bigint} reserve
 * @param {number} outcome
 * @param {bigint} shares
 * @returns {BigUint64Array}
 */
export function quoteSell(q, b, reserve, outcome, shares) {
    const val2 = BigInt.asIntN(64, b);
    const val3 = BigInt.asIntN(64, reserve);
    const val4 = +outcome;
    const val5 = BigInt.asIntN(64, shares);
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.quoteSell(ptr0, len0, val2, val3, val4, val5);
    if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
    }
    var v6 = getArrayU64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v6;
}

/**
 * The reserve a state must hold, `ceil(C_up(q))`.
 * @param {BigUint64Array | bigint[]} q
 * @param {bigint} b
 * @returns {bigint}
 */
export function reserve(q, b) {
    const val2 = BigInt.asIntN(64, b);
    const ptr0 = passArray64ToWasm0(q, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.reserve(ptr0, len0, val2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return BigInt.asUintN(64, ret[0]);
}

/**
 * Void refund for one position (§16.9), rounded down.
 * @param {bigint} cost_basis
 * @param {bigint} pool
 * @param {bigint} total_cost_basis
 * @returns {bigint}
 */
export function voidRefund(cost_basis, pool, total_cost_basis) {
    const ret = wasm.voidRefund(cost_basis, pool, total_cost_basis);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return BigInt.asUintN(64, ret[0]);
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_208446807d0d1e30: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./trayse_lmsr_wasm_bg.js": import0,
    };
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getBigUint64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

let cachedBigUint64ArrayMemory0 = null;
function getBigUint64ArrayMemory0() {
    if (cachedBigUint64ArrayMemory0 === null || cachedBigUint64ArrayMemory0.byteLength === 0) {
        cachedBigUint64ArrayMemory0 = new BigUint64Array(wasm.memory.buffer);
    }
    return cachedBigUint64ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function passArray64ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 8, 8) >>> 0;
    getBigUint64ArrayMemory0().set(arg, ptr / 8);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedBigUint64ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('trayse_lmsr_wasm_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
