#!/usr/bin/env bash
# Pre-flight: does every package in config/packages/*.list exist in trixie (+contrib,
# non-free, backports, i386)?  Takes about a minute, saves a failed 20-minute build.
#   ./tools/check-packages.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/config/distro.conf"
ENGINE="${ENGINE:-$(command -v podman || command -v docker || true)}"
[ -n "$ENGINE" ] || { echo "install podman (or docker) first" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"
# docker group members can talk to the daemon directly; rootless podman cant do --mode=root, so it keeps sudo
[ "${ENGINE##*/}" = docker ] && "$ENGINE" info >/dev/null 2>&1 && SUDO=""

$SUDO "$ENGINE" run --rm \
  -v "$ROOT":/torii:ro -e SUITE="$SUITE" -e COMPONENTS="$COMPONENTS" -e LISTS="$PACKAGE_LISTS" -e NVURL="$NVIDIA_KEYRING_URL" \
  docker.io/library/debian:trixie bash -c '
    set -e
    dpkg --add-architecture i386
    rm -f /etc/apt/sources.list.d/*
    cat > /etc/apt/sources.list.d/d.sources <<EOF
Types: deb
URIs: http://deb.debian.org/debian
Suites: $SUITE $SUITE-updates $SUITE-backports
Components: $COMPONENTS
EOF
    apt-get update -qq && apt-get install -y -qq curl >/dev/null
    curl -fsSL -o /tmp/k.deb "$NVURL" && dpkg -i /tmp/k.deb >/dev/null
    cp /torii/overlay/etc/apt/preferences.d/torii-nvidia /etc/apt/preferences.d/
    apt-get update -qq
    rc=0
    for l in $LISTS; do
      echo "[$l]"
      bash /torii/build/chroot-install.sh /torii/config/packages/$l.list no --check || rc=1
    done
    exit $rc
  '
