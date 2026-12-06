#!/usr/bin/env bash
# Torii ISO builder.  Run as root inside a Debian trixie environment
# (use build/podman-build.sh, which sets that up for you).
#
# Pipeline: mmdebstrap -> add backports/i386 -> install package lists -> copy overlay
#           -> run hooks -> squashfs -> grub-mkrescue (hybrid BIOS+UEFI ISO)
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
for c in mmdebstrap mksquashfs grub-mkrescue xorriso; do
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

# ---------- 1. bootstrap ----------------------------------------------------
log "Bootstrapping Debian $SUITE ($ARCH)"
umount_chroot
rm -rf "$WORK"
mkdir -p "$WORK" "$OUT"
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
cp -a "$ROOT/overlay/." "$ROOTFS/"
chmod 755 "$ROOTFS"/usr/local/bin/* 2>/dev/null || true
run_hooks post

# ---------- 5. clean up -----------------------------------------------------
log "Cleaning chroot"
inchroot apt-get clean
rm -rf "$ROOTFS"/var/lib/apt/lists/* "$ROOTFS"/tmp/* "$ROOTFS"/var/cache/apt/*.bin
rm -f "$ROOTFS/usr/sbin/policy-rc.d" "$ROOTFS/etc/resolv.conf"
: > "$ROOTFS/etc/machine-id"
rm -f "$ROOTFS/var/lib/dbus/machine-id"

KERNEL="$(ls -v "$ROOTFS"/boot/vmlinuz-* | tail -n1)"
KVER="${KERNEL##*/vmlinuz-}"
INITRD="$ROOTFS/boot/initrd.img-$KVER"
[ -f "$INITRD" ] || die "no initrd for $KVER (did update-initramfs run?)"
umount_chroot

# ---------- 6. squashfs + ISO tree -----------------------------------------
log "Building squashfs (zstd level $SQUASH_LEVEL) for kernel $KVER"
mkdir -p "$ISODIR/live" "$ISODIR/boot/grub"
cp "$KERNEL" "$ISODIR/live/vmlinuz"
cp "$INITRD" "$ISODIR/live/initrd.img"
mksquashfs "$ROOTFS" "$ISODIR/live/filesystem.squashfs" \
  -comp zstd -Xcompression-level "$SQUASH_LEVEL" -b 1M -noappend

cp "$ROOT/overlay/usr/share/torii/branding/grub-background.png" "$ISODIR/boot/grub/background.png"
cat > "$ISODIR/boot/grub/grub.cfg" <<EOF
set default=0
set timeout=6
insmod all_video
insmod gfxterm
insmod png
set gfxmode=auto
terminal_output gfxterm
background_image /boot/grub/background.png
set menu_color_normal=black/light-gray
set menu_color_highlight=white/dark-gray

menuentry "$DISTRO_NAME $DISTRO_VERSION (Live)" {
  linux /live/vmlinuz boot=live components quiet username=$LIVE_USER
  initrd /live/initrd.img
}
menuentry "$DISTRO_NAME $DISTRO_VERSION (Live, safe graphics)" {
  linux /live/vmlinuz boot=live components nomodeset username=$LIVE_USER
  initrd /live/initrd.img
}
menuentry "$DISTRO_NAME $DISTRO_VERSION (Live, load into RAM)" {
  linux /live/vmlinuz boot=live components toram quiet username=$LIVE_USER
  initrd /live/initrd.img
}
EOF

log "Writing ISO"
grub-mkrescue -o "$OUT/$ISO_NAME" "$ISODIR" -- -volid TORII 2>&1 | tail -n 5
( cd "$OUT" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256" )
log "Done: $OUT/$ISO_NAME  ($(du -h "$OUT/$ISO_NAME" | cut -f1))"
