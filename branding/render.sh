#!/usr/bin/env bash
# Render Torii's SVG sources to the PNGs the OS needs.
# Needs: rsvg-convert (librsvg2-bin) and ImageMagick. Run from anywhere.
set -euo pipefail
cd "$(dirname "$0")"
OUT=../overlay/usr/share/torii/branding

# Your AI-generated logo (branding/logo.png, square, ideally 1024x1024) is used if present.
for s in 16 24 32 48 64 128 256 512; do
  if [ -f logo.png ]; then
    magick logo.png -resize "${s}x${s}" -background none -gravity center -extent "${s}x${s}" "$OUT/icons/torii-$s.png"
  else
    rsvg-convert -w "$s" -h "$s" logo.svg -o "$OUT/icons/torii-$s.png"
  fi
done
[ -f logo.png ] && cp logo.png "$OUT/"
# logo.svg changed? Run make_assets.py first so wordmark/lockup match.
cp logo.svg wordmark.svg lockup.svg "$OUT/"
# The one wallpaper: the torii photo, on the desktop and (resized) in the Limine boot menu
cp wallpaper.jpg "$OUT/wallpaper.jpg"
# Boot menu (Limine) background: same picture at 1080p
magick "$OUT/wallpaper.jpg" -resize 1920x1080^ -gravity center -extent 1920x1080 "$OUT/boot-background.png"
echo "branding rendered -> $OUT"
