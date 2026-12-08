#!/bin/sh
# Build one Torii app with Debian 13's Rust, incrementally (keeps a torii-rust image; shares cache/ with the ISO build).
#   tools/dev/builder.sh decorii   -> cache/cargo-target/release/decorii
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
E="${ENGINE:-$(command -v podman || command -v docker)}"
if ! "$E" image inspect torii-rust >/dev/null 2>&1; then
  echo "making the torii-rust builder image (once)..." >&2
  "$E" run --name torii-rust-mk docker.io/library/debian:trixie sh -c 'apt-get update -qq && apt-get install -y -qq --no-install-recommends cargo rustc libgtk-4-dev libadwaita-1-dev pkg-config ca-certificates >/dev/null'
  "$E" commit torii-rust-mk torii-rust >/dev/null && "$E" rm torii-rust-mk >/dev/null
fi
nice -n 19 "$E" run --rm -v "$ROOT":/torii -w /torii/apps -e HOST_ID="$(id -u):$(id -g)" torii-rust sh -c '
  rc=0; CARGO_HOME=/torii/cache/cargo CARGO_TARGET_DIR=/torii/cache/cargo-target cargo build --release -q -p "$1" || rc=$?
  chown -R "$HOST_ID" /torii/cache/cargo-target /torii/apps/Cargo.lock 2>/dev/null; exit $rc' sh "$1"
