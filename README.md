# Torii

A bare-bones, gaming-tuned Debian 13 ("trixie") remix: stock Hyprland to rice, Limine boot menu with a
time machine, NVIDIA ready, no bloat. Built for a first-time Linux user who games.

> **Status: v0.1 in testing.** The ISO builds and the live session boots to Hyprland (BIOS + UEFI, QEMU).
> The installer (Limine + btrfs + snapper) is written but not yet test-installed. See `docs/TESTING.md`.

## Build it (on CachyOS or any Linux with podman/docker)

```bash
./tools/check-packages.sh        # ~1 min: do all packages exist in trixie? saves a failed build
SQUASH_LEVEL=3 ./build/podman-build.sh   # quick test build (bigger ISO)
./build/podman-build.sh                  # final build (smaller ISO, slower)
# -> out/torii-0.1-amd64.iso (+ .sha256)
```

Test boot in QEMU first (BIOS): 
`qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -cdrom out/torii-0.1-amd64.iso -boot d -device virtio-vga-gl -display gtk,gl=on`
(Hyprland needs GPU acceleration in the VM; plain `-vga virtio` may give a black screen)
(for UEFI add `-bios <path to OVMF.fd>`; the path differs per distro)

## What's inside

| Path | What it is |
|---|---|
| `config/distro.conf` | name, version, Debian suite, which package lists to install |
| `config/packages/*.list` | package lists (`pkg?` = optional, skipped if missing) |
| `build/` | `podman-build.sh` wrapper, `build-iso.sh` (bootstrap, squashfs, ISO), chroot hooks |
| `overlay/` | files copied into the image: tuning, branding, tools, desktop launchers |
| `branding/` | logo SVG + generator, `wallpaper.jpg`; `render.sh` makes every PNG the OS needs |
| `tools/` | `check-packages.sh` (pre-flight), `test-limine-sync.sh` (boot menu self-check) |
| `docs/` | testing checklist + roadmap |

## Torii's own tools

| Command | What it does |
|---|---|
| `ezcmd` | The app (GTK4/libadwaita, `Super+F1` or the app launcher): every command in plain English with a memory trick, a safe "Try it" button, ranks, and a **Make it yours** ricing guide (backup/restore, wallpaper, config). `ezcmd <word>` / `ezcmd --cli` = terminal version. |
| `torii-update` | Snapshot, then update everything (apps, system, drivers, safe kernel), tidy up, refresh the boot menu. |
| `torii-drivers` | Detects CPU + GPUs from `/sys`, sets up NVIDIA (NVIDIA's repo for RTX 20+, Debian 550 for GTX 900/1000). EZCMD shows a banner when something's missing. |

Behind the scenes: `torii-boot-install` (installer: Limine + snapper), `torii-limine-sync` (writes the boot
menu), `torii-safe-kernel` (keeps one Debian stable kernel next to the gaming kernel), and the
`torii-restore` initramfs script (the time machine).

## Boot menu + time machine (Limine)

Limine (built from a pinned, checksummed release) on the USB and the installed system. The EFI partition is
mounted at `/boot` because Limine reads FAT, not btrfs. Menu: **Torii** (backports gaming kernel),
**Torii (safe kernel)** (Debian stable), **Time machine** (snapper snapshots, taken before every apt run
and by `torii-update`). Picking a snapshot swaps the root subvolume `@` for it inside the initramfs, before
anything mounts; the old system is kept as `@broken-before-<N>`. `/home` is its own subvolume, so a
restore never touches personal files. UEFI installs only (no legacy BIOS).

## Desktop: Hyprland

Stock Hyprland 0.55 config (Lua) from trixie-backports, so every tutorial matches while he learns to rice.
Torii only adds a clearly marked block at the bottom: wallpaper, polkit agent, idle lock, game tearing
rule, shader cache sizes, `Super+F1` for EZCMD. Stock keys: `Super+Q` terminal, `Super+R` apps,
`Super+C` close, `Super+M` exit.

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
