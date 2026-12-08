#!/usr/bin/env bash
# Torii ISO builder.  Run as root inside a Debian trixie environment
# (use build/podman-build.sh, which sets that up for you).
#
# Pipeline: build Limine -> mmdebstrap -> add backports/i386 -> install package lists -> overlay
#           -> hooks -> squashfs -> xorriso (UEFI ISO, Secure Boot: shim -> systemd-boot, both signed)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=../config/distro.conf
. "$ROOT/config/distro.conf"

WORK="${WORK:-$ROOT/work}"
OUT="${OUT:-$ROOT/out}"
SQUASH_LEVEL="${SQUASH_LEVEL:-15}"      # zstd level: lower = faster build, bigger ISO
ROOTFS="$WORK/rootfs"
ISODIR="$WORK/iso"
ISO_NAME="torii-${DISTRO_VERSION}-${ARCH}.iso"

log()  { printf '\n\033[1;35m==> %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31mERROR: %s\033[0m\n' "$*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "run as root (podman-build.sh does this for you)"
for c in mmdebstrap mksquashfs xorriso curl mkfs.vfat mcopy meson ninja; do
  command -v "$c" >/dev/null || die "missing tool: $c"
done

# ---------- chroot plumbing -------------------------------------------------
MOUNTED=0
mount_chroot() {
  mount --bind /dev "$ROOTFS/dev"
  mount -t devpts devpts "$ROOTFS/dev/pts"
  mount -t proc proc "$ROOTFS/proc"
  mount -t sysfs sysfs "$ROOTFS/sys"
  MOUNTED=1
}
umount_chroot() {
  [ "$MOUNTED" -eq 1 ] || return 0
  for m in sys proc dev/pts dev; do umount -l "$ROOTFS/$m" 2>/dev/null || true; done
  MOUNTED=0
}
trap umount_chroot EXIT

inchroot() {
  chroot "$ROOTFS" env DEBIAN_FRONTEND=noninteractive LC_ALL=C \
    PATH=/usr/sbin:/usr/bin:/sbin:/bin "$@"
}

umount_chroot
rm -rf "$WORK"
mkdir -p "$WORK" "$OUT" "$ROOT/cache"

# ---------- 0. rofi 2.x (Debian has only the X11 1.7): build the pinned release, Wayland only ----
ROFI_TAR="$ROOT/cache/rofi-$ROFI_VERSION.tar.xz"
log "Building rofi $ROFI_VERSION"
if [ ! -f "$ROFI_TAR" ]; then
  curl -fL -o "$ROFI_TAR.part" "https://github.com/davatorium/rofi/releases/download/$ROFI_VERSION/rofi-$ROFI_VERSION.tar.xz"
  mv "$ROFI_TAR.part" "$ROFI_TAR"
fi
echo "$ROFI_SHA256  $ROFI_TAR" | sha256sum -c --quiet || { rm -f "$ROFI_TAR"; die "rofi checksum mismatch"; }
tar -xf "$ROFI_TAR" -C "$WORK"
( cd "$WORK/rofi-$ROFI_VERSION" &&
  meson setup b --prefix=/usr --buildtype=release -Dxcb=disabled -Dwayland=enabled -Dimdkit=false \
    -Dcheck=disabled -Dwindow=false >/dev/null &&
  ninja -C b >/dev/null && DESTDIR="$WORK/rofi-root" meson install -C b >/dev/null ) || die "rofi build failed"

# mpvpaper (video wallpapers for Decorii; not in Debian): pinned tag, checksum-verified
MPVP_TAR="$ROOT/cache/mpvpaper-$MPVPAPER_VERSION.tar.gz"
log "Building mpvpaper $MPVPAPER_VERSION"
if [ ! -f "$MPVP_TAR" ]; then
  curl -fL -o "$MPVP_TAR.part" "https://github.com/GhostNaN/mpvpaper/archive/refs/tags/$MPVPAPER_VERSION.tar.gz"
  mv "$MPVP_TAR.part" "$MPVP_TAR"
fi
echo "$MPVPAPER_SHA256  $MPVP_TAR" | sha256sum -c --quiet || { rm -f "$MPVP_TAR"; die "mpvpaper checksum mismatch"; }
tar -xzf "$MPVP_TAR" -C "$WORK"
( cd "$WORK/mpvpaper-$MPVPAPER_VERSION" && meson setup b --prefix=/usr --buildtype=release >/dev/null &&
  ninja -C b >/dev/null && DESTDIR="$WORK/apps-root" meson install -C b >/dev/null ) || die "mpvpaper build failed"

# Torii apps (Rust workspace in apps/), built with Debian's own toolchain; cache/ keeps crates + objects
log "Building Torii apps"
( cd "$ROOT/apps" && CARGO_HOME="$ROOT/cache/cargo" CARGO_TARGET_DIR="$ROOT/cache/cargo-target" \
  cargo build --release --locked ) || die "Torii apps build failed"
install -Dm755 "$ROOT/cache/cargo-target/release/termii" "$WORK/apps-root/usr/lib/torii/termii-app"
install -Dm755 "$ROOT/cache/cargo-target/release/decorii" "$WORK/apps-root/usr/local/bin/decorii"
install -Dm755 "$ROOT/cache/cargo-target/release/storii" "$WORK/apps-root/usr/local/bin/storii"
install -Dm755 "$ROOT/cache/cargo-target/release/torii-setup" "$WORK/apps-root/usr/local/bin/torii-setup"
for app in mendii memorii gamii tunii; do install -Dm755 "$ROOT/cache/cargo-target/release/$app" "$WORK/apps-root/usr/local/bin/$app"; done

# ---------- 1. bootstrap ----------------------------------------------------
log "Bootstrapping Debian $SUITE ($ARCH)"
mmdebstrap --mode=root --variant=minbase --architectures="$ARCH" \
  --components="$COMPONENTS" --include=ca-certificates,gnupg,apt-utils \
  "$SUITE" "$ROOTFS" "$MIRROR"

mount_chroot
printf '#!/bin/sh\nexit 101\n' > "$ROOTFS/usr/sbin/policy-rc.d"
chmod 755 "$ROOTFS/usr/sbin/policy-rc.d"           # don't start services in the chroot
cp /etc/resolv.conf "$ROOTFS/etc/resolv.conf"

# ---------- 2. apt sources: updates + security + backports + i386 -----------
log "Configuring apt (backports + i386)"
rm -f "$ROOTFS/etc/apt/sources.list" "$ROOTFS/etc/apt/sources.list.d/debian.sources"
cat > "$ROOTFS/etc/apt/sources.list.d/debian.sources" <<EOF
Types: deb
URIs: $MIRROR
Suites: $SUITE ${SUITE}-updates ${SUITE}-backports
Components: $COMPONENTS
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: $SECURITY_MIRROR
Suites: ${SUITE}-security
Components: $COMPONENTS
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
EOF
# Prefer newer kernel + Mesa + firmware from backports (needs to exist BEFORE the first install).
# Pins without an arch suffix only match amd64; Steam needs the same Mesa as :i386 too.
cat > "$ROOTFS/etc/apt/preferences.d/torii-backports" <<EOF
Package: linux-* mesa-* libgl1-mesa-dri libglx-mesa0 libegl-mesa0 libgbm1 libvulkan1 firmware-* mesa-*:i386 libgl1-mesa-dri:i386 libglx-mesa0:i386 libegl-mesa0:i386 libgbm1:i386 libvulkan1:i386
Pin: release n=${SUITE}-backports
Pin-Priority: 600

Package: hyprland* hypr* libhypr* libaquamarine* aquamarine* xdg-desktop-portal-hyprland
Pin: release n=${SUITE}-backports
Pin-Priority: 600
EOF
# NVIDIA's repo (pinned keyring package; pin file keeps it to driver packages only)
NV_DEB="$ROOT/cache/${NVIDIA_KEYRING_URL##*/}"
if [ ! -f "$NV_DEB" ]; then curl -fL -o "$NV_DEB.part" "$NVIDIA_KEYRING_URL"; mv "$NV_DEB.part" "$NV_DEB"; fi
echo "$NVIDIA_KEYRING_SHA256  $NV_DEB" | sha256sum -c --quiet || { rm -f "$NV_DEB"; die "NVIDIA keyring checksum mismatch"; }
cp "$NV_DEB" "$ROOTFS/tmp/cuda-keyring.deb"
inchroot dpkg -i /tmp/cuda-keyring.deb
install -D -m644 "$ROOT/overlay/etc/apt/preferences.d/torii-nvidia" "$ROOTFS/etc/apt/preferences.d/torii-nvidia"
inchroot dpkg --add-architecture i386
inchroot apt-get update

# ---------- 3. packages -----------------------------------------------------
cp "$ROOT/build/chroot-install.sh" "$ROOTFS/tmp/chroot-install.sh"
for L in $PACKAGE_LISTS; do
  f="$ROOT/config/packages/$L.list"
  [ -f "$f" ] || die "missing package list: $f"
  recs=no; case " $RECOMMENDS_LISTS " in *" $L "*) recs=yes ;; esac
  target=""; case " ${BACKPORTS_LISTS:-} " in *" $L "*) target="${SUITE}-backports" ;; esac
  log "Installing package list: $L (recommends: $recs${target:+, from $target})"
  cp "$f" "$ROOTFS/tmp/$L.list"
  inchroot env APT_TARGET="$target" bash /tmp/chroot-install.sh "/tmp/$L.list" "$recs"
  # systemd-resolved swaps resolv.conf for a symlink to a stub that isn't running in the chroot
  [ -L "$ROOTFS/etc/resolv.conf" ] && { rm -f "$ROOTFS/etc/resolv.conf"; cp /etc/resolv.conf "$ROOTFS/etc/resolv.conf"; }
done

# ---------- 4. pre-hooks, overlay, post-hooks -------------------------------
mkdir -p "$ROOTFS/tmp/hooks"
cp "$ROOT"/build/hooks/*.sh "$ROOTFS/tmp/hooks/"
cp "$ROOT/config/distro.conf" "$ROOTFS/tmp/distro.conf"

run_hooks() {
  for h in "$ROOT"/build/hooks/"$1"-*.sh; do
    [ -e "$h" ] || continue
    log "Hook: $(basename "$h")"
    inchroot bash "/tmp/hooks/$(basename "$h")"
  done
}
run_hooks pre
log "Copying overlay"
# root:root, never the host user's uid: otherwise the first user on every install would own /etc and /usr
cp -a --no-preserve=ownership "$ROOT/overlay/." "$ROOTFS/"
cp -a --no-preserve=ownership "$WORK/rofi-root/." "$ROOTFS/"   # rofi 2.x built in step 0
cp -a --no-preserve=ownership "$WORK/apps-root/." "$ROOTFS/"   # Torii apps built in step 0
chmod 755 "$ROOTFS"/usr/local/bin/* 2>/dev/null || true
# Limine for the installed system (the installer and torii-update use these)
run_hooks post

# ---------- 5. clean up -----------------------------------------------------
log "Cleaning chroot"
inchroot apt-get clean
rm -rf "$ROOTFS"/var/lib/apt/lists/* "$ROOTFS"/tmp/* "$ROOTFS"/var/cache/apt/*.bin
rm -f "$ROOTFS/usr/sbin/policy-rc.d" "$ROOTFS/etc/resolv.conf"
ln -s ../run/systemd/resolve/stub-resolv.conf "$ROOTFS/etc/resolv.conf"   # all DNS goes through systemd-resolved
# dkms made a module-signing key during the build: never ship one private key to every install
# (each machine makes its own on its next driver build)
rm -f "$ROOTFS"/var/lib/dkms/mok.key "$ROOTFS"/var/lib/dkms/mok.pub
# safety net: the image must have no files owned by a normal user (uid 1000-59999)
bad="$(find "$ROOTFS" -xdev \( -uid +999 -a -uid -60000 \) -print -quit)"
[ -z "$bad" ] || die "file owned by a normal user in the image: ${bad#$ROOTFS}"
# safety net: the installer's apt remove fails the whole install if it names a package the image lacks
for p in $(sed -n "s/^ *- '\(.*\)'$/\1/p" "$ROOTFS/etc/calamares/modules/packages.conf"); do
  inchroot dpkg -s "$p" >/dev/null 2>&1 || die "packages.conf removes '$p', which is not installed"
done
: > "$ROOTFS/etc/machine-id"
rm -f "$ROOTFS/var/lib/dbus/machine-id"

KERNEL="$(ls -v "$ROOTFS"/boot/vmlinuz-* | tail -n1)"
KVER="${KERNEL##*/vmlinuz-}"
INITRD="$ROOTFS/boot/initrd.img-$KVER"
[ -f "$INITRD" ] || die "no initrd for $KVER (did update-initramfs run?)"
umount_chroot

# ---------- 6. squashfs + ISO tree -----------------------------------------
log "Building squashfs (zstd level $SQUASH_LEVEL) for kernel $KVER"
mkdir -p "$ISODIR/live"
mksquashfs "$ROOTFS" "$ISODIR/live/filesystem.squashfs" \
  -comp zstd -Xcompression-level "$SQUASH_LEVEL" -b 1M -noappend

# UEFI boot partition (FAT): signed shim -> signed systemd-boot -> Debian-signed kernel. Boots with
# Secure Boot ON, so nobody has to change firmware settings. systemd-boot can only read this FAT
# image, so the kernel + initrd live in it. (UEFI only: Torii doesn't support legacy BIOS.)
log "Building the UEFI boot image"
ESPDIR="$WORK/esp"
mkdir -p "$ESPDIR/EFI/BOOT" "$ESPDIR/loader/entries" "$ESPDIR/live"
cp "$ROOTFS/usr/lib/shim/shimx64.efi.signed" "$ESPDIR/EFI/BOOT/BOOTX64.EFI"
cp "$ROOTFS/usr/lib/shim/mmx64.efi.signed" "$ESPDIR/EFI/BOOT/mmx64.efi"
cp "$ROOTFS/usr/lib/systemd/boot/efi/systemd-bootx64.efi.signed" "$ESPDIR/EFI/BOOT/grubx64.efi"   # shim starts grubx64.efi
cp "$KERNEL" "$ESPDIR/live/vmlinuz"
cp "$INITRD" "$ESPDIR/live/initrd.img"
# nox11autologin: no display-manager autologin from live-config (Torii logs in on tty1, see post-10)
LIVE="boot=live components nox11autologin username=$LIVE_USER"
printf 'default live.conf\ntimeout 5\neditor no\nconsole-mode keep\n' > "$ESPDIR/loader/loader.conf"
live_entry() {  # live_entry <file> <title> <sort-key> <options>
  printf 'title     %s\nsort-key  %s\nlinux     /live/vmlinuz\ninitrd    /live/initrd.img\noptions   %s\n' \
    "$2" "$3" "$4" > "$ESPDIR/loader/entries/$1.conf"
}
live_entry live    "$DISTRO_NAME $DISTRO_VERSION (Live)" a "$LIVE quiet"
live_entry safe    "$DISTRO_NAME $DISTRO_VERSION (Live, safe graphics: black screen? pick this)" b "$LIVE nomodeset"
live_entry toram   "$DISTRO_NAME $DISTRO_VERSION (Live, load into RAM: faster, USB can be unplugged)" c "$LIVE toram quiet"
# The FAT image goes inside the ISO tree too: firmware boots it as the El Torito image (DVD/VM),
# and the same file is appended as a GPT EFI partition for USB sticks.
ESPIMG="$ISODIR/boot/efiboot.img"
mkdir -p "$ISODIR/boot"
size_kb=$(( $(du -sk "$ESPDIR" | cut -f1) + 8192 ))
rm -f "$ESPIMG"; mkfs.vfat -C -n TORII_EFI "$ESPIMG" "$size_kb" >/dev/null
mcopy -s -i "$ESPIMG" "$ESPDIR"/* ::/

log "Writing ISO"
xorriso -as mkisofs -iso-level 3 -R -J -V TORII \
  -e boot/efiboot.img -no-emul-boot \
  -append_partition 2 0xef "$ESPIMG" -isohybrid-gpt-basdat \
  -o "$OUT/$ISO_NAME" "$ISODIR" 2>&1 | tail -n 3
( cd "$OUT" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256" )
log "Done: $OUT/$ISO_NAME  ($(du -h "$OUT/$ISO_NAME" | cut -f1))"
