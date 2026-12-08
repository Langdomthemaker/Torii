#!/bin/sh
# Screenshot the whole test-VM screen (pops up on your desktop), optionally after a setup command.
#   tools/dev/screen.sh desktop 'foot & decorii &'      WAIT=4 tools/dev/screen.sh lock 'hyprlock &'
set -eu
exec "$(dirname "$0")/run.sh" "${2:-true}
sleep ${WAIT:-3}; grim /tmp/screen.png && curl -fsS --data-binary @/tmp/screen.png http://10.0.2.2:8765/shot/${1:-screen} >/dev/null && echo shot ${1:-screen}"
