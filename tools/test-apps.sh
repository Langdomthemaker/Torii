#!/usr/bin/env bash
# Run the Torii apps' tests with Debian 13's own Rust (same toolchain + cache as the ISO build).
#   ./tools/test-apps.sh              # all apps
#   ./tools/test-apps.sh -p torii-setup
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ENGINE="${ENGINE:-$(command -v podman || command -v docker || true)}"
[ -n "$ENGINE" ] || { echo "install podman (or docker) first" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"
[ "${ENGINE##*/}" = docker ] && "$ENGINE" info >/dev/null 2>&1 && SUDO=""

$SUDO "$ENGINE" run --rm -v "$ROOT":/torii -w /torii/apps -e HOST_ID="$(id -u):$(id -g)" \
  docker.io/library/debian:trixie bash -c '
    set -e
    apt-get update -qq && apt-get install -y -qq --no-install-recommends cargo rustc libgtk-4-dev libadwaita-1-dev pkg-config >/dev/null
    rc=0; CARGO_HOME=/torii/cache/cargo CARGO_TARGET_DIR=/torii/cache/cargo-target cargo test --release "$@" || rc=$?
    # (no --locked: a new app adds itself to Cargo.lock here; the ISO build then uses --locked)
    find /torii/cache /torii/apps/Cargo.lock -xdev -exec chown -h "$HOST_ID" {} + 2>/dev/null || true
    exit $rc
  ' bash "$@"
