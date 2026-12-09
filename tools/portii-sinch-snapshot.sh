#!/bin/sh
# Copy Sinch (the Switch -> PC recompiler Portii runs) into cache/sinch for the torii-portii package: only files
# committed in the Sinch repo (git archive), so half-done work there never ships. Run on the host before
# `build/podman-build.sh repo`; it records which Sinch commit went in.
#   tools/portii-sinch-snapshot.sh [path to the Sinch repo, default ~/Downloads/sinch-xlate]
set -eu
SRC="${1:-$HOME/Downloads/sinch-xlate}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/cache/sinch"
rm -rf "$DEST" && mkdir -p "$DEST"
FILES=$(git -C "$SRC" ls-files 'sinch*.py' runtime LICENSE | grep -v '^sinch_test.py$' || true)
[ -n "$FILES" ] || { echo "no Sinch sources in $SRC" >&2; exit 1; }
# shellcheck disable=SC2086
git -C "$SRC" archive HEAD $FILES | tar -x -C "$DEST"
git -C "$SRC" rev-parse --short HEAD > "$DEST/COMMIT"
echo "Sinch $(cat "$DEST/COMMIT") -> $DEST ($(du -sh "$DEST" | cut -f1))"
