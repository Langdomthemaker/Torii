#!/bin/sh
# The design-loop test VM: hidden, muted, KVM, lowest priority. Files in ~/.cache/torii-vm/dev.
#   devvm.sh fresh          new disk, boot the ISO (install Torii, e.g. driven with ../../.cache/torii-vm/qmp.py)
#   devvm.sh start | stop | status
#   devvm.sh install-agent  (once, with the session unlocked) start agent.sh from the VM's hyprland.lua
set -eu
D="$HOME/.cache/torii-vm/dev"; HERE="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$D/srv"
ISO="${ISO:-$HERE/../../out/torii-0.1-amd64.iso}"
vm_pid() { for p in $(pgrep qemu-system-x86 || true); do tr '\0' ' ' < /proc/$p/cmdline | grep -q "$D/qmp.sock" && echo "$p"; done; }
srv_pid() { for p in $(pgrep -x python3 || true); do tr '\0' ' ' < /proc/$p/cmdline | grep -q 'tools/dev/hostsrv.py' && echo "$p"; done; }
host_up() { [ -n "$(srv_pid)" ] || (setsid python3 "$HERE/hostsrv.py" >"$D/hostsrv.log" 2>&1 &); }
boot() {
  [ -z "$(vm_pid)" ] || { echo "already running"; return; }
  host_up
  setsid nice -n 19 qemu-system-x86_64 -accel kvm -accel tcg -machine q35 -cpu max -smp 4 -m 6G \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd -drive if=pflash,format=raw,file="$D/vars.fd" \
    -drive file="$D/disk.qcow2",if=virtio "$@" -device virtio-vga,xres=1920,yres=1080 -display none -audio none -usb -device usb-tablet \
    -nic user,model=virtio-net-pci -qmp unix:"$D/qmp.sock",server,nowait > "$D/qemu.log" 2>&1 &
  echo "dev VM starting (qmp: $D/qmp.sock)"
}
case "${1:-status}" in
  fresh) [ -z "$(vm_pid)" ] || { echo "stop it first"; exit 1; }
         rm -f "$D/disk.qcow2"; qemu-img create -q -f qcow2 "$D/disk.qcow2" 40G
         cp /usr/share/edk2/x64/OVMF_VARS.4m.fd "$D/vars.fd"; boot -cdrom "$ISO" -boot d ;;
  start) boot ;;
  stop)  p=$(vm_pid); [ -n "$p" ] && kill "$p" && echo stopped || echo "not running" ;;
  status) echo "vm: $(vm_pid || true)  host: $(srv_pid || true)" ;;
  install-agent)
    host_up; cp -f "$HERE/agent.sh" "$D/srv/agent.sh"
    cat > "$D/srv/agent-setup.sh" <<'SETUP'
mkdir -p ~/.local/bin
curl -fsS -o ~/.local/bin/torii-dev-agent http://10.0.2.2:8765/f/agent.sh && chmod 755 ~/.local/bin/torii-dev-agent
grep -q torii-dev-agent ~/.config/hypr/hyprland.lua ||
  echo 'hl.on("hyprland.start", function() hl.exec_cmd("~/.local/bin/torii-dev-agent") end) -- test VM only' >> ~/.config/hypr/hyprland.lua
grep -q torii-dev-float ~/.config/hypr/hyprland.lua || cat >> ~/.config/hypr/hyprland.lua <<'LUA'
-- test VM only (torii-dev-float): Torii apps open as a big centered window so screenshots show the whole layout
hl.window_rule({ name = "torii-dev-float", match = { class = "org\\.torii\\..*" }, float = true, size = "1240 800", center = true })
LUA
setsid ~/.local/bin/torii-dev-agent >/dev/null 2>&1 < /dev/null &
SETUP
    Q="python3 $HOME/.cache/torii-vm/qmp.py $D/qmp.sock"
    $Q keys meta_l-q; sleep 2
    QMP_DELAY=0.05 $Q type "curl -fsS 10.0.2.2:8765/f/agent-setup.sh | sh; exit"; $Q keys ret; sleep 3
    "$HERE/run.sh" 'echo agent ok: $(whoami)@$(hostname)' ;;
esac
