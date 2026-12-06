#!/usr/bin/env python3
"""Generate Torii's derived SVG assets (wordmark, lockup). The wallpaper is branding/wallpaper.jpg.

Needs: fontTools, and Fira Sans Light (OFL licence) to turn text into outlines,
so the finished SVGs do not depend on any font being installed.

Usage: make_assets.py [path/to/FiraSans-Light.ttf]
"""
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


if __name__ == "__main__":
    wordmark()
    lockup()
    print("wrote wordmark.svg lockup.svg")
