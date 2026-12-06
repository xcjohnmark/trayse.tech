#!/usr/bin/env python3
"""Check trayse-lmsr results against a high-precision reference.

Reference: Python's standard-library `decimal` module (libmpdec), whose exp()
and ln() are correctly rounded at the working precision. We work at 80
significant digits; the library's raw values are integers below 2^128 (39
digits), so the reference is ~10^-40 relative, far finer than one raw unit.

A result counts as "on its declared side" only if it is on that side of the
reference by more than the reference's own error; any closer call is reported
as indeterminate (it would make the check fail).

Usage:
  check_reference.py grid   FILE   # lines: fn x lo hi   (raw Q64.64)
  check_reference.py trades FILE   # JSON lines from examples/reference_dump.rs
"""
import json
import sys
from decimal import Decimal, getcontext, ROUND_FLOOR

getcontext().prec = 80
TWO64 = Decimal(2) ** 64
EPS = Decimal("1e-60")  # relative margin for "too close to call"
# Relative error is reported only where the true value is >= 2^-20 (below
# that, absolute error in raw units is the meaningful figure).
REL_FLOOR = TWO64 / Decimal(2) ** 20


def ref_value(fn, x):
    xv = Decimal(x) / TWO64
    if fn == "exp_neg":
        return (-xv).exp() * TWO64
    if fn == "exp_pos":
        return xv.exp() * TWO64
    if fn == "ln":
        return xv.ln() * TWO64
    raise ValueError(fn)


def check_grid(path):
    stats = {}
    failures = 0
    indeterminate = 0
    with open(path) as fh:
        for line in fh:
            fn, x, lo, hi = line.split()
            x, lo, hi = int(x), int(lo), int(hi)
            ref = ref_value(fn, x)
            margin = abs(ref) * EPS + Decimal("1e-50")
            s = stats.setdefault(
                fn,
                {"n": 0, "max_lo_ulp": Decimal(0), "max_hi_ulp": Decimal(0),
                 "max_lo_rel": Decimal(0), "max_hi_rel": Decimal(0)},
            )
            s["n"] += 1
            for side, val in (("lo", lo), ("hi", hi)):
                d = (ref - val) if side == "lo" else (val - ref)
                if d < -margin:
                    failures += 1
                    if failures <= 20:
                        print(f"FAIL {fn} x={x} {side}={val} ref={ref}")
                elif d < margin and d != 0:
                    indeterminate += 1
                if d > s[f"max_{side}_ulp"]:
                    s[f"max_{side}_ulp"] = d
                if ref >= REL_FLOOR:
                    rel = d / abs(ref)
                    if rel > s[f"max_{side}_rel"]:
                        s[f"max_{side}_rel"] = rel
    for fn, s in stats.items():
        print(
            f"{fn:8s} points={s['n']:7d}  max(ref-lo)={float(s['max_lo_ulp']):.3f} ulp"
            f"  max(hi-ref)={float(s['max_hi_ulp']):.3f} ulp"
            f"  max rel lo(>=2^-20)={float(s['max_lo_rel']):.3e}  max rel hi(>=2^-20)={float(s['max_hi_rel']):.3e}"
        )
    print(f"wrong side: {failures}  indeterminate: {indeterminate}")
    return failures == 0 and indeterminate == 0


def cost(q, b):
    """Exact C(q) = m + b ln sum exp((q_j - m)/b) at 80 digits."""
    m = max(q)
    bd = Decimal(b)
    s = sum(((Decimal(x) - m) / bd).exp() for x in q)
    return Decimal(m) + bd * s.ln()


def check_trades(path):
    counts = {}
    failures = 0
    worst = {}

    def track(key, val):
        if key not in worst or val > worst[key]:
            worst[key] = val

    def fail(msg):
        nonlocal failures
        failures += 1
        if failures <= 20:
            print("FAIL", msg)

    with open(path) as fh:
        for line in fh:
            rec = json.loads(line)
            k = rec["k"]
            counts[k] = counts.get(k, 0) + 1
            q, b = rec["q"], rec["b"]
            c = cost(q, b)
            if k == "cost":
                m = rec["m"]
                exact = (c - m) * TWO64
                if not (rec["lo"] <= exact <= rec["hi"]):
                    fail(f"cost bounds {rec}")
                if not (rec["r"] >= c >= max(q)):
                    fail(f"reserve below C or C below max q {rec}")
                if not (rec["cf"] <= c):
                    fail(f"cost floor above C {rec}")
                track("cost: reserve - C (base units)", rec["r"] - c)
                track("cost: (hi - lo) raw Q64.64 of C-m", Decimal(rec["hi"] - rec["lo"]))
                continue
            i = rec["i"]
            q2 = list(q)
            if k in ("buy", "shares"):
                q2[i] += rec["shares"]
            else:
                q2[i] -= rec["shares"]
            c2 = cost(q2, b)
            if not rec["nr"] >= c2:
                fail(f"new reserve below C(q') {rec}")
            if not rec["nr"] >= max(q2):
                fail(f"new reserve below max q' {rec}")
            track("new reserve - C(q')", rec["nr"] - c2)
            if rec["r"] + (rec["amount"] if k != "sell" else -rec["amount"]) != rec["nr"] + rec["dust"]:
                fail(f"conservation {rec}")
            if k in ("buy", "shares"):
                exact = c2 - c
                if not rec["amount"] >= exact:
                    fail(f"charged less than exact cost {rec} exact={exact}")
                track(f"{k}: amount - exact cost", rec["amount"] - exact)
            else:
                exact = c - c2
                if not rec["amount"] <= exact:
                    fail(f"paid more than exact proceeds {rec} exact={exact}")
                track("sell: exact proceeds - amount", exact - rec["amount"])
    print("records:", counts)
    for key, val in sorted(worst.items()):
        print(f"  max {key}: {float(val):.6g}")
    print(f"violations: {failures}")
    return failures == 0


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ("grid", "trades"):
        print(__doc__)
        sys.exit(2)
    ok = check_grid(sys.argv[2]) if sys.argv[1] == "grid" else check_trades(sys.argv[2])
    print("PASS" if ok else "FAIL")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
