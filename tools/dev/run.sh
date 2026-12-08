#!/bin/sh
# Run a shell command in the test VM (as its user, inside the Hyprland session) and print its output.
#   tools/dev/run.sh 'hyprctl clients'        TIMEOUT=60 tools/dev/run.sh 'long thing'
set -eu
D="$HOME/.cache/torii-vm/dev"; id="j$(date +%s%N)"
mkdir -p "$D/queue" "$D/out"
printf '%s\n' "$1" > "$D/queue/$id.tmp" && mv "$D/queue/$id.tmp" "$D/queue/$id.sh"
t=0; while [ ! -f "$D/out/$id.txt" ]; do
  sleep 0.5; t=$((t + 1)); [ "$t" -lt $(( ${TIMEOUT:-30} * 2 )) ] || { echo "no answer from the VM agent (devvm.sh status)" >&2; rm -f "$D/queue/$id.sh"; exit 1; }
done
cat "$D/out/$id.txt"; rm -f "$D/out/$id.txt"
