# Testing Torii (do this BEFORE it goes on your friend's laptop)

## 1. Does it build?
- [x] `./tools/check-packages.sh` shows no `[REQUIRED, not found]` (2026-12-06)
- [x] `./build/podman-build.sh` finishes and writes `out/torii-*.iso` (SQUASH_LEVEL=3: ~1.3 GB)
- [x] Note which optional packages were skipped: none
- [x] `./tools/test-limine-sync.sh` passes

## 2. Does it boot? (QEMU first, then real hardware)
- [x] BIOS boot shows the Limine menu with the Torii background (QEMU, no KVM)
- [ ] BIOS boot reaches the live desktop (UEFI does; BIOS last tested before the autologin fix)
- [x] UEFI boot (OVMF) reaches the live desktop
- [ ] "safe graphics" and "load into RAM" entries work
- [x] Live user lands on the desktop without a login prompt (needed `user-setup` + `nox11autologin`)
- [ ] Live session: stock Hyprland, no red config-error bar; Super+F1 opens the EZCMD app
- [ ] NVIDIA PC: live session uses the `nvidia` driver (`lsmod | grep nvidia`), Hyprland runs

## 3. Does it install?
- [ ] Calamares launches and is branded Torii (if it falls back to Debian branding, check `/etc/calamares/settings.conf`)
- [ ] Erase-disk install in a UEFI VM: EFI partition at /boot (2 GB, FAT), btrfs root with @, @home, @snapshots, @log, @cache
- [ ] Reboot shows the Limine menu: Torii, Torii (safe kernel), and both kernels boot
- [ ] Installed system shows "Torii" in `cat /etc/os-release`; `efibootmgr` lists "Torii"
- [ ] The installed user is NOT auto-logged-in as "live"; live packages + calamares are gone
- [ ] Non-NVIDIA install: NVIDIA packages, headers and dkms were removed; the other CPU brand's microcode too
- [ ] `sudo apt install <something>` creates pre/post snapshots (`sudo snapper list`); boot menu gains a Time machine entry
- [ ] Time machine: install something, reboot into the earlier snapshot, it's gone; `@broken-before-N` exists
- [ ] `torii-update` runs clean; `torii-drivers` explains the hardware

## 4. Daily-driver checks (use it as your main OS for a week)
- [ ] Suspend/resume, lid close, brightness keys, WiFi, Bluetooth, audio (speakers + headphones + mic)
- [ ] Steam installs, logs in, a Proton game runs; `mangohud` and `gamemoderun` launch options work
- [ ] NVIDIA machine: driver 620 preinstalled from NVIDIA's repo; survives a gaming-kernel update (dkms rebuilds via linux-headers-amd64)
- [ ] `sudo apt update && sudo apt upgrade` clean; `ufw status` active
- [ ] `dpkg -l | wc -l` package count noted after each cleanup pass
- [ ] Idle RAM + boot time measured (`systemd-analyze`, `free -h`) so "snappy" is a number, not a feeling

## 5. Friend's laptop checklist
- [ ] Which GPU? (NVIDIA needs driver install + possibly Secure Boot key enrollment)
- [ ] Secure Boot: Limine is NOT signed, on the USB or installed. Secure Boot must be OFF (fine for Linux games;
      matters only if he also dual-boots Windows games whose anti-cheat requires it)
- [ ] UEFI mode (no legacy/CSM): Torii installs are UEFI-only
- [ ] Back up anything on the laptop first; decide dual-boot vs wipe
- [ ] Do a full run-through on a spare USB + the laptop's own live session before installing
