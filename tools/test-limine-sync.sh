#!/usr/bin/env bash
# Self-check for overlay/usr/sbin/torii-limine-sync against a fake /boot + /.snapshots.
#   ./tools/test-limine-sync.sh        (no root needed)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
B="$T/boot"; S="$T/snapshots"
mkdir -p "$B/limine" "$B/EFI/Microsoft/Boot"
touch "$B/EFI/Microsoft/Boot/bootmgfw.efi"
GAME=7.3.4+deb13-amd64; SAFE=6.12.117+deb13-amd64
for k in $GAME $SAFE; do touch "$B/vmlinuz-$k"; done

snap() {  # snap <n> <type> <description> <kernel modules present...>
  local n=$1 type=$2 desc=$3; shift 3
  mkdir -p "$S/$n/snapshot/usr/lib/modules"
  for k in "$@"; do mkdir -p "$S/$n/snapshot/usr/lib/modules/$k"; done
  printf '<snapshot><type>%s</type><num>%s</num><date>2026-12-0%s 10:00:00</date><description>%s</description></snapshot>\n' \
    "$type" "$n" "$n" "$desc" > "$S/$n/info.xml"
}
snap 1 single "fresh install" $SAFE           # only the safe kernel's drivers -> boots with safe
snap 2 pre apt $GAME $SAFE
snap 3 post apt $GAME $SAFE                   # "post" snapshots are hidden
snap 4 single "old" 6.1.0-old                 # no matching kernel on /boot -> no entry
snap 10 single "before torii-update" $GAME    # numeric sort: 10 must come before 2

TORII_BOOT="$B" TORII_SNAPSHOTS="$S" TORII_GAMING='7.*' \
  bash "$ROOT/overlay/usr/sbin/torii-limine-sync"
C="$B/limine/limine.conf"

fail() { echo "FAIL: $*"; echo "----- limine.conf -----"; cat "$C"; exit 1; }
grep -q "^/Torii$" "$C"                              || fail "no default Torii entry"
grep -A2 "^/Torii$" "$C" | grep -q "vmlinuz-$GAME"    || fail "default entry is not the gaming kernel"
grep -q "^/Torii (safe kernel 6.12.117)$" "$C"        || fail "no safe kernel entry"
grep -q "^/Time machine" "$C"                         || fail "no time machine folder"
[ "$(grep -c '^//' "$C")" -eq 3 ]                     || fail "expected 3 snapshots (1, 2, 10)"
grep -q "torii.restore=3" "$C"                        && fail "post snapshot listed"
grep -q "torii.restore=4" "$C"                        && fail "snapshot without a matching kernel listed"
grep -A4 "fresh install" "$C" | grep -q "vmlinuz-$SAFE" || fail "snapshot 1 should boot the safe kernel"
first="$(grep -m1 -o 'torii.restore=[0-9]*' "$C")"
[ "$first" = "torii.restore=10" ]                     || fail "newest snapshot not first ($first)"
grep -q "^/Windows" "$C"                              || fail "no Windows entry"
[ -n "${SHOW:-}" ] && cat "$C"
echo "torii-limine-sync: all checks passed"
