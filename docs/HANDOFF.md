# Torii: where work stands (handoff, 2026-12-06)

Read this first in a new session, then `docs/ROADMAP.md` and `docs/TESTING.md`.

## Rules that still apply
- Ask before adding ANY package (one line each in `config/packages/*.list`, with a comment). No Recommends.
- Commit as you go (repo-local identity Langdomthemaker), push to origin/main when a batch works.
- Test VMs: files in `~/.cache/torii-vm` (NOT /tmp: it's RAM). Test windows hidden unless the user asks to see.
- Never `pkill -f` / `pgrep -f` a pattern that appears in your own command line.
- Casual tone, explain why, options with a recommended pick at real choices.

## Done (all pushed unless noted)
- Boot: shim (Microsoft-signed) -> systemd-boot (Debian-signed) -> Debian kernel, on USB + installed.
  Verified in OVMF with Secure Boot ON (Microsoft keys): ISO boots to the menu and kernel.
  `torii-boot-sync` writes entries (gaming kernel default with lockdown/IOMMU/kexec-off for Fortnite EAC,
  safe kernel without lockdown, snapper "Time machine" entries). `tools/test-boot-sync.sh` passes.
- Scripted install of build 15 (same steps as Calamares): partitions, subvolumes, user (+gamemode group),
  torii-boot-install, initramfs: all OK.
- Security: no telemetry (Firefox policy), encrypted DNS (systemd-resolved, DoT to Quad9, `torii-dns`),
  MAC randomization, sysctl + kernel hardening, build fails on user-owned files.
- Desktop: stock Hyprland 0.55 Lua + Torii block; rofi 2.1.2 compiled in the build (glass theme, Super+R,
  spring/popin layer animations); hyprlock themed; brightnessctl/playerctl; hyprland-guiutils (committed,
  not in a build yet).
- EZCMD rewritten in Rust (`apps/ezcmd`, gtk4-rs 0.10 + libadwaita 0.8, Debian rustc 1.85). 4 tests pass.
  54 MB RAM vs 80 MB (Python), 0.5 MB binary. NOT yet wired into the build (see Next).

## Verified 2026-12-06: installed system under Secure Boot (OVMF + Microsoft keys)
SecureBoot enabled, lockdown [integrity], kexec disabled, bpf in the LSM list, no failed units, boot 21.8 s
in an emulated VM (no KVM). DNS-over-TLS to Quad9 works. apt install made snapper pre/post snapshots; the
systemd-boot menu shows Torii, safe kernel and Time machine entries. Log: `~/.cache/torii-vm/inst/post-sb.log`.
Test disk + firmware for reruns: `~/.cache/torii-vm/inst/` (serial.py + scripts in `~/.cache/torii-vm/`).

## Next, in order
1. **Wire Rust EZCMD into the build**: build container gets `cargo rustc libgtk-4-dev libadwaita-1-dev`;
   `build-iso.sh` step 0 runs `cargo build --release --locked` in `apps/` (CARGO_HOME=/torii/cache/cargo),
   installs `ezcmd` to `/usr/lib/torii/ezcmd-app`; `overlay/usr/local/bin/ezcmd` execs it; delete
   `ezcmd-app.py`; swap `gir1.2-gtk-4.0 gir1.2-adw-1` for `libgtk-4-1 libadwaita-1-0` in desktop.list
   (same GTK stack, already approved). Commit `apps/Cargo.lock`.
2. **EZCMD dotfiles lesson** (Make it yours): what dotfiles are, back up, explore others, and the user's
   setup as a showcase: Iridium Shell by Sarods2D (MIT, keep LICENSE + credit), source = user's working copy
   in `~/dotfiles/config/quickshell` minus prefs.json, app_usage.json, *.bak*, weather (WeatherBackend +
   weather widgets/cards: user said remove), wallpaper art. "Use this setup" installs `quickshell` (trixie-
   backports, ~450 MB Qt6) only when pressed. Missing in Debian: matugen, Material Symbols font (needs a
   pinned download), cava/ffmpeg/mpv features: hide or degrade gracefully. Quickshell 0.3.0 (Debian) vs 0.3.2
   (user's): test for API breaks.
3. **Prism in Rust** (user's Electron app `~/prism-wallpaper`, MIT, ~1500 lines): GTK4 UI, exits when closed;
   renderers: mpvpaper (compile pinned release in the build, like rofi) for video, swaybg for images;
   keep gamewatch (pause wallpaper during fullscreen games), hardware decode, fps cap. Steam Workshop via the
   Steam client (lib/steam_ugc.py logic), MotionBGs/MoeWalls sources. linux-wallpaperengine later (huge).
4. **Storii** (the user's name for the Torii store): Rust GTK4 app on Debian AppStream + apt (pkexec),
   for apps AND game launchers (Steam, Heroic/Lutris if in Debian, Epic launcher .deb for Fortnite).
   Needs the `appstream` package: ASK first.
5. **Laptop + external monitor + keyboard/mouse gaming** (friend's setup): monitor rule already
   `highrr, auto` for every output; add a lid-switch bind that disables the laptop panel when an external
   monitor is connected (check Hyprland 0.55 Lua syntax for switch binds in
   `/usr/share/hypr/stubs/hl.meta.lua`), keep logind `HandleLidSwitchDocked=ignore` (default), consider
   flat mouse accel for mice only, test hotplug. NVIDIA laptops: HDMI is often wired to the dGPU, so check
   Hyprland multi-GPU (AQ_DRM_DEVICES) on real hardware.
6. **Sinch support** (user's Switch->PC recompiler, `~/Downloads/sinch-xlate`): runtime needs python3 +
   python3-cryptography, clang + lld + llvm (generates and compiles C), SDL2, Vulkan. Compiler toolchain is
   big: propose an on-demand install (EZCMD Gaming card / `torii-sinch-setup`), ASK before adding packages.
7. Daily-driver gaps to propose (packages, ASK): notification daemon (unless Iridium), screenshots
   (grim + slurp + wl-clipboard), file manager, Bluetooth/audio GUI, xdg-desktop-portal-gtk.
8. Then: Calamares GUI install test, NVIDIA MOK flow on real hardware, boot-time measurement, docs.
