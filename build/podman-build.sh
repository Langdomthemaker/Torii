#!/usr/bin/env bash
# Build the Torii ISO inside a throwaway Debian trixie container.
# Works from CachyOS/Arch/anything with podman (or docker). Needs root-ish container
# privileges for mounts, so it uses sudo unless you are already root.
#
#   ./build/podman-build.sh            # full build -> out/torii-*.iso
#   SQUASH_LEVEL=3 ./build/podman-build.sh   # quicker test build, bigger ISO
#   ./build/podman-build.sh repo       # only the torii-desktop package + apt index -> out/repo (tools/publish-repo.sh)
set -euo pipefail
TARGET="${1:-iso}"
case "$TARGET" in iso|repo) ;; *) echo "usage: $0 [iso|repo]" >&2; exit 1 ;; esac
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ENGINE="${ENGINE:-$(command -v podman || command -v docker || true)}"
[ -n "$ENGINE" ] || { echo "install podman (or docker) first" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"
# docker group members can talk to the daemon directly; rootless podman cant do --mode=root, so it keeps sudo
[ "${ENGINE##*/}" = docker ] && "$ENGINE" info >/dev/null 2>&1 && SUDO=""
TTY=(); [ -t 1 ] && TTY=(-it)

$SUDO "$ENGINE" run --rm "${TTY[@]}" --privileged \
  -v "$ROOT":/torii -w /torii \
  -e SQUASH_LEVEL="${SQUASH_LEVEL:-15}" -e SQUASH_COMP="${SQUASH_COMP:-zstd}" -e HOST_ID="$(id -u):$(id -g)" -e TARGET="$TARGET" \
  docker.io/library/debian:trixie bash -c '
    set -e
    apt-get update
    apt-get install -y --no-install-recommends mmdebstrap squashfs-tools xorriso \
      ca-certificates curl xz-utils dosfstools mtools \
      meson ninja-build gcc pkg-config flex bison libglib2.0-dev libgdk-pixbuf-2.0-dev \
      libcairo2-dev libpango1.0-dev libxkbcommon-dev libwayland-dev wayland-protocols \
      libmpv-dev libegl-dev liblz4-dev apt-utils \
      cargo rustc libwebkit2gtk-4.1-dev   # rofi 2.x, mpvpaper, Torii apps (Rust; Tauri = WebKitGTK)
    rc=0
    if [ "$TARGET" = repo ]; then ./build/build-repo.sh || rc=$?; else ./build/build-iso.sh || rc=$?; fi
    # hand output back to you, not root; -xdev so a leftover /dev bind mount is never touched
    find out work cache -xdev -exec chown -h "$HOST_ID" {} + 2>/dev/null || true
    exit $rc
  '
echo "Output is in $ROOT/out/"
