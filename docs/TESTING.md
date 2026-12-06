# Testing Torii (do this BEFORE it goes on your friend's laptop)

## 1. Does it build?
- [ ] `./tools/check-packages.sh` shows no `[REQUIRED, not found]`
- [ ] `./build/podman-build.sh` finishes and writes `out/torii-*.iso`
- [ ] Note which optional packages were skipped (`[optional, not available here, skipped]`)

## 2. Does it boot? (QEMU first, then real hardware)
- [ ] BIOS boot reaches the live desktop
- [ ] UEFI boot (OVMF) reaches the live desktop
- [ ] Grub menu shows the Torii background; "safe graphics" entry works
- [ ] Live user lands on the desktop without a login prompt (live-config + SDDM autologin: unverified)
- [ ] Live session lands in Hyprland (watch for config errors in a red bar at the top); EZCMD button on the top bar opens; Super+F1 opens it too

## 3. Does it install?
- [ ] Calamares launches and is branded Torii (if it falls back to Debian branding, check `/etc/calamares/settings.conf`)
- [ ] Install to a VM disk, reboot, log in
- [ ] Installed system shows "Torii" in `cat /etc/os-release` and GRUB menu
- [ ] The installed user is NOT auto-logged-in as "live"

## 4. Daily-driver checks (use it as your main OS for a week)
- [ ] Suspend/resume, lid close, brightness keys, WiFi, Bluetooth, audio (speakers + headphones + mic)
- [ ] Steam installs, logs in, a Proton game runs; `mangohud` and `gamemoderun` launch options work
- [ ] NVIDIA machine: `sudo apt install nvidia-driver nvidia-driver-libs:i386` works (needs headers + dkms, not in the base image)
- [ ] `sudo apt update && sudo apt upgrade` clean; `ufw status` active
- [ ] `dpkg -l | wc -l` package count noted after each cleanup pass
- [ ] Idle RAM + boot time measured (`systemd-analyze`, `free -h`) so "snappy" is a number, not a feeling

## 5. Friend's laptop checklist
- [ ] Which GPU? (NVIDIA needs driver install + possibly Secure Boot key enrollment)
- [ ] Secure Boot: the v0.1 live ISO is NOT signed. He must turn Secure Boot off to boot the USB (the installed system can use signed shim/GRUB)
- [ ] Back up anything on the laptop first; decide dual-boot vs wipe
- [ ] Do a full run-through on a spare USB + the laptop's own live session before installing
