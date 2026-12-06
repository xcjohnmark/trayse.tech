"""Build the Trayse logo files from the brand fonts.

Usage (from the repository root):
    python -I brand/tools/build_logo.py

Needs: fonttools, uharfbuzz, Pillow (pip install fonttools uharfbuzz brotli pillow).
Outputs SVG and PNG files into brand/logo/. The wordmark is converted to outlines,
so the SVGs render the same everywhere without the font installed.
"""
from __future__ import annotations

import io
from pathlib import Path

import uharfbuzz as hb
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "brand" / "fonts"
OUT = ROOT / "brand" / "logo"

GREEN = "#25C98F"
INK = "#0A0D0C"
WHITE = "#FFFFFF"
WORD = "TRAYSE"
WEIGHT = 900  # Outfit Black
TRACKING = -0.005  # em, applied between letters


def load_instance(path: Path, wght: int) -> tuple[TTFont, bytes]:
    font = TTFont(path)
    inst = instantiateVariableFont(font, {"wght": wght}, inplace=False)
    buf = io.BytesIO()
    inst.save(buf)
    return inst, buf.getvalue()


def shape(font_bytes: bytes, text: str):
    face = hb.Face(font_bytes)
    font = hb.Font(face)
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf, {"kern": True, "liga": False})
    return buf.glyph_infos, buf.glyph_positions


def outline(inst: TTFont, font_bytes: bytes, text: str, tracking_em: float):
    """Return (svg path d in font units with y flipped, bbox, cap height)."""
    upem = inst["head"].unitsPerEm
    gs = inst.getGlyphSet()
    order = inst.getGlyphOrder()
    infos, positions = shape(font_bytes, text)
    pen = SVGPathPen(gs)
    bpen = BoundsPen(gs)
    x = 0
    for i, (info, pos) in enumerate(zip(infos, positions)):
        name = order[info.codepoint]
        # Flip y so the path is in SVG coordinates (y grows downwards).
        tpen = TransformPen(pen, (1, 0, 0, -1, x + pos.x_offset, -pos.y_offset))
        gs[name].draw(tpen)
        tb = TransformPen(bpen, (1, 0, 0, -1, x + pos.x_offset, -pos.y_offset))
        gs[name].draw(tb)
        x += pos.x_advance
        if i < len(infos) - 1:
            x += tracking_em * upem
    cap = inst["OS/2"].sCapHeight
    return pen.getCommands(), bpen.bounds, cap


def svg_doc(w: float, h: float, body: str, title: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" '
        f'role="img" aria-label="{title}"><title>{title}</title>{body}</svg>\n'
    )


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    inst, fbytes = load_instance(FONTS / "outfit" / "Outfit[wght].ttf", WEIGHT)
    d, (x0, y0, x1, y1), cap = outline(inst, fbytes, WORD, TRACKING)
    ww, wh = x1 - x0, y1 - y0
    shift = f'transform="translate({-x0:.1f} {-y0:.1f})"'

    # 1. Bare wordmarks (tight bounding box).
    for name, fill in [("currentcolor", "currentColor"), ("green", GREEN), ("ink", INK), ("white", WHITE)]:
        body = f'<path {shift} fill="{fill}" d="{d}"/>'
        (OUT / f"trayse-wordmark-{name}.svg").write_text(svg_doc(ww, wh, body, "Trayse"), encoding="utf-8")

    # 2. Block logos: wordmark inside a solid field. Padding is the clear space:
    #    0.6 x cap height top and bottom, 0.8 x cap height left and right.
    px, py = 0.8 * cap, 0.6 * cap
    bw, bh = ww + 2 * px, wh + 2 * py
    blocks = [
        ("block-green", GREEN, WHITE),  # primary, as the founder specified
        ("block-green-ink", GREEN, INK),  # high-contrast variant for small sizes
        ("block-ink", INK, GREEN),
        ("block-white", WHITE, GREEN),
    ]
    for name, bg, fg in blocks:
        body = (
            f'<rect width="{bw:.0f}" height="{bh:.0f}" fill="{bg}"/>'
            f'<path transform="translate({px - x0:.1f} {py - y0:.1f})" fill="{fg}" d="{d}"/>'
        )
        (OUT / f"trayse-logo-{name}.svg").write_text(svg_doc(bw, bh, body, "Trayse"), encoding="utf-8")

    # 3. Monogram "T" for icons and favicons.
    td, (tx0, ty0, tx1, ty1), _ = outline(inst, fbytes, "T", 0)
    tw, th = tx1 - tx0, ty1 - ty0
    size = max(tw, th) / 0.56  # letter fills about 56% of the tile
    ox, oy = (size - tw) / 2 - tx0, (size - th) / 2 - ty0
    radius = size * 0.22
    for name, bg, fg in [("green", GREEN, WHITE), ("green-ink", GREEN, INK), ("ink", INK, GREEN)]:
        body = (
            f'<rect width="{size:.0f}" height="{size:.0f}" rx="{radius:.0f}" fill="{bg}"/>'
            f'<path transform="translate({ox:.1f} {oy:.1f})" fill="{fg}" d="{td}"/>'
        )
        (OUT / f"trayse-icon-{name}.svg").write_text(svg_doc(size, size, body, "Trayse"), encoding="utf-8")

    # Favicon: ink T on green (contrast 9:1), adapts nothing; works on light and dark tabs.
    fav = (
        f'<rect width="{size:.0f}" height="{size:.0f}" rx="{radius:.0f}" fill="{GREEN}"/>'
        f'<path transform="translate({ox:.1f} {oy:.1f})" fill="{INK}" d="{td}"/>'
    )
    (OUT / "favicon.svg").write_text(svg_doc(size, size, fav, "Trayse"), encoding="utf-8")

    # 4. PNG icons rendered from the same outlines.
    def render_icon(px_size: int, bg: str, fg: str, rounded: bool) -> Image.Image:
        scale = 4
        S = px_size * scale
        img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        dr = ImageDraw.Draw(img)
        if rounded:
            dr.rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * 0.22), fill=bg)
        else:
            dr.rectangle([0, 0, S, S], fill=bg)
        k = S / size
        polys = glyph_polygons(inst, "T", k, ox, oy)
        for poly in polys:
            dr.polygon(poly, fill=fg)
        return img.resize((px_size, px_size), Image.LANCZOS)

    render_icon(180, GREEN, INK, False).save(OUT / "apple-touch-icon.png")  # iOS rounds it itself
    render_icon(192, GREEN, INK, False).save(OUT / "icon-192.png")
    render_icon(512, GREEN, INK, False).save(OUT / "icon-512.png")
    ico = render_icon(64, GREEN, INK, True)
    ico.save(OUT / "favicon.ico", sizes=[(16, 16), (32, 32), (48, 48), (64, 64)])
    print("wrote", sorted(p.name for p in OUT.iterdir()))


def glyph_polygons(inst: TTFont, ch: str, k: float, ox: float, oy: float):
    """Flatten a glyph (the T is all straight lines) into polygons in pixel space."""
    from fontTools.pens.recordingPen import RecordingPen

    gs = inst.getGlyphSet()
    name = inst.getBestCmap()[ord(ch)]
    rec = RecordingPen()
    gs[name].draw(TransformPen(rec, (1, 0, 0, -1, 0, 0)))
    polys, cur = [], []
    for op, pts in rec.value:
        if op == "moveTo":
            cur = [pts[0]]
        elif op in ("lineTo", "qCurveTo", "curveTo"):
            cur.extend(pts)
        elif op in ("closePath", "endPath"):
            if cur:
                polys.append([((x + ox) * k, (y + oy) * k) for x, y in cur])
            cur = []
    return polys


if __name__ == "__main__":
    main()
