#!/bin/sh
# Show a fresh design-loop screenshot: one browser page (http://127.0.0.1:8790/) lists every shot from the
# last 12 hours, newest first, and refreshes by itself. The browser opens only when the page isn't being served yet.
png="$1"; dir=$(dirname "$png"); DIR="$(cd "$(dirname "$0")" && pwd)"; PORT=8790
cp -f "$DIR/gallery.html" "$dir/index.html"
# shots.json: [{name, t}] newest first (loopback-only server below serves it)
find "$dir" -maxdepth 1 -name '*.png' ! -name current.png -mmin -720 -printf '%T@ %f\n' | sort -rn |
  awk 'BEGIN{printf "["} {sub(/\.png$/,"",$2); printf "%s{\"name\":\"%s\",\"t\":%d}", (NR>1?",":""), $2, $1} END{print "]"}' > "$dir/shots.json"
if ! ss -ltn "sport = :$PORT" | grep -q LISTEN; then
  (cd "$dir" && setsid nice -n 19 python3 -m http.server $PORT --bind 127.0.0.1 >/dev/null 2>&1 &)
  sleep 0.5
  xdg-open "http://127.0.0.1:$PORT/" >/dev/null 2>&1 &
fi
