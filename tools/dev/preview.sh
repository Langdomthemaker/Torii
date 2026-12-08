#!/bin/sh
# Show a fresh design-loop screenshot on the user's desktop: a notification with the picture, and Gwenview
# on current.png (reloads by itself when the file changes, so one window follows every new shot).
png="$1"; name=$(basename "$png" .png); dir=$(dirname "$png")
cp -f "$png" "$dir/current.png"
notify-send -a "Torii preview" -i "$png" -h "string:image-path:$png" "Torii · $name" "New screenshot" 2>/dev/null
running=""
for p in $(pgrep -x gwenview); do
  tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null | grep -q 'preview/current.png' && running=1
done
[ -n "$running" ] || (setsid gwenview "$dir/current.png" >/dev/null 2>&1 &)
