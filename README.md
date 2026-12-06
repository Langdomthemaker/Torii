# Torii

A bare-bones, gaming-tuned Debian 13 ("trixie") remix. A calm white look, no bloat,
and one custom tool: EZCMD, the "I forgot the command" button.

> **Status: v0.1 build kit. Nothing in here has been built or booted yet.** The scripts are
> syntax-checked and ezcmd was run, but the ISO build itself
> needs a machine with podman. See `docs/TESTING.md` before this goes on a friend's laptop.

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
| `branding/` | logo SVG + generator; `render.sh` makes every PNG the OS needs |
| `docs/` | testing checklist + roadmap |

## The one tool: EZCMD

`ezcmd` (top-bar button, `Super+F1`, or type `ezcmd`): every command explained in plain English, with a
picture to remember it by, a safe "run it" button, rank-ups and hype.

## Desktop: Hyprland

Animated tiling Wayland, from Debian's official trixie-backports. Calm light theme; blur and shadows are
off for speed and FPS; snappy animations stay on. Keys: `Super+Enter` terminal, `Super+D` apps,
`Super+Q` close, `Super+F` fullscreen, `Super+L` lock, `Super+F1` EZCMD. Configs in `overlay/etc/skel/.config/`.

## Performance tuning (all in `overlay/`)

zram swap (zstd), gaming sysctls (`vm.max_map_count`, dirty-page limits, BBR), per-disk I/O schedulers,
earlyoom, fast systemd timeouts, no wait-online delay, nothing installs "Recommends", no boot splash,
Steam + GameMode + MangoHud, backports kernel + Mesa. Security stays on: AppArmor, ufw, automatic security updates, no `mitigations=off`.

## Rebranding

Put the AI-generated logo at `branding/logo.png` (prompt in `branding/LOGO-PROMPT.md`), then run
`branding/make_assets.py && branding/render.sh`. (`logo.svg` is only a placeholder.)
Needs `rsvg-convert`, ImageMagick and Python `fontTools`.
