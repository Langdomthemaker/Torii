#!/bin/bash
# Runs INSIDE the chroot (or a throwaway container for tools/check-packages.sh).
# usage: chroot-install.sh <list-file> <recommends: yes|no> [--check]
#   "pkg"  = required   "pkg?" = optional (skipped with a notice if no candidate)
set -euo pipefail
list="$1"; recs="$2"; mode="${3:-install}"
want=(); missing=(); skipped=()

while IFS= read -r line || [ -n "$line" ]; do
  p="${line%%#*}"
  p="$(echo "$p" | xargs)"
  [ -n "$p" ] || continue
  opt=0
  if [[ "$p" == *\? ]]; then opt=1; p="${p%\?}"; fi
  cand="$(apt-cache policy "$p" 2>/dev/null | awk '/Candidate:/ {print $2}')"
  if [ -z "$cand" ] || [ "$cand" = "(none)" ]; then
    if [ "$opt" -eq 1 ]; then skipped+=("$p"); else missing+=("$p"); fi
  else
    want+=("$p")
  fi
done < "$list"

[ "${#skipped[@]}" -eq 0 ] || echo "  [optional, not available here, skipped] ${skipped[*]}" >&2
if [ "${#missing[@]}" -gt 0 ]; then
  echo "  [REQUIRED, not found] ${missing[*]}" >&2
  [ "$mode" = "--check" ] && exit 2
  exit 1
fi
[ "$mode" = "--check" ] && { echo "  ok: ${#want[@]} packages resolvable"; exit 0; }

flags=(-y)
[ -n "${APT_TARGET:-}" ] && flags+=(-t "$APT_TARGET")
[ "$recs" = "no" ] && flags+=(--no-install-recommends)
apt-get install "${flags[@]}" "${want[@]}"
