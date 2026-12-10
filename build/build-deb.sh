#!/usr/bin/env bash
# Builds everything Torii compiles itself (rofi 2.x, mpvpaper, awww, the Torii apps) and packs it, plus
# overlay/usr, into ONE package: torii-desktop. The ISO installs it, and the Torii apt repo serves newer
# versions of it, so installed PCs get new apps and fixes through torii-update.
#   Runs inside the Debian build container (build/podman-build.sh does that; `podman-build.sh deb` = just this).
#   Output: $OUT/debs/torii-desktop_<version>_amd64.deb
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=../config/distro.conf
. "$ROOT/config/distro.conf"
OUT="${OUT:-$ROOT/out}"
WORK="${WORK:-$ROOT/work}/deb"
PKG="$WORK/root"
log()  { printf '\n\033[1;35m==> %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31mERROR: %s\033[0m\n' "$*" >&2; exit 1; }
rm -rf "$WORK"; mkdir -p "$WORK" "$OUT/debs" "$ROOT/cache"

# fetch <url> <sha256> <file in cache/>: pinned downloads, checked every build
fetch() {
  local f="$ROOT/cache/$3"
  [ -f "$f" ] || { curl -fL -o "$f.part" "$1" && mv "$f.part" "$f"; }
  echo "$2  $f" | sha256sum -c --quiet || { rm -f "$f"; die "checksum mismatch: $3"; }
}

# rofi 2.x (Debian has only the X11 1.7): the pinned release, Wayland only
log "Building rofi $ROFI_VERSION"
fetch "https://github.com/davatorium/rofi/releases/download/$ROFI_VERSION/rofi-$ROFI_VERSION.tar.xz" "$ROFI_SHA256" "rofi-$ROFI_VERSION.tar.xz"
tar -xf "$ROOT/cache/rofi-$ROFI_VERSION.tar.xz" -C "$WORK"
( cd "$WORK/rofi-$ROFI_VERSION" &&
  meson setup b --prefix=/usr --buildtype=release -Dxcb=disabled -Dwayland=enabled -Dimdkit=false \
    -Dcheck=disabled -Dwindow=false >/dev/null &&
  ninja -C b >/dev/null && DESTDIR="$PKG" meson install -C b >/dev/null ) || die "rofi build failed"

# mpvpaper (video wallpapers for Decorii; not in Debian)
log "Building mpvpaper $MPVPAPER_VERSION"
fetch "https://github.com/GhostNaN/mpvpaper/archive/refs/tags/$MPVPAPER_VERSION.tar.gz" "$MPVPAPER_SHA256" "mpvpaper-$MPVPAPER_VERSION.tar.gz"
tar -xzf "$ROOT/cache/mpvpaper-$MPVPAPER_VERSION.tar.gz" -C "$WORK"
( cd "$WORK/mpvpaper-$MPVPAPER_VERSION" && meson setup b --prefix=/usr --buildtype=release >/dev/null &&
  ninja -C b >/dev/null && DESTDIR="$PKG" meson install -C b >/dev/null ) || die "mpvpaper build failed"

# awww (Iridium Shell's wallpaper daemon; not in Debian). Needs Rust 1.89, Debian has 1.85: a pinned rustup
# installs that toolchain (rustup checks its hashes) into cache/ on the build machine only.
log "Building awww $AWWW_VERSION"
fetch "https://codeberg.org/LGFae/awww/archive/v$AWWW_VERSION.tar.gz" "$AWWW_SHA256" "awww-$AWWW_VERSION.tar.gz"
fetch "https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/x86_64-unknown-linux-gnu/rustup-init" "$RUSTUP_SHA256" "rustup-init"
mkdir -p "$WORK/rustup-bin"; install -m755 "$ROOT/cache/rustup-init" "$WORK/rustup-bin/rustup-init"   # rustup goes by its file name
export RUSTUP_HOME="$ROOT/cache/rustup"; RCARGO="$ROOT/cache/rustup-cargo"
CARGO_HOME="$RCARGO" "$WORK/rustup-bin/rustup-init" -y -q --profile minimal --default-toolchain "$AWWW_RUST" --no-modify-path >/dev/null
tar -xzf "$ROOT/cache/awww-$AWWW_VERSION.tar.gz" -C "$WORK"
( cd "$WORK/awww" && CARGO_HOME="$RCARGO" CARGO_TARGET_DIR="$ROOT/cache/awww-target" \
  "$RCARGO/bin/cargo" +"$AWWW_RUST" build --release --locked -q ) || die "awww build failed"
for b in awww awww-daemon; do install -Dm755 "$ROOT/cache/awww-target/release/$b" "$PKG/usr/local/bin/$b"; done
unset RUSTUP_HOME

# Torii apps (Rust workspace in apps/), Debian's own toolchain; cache/ keeps crates + objects
log "Building Torii apps"
( cd "$ROOT/apps" && CARGO_HOME="$ROOT/cache/cargo" CARGO_TARGET_DIR="$ROOT/cache/cargo-target" \
  cargo build --release --locked ) || die "Torii apps build failed"
install -Dm755 "$ROOT/cache/cargo-target/release/termii" "$PKG/usr/lib/torii/termii-app"
for app in decorii storii mendii gamii tunii; do install -Dm755 "$ROOT/cache/cargo-target/release/$app" "$PKG/usr/local/bin/$app"; done

# ---------- the package ----------
VER="$DISTRO_VERSION.$(date -u +%Y%m%d%H%M)"   # each build is newer than the last
log "Packing torii-desktop $VER"
# overlay/usr = Torii's scripts, data, icons, app entries and the repo key; os-release belongs to base-files
cp -a --no-preserve=ownership "$ROOT/overlay/usr/." "$PKG/usr/"
rm -f "$PKG/usr/lib/os-release"
chmod 755 "$PKG"/usr/local/bin/* "$PKG"/usr/sbin/*
# where updates come from + the pin that limits that source to torii-* packages (conffiles: your edits stay)
CONFS="etc/apt/sources.list.d/torii.sources etc/apt/preferences.d/torii-repo etc/apt/apt.conf.d/52torii-unattended etc/apt/sources.list.d/librewolf.sources etc/apt/preferences.d/torii-librewolf"
for f in $CONFS; do install -Dm644 "$ROOT/overlay/$f" "$PKG/$f"; done
mkdir -p "$PKG/DEBIAN"
for f in $CONFS; do echo "/$f"; done > "$PKG/DEBIAN/conffiles"
printf '#!/bin/sh\n[ "$1" = configure ] || exit 0; torii-keyboard-sync || true; torii-splash-setup || true\n' > "$PKG/DEBIAN/postinst"; chmod 755 "$PKG/DEBIAN/postinst"
cat > "$PKG/DEBIAN/control" <<CONTROL
Package: torii-desktop
Version: $VER
Architecture: $ARCH
Maintainer: Torii <Langdomthemaker@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$PKG" | cut -f1)
Depends: libwebkit2gtk-4.1-0, libmpv2, liblz4-1, libxxhash0, libcairo2, libpango-1.0-0, libpangocairo-1.0-0, libgdk-pixbuf-2.0-0, libwayland-client0, libwayland-cursor0, libxkbcommon0, xdg-utils, iproute2, systemd-timesyncd, plymouth, plymouth-themes, qt6-wayland
Section: misc
Priority: optional
Homepage: https://github.com/Langdomthemaker/Torii
Description: Torii's apps and tools
 Storii, Decorii, Mendii, Gamii, Tunii and Termii, the torii-* commands, rofi 2.x,
 mpvpaper and awww, plus the Torii update source. Updates arrive through torii-update.
CONTROL
DEB="$OUT/debs/torii-desktop_${VER}_$ARCH.deb"
dpkg-deb --root-owner-group -Zxz --build "$PKG" "$DEB" >/dev/null
log "Built $DEB ($(du -h "$DEB" | cut -f1))"
