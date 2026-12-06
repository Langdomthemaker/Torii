#!/usr/bin/env bash
# Render Torii's SVG sources to the PNGs the OS needs.
# Needs: rsvg-convert (librsvg2-bin) and ImageMagick. Run from anywhere.
set -euo pipefail
cd "$(dirname "$0")"
OUT=../overlay/usr/share/torii/branding

# Your AI-generated logo (branding/logo.png, square, ideally 1024x1024) is used if present.
for s in 16 24 32 48 64 128 256 512; do
  if [ -f logo.png ]; then
    convert logo.png -resize "${s}x${s}" -background none -gravity center -extent "${s}x${s}" "$OUT/icons/torii-$s.png"
  else
    rsvg-convert -w "$s" -h "$s" logo.svg -o "$OUT/icons/torii-$s.png"
  fi
done
[ -f logo.png ] && cp logo.png "$OUT/"
cp logo.svg wordmark.svg lockup.svg wallpaper.svg "$OUT/"
rsvg-convert -w 3840 -h 2160 wallpaper.svg -o "$OUT/wallpaper-4k.png"
convert "$OUT/wallpaper-4k.png" -resize 1920x1080 -quality 92 "$OUT/wallpaper-1080p.jpg"
convert "$OUT/wallpaper-4k.png" -resize 1920x1080 "$OUT/grub-background.png"
echo "branding rendered -> $OUT"
