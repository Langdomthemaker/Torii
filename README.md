<p align="center"><img src="branding/logo.svg" width="96" alt="Torii"></p>
<h1 align="center">Torii</h1>
<p align="center"><b>A fast, private Linux for playing games.</b><br>Built on Debian 13, tuned for gaming out of the box, simple enough to be your first Linux.</p>
<p align="center"><a href="https://langdomthemaker.github.io/Torii/"><b>Website</b></a> · <a href="https://github.com/Langdomthemaker/Torii/releases/latest"><b>Download the ISO</b></a></p>

<p align="center">
<img src="tools/site/gallery/termii.jpg" width="49%" alt="Your Torii apps"> <img src="tools/site/gallery/decorii-displays.jpg" width="49%" alt="Decorii">
<img src="tools/site/gallery/gamii-overlay.jpg" width="49%" alt="Gamii FPS overlay"> <img src="tools/site/gallery/mendii-health.jpg" width="49%" alt="Mendii">
</p>

- **Ready to play:** Steam and Proton, GameMode, MangoHud, controllers, NVIDIA/AMD/Intel drivers, games skip the compositor.
- **Fast:** full kernel preemption, zram, per-drive I/O schedulers, BBR, no background jobs mid-game.
- **Undo anything:** a btrfs snapshot before every install and update, bootable from the menu.
- **Private:** no telemetry, firewall on, encrypted DNS, Secure Boot, automatic security updates.
- **Apps:** Storii, Gamii, Decorii, Tunii, Mendii, Termii, and Portii (beta) from Storii.

> **Status: v0.1 beta.** Tested in VMs; first real-hardware installs are happening now.

---

# Building Torii

## Build it (on CachyOS or any Linux with podman/docker)

```bash
./tools/check-packages.sh        # ~1 min: do all packages exist in trixie? saves a failed build
SQUASH_LEVEL=3 ./build/podman-build.sh   # quick test build (bigger ISO)
./build/podman-build.sh                  # final build (smaller ISO, slower)
# -> out/torii-0.1-amd64.iso (+ .sha256)
```

Test boot in QEMU (UEFI only; Torii has no legacy BIOS boot):
`qemu-system-x86_64 -enable-kvm -machine q35 -m 4G -smp 4 -bios <OVMF.fd> -cdrom out/torii-0.1-amd64.iso -device virtio-vga-gl -display gtk,gl=on`
(Hyprland needs GPU acceleration in the VM; plain `-vga virtio` may give a black screen. For a Secure Boot
test use the `OVMF_CODE_4M.secboot.fd` + `OVMF_VARS_4M.ms.fd` pair from Debian's `ovmf` package.)

## What's inside

| Path | What it is |
|---|---|
| `config/distro.conf` | name, version, Debian suite, which package lists to install |
| `config/packages/*.list` | package lists (`pkg?` = optional, skipped if missing) |
| `build/` | `podman-build.sh` wrapper, `build-iso.sh` (bootstrap, squashfs, ISO), chroot hooks |
| `apps/` | Torii's own apps (Rust + Tauri 2 workspace; `webkit/` is the shared window and look) |
| `overlay/` | files copied into the image: tuning, branding, tools, desktop launchers |
| `branding/` | logo SVG + generator, `wallpaper.jpg`; `render.sh` makes every PNG the OS needs |
| `tools/` | `check-packages.sh` (pre-flight), `test-apps.sh` (app tests), `test-boot-sync.sh` (boot menu self-check) |
| `docs/` | testing checklist + roadmap |

## Torii's apps

Small Rust apps (about 0.5 MB each, nothing running in the background) with one shared look. Tap Super and
type the name, or just what you want ("settings", "fix", "undo", "games"):

| App | What it's for |
|---|---|
| Torii Setup | First boot, like a new Mac: Wi-Fi, your account and photo, light or dark, apps to install |
| Tunii | Settings: display (with "keep or go back"), night light, sound, Bluetooth, mouse, keyboard, power, dark mode |
| Storii | App store: Debian's apps and Flathub (Discord, Spotify, game launchers) in one place |
| Decorii | Wallpapers, pictures or live videos (paused while you game) |
| Mendii | Finds and fixes common problems (internet, sound, disk, updates), shows the commands, and can go back in time to before an install or update (your files are never touched) |
| Gamii | Game doctor: driver checks, your Steam games and their Proton, launch options, crash errors |
| Termii | Forgot a command? Every command in plain English, a safe "Try it", and a ricing guide (`Super+F1`) |

## Torii's own tools

| Command | What it does |
|---|---|
| `termii <word>` | Termii in the terminal, e.g. `termii copy`; `termii --cli` to browse. |
| `torii-update` | Snapshot, then update everything (apps, system, drivers, safe kernel), tidy up, refresh the boot menu. |
| `torii-drivers` | Detects CPU + GPUs from `/sys`, sets up NVIDIA (NVIDIA's repo for RTX 20+, Debian 550 for GTX 900/1000), finishes the NVIDIA Secure Boot key, and checks **Fortnite-readiness** with a plain fix per missing item. Termii shows a banner when something's missing. |
| `torii-dns` | Encrypted DNS status; `torii-dns off` / `on` for hotel/airport Wi-Fi login pages. |

Behind the scenes: `torii-boot-install` (installer: boot chain, snapper, NVIDIA key), `torii-boot-sync`
(writes the boot menu, keeps the signed boot files current), `torii-safe-kernel` (keeps one Debian stable kernel next to the gaming kernel), and the
`torii-restore` initramfs script (the time machine).

## Boot: Secure Boot + time machine (systemd-boot)

Signed chain on the USB and the installed system: shim (Microsoft-signed) -> systemd-boot (Debian-signed) ->
Debian kernel. Boots with Secure Boot ON, so Windows laptops need no firmware changes. The EFI partition is
mounted at `/boot` (2 GB, FAT). Menu: **Torii** (backports gaming kernel; lockdown, IOMMU, kexec off: what
Fortnite's Easy Anti-Cheat requires), **Torii (safe kernel)** (Debian stable, no lockdown: always a way in),
**Time machine**: snapper snapshots (before/after every apt run, at boot and by `torii-update`) are
restored from Mendii's "Go back in time" (asks for the password), NOT from the boot menu: a menu entry would
roll back, old password included, with no password. Mendii writes a one-shot entry; the restore swaps the
root subvolume `@` for the snapshot inside the initramfs, before anything mounts; the old system is kept as `@broken-before-<N>`. `/home` is its own subvolume, so a
restore never touches personal files. The menu editor is disabled. UEFI installs only (no legacy BIOS).

NVIDIA under Secure Boot: the installer makes a per-PC driver key and queues it; on the first restart a blue
"MOK management" screen asks once to enroll it (password `torii`). dkms signs later driver builds itself.

## Security + privacy

No telemetry (no popularity-contest, no connectivity checks; Firefox locked down by policy: telemetry,
studies, crash upload, Pocket, sponsored content, AI chatbot off; HTTPS-only). Encrypted DNS: systemd-resolved,
DNS-over-TLS to Quad9 only, no plain-text fallback. Random Wi-Fi MAC per network. Firewall (ufw) denies
incoming; nothing listens. AppArmor, automatic security updates, kernel lockdown, sysctl hardening
(BPF root-only, ptrace scope 1, protected files, no ICMP redirects), slab/stack hardening flags.
None of it touches the GPU path or the scheduler. The build fails if any system file is user-owned.

## Desktop: Hyprland

Stock Hyprland 0.55 config (Lua) from trixie-backports, so every tutorial matches while you learn to rice.
Torii only adds a clearly marked block at the bottom: wallpaper, polkit agent, idle lock, game tearing
rule, shader cache sizes, highest refresh rate, VRR + direct scanout for fullscreen games, smoother
ease-out/spring animations, `Super+F1` for Termii. Launcher: rofi 2.x (native Wayland; Debian only has the
X11 1.7, so the build compiles the pinned release), themed glass. Terminal foot, lock screen hyprlock, both
themed from the torii photo. Stock keys: `Super+Q` terminal, `Super` (tap) apps, `Super+C` close, `Super+M` exit.

## Performance tuning (all in `overlay/`)

zram swap (zstd), gaming sysctls (`vm.max_map_count`, dirty-page limits, BBR), per-disk I/O schedulers,
earlyoom, fast systemd timeouts, no wait-online delay, nothing installs "Recommends", no boot splash,
Steam + GameMode + MangoHud, backports kernel + Mesa. Gaming extras: ntsync (Proton thread sync),
`split_lock_mitigate=0`, GameMode config (renice + performance power profile), tearing for fullscreen
games, no man-db/e2scrub timers firing mid-game. Security stays on: AppArmor, ufw, automatic security updates, no `mitigations=off`.

## Rebranding

Put the AI-generated logo at `branding/logo.png` (prompt in `branding/LOGO-PROMPT.md`), then run
`branding/make_assets.py && branding/render.sh`. (`logo.svg` is only a placeholder.)
Needs `rsvg-convert`, ImageMagick and Python `fontTools`.
