#!/bin/sh
# VM half of the design loop. Runs inside the TEST VM's Hyprland session only (never in the ISO):
# asks the host for a command every second, runs it as this user, sends the output back.
H=http://10.0.2.2:8765
pkill -x hypridle   # test VM: never dim, lock or sleep under the design loop
while :; do
  job=$(curl -fsS --max-time 5 "$H/cmd" 2>/dev/null)
  if [ -n "$job" ]; then
    id=$(printf '%s\n' "$job" | sed -n '1s/^__ID=//p')
    printf '%s\n' "$job" | sed 1d > /tmp/torii-dev-job.sh
    sh /tmp/torii-dev-job.sh > /tmp/torii-dev-out.txt 2>&1
    echo "[exit $?]" >> /tmp/torii-dev-out.txt
    curl -fsS --max-time 20 --data-binary @/tmp/torii-dev-out.txt "$H/done/$id" >/dev/null 2>&1
  else
    sleep 1
  fi
done
