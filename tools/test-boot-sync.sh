#!/usr/bin/env bash
# Self-check for overlay/usr/sbin/torii-boot-sync against a fake /boot + /.snapshots.
#   ./tools/test-boot-sync.sh        (no root needed; SHOW=1 prints the menu)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
B="$T/boot"; S="$T/snapshots"; L="$T/lib"
mkdir -p "$B/loader/entries" "$L/shim" "$L/systemd/boot/efi"
echo shim > "$L/shim/shimx64.efi.signed"; echo mm > "$L/shim/mmx64.efi.signed"
echo sdboot > "$L/systemd/boot/efi/systemd-bootx64.efi.signed"
echo "title Other distro" > "$B/loader/entries/other.conf"       # must survive
echo "title stale" > "$B/loader/entries/torii-snapshot-99.conf"  # must be removed
GAME=7.3.4+deb13-amd64; SAFE=6.12.117+deb13-amd64
for k in $GAME $SAFE; do touch "$B/vmlinuz-$k"; done

snap() {  # snap <n> <type> <description> <kernel modules present...>
  local n=$1 type=$2 desc=$3; shift 3
  mkdir -p "$S/$n/snapshot/usr/lib/modules"
  for k in "$@"; do mkdir -p "$S/$n/snapshot/usr/lib/modules/$k"; done
  printf '<snapshot><type>%s</type><num>%s</num><date>2026-12-0%s 10:00:00</date><description>%s</description></snapshot>\n' \
    "$type" "$n" "$((n % 9 + 1))" "$desc" > "$S/$n/info.xml"
}
snap 1 single "fresh install" $SAFE           # only the safe kernel's drivers -> boots with safe
snap 2 pre apt $GAME $SAFE
snap 3 post apt $GAME $SAFE                   # "post" snapshots are hidden
snap 4 single "old" 6.1.0-old                 # no matching kernel on /boot -> no entry
snap 10 single "before torii-update" $GAME    # numeric sort: 10 is newest

sync_() { TORII_BOOT="$B" TORII_SNAPSHOTS="$S" TORII_EFI_SRC="$L" TORII_GAMING='7.*' \
  bash "$ROOT/overlay/usr/sbin/torii-boot-sync"; }
sync_
E_="$B/loader/entries"

fail() { echo "FAIL: $*"; for f in "$B/loader/loader.conf" "$E_"/*.conf; do echo "--- $f"; cat "$f"; done; exit 1; }
grep -q "^default torii.conf$" "$B/loader/loader.conf"           || fail "default is not torii.conf"
grep -q "^editor no$" "$B/loader/loader.conf"                    || fail "boot editor not disabled"
grep -q "vmlinuz-$GAME" "$E_/torii.conf"                         || fail "default entry is not the gaming kernel"
grep -q "lockdown=integrity" "$E_/torii.conf"                    || fail "default entry not Fortnite-ready"
grep -q "kexec_load_disabled=1" "$E_/torii.conf"                 || fail "kexec not disabled on default entry"
[ -f "$E_/torii-safe-$SAFE.conf" ]                               || fail "no safe kernel entry"
grep -q "lockdown" "$E_/torii-safe-$SAFE.conf"                   && fail "safe entry must not use lockdown"
ls "$E_"/torii-snapshot-*.conf >/dev/null 2>&1                  && fail "snapshots in the boot menu (rollback without a password)"
[ -f "$E_/other.conf" ]                                          || fail "another distro's entry was deleted"
# Mendii's "Go back in time" (torii-timemachine N): exactly that one entry, for a one-shot boot
TORII_RESTORE=10 sync_
[ "$(ls "$E_"/torii-snapshot-*.conf | wc -l)" -eq 1 ]            || fail "restore should write only snapshot 10"
grep -q "torii.restore=10" "$E_/torii-snapshot-10.conf"          || fail "restore parameter missing"
TORII_RESTORE=1 sync_
grep -q "vmlinuz-$SAFE" "$E_/torii-snapshot-1.conf"              || fail "snapshot 1 should boot the safe kernel"
[ -f "$E_/torii-snapshot-10.conf" ]                              && fail "previous restore entry not removed"
TORII_RESTORE=3 sync_; [ -f "$E_/torii-snapshot-3.conf" ]        && fail "post snapshot restorable"
TORII_RESTORE=4 sync_; [ -f "$E_/torii-snapshot-4.conf" ]        && fail "snapshot without a matching kernel restorable"
sync_; ls "$E_"/torii-snapshot-*.conf >/dev/null 2>&1           && fail "restore entry left in the menu"
[ "$(cat "$B/EFI/BOOT/BOOTX64.EFI")" = shim ]                    || fail "fallback path is not shim"
[ "$(cat "$B/EFI/torii/grubx64.efi")" = sdboot ]                 || fail "shim's next stage is not systemd-boot"
[ -f "$B/EFI/torii/mmx64.efi" ]                                  || fail "MokManager missing"
[ -n "${SHOW:-}" ] && { cat "$B/loader/loader.conf"; head -n 20 "$E_"/*.conf; }
echo "torii-boot-sync: all checks passed"
