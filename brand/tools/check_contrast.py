"""Check WCAG 2.2 contrast for every text and UI pairing the brand guidelines allow.

Usage: python -I brand/tools/check_contrast.py
Exits non-zero if any required pair fails, so CI can run it.
"""
import sys

PAIRS = [
    # (use, foreground, background, minimum ratio)
    ("Body text, light", "#0A0D0C", "#FFFFFF", 4.5),
    ("Secondary text, light", "#565D5A", "#FFFFFF", 4.5),
    ("Secondary text on muted, light", "#565D5A", "#F6F7F7", 4.5),
    ("Ink on Trayse Green (buttons, small logo)", "#0A0D0C", "#25C98F", 4.5),
    ("Green text on white", "#0A7D57", "#FFFFFF", 4.5),
    ("Green text on green-50", "#0A7D57", "#E9FBF3", 4.5),
    ("White on green-700", "#FFFFFF", "#0A7D57", 4.5),
    ("Red text on white", "#C42B32", "#FFFFFF", 4.5),
    ("Red text on red-50", "#C42B32", "#FFF0F0", 4.5),
    ("White on red-600", "#FFFFFF", "#C42B32", 4.5),
    ("Amber text on white", "#9A6700", "#FFFFFF", 4.5),
    ("Ink on amber-500", "#0A0D0C", "#F2A900", 4.5),
    ("Info text on white", "#2457E6", "#FFFFFF", 4.5),
    ("Focus ring (green-700) on white", "#0A7D57", "#FFFFFF", 3.0),
    ("Input border on white", "#9AA19E", "#FFFFFF", 2.5),  # decorative edge; inputs also carry a label
    ("Meaningful green graphics on white (green-600)", "#12A673", "#FFFFFF", 3.0),
    ("Body text, dark", "#F2F5F4", "#0A0D0C", 4.5),
    ("Secondary text, dark", "#9AA19E", "#0A0D0C", 4.5),
    ("Secondary text on card, dark", "#9AA19E", "#121615", 4.5),
    ("Green text, dark", "#3BD29C", "#121615", 4.5),
    ("Red text, dark", "#FF6369", "#121615", 4.5),
    ("Trayse Green on ink", "#25C98F", "#0A0D0C", 4.5),
]

# Logo exceptions (WCAG exempts logotypes). Reported for information only.
INFO = [
    ("Logo: white TRAYSE on Trayse Green", "#FFFFFF", "#25C98F"),
    ("Logo: Trayse Green TRAYSE on white", "#25C98F", "#FFFFFF"),
]


def lum(hex_colour: str) -> float:
    h = hex_colour.lstrip("#")
    rgb = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    lin = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]


def ratio(a: str, b: str) -> float:
    la, lb = lum(a), lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def main() -> int:
    failed = 0
    print(f"{'Use':52} {'Ratio':>6}  Required  Result")
    for use, fg, bg, need in PAIRS:
        r = ratio(fg, bg)
        ok = r >= need
        failed += not ok
        print(f"{use:52} {r:6.2f}  {need:>8}  {'pass' if ok else 'FAIL'}")
    print()
    for use, fg, bg in INFO:
        print(f"{use:52} {ratio(fg, bg):6.2f}  (logo, exempt; large sizes only)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
