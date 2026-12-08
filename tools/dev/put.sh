#!/bin/sh
# Copy a host file into the test VM:  tools/dev/put.sh apps/kit/x.css '~/.config/torii/x.css'
set -eu
n=$(basename "$1"); cp -f "$1" "$HOME/.cache/torii-vm/dev/srv/$n"
exec "$(dirname "$0")/run.sh" "mkdir -p \$(dirname $2) && curl -fsS -o $2 http://10.0.2.2:8765/f/$n && echo copied $n"
