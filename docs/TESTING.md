# Testing Torii (do this BEFORE it goes on your friend's laptop)

## 1. Does it build?
- [x] `./tools/check-packages.sh` shows no `[REQUIRED, not found]` (2026-12-06)
- [x] `./build/podman-build.sh` finishes and writes `out/torii-*.iso` (SQUASH_LEVEL=3: ~1.3 GB)
- [x] Note which optional packages were skipped: none
- [x] `./tools/test-boot-sync.sh` passes

## 2. Does it boot? (QEMU first, then real hardware)
- [x] UEFI boot with Secure Boot ON (OVMF + Microsoft keys): shim -> systemd-boot menu -> kernel
- [x] Secure Boot live session reaches the desktop (firmware boot, OVMF + Microsoft keys, 2026-12-06)
- [x] UEFI boot (OVMF, Limine era) reaches the live desktop
- [ ] "safe graphics" and "load into RAM" entries work
- [x] Live user lands on the desktop without a login prompt (needed `user-setup` + `nox11autologin`)
- [ ] Live session: stock Hyprland, no red config-error bar; Super+F1 opens Termii; tapping Super opens rofi, Super+Q does not
  (2026-12-06: `hyprctl configerrors` empty; lid + Print binds registered; Termii autostarts)
- [x] Decorii (was Prism) in the live session: `--restore` (still + mpvpaper on the background layer), game mode stops the
  video for a `steam_app_*` window and resumes after it closes, `--stop`, 4 parallel restores = 1 renderer (2026-12-06)
- [x] Dolphin, grim, slurp, wl-copy present; `/etc/xdg/menus/applications.menu` exists (2026-12-06)
- [ ] `resolvectl status` shows DNS-over-TLS to Quad9; websites load; `torii-dns off/on` works
- [ ] NVIDIA PC: live session uses the `nvidia` driver (`lsmod | grep nvidia`), Hyprland runs

## 3. Does it install?
- [ ] Calamares launches and is branded Torii (if it falls back to Debian branding, check `/etc/calamares/settings.conf`)
  (2026-12-06: Debian's launcher could NOT open it on Hyprland (needs xhost/X11); fixed with `torii-install`
  + qt6-wayland; branding confirmed "Welcome to the Torii 0.1 installer". Full GUI install still to do.)
- [x] Scripted install (same steps as Calamares) in a UEFI VM: EFI partition at /boot (2 GB, FAT), btrfs @, @home, @snapshots, @log, @cache (Limine era)
- [x] Installed system boots to login, no failed units, ufw + AppArmor on, snapshots + time machine entries appear (Limine era)
- [x] Same with Secure Boot ON: systemd-boot menu (Torii, safe kernel, time machine), lockdown = integrity, DoT DNS, apt pre/post snapshots (2026-12-06)
- [ ] Installed system shows "Torii" in `cat /etc/os-release`; `efibootmgr` lists "Torii"
- [ ] The installed user is NOT auto-logged-in as "live"; live packages + calamares are gone
- [ ] Non-NVIDIA install: NVIDIA packages, headers and dkms were removed; the other CPU brand's microcode too
- [ ] `sudo apt install <something>` creates pre/post snapshots (`sudo snapper list`); the boot menu does NOT gain an entry (Mendii lists it)
- [ ] Time machine: install something, Mendii > Go back in time to the earlier snapshot, it's gone; `@broken-before-N` exists
- [ ] `torii-update` runs clean; `torii-drivers` explains the hardware

## 3b. First boot (Torii Setup)
- [ ] Live USB boots straight into Hyprland (no login screen), installer opens
- [ ] Installer has no Users page; install finishes
- [ ] First boot opens Torii Setup full screen (no login screen, no text flashing)
- [ ] Wi-Fi page lists networks and connects (real laptop); with a cable it says "You're online"
- [ ] Account: name -> account name fills in; bad names/passwords explained; photo shows in the circle
- [ ] Look: light/dark previews live; apps chosen install in the background after setup (`systemctl status torii-setup-apps`)
- [ ] "Start using Torii" lands on the desktop without a lock screen; next boot shows hyprlock with photo + name
- [ ] After a reboot `id torii-setup` fails (account removed); `hostnamectl` shows `<user>-torii`
- [ ] Picked Dark in Setup: Torii apps open dark after login
- [ ] Keyboard layout picked in the installer is the one you type with on the desktop (not always US)

## 3c. Torii apps (tap Super, type the plain word)
- [ ] Tap Super opens the launcher; Super+Q etc. do NOT also open it; each Torii app shows what it is
- [ ] "settings" finds Tunii: change volume, output device, pointer speed, layout, dark mode; Display: change
      scale, then let the 15 s dialog run out: it goes back by itself
- [ ] "fix" finds Mendii: mute the sound (`wpctl set-mute @DEFAULT_AUDIO_SINK@ 1`), Unmute fixes it, the
      details show the commands
- [ ] "undo" finds Mendii's "Go back in time": after `sudo apt install cowsay`, a "Before installing cowsay" copy shows up;
      "Go back to this" asks for the password, restarts into it, cowsay is gone, `ls /` still has your stuff
- [ ] "games" finds Gamii: driver row green on the real GPU (NVIDIA: red until MOK is enrolled), Steam games
      listed after Steam's first sign-in, Copy puts a launch option on the clipboard

## 4. Daily-driver checks (use it as your main OS for a week)
- [ ] Suspend/resume, lid close, brightness keys, WiFi, Bluetooth, audio (speakers + headphones + mic)
- [ ] Steam installs, logs in, a Proton game runs; `mangohud` and `gamemoderun` launch options work
- [ ] NVIDIA machine: driver 620 preinstalled from NVIDIA's repo; survives a gaming-kernel update (dkms rebuilds via linux-headers-amd64)
- [ ] `sudo apt update && sudo apt upgrade` clean; `ufw status` active
- [ ] `dpkg -l | wc -l` package count noted after each cleanup pass
- [ ] Idle RAM + boot time measured (`systemd-analyze`, `free -h`) so "snappy" is a number, not a feeling

## 5. Friend's laptop checklist
- [ ] Which GPU? NVIDIA: on the first restart after install, enroll the driver key (blue MOK screen, password `torii`)
- [ ] Secure Boot ON (laptops ship that way; the signed USB boots with it)
- [ ] TPM (fTPM/PTT) and IOMMU (AMD-Vi/VT-d) on in the firmware: `torii-drivers` shows ✓ for Fortnite
- [ ] UEFI mode (no legacy/CSM): Torii installs are UEFI-only
- [ ] Back up anything on the laptop first; decide dual-boot vs wipe
- [ ] Do a full run-through on a spare USB + the laptop's own live session before installing
