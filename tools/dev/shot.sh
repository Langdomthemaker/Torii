#!/bin/sh
# Rebuild an app, run it in the test VM and screenshot its window (pops up on your desktop).
#   tools/dev/shot.sh decorii            WAIT=5 tools/dev/shot.sh storii
#   NOBUILD=1 tools/dev/shot.sh tunii    (just re-run + re-shoot, e.g. after put.sh of a CSS file)
set -eu
app="$1"; shift; args="$*"; DIR="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$DIR/../.." && pwd)"
[ -n "${NOBUILD:-}" ] || "$DIR/builder.sh" "$app"
cp -f "$ROOT/cache/cargo-target/release/$app" "$HOME/.cache/torii-vm/dev/srv/$app"
exec "$DIR/run.sh" "
pkill -x $app; sleep 0.3
mkdir -p ~/.local/bin && curl -fsS -o ~/.local/bin/.$app.new http://10.0.2.2:8765/f/$app && chmod +x ~/.local/bin/.$app.new && mv -f ~/.local/bin/.$app.new ~/.local/bin/$app
setsid ~/.local/bin/$app $args >/tmp/$app.log 2>&1 &
pid=\$!; sleep ${WAIT:-3}
hyprctl dispatch focuswindow pid:\$pid >/dev/null
g=\$(hyprctl activewindow | awk '/^[[:space:]]*at:/{a=\$2} /^[[:space:]]*size:/{split(\$2,z,\",\")} END{print a\" \"z[1]\"x\"z[2]}')
grim -g \"\$g\" /tmp/$app.png && curl -fsS --data-binary @/tmp/$app.png http://10.0.2.2:8765/shot/$app >/dev/null && echo \"shot $app (\$g)\"
tail -n 5 /tmp/$app.log"
