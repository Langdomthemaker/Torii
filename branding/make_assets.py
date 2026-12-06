#!/usr/bin/env python3
"""Generate Torii's derived SVG assets (wordmark, lockup, wallpaper).

Needs: fontTools, and Fira Sans Light (OFL licence) to turn text into outlines,
so the finished SVGs do not depend on any font being installed.

Usage: make_assets.py [path/to/FiraSans-Light.ttf]
"""
import random
import re
import sys
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
FONT = sys.argv[1] if len(sys.argv) > 1 else (
    "/usr/share/fonts/truetype/google-fonts/ofl/firasans/FiraSans-Light.ttf")

from fontTools.pens.transformPen import TransformPen

WORD, SIZE, TRACK = "TORII", 120, 46


def _word_width():
    font = TTFont(FONT)
    gs, cmap = font.getGlyphSet(), font.getBestCmap()
    scale = SIZE / font["head"].unitsPerEm
    return sum(gs[cmap[ord(c)]].width * scale for c in WORD) + TRACK * (len(WORD) - 1)


W = _word_width()
GRAD = ('<linearGradient id="wm" gradientUnits="userSpaceOnUse" x1="0" y1="0" '
        f'x2="{W:.1f}" y2="0"><stop offset="0" stop-color="#2f3437"/>'
        '<stop offset="1" stop-color="#4b5a5e"/></linearGradient>')


def text_paths(text, size, tracking):
    """Return (svg path elements, total width, cap height) with y baseline at 0."""
    font = TTFont(FONT)
    gs = font.getGlyphSet()
    cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm
    scale = size / upm
    x = 0.0
    out = []
    for ch in text:
        name = cmap[ord(ch)]
        pen = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}")
        # font y is up, SVG y is down -> flip; offset baked in so the gradient flows across the word
        gs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, x, 0)))
        out.append(f'<path d="{pen.getCommands()}"/>')
        x += gs[name].width * scale + tracking
    return "".join(out), x - tracking, size * 0.7


def logo_inner():
    """The AI-generated branding/logo.png wins if present; otherwise the placeholder logo.svg."""
    png = HERE / "logo.png"
    if png.exists():
        import base64
        b64 = base64.b64encode(png.read_bytes()).decode()
        return (f'<image width="512" height="512" preserveAspectRatio="xMidYMid meet" '
                f'href="data:image/png;base64,{b64}" xlink:href="data:image/png;base64,{b64}"/>')
    svg = (HERE / "logo.svg").read_text()
    return re.sub(r"^<svg[^>]*>|</svg>\s*$", "", svg.strip(), flags=re.S)


def wordmark():
    paths, w, _ = text_paths("TORII", 120, 14)
    (HERE / "wordmark.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-10 -110 {w + 20:.0f} 140">'
        f'<title>Torii</title><defs>{GRAD}</defs><g fill="url(#wm)">{paths}</g></svg>\n')
    return w


def lockup():
    paths, w, _ = text_paths("TORII", 120, 14)
    total = 512 + 24 + w + 24
    (HERE / "lockup.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {total:.0f} 512">'
        f'<title>Torii</title><defs>{GRAD}</defs>'
        f'<svg x="0" y="0" width="512" height="512" viewBox="0 0 512 512">{logo_inner()}</svg>'
        f'<g transform="translate({512 + 24},{256 + 42})" fill="url(#wm)">{paths}</g></svg>\n')


def wallpaper(w=3840, h=2160):
    """Calm white: paper sky, soft sun, layered misty hills, still water."""
    rnd = random.Random(7)  # fixed seed -> identical wallpaper every build
    water = int(h * 0.72)
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {w} {h}" width="{w}" height="{h}">',
        '<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#fbfaf7"/><stop offset="1" stop-color="#ece8df"/></linearGradient>'
        '<linearGradient id="water" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#e2e6e3"/><stop offset="1" stop-color="#f4f2ec"/></linearGradient>'
        f'{GRAD}</defs>',
        f'<rect width="{w}" height="{h}" fill="url(#sky)"/>',
    ]
    # misty hill layers, back (lightest) to front
    for i, (col, op, base, amp) in enumerate([
            ("#c9d3d6", 0.55, 0.58, 0.07), ("#b3c2c0", 0.55, 0.63, 0.06), ("#94aaa3", 0.45, 0.68, 0.045)]):
        pts = [f"0,{water}"]
        x = 0
        y0 = h * base
        while x <= w:
            pts.append(f"{x:.0f},{y0 - rnd.uniform(0, 1) * h * amp:.0f}")
            x += w / 9
        pts.append(f"{w},{water}")
        d = "M" + " L".join(pts) + " Z"
        parts.append(f'<path d="{d}" fill="{col}" opacity="{op}" stroke-linejoin="round"/>')
    parts.append(f'<rect x="0" y="{water}" width="{w}" height="{h - water}" fill="url(#water)"/>')
    for i in range(7):  # soft ripples
        yy = water + 260 + i * 46
        ww = rnd.uniform(0.15, 0.4) * w
        parts.append(f'<rect x="{(w - ww) / 2:.0f}" y="{yy:.0f}" width="{ww:.0f}" height="3" rx="1.5" fill="#b3c2c0" opacity="0.5"/>')
    size = 760
    parts.append(f'<svg x="{(w - size) / 2:.0f}" y="{h * 0.36 - size / 2:.0f}" width="{size}" height="{size}" viewBox="0 0 512 512">{logo_inner()}</svg>')
    paths, tw, _ = text_paths(WORD, SIZE, TRACK)
    s = 1.0
    parts.append(f'<g transform="translate({(w - tw * s) / 2:.0f},{water + 170}) scale({s})" fill="url(#wm)" opacity="0.9">{paths}</g>')
    parts.append("</svg>")
    (HERE / "wallpaper.svg").write_text("\n".join(parts) + "\n")


if __name__ == "__main__":
    wordmark()
    lockup()
    wallpaper()
    print("wrote wordmark.svg lockup.svg wallpaper.svg")
