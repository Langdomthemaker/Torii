#!/usr/bin/env bash
# Torii ISO builder.  Run as root inside a Debian trixie environment
# (use build/podman-build.sh, which sets that up for you).
#
# Pipeline: build Limine -> mmdebstrap -> add backports/i386 -> install package lists -> overlay
#           -> hooks -> squashfs -> xorriso + limine bios-install (hybrid BIOS+UEFI ISO)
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
for c in mmdebstrap mksquashfs xorriso curl make clang; do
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

# ---------- 0. Limine (not in Debian: build the pinned release) -------------
LIMINE_TAR="$ROOT/cache/limine-$LIMINE_VERSION.tar.xz"
LIMINE="$WORK/limine-$LIMINE_VERSION/bin"
log "Building Limine $LIMINE_VERSION"
if [ ! -f "$LIMINE_TAR" ]; then
  curl -fL -o "$LIMINE_TAR.part" \
    "https://github.com/limine-bootloader/limine/releases/download/v$LIMINE_VERSION/limine-$LIMINE_VERSION.tar.xz"
  mv "$LIMINE_TAR.part" "$LIMINE_TAR"
fi
echo "$LIMINE_SHA256  $LIMINE_TAR" | sha256sum -c --quiet || { rm -f "$LIMINE_TAR"; die "Limine checksum mismatch"; }
tar -xf "$LIMINE_TAR" -C "$WORK"
( cd "$WORK/limine-$LIMINE_VERSION" && ./configure --prefix=/usr --enable-bios --enable-bios-cd \
    --enable-uefi-x86-64 --enable-uefi-cd >/dev/null && make -j"$(nproc)" >/dev/null ) || die "Limine build failed"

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
chmod 755 "$ROOTFS"/usr/local/bin/* 2>/dev/null || true
# Limine for the installed system (the installer and torii-update use these)
install -D -m755 "$LIMINE/limine" "$ROOTFS/usr/bin/limine"
install -D -m644 -t "$ROOTFS/usr/share/limine" "$LIMINE/limine-bios.sys" "$LIMINE/limine-bios-hdd.bin" "$LIMINE/BOOTX64.EFI"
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
: > "$ROOTFS/etc/machine-id"
rm -f "$ROOTFS/var/lib/dbus/machine-id"

KERNEL="$(ls -v "$ROOTFS"/boot/vmlinuz-* | tail -n1)"
KVER="${KERNEL##*/vmlinuz-}"
INITRD="$ROOTFS/boot/initrd.img-$KVER"
[ -f "$INITRD" ] || die "no initrd for $KVER (did update-initramfs run?)"
umount_chroot

# ---------- 6. squashfs + ISO tree -----------------------------------------
log "Building squashfs (zstd level $SQUASH_LEVEL) for kernel $KVER"
mkdir -p "$ISODIR/live" "$ISODIR/boot/limine" "$ISODIR/EFI/BOOT"
cp "$KERNEL" "$ISODIR/live/vmlinuz"
cp "$INITRD" "$ISODIR/live/initrd.img"
mksquashfs "$ROOTFS" "$ISODIR/live/filesystem.squashfs" \
  -comp zstd -Xcompression-level "$SQUASH_LEVEL" -b 1M -noappend

cp "$LIMINE"/limine-bios.sys "$LIMINE"/limine-bios-cd.bin "$LIMINE"/limine-uefi-cd.bin "$ISODIR/boot/limine/"
cp "$LIMINE/BOOTX64.EFI" "$ISODIR/EFI/BOOT/"
cp "$ROOT/overlay/usr/share/torii/branding/boot-background.png" "$ISODIR/boot/limine/background.png"
# nox11autologin: live-config writes /etc/sddm.conf with an empty Session= (it only knows Plasma/LXQt),
# which overrides our sddm.conf.d autologin into Hyprland. This skips that live-config step.
LIVE="boot=live components nox11autologin username=$LIVE_USER"
cat > "$ISODIR/boot/limine/limine.conf" <<LIMINECONF
timeout: 5
wallpaper: boot():/boot/limine/background.png
interface_branding: $DISTRO_NAME $DISTRO_VERSION
interface_branding_colour: c9d6e2
interface_help_hidden: yes
term_font_scale: 2x2
term_foreground: e8eef3
term_background: 60141c26
term_palette: 141c26;d08770;a3be8c;ebcb8b;81a1c1;b48ead;88c0d0;c9d6e2
term_palette_bright: 4c566a;d08770;a3be8c;ebcb8b;8fbcbb;b48ead;8fbcbb;eceff4
term_margin: 48

/$DISTRO_NAME $DISTRO_VERSION (Live)
    protocol: linux
    path: boot():/live/vmlinuz
    module_path: boot():/live/initrd.img
    cmdline: $LIVE quiet

/$DISTRO_NAME $DISTRO_VERSION (Live, safe graphics)
    comment: Use this if the screen stays black or glitches.
    protocol: linux
    path: boot():/live/vmlinuz
    module_path: boot():/live/initrd.img
    cmdline: $LIVE nomodeset

/$DISTRO_NAME $DISTRO_VERSION (Live, load into RAM)
    comment: Copies the whole system to RAM: faster, and you can unplug the USB after boot.
    protocol: linux
    path: boot():/live/vmlinuz
    module_path: boot():/live/initrd.img
    cmdline: $LIVE toram quiet
LIMINECONF

log "Writing ISO"
xorriso -as mkisofs -R -r -J -V TORII -b boot/limine/limine-bios-cd.bin \
  -no-emul-boot -boot-load-size 4 -boot-info-table -hfsplus -apm-block-size 2048 \
  --efi-boot boot/limine/limine-uefi-cd.bin -efi-boot-part --efi-boot-image \
  --protective-msdos-label "$ISODIR" -o "$OUT/$ISO_NAME" 2>&1 | tail -n 3
"$LIMINE/limine" bios-install "$OUT/$ISO_NAME"
( cd "$OUT" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256" )
log "Done: $OUT/$ISO_NAME  ($(du -h "$OUT/$ISO_NAME" | cut -f1))"
