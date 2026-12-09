#!/bin/sh
# Look loop: an app's page with sample data, over Torii's blurred wallpaper, screenshotted by a hidden
# Chromium in about a second. No ISO, no VM, no Rust build: edit the web/ files and run it again.
#   tools/dev/look.sh gamii                     first page
#   tools/dev/look.sh gamii tasks               a sidebar page (its data-page)
#   tools/dev/look.sh storii "js=details('gimp')"   any JS after load
#   NOPOP=1 tools/dev/look.sh tunii look        just write the PNG (path printed)
# Sample data: tools/dev/look/fixtures/<app>.js. Chromium is not WebKit: check the final look once in the dev VM.
set -eu
app="$1"; arg="${2:-}"
DIR="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$DIR/../.." && pwd)"
web="$ROOT/apps/$app/web"; [ -f "$web/index.html" ] || { echo "no app $app" >&2; exit 1; }
work="$HOME/.cache/torii-look"; shots="$HOME/.cache/torii-vm/preview"; mkdir -p "$work/$app" "$shots"
size=$(grep -A1 '"width"' "$ROOT/apps/$app/tauri.conf.json" | tr -dc '0-9\n' | paste -sd ' ')
set -- $size; W=$1; H=$2; M=36
case "$arg" in ''|*=*) hash="$arg"; name="$app" ;; *) hash="page=$arg"; name="$app-$arg" ;; esac
case "$arg" in js=*) name="$app-js" ;; *slow=*) name="$app-loading" ;; esac

# the app's own page (shared kit from apps/webkit: the per-app copies are build output); CSP dropped (file:// can't meet it), fake Tauri + sample data loaded first
sed -e '/Content-Security-Policy/d' \
    -e "s#href=\"kit.css\"#href=\"file://$ROOT/apps/webkit/web/kit.css\"#" -e "s#src=\"kit.js\"#src=\"file://$ROOT/apps/webkit/web/kit.js\"#" \
    -e "s#<head>#<head><base href=\"file://$web/\"><script>LOOK_ROOT='file://$ROOT'</script><script src=\"file://$DIR/look/fixtures/$app.js\"></script><script src=\"file://$DIR/look/mock.js\"></script>#" \
    "$web/index.html" > "$work/$app/index.html"
# the desktop around it: wallpaper, Hyprland's blur (size 6, passes 3), 10px corners, 2px border, shadow
cat > "$work/$app/frame.html" <<EOF
<!DOCTYPE html><html><head><style>
html,body{margin:0;height:100%;overflow:hidden;background:#000 url("file://$ROOT/branding/wallpaper.jpg") center/cover}
.win{position:absolute;left:${M}px;top:${M}px;width:${W}px;height:${H}px;border-radius:10px;overflow:hidden;
 backdrop-filter:blur(20px) saturate(1.55) brightness(.95);box-shadow:0 0 0 2px rgba(51,204,255,.93),0 6px 18px rgba(0,0,0,.55)}
iframe{border:0;width:100%;height:100%;background:transparent;display:block}
</style></head><body><div class="win"><iframe src="index.html#$hash" allowtransparency></iframe></div></body></html>
EOF
png="$shots/$name.png"
nice -n 19 ionice -c3 chromium --headless=new --disable-gpu --hide-scrollbars --mute-audio --no-first-run \
  --user-data-dir="$work/.chromium" --allow-file-access-from-files --window-size=$((W + 2 * M)),$((H + 2 * M)) \
  --virtual-time-budget="${WAIT:-4000}" --enable-logging=stderr --v=0 --screenshot="$png" "file://$work/$app/frame.html" 2>"$work/$app/console.log" >/dev/null || true
grep -o 'CONSOLE[^"]*"[^"]*"' "$work/$app/console.log" | grep -iv 'favicon' | sed 's/.*"\(.*\)"/console: \1/' | sort -u || true
[ -s "$png" ] || { echo "no screenshot (see $work/$app/console.log)" >&2; exit 1; }
echo "$png"
[ -n "${NOPOP:-}" ] || "$DIR/preview.sh" "$png"
