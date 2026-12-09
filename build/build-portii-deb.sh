#!/usr/bin/env bash
# torii-portii: Portii (Torii's Switch game library) + the Sinch it runs. Optional: people add it from Storii.
#   Needs cache/sinch from tools/portii-sinch-snapshot.sh (run on the host first). Runs in the build container,
#   after build-deb.sh built the apps workspace. Output: $OUT/debs/torii-portii_<version>_amd64.deb
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/config/distro.conf"
OUT="${OUT:-$ROOT/out}"
WORK="${WORK:-$ROOT/work}/portii"
PKG="$WORK/root"
die() { printf '\033[1;31mERROR: %s\033[0m\n' "$*" >&2; exit 1; }
SINCH="$ROOT/cache/sinch"
[ -f "$SINCH/sinch.py" ] || die "no Sinch in $SINCH: run tools/portii-sinch-snapshot.sh first"
BIN="$ROOT/cache/cargo-target/release/portii"
[ -x "$BIN" ] || ( cd "$ROOT/apps" && CARGO_HOME="$ROOT/cache/cargo" CARGO_TARGET_DIR="$ROOT/cache/cargo-target" cargo build --release --locked -p portii ) \
  || die "Portii build failed"
rm -rf "$WORK"; mkdir -p "$PKG/DEBIAN" "$OUT/debs"
install -Dm755 "$BIN" "$PKG/usr/local/bin/portii"
mkdir -p "$PKG/usr/lib/portii" && cp -a --no-preserve=ownership "$SINCH" "$PKG/usr/lib/portii/sinch"
install -Dm644 "$ROOT/apps/portii/pkg/portii.desktop" "$PKG/usr/share/applications/portii.desktop"
install -Dm644 "$ROOT/apps/portii/web/icon.svg" "$PKG/usr/share/icons/hicolor/scalable/apps/portii.svg"
VER="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/apps/portii/Cargo.toml" | head -1)+sinch$(cat "$SINCH/COMMIT").$(date -u +%Y%m%d%H%M)"
cat > "$PKG/DEBIAN/control" <<CONTROL
Package: torii-portii
Version: $VER
Architecture: $ARCH
Maintainer: Torii <Langdomthemaker@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$PKG" | cut -f1)
Depends: torii-desktop, libwebkit2gtk-4.1-0, python3, python3-cryptography, clang, lld, llvm, libvulkan-dev, libavcodec-dev, libsdl2-2.0-0, libpulse0
Section: games
Priority: optional
Homepage: https://github.com/Langdomthemaker/Torii
Description: Play Switch games you dumped from your own console, as PC games (beta)
 Portii turns a game dump into a PC program once with Sinch, Torii's Switch-to-PC recompiler, then plays it.
 Saves are kept per game. Many games don't work yet.
CONTROL
DEB="$OUT/debs/torii-portii_${VER}_$ARCH.deb"
dpkg-deb --root-owner-group -Zxz --build "$PKG" "$DEB" >/dev/null
echo "Built $DEB ($(du -h "$DEB" | cut -f1))"
