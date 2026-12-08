# Torii roadmap

## Open decisions
- **Package cleanup pass.** Go through config/packages/*.list line by line and cut.
- Third-party kernel (XanMod / Liquorix) for lower latency: more speed, but a third-party apt repo to maintain.

## Next up
- Fortnite on NVIDIA: does Epic accept dkms modules signed with a per-PC MOK key? Test on real hardware
- Package rofi as a .deb in our own repo so torii-update can update it
- Real `.deb` packages (`torii-apps`, `torii-base`, `torii-gaming`, `torii-branding`) and our own apt repo, replacing the
  overlay copy. This is how installed PCs (the friend's laptop) get new apps and fixes through torii-update / Storii
- Opt-in `torii-boost` toggle (e.g. `mitigations=off`) with a clear security warning, off by default
- Final AI-generated Torii logo (branding/LOGO-PROMPT.md)
- Measure idle RAM / boot time vs Windows, put the numbers in the README
- CI: build the ISO on every change, run a QEMU boot smoke test

## Done in v0.1 testing
Secure Boot chain (shim + systemd-boot, USB + installed), lockdown/IOMMU for Fortnite, btrfs + snapper time machine, gaming + safe kernel, torii-update, torii-drivers,
NVIDIA 620 preinstalled (removed on non-NVIDIA installs), all seven Torii apps on Tauri 2, stock Hyprland (Lua),
noatime + zstd compression on btrfs, encrypted DNS, no telemetry, sysctl/kernel hardening, rofi 2.x,
brightnessctl/playerctl.

## Known risks in v0.1
- The installer path (Calamares partition/mount/unpackfs overrides, torii-boot-install, ESP at /boot) is
  untested end to end
- Time machine restore (initramfs script) untested on a real snapshot
- Calamares "install alongside Windows" reuses Windows' EFI partition (often 100 MB): too small for two
  kernels + initrds. Wipe-install or a bigger ESP needed
- NVIDIA 620 + dkms on the 7.3 backports kernel: builds in the image, untested on hardware
