<p align="center"><img src="branding/logo.svg" width="104" alt=""></p>
<h1 align="center">Torii</h1>
<p align="center"><b>A fast, private Linux for playing games.</b><br>
Built on Debian 13, tuned for gaming out of the box, simple enough to be your first Linux.</p>

<p align="center">
<a href="https://github.com/Langdomthemaker/Torii/releases/latest/download/torii-0.1-amd64.iso"><img alt="Download Torii 0.1" src="https://img.shields.io/badge/Download-Torii%200.1%20beta-b06a55?style=for-the-badge"></a>
<a href="https://langdomthemaker.github.io/Torii/"><img alt="Website" src="https://img.shields.io/badge/Website-langdomthemaker.github.io-3a3631?style=for-the-badge"></a>
</p>
<p align="center">
<a href="https://sourceforge.net/projects/torii/files/">SourceForge mirror</a> ·
<a href="https://github.com/Langdomthemaker/Torii/releases/latest">Checksum and release notes</a> ·
64-bit PCs with UEFI · 1.9 GB
</p>

<p align="center"><img src="tools/site/gallery/termii.jpg" width="88%" alt="The Torii desktop with the Torii apps hub open"></p>

## Why Torii

| | |
|---|---|
| **Ready to play** | Steam and Proton, GameMode, MangoHud, controllers and NVIDIA, AMD or Intel drivers are set up on install. Fullscreen games skip the compositor for the lowest input lag. |
| **Fast all the way down** | A gaming kernel with full preemption, compressed memory in RAM, the right disk scheduler for each drive, ntsync for Proton, and no background jobs firing mid-game. |
| **Undo anything** | A snapshot before every install and update. Something broke? Go back in time from Mendii. Your files are never touched. |
| **Private by default** | No telemetry, firewall on, encrypted DNS, Secure Boot with lockdown, and security updates that install themselves. |
| **Your first Linux** | Every app explains itself in plain words and shows the command it ran, so you learn as you go. |

## The apps

One small app for each job. Tap <kbd>Super</kbd> and type its name, or what you want ("settings", "fix", "games").

| | App | What it does |
|:-:|---|---|
| <img src="tools/site/storii.svg" width="40" alt=""> | **Storii** | Apps and games from Debian and Flathub in one store, with clean, complete removal. |
| <img src="tools/site/gamii.svg" width="40" alt=""> | **Gamii** | Tune each game, an FPS overlay with a live preview, GE-Proton installs checked before they run, a task manager. |
| <img src="tools/site/decorii.svg" width="40" alt=""> | **Decorii** | Live wallpapers per screen that color the whole desktop and pause while you play. |
| <img src="tools/site/tunii.svg" width="40" alt=""> | **Tunii** | Settings: look and feel, displays and adaptive sync, sound, input, power, lock and sleep. |
| <img src="tools/site/mendii.svg" width="40" alt=""> | **Mendii** | Twelve health checks fixed with one button, startup speed, cleanup, and going back in time. |
| <img src="tools/site/termii.svg" width="40" alt=""> | **Termii** | The terminal in plain English, with safe "Try it" examples and guided lessons in a sandbox. |
| <img src="tools/site/portii.svg" width="40" alt=""> | **Portii** (beta) | Switch games you dumped from your own console, as PC games, and streamed to a modded Switch. |

<p align="center">
<img src="tools/site/gallery/decorii-displays.jpg" width="49%" alt="Decorii displays page">
<img src="tools/site/gallery/gamii-overlay.jpg" width="49%" alt="Gamii FPS overlay page">
<img src="tools/site/gallery/mendii-health.jpg" width="49%" alt="Mendii health checks">
<img src="tools/site/gallery/tunii-look.jpg" width="49%" alt="Tunii look and feel">
</p>

More pictures in the [gallery](https://langdomthemaker.github.io/Torii/#gallery).

## Install

1. **Download** the ISO above. Check it: `sha256sum -c torii-0.1-amd64.iso.sha256`.
2. **Write it to a USB stick** (4 GB or more) with Impression, Ventoy or `dd`, or Rufus on Windows (DD mode).
3. **Start from the stick** using your PC's boot menu (often F12, F8 or Esc). Secure Boot can stay on.
4. **Install.** The installer opens by itself. Pick the disk, make your account, and you're done in about 10 minutes.

NVIDIA under Secure Boot: on the first restart a blue screen asks once to enroll Torii's driver key
(Enroll MOK, Continue, Yes, password `torii`).

## Good to know

- **Anti-cheat:** games whose anti-cheat supports Linux run (Fortnite's Easy Anti-Cheat requirements are
  met). Games that block Linux in their anti-cheat, like Valorant, don't run on any Linux.
- **Updates** come by themselves: Debian security fixes daily, Torii's apps overnight. `torii-update` does
  everything at once, with a snapshot first.
- **Status:** 0.1 is a beta. It's tested in virtual machines, and first installs on real PCs are happening now.
  Found a problem? [Open an issue](https://github.com/Langdomthemaker/Torii/issues).

<details>
<summary><b>Under the hood</b></summary>

**Boot.** shim (Microsoft-signed) → systemd-boot (Debian-signed) → Debian kernel, so Secure Boot stays on.
Menu: Torii (backports gaming kernel with lockdown, IOMMU and kexec off, which Easy Anti-Cheat requires) and
Torii (safe kernel, Debian stable). Snapshots are restored from Mendii (password required), never from the
boot menu; the restore swaps the root subvolume inside the initramfs and keeps the old one. `/home` is its own
subvolume.

**Security.** systemd-resolved with DNS-over-TLS to Quad9 and no plain-text fallback, random Wi-Fi MAC,
ufw denying incoming, AppArmor, sysctl and slab/stack hardening, Firefox telemetry off by policy. SysRq
allows only sync, read-only remount and reboot. None of it touches the GPU path or the scheduler.

**Performance.** `preempt=full`, zram (zstd) with zswap off, `vm.max_map_count`, BBR, per-disk I/O
schedulers, earlyoom, ntsync, `split_lock_mitigate=0`, GameMode (renice + performance power profile),
tearing and direct scanout for fullscreen games, NVIDIA PAT, no man-db or e2scrub timers. No
`mitigations=off`.

**Desktop.** Stock Hyprland 0.55 (Lua config) so every tutorial matches, plus one marked Torii block.
rofi 2.x launcher, foot terminal, hyprlock, all themed from the wallpaper.

**Tools.** `torii-update` (snapshot, then update everything), `torii-drivers` (GPU detection, NVIDIA setup,
Fortnite-readiness check), `torii-dns` (`off` / `on` for hotel Wi-Fi logins), `termii <word>` in the terminal.

</details>

<details>
<summary><b>Build it yourself</b></summary>

On any Linux with podman or docker:

```bash
./tools/check-packages.sh                     # 1 min: do all packages exist? saves a failed build
SQUASH_LEVEL=3 ./build/podman-build.sh        # quick test build (bigger ISO)
SQUASH_COMP=xz ./build/podman-build.sh        # release build (fits GitHub's 2 GiB limit)
# -> out/torii-0.1-amd64.iso (+ .sha256)
```

Test in QEMU (UEFI only): `qemu-system-x86_64 -enable-kvm -machine q35 -m 4G -smp 4 -bios <OVMF.fd>
-cdrom out/torii-0.1-amd64.iso -device virtio-vga-gl -display gtk,gl=on`. For Secure Boot use Debian's
`OVMF_CODE_4M.secboot.fd` + `OVMF_VARS_4M.ms.fd`.

| Path | What it is |
|---|---|
| `config/` | name, version, Debian suite, package lists |
| `build/` | build wrapper, ISO builder, chroot hooks, package and repo builders |
| `apps/` | Torii's apps (Rust + Tauri 2 workspace; `webkit/` is the shared window and look) |
| `overlay/` | system files copied into the image: tuning, branding, tools |
| `branding/` | logo, wallpaper and the asset generator |
| `tools/` | pre-flight checks, tests, the website (`tools/site`), repo publishing |
| `docs/` | testing checklist, roadmap, handoff notes |

</details>

## License

Torii's own code is under the [MIT License](LICENSE). Debian, Hyprland and the other software it ships
keep their own licenses.
