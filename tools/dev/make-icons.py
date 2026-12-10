#!/usr/bin/env python3
"""Torii app icons: one flat rounded tile per app, one simple white glyph. Run from the repo root; writes every copy."""
import subprocess, shutil, os
W = 'fill="none" stroke="#fff" stroke-width="30" stroke-linecap="round" stroke-linejoin="round"'
ICONS = {
 "storii":  ("#f08a1c", f'<path d="M150 204h212l14 190a24 24 0 0 1-24 26H160a24 24 0 0 1-24-26z" {W}/><path d="M200 204v-24a56 56 0 0 1 112 0v24" {W}/>'),
 "decorii": ("#18b8a4", f'<rect x="120" y="136" width="272" height="240" rx="30" {W}/><circle cx="204" cy="220" r="22" fill="#fff"/><path d="M136 352l92-92 56 56 40-40 72 72" {W}/>'),
 "mendii":  ("#e5484d", f'<path d="M104 268h72l36-92 56 164 32-72h108" {W}/>'),
 "gamii":   ("#35b85a", f'<path d="M168 188h176a76 76 0 0 1 74 94l-12 50a40 40 0 0 1-68 16l-24-30H198l-24 30a40 40 0 0 1-68-16l-12-50a76 76 0 0 1 74-94z" {W}/><path d="M190 232v48M166 256h48" {W}/><circle cx="318" cy="244" r="9" fill="#fff"/><circle cx="350" cy="268" r="9" fill="#fff"/>'),
 "tunii":   ("#3b82f0", f'<path d="M132 176h248M132 256h248M132 336h248" {W}/><circle cx="196" cy="176" r="30" fill="#3b82f0" stroke="#fff" stroke-width="30"/><circle cx="316" cy="256" r="30" fill="#3b82f0" stroke="#fff" stroke-width="30"/><circle cx="224" cy="336" r="30" fill="#3b82f0" stroke="#fff" stroke-width="30"/>'),
 "termii":  ("#2b2f3a", f'<path d="M140 188l96 76-96 76" {W}/><path d="M270 346h110" {W}/>'),
 "portii":  ("#e8457c", f'<path d="M256 120v190M190 250l66 66 66-66" {W}/><path d="M136 352v18a22 22 0 0 0 22 22h196a22 22 0 0 0 22-22v-18" {W}/>'),
}
for name, (bg, glyph) in ICONS.items():
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512"><title>{name.capitalize()}</title>\n<rect x="16" y="16" width="480" height="480" rx="112" fill="{bg}"/>\n{glyph}\n</svg>\n'
    dests = [f"apps/{name}/web/icon.svg"]
    if name != "portii": dests.append(f"overlay/usr/share/icons/hicolor/scalable/apps/{name}.svg")
    else: dests.append("apps/storii/web/torii/portii.svg")
    for d in dests: open(d, "w").write(svg)
    png = f"apps/{name}/icons/icon.png"
    if os.path.exists(png): subprocess.run(["magick", "-background", "none", f"apps/{name}/web/icon.svg", "-resize", "512x512", png], check=True)
