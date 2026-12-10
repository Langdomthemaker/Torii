# Torii: where work stands (handoff, updated 2026-12-09)

## Start here (2026-12-10, after the friend test)
The user is installing Torii on THEIR OWN machine; work happens there (logs, config, commands they paste), not in the VM. Never screenshot their desktop without asking.
A friend installed v0.1.1 on real hardware and gave up for CachyOS: lots of real-hardware bugs. Fixed + PUBLISHED (torii-desktop 0.1.202612100031, `sudo torii-update`):
- Keyboard layout: the installer saves it in /etc/X11/xorg.conf.d/00-keyboard.conf, the desktop read /etc/default/keyboard (so non-US users got US: install password != desktop password). torii-keyboard-sync (postinst + torii-boot-install).
- Screen share: the installer REMOVED qt6-wayland (packages.conf) so hyprland-share-picker aborted ("no Qt platform plugin wayland"). torii-desktop now Depends on it; packages.conf no longer removes it (ISO fix needs a rebuild).
- Boot splash (Plymouth, torii-splash-setup), clean boot menu names, systemd-timesyncd, Storii polkit keep-password, fullscreen/minimize buttons via hyprctl (Super+Shift+M shows minimized; Super+M = log out), Tunii Swap left/right + Scroll/One-at-a-time layouts, flat app icons (tools/dev/make-icons.py).
COMMITTED, NOT PUBLISHED / not in any ISO: Waybar taskbar (skel config + Decorii writes waybar/colors.css; new users only; never rendered), Termii launcher rename ("Termii (learn commands)", no 'terminal' keyword), qt6-wayland not removed by installer.
OPEN (need the user's machine):
1. Terminal from the rofi launcher "wouldn't work" for the friend while Super+Q (foot) did. foot.desktop looks right (Exec=foot, /usr/local/share/applications); not reproduced. Ask: `rofi -show drun -filter Terminal 2>&1 | head`.
2. Main (backports) kernel wouldn't boot, safe kernel did, resolution wrong. Suspect NVIDIA + MOK key not enrolled (blue screen, password torii) or the SECURE cmdline (lockdown=integrity). Need GPU + `journalctl -b -1 -p err`, `mokutil --sb-state`.
3. "sudo isn't recognized": sudo is fine on a real VM install (/usr/bin/sudo, user in sudo group). Most likely he typed it in Termii (practice sandbox, 17 commands). Unconfirmed.
4. Discord screen share after the qt6 fix: unverified on hardware. Colour theming "didn't work well", general usability: no specifics yet.
5. Hyprland output is discarded at login (exec start-hyprland >/dev/null): a failing start shows only a blinking cursor. Consider logging to a file.
LESSONS: test non-US keyboard installs, the launcher path a new user takes, and real hardware; VM-only passes missed all of the above. Release ISO (xz, <2 GiB) not rebuilt since v0.1.1; rebuild only after the machine fixes.


Read this first in a new session, then `docs/ROADMAP.md` and `docs/TESTING.md`.

## Update 2026-12-09 night (read first, then the section below)
- Decisions: per-app colours inside apps (desktop chrome keeps the wallpaper accent); LibreWolf replaces Firefox (its own apt repo, pinned); Super+Shift+S = area screenshot, Print = screen (Iridium/Windows), scratchpad binds dropped.
- Published to the repo (torii-desktop 0.1.202612091405): LibreWolf source + pin, rofi like the user's, Foot shown as Terminal (footclient/foot-server hidden), Mendii Fix all, Super+? shortcut sheet (`tunii --keys`), Tunii night light schedule + power modes limited to what the PC has, Storii auto-fetches the catalog (empty catalog was why search found nothing), Liner via GitHub .deb (checksum-verified; WEB_APPS in storii), Sober, Modrinth, category examples, square windows (Hyprland draws border + rounding), hover-only scrollbars, edge fades, per-visit page containers + "That didn't load" retry, narrow-window icon sidebar, xdg-utils + iproute2 (xdg-open was MISSING from the v0.1 ISO: every "open link" and Tunii Default apps were broken).
- Button-mash report: ~/.cache/torii-vm/agent-mash2/REPORT.md (all real items fixed).
- ISO rebuilt 09:23 (SQUASH_LEVEL=3, 2.4 GiB, has LibreWolf, no Firefox). A release build needs SQUASH_COMP=xz and may now exceed GitHub's 2 GiB limit (LibreWolf is ~150 MB): check before releasing, SourceForge has no limit.
- OPEN: hover in the user's VM did nothing (cursor changed, no :hover paint) before the virgl change; Chromium shows hover rules fire, so it is WebKit-in-VM rendering. Ask the user if it persists, debug live. Not verified in real WebKit: colours, fades, compact sidebar, night light on real hardware.
- RELEASED v0.1.1 (GitHub + SourceForge /0.1.1/, same file name torii-0.1-amd64.iso, 2,069,778,432 bytes xz, sha256 257da93c...fae1a; v0.1 kept). Repo torii-desktop 0.1.202612091538. ISO tester report: ~/.cache/torii-vm/agent-iso/REPORT.md (all fixed except: Super+V floats at the tiled size; night light needs real hardware).
- Hover: the 'you' VM used usb-tablet (absolute pointer): Hyprland 0.55 sends no motion to apps with it. run.sh now uses usb-mouse + usb-kbd (Ctrl+Alt+G to grab). Not a WebKit bug.
- Next: the user's own VM install of v0.1.1 (`~/.cache/torii-vm/you/run.sh fresh`, ask first: wipes the test disk), then real install. Open: Super+V float size, hyprsunset on real hardware.

## Start here (2026-12-09, evening)
**v0.1 IS RELEASED.** Nothing in the release flow is pending.
- GitHub release v0.1 (ISO 2,035,634,176 bytes, xz build, sha256 ff979773...51bdc3) with notes:
  https://github.com/Langdomthemaker/Torii/releases/tag/v0.1. Boot-tested headless: live desktop + installer.
- SourceForge mirror: project `torii` (user account torridev), files in /home/frs/project/torii/0.1/.
  Upload: `rsync -e "ssh -i ~/.ssh/torii_sourceforge" FILE torridev@frs.sourceforge.net:/home/frs/project/torii/<ver>/`.
  Optional for the user: in SourceForge Files, click the ISO's (i) and set it as the default download.
- Website + apt repo live at https://langdomthemaker.github.io/Torii/ (tools/site, published by
  tools/publish-repo.sh, which signs the repo and force-pushes gh-pages). Repo has torii-desktop and
  torii-portii 0.2.0 (with the \r progress fix).
- GitHub page polished: README is a landing page, MIT LICENSE, description, homepage, topics, wiki/projects
  off. `branding/social-preview.png` (1280x640) must be uploaded BY THE USER: repo Settings > General >
  Social preview (no API for it).
- The last ISO speedrun install (VM) passed everything; pentest, button-mash and boredom reports are all
  handled (see git log 12-09). Agents' scratch output: ~/.cache/torii-vm/agent-*.

Do next, in order:
1. The user's own VM test install of the release ISO (`~/.cache/torii-vm/you/run.sh fresh`; it wipes the
   old test disk), then backup planning (one USB stick, Windows drive nearly full), then the real install
   on their 2 TB NVMe. Torii becomes their daily OS: keep improving it from there.
2. Open decision: per-app accent colours (boredom test's top ask) vs the rule "one accent from the
   wallpaper". Ask the user.
3. Projects after release, in the user's order: (1) gaming performance beyond Windows (Proton tuning,
   ntsync, Wine Wayland, shared shader cache); (2) a game hub (Gamii as a launcher for Steam/Epic/GOG + mods)
   including a Minecraft launcher better than CurseForge (instances, Modrinth/CurseForge modpacks, fast Java
   setup); (3) a light browser on the Torii app kit.
4. Crash reports in Portii: USER DECIDED 12-09 "on by default; telemetry is fine, it's just Sinch crash logs
   for us". PUBLISHED 12-09: repo has torii-portii 0.2.0+sinch9ae3408 (reports go through the live relay).
   To ship newer Sinch: tools/portii-sinch-snapshot.sh, `./build/podman-build.sh repo`, `tools/publish-repo.sh --no-build`. Settings switch "Send crash reports" (off = ~/.config/portii/reports-off),
   dim notice under the library. Transport is still open: sinch_report.py TOKEN is empty (reports queue locally);
   the Sinch agent owns choosing a relay. Never ship a token in the .deb. Torii itself still sends nothing.
5. Ideas the boredom test raised (not done): Tunii preset cards as live desktop mocks, Decorii brighter
   thumbnails + hover previews, Termii hub "Do this first" row, Gamii plain-English crash reasons, Mendii
   "Fix all" (DONE 12-09, published), bouncier window animations, Super+? cheat sheet (DONE 12-09: tunii --keys in
   rofi; the bind is in skel, so it reaches new installs and the next ISO only).

Rules (user): ask before big package additions, but small secure packages are OK'd. Never screenshot the
live desktop. Tests/renders headless, muted, nice'd. VM files in ~/.cache/torii-vm. Commit as
Langdomthemaker + Co-Authored-By line; check `git log origin/main..` before pushing (shared checkout:
another session owns windows/). The user's email is private.

New since 12-08 (all released):
- Performance: `preempt=full zswap.enabled=0`, NVIDIA PAT + suspend fix for the preinstalled driver,
  SysRq 176. Pentest fixes (boot lock fails closed, Decorii/Storii/Termii/Mendii hardening).
  Button-mash fixes (Termii/Decorii survive failed loads, Mendii spinner, Gamii late callback).
- Portii "Play on Switch" (stream.rs, docs/PORTII-SWITCH.md): Sunshine + Moonlight-Switch. Untested with a
  real Switch. iputils-ping added. Release builds: SQUASH_COMP=xz.

## Sinch (now owned by a separate agent: full handoff in docs/SINCH-FOR-PORTII.md)
- `docs/SINCH-AUDIT.md`: ranked list. Started in ~/Downloads/sinch-xlate (UNCOMMITTED): `sinch.py`
  `opt_flags()` = `-march=native` (SINCH_PORTABLE=1 to skip) + SINCH_PGO=gen|use play-profile builds;
  `runtime/sinch_rt.c` saves the profile at quick_exit. Baseline Skyward Sword HD headless uncapped: ~84 fps
  (nice 19). A -march=native rebuild was running to compare; check, then run Sinch's suite
  (`tests/run_recomp_test.sh`, must say 61 passed) before committing with Sinch's identity (its HANDOFF).
- 12-09 later: UNCOMMITTED in sinch-xlate: sinch.py opt_flags (-march=native, SINCH_PGO), sinch_rt.c
  at_quick_exit profile save, vk.c no-Vulkan stub now defines vk_stall_ns/vk_stall_n (the link bug).
  -march=native measured: no gain (SS HD ~80 vs ~84 fps, noise). Real bottleneck seen: one GPU wait
  (flush) per frame (5482 waits / 5482 frames), so CPU and GPU take turns; pipeline frames instead.
  This host has no /usr/include/vulkan: build with CPATH=~/Downloads/sinch-win-deps/Vulkan-Headers-1.4.369/include
  or the game silently builds without Vulkan. The SS HD build in build/01002DA013484000 was rebuilt that way.
  Audio still choppy (user, 12-09). A different agent owns Sinch/Portii from here.
- Next from the audit: compressed textures on the GPU (BC passthrough, ASTC decode not to RGBA32F),
  push descriptors, async pipeline compiles, Portii "Optimize this game" button for PGO.
- Skyward Sword audio still glitches (user confirmed 12-09). Sinch HANDOFF "Audio" section has the chain.
- Switch 2: user wants it in Portii/Sinch. Dumping Switch 2 games IS possible now (the user checked; their
  brother dumps games for Eden-era Switch 2 emulation). Portii plays the user's own dumps. Work needed: the
  CPU translator carries over (ARM64), but the GPU (Ampere-class, new command set), new system services and
  new file/crypto formats are new. Plan: keep Sinch's GPU and service layers generic, then add a Switch 2
  backend after Switch 1 games run well. Look at what the open Switch 2 emulation projects document first.
- AUDIO IS TOP PRIORITY (user, 12-09): "fix the Skyward Sword audio, or audio for all games." Known so far:
  the game mixes its own audio and hands audout ~30 buffers/s in movies (needs ~47). audout itself is
  correct (checked 12-09: queue, release, event, GetReleased). Vsync is a steady 60 Hz (not the cause).
  Next: measure with SINCH_AUDIO_STATS=1 + SINCH_AUDIO_WAV in the movie AND in gameplay; find what wakes
  job thread 23 (timer service? nvdec completion? a cv tied to video frame decode) and why it's 25-35 ms.
  Generic safety net for all games: when a source runs dry, stretch the last few ms instead of 5 ms of silence.

## After release: projects the user picked (in order)
1. Gaming performance beyond Windows: own Proton tuning (ntsync, Wine Wayland, shared shader cache).
2. A game hub (Gamii as launcher for Steam/Epic/GOG + mods), including a Minecraft launcher that beats
   CurseForge (instances, modpacks from Modrinth/CurseForge, fast Java setup).
3. A light browser on the Torii app kit.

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
- Desktop: stock Hyprland 0.55 Lua + Torii block; rofi 2.1.2 compiled in the build (glass theme, tap Super,
  spring/popin layer animations); hyprlock themed; brightnessctl/playerctl; hyprland-guiutils (committed,
  not in a build yet).
- Termii rewritten in Rust (`apps/termii`, gtk4-rs 0.10 + libadwaita 0.8, Debian rustc 1.85). 4 tests pass.
  54 MB RAM vs 80 MB (Python), 0.5 MB binary. NOT yet wired into the build (see Next).

## Verified 2026-12-06: installed system under Secure Boot (OVMF + Microsoft keys)
SecureBoot enabled, lockdown [integrity], kexec disabled, bpf in the LSM list, no failed units, boot 21.8 s
in an emulated VM (no KVM). DNS-over-TLS to Quad9 works. apt install made snapper pre/post snapshots; the
systemd-boot menu shows Torii, safe kernel and Time machine entries. Log: `~/.cache/torii-vm/inst/post-sb.log`.
Test disk + firmware for reruns: `~/.cache/torii-vm/inst/` (serial.py + scripts in `~/.cache/torii-vm/`).

## Verified 2026-12-06 (live ISO, Hyprland 0.55)
Prism restore + game mode stop/resume + --stop, apply lock (4 parallel restores = 1 renderer), no config
errors, lid + Print binds registered, Dolphin/grim/slurp present. Test scripts: `~/.cache/torii-vm/live/`.

## Torii Setup + no login manager (2026-12-07, fa69f39) — user's call
User asked for an Apple-style first boot and NO SDDM ("log in automatically, hyprlock is the only
password screen"). Design:
- Installer (Calamares) has no Users page. torii-boot-install makes a system account `torii-setup`
  (home /var/lib/torii-setup, hypr config -> /usr/share/torii/setup/hyprland.lua) and `torii-autologin
  torii-setup` (getty@tty1 drop-in). /etc/profile.d/torii-session.sh execs start-hyprland on tty1.
- That session runs `torii-setup` (apps/setup, Rust GTK4) full screen: Hello, Wi-Fi (nmcli), You (name,
  account, password, photo), Look (light/dark), Apps (6 Flathub picks), All set.
- "Start using Torii" -> pkexec /usr/lib/torii/torii-setup-apply (polkit rule 50-torii-setup: only the
  setup account, plus NetworkManager without prompts). Password on stdin. Makes the user (old installer
  groups), hostname `<user>-torii`, ~/.face (square crop; hyprlock rounds it), gsettings color-scheme,
  queues apps for torii-setup-apps.service (retries until online), autologin -> new user, restarts tty1.
- Desktop session starts locked (hyprlock --immediate-render) except once after setup
  (~/.cache/torii-skip-lock). torii-setup-cleanup.service deletes the setup account on the next boot.
- Live USB: same tty1 auto-login (drop-in written in post-10 for `live`; live-config has no getty step).
- Tests: `tools/test-apps.sh -p torii-setup` (4 pass). Helper input checks tested with hostile input.
  VERIFIED in the VM 2026-12-07 (GUI install -> first boot -> setup -> reboot): live USB autologin (no SDDM),
  installer without Users page, Setup full screen on first boot, nmcli sees the cable, account + groups +
  hostname sam-torii, lands on the desktop unlocked once, VLC installed by torii-setup-apps.service, reboot ->
  hyprlock with the full name, torii-setup account + home deleted, no failed units.
  Fixed from that run: account name stopped following the full name (set_text emits changed twice),
  dark look was dropped (no gsettings binary: `torii-setup --color-scheme` writes it via GIO), root helper
  used a fixed /tmp file (symlink attack) and read the photo as root (now read as PKEXEC_UID), Super+L lock
  bind was missing (the ready page promises it). These fixes are NOT yet re-run in a VM.
- Polish pass 2026-12-07 (8f44e21) with heydamir/unslop (GitHub; NOT the local Sekram unslop skill): photo-led
  Hello, gate mark + "n of 5" header, ink ramp + slate accent #4c6f99, weights 400-500, 10px controls, real
  light/dark desktop previews, keycaps on the ready page, dark palette. Screenshot it without a VM: run the
  binary in a debian container under `gtk4-broadwayd` and shoot with headless chromium;
  `TORII_SETUP_PAGE=look TORII_SETUP_DARK=1 torii-setup` opens any page. Mount the target DIR, not the binary
  file (a file bind-mount pins the old inode after a rebuild). Don't name CSS classes `title` (libadwaita rows use it).

## Torii apps now (2026-12-08): all seven on Tauri 2 (WebKitGTK), GTK4 kit removed
Supersedes the torii-kit section below (kept for history).
- `apps/webkit` (crate torii-web): window setup, one `call(ch, args)` command, built-in channels (accent, open,
  win), `already_open`, accent poller. `web/kit.css` + `web/kit.js` = the shared look and helpers
  (`torii.call/on/h/esc/toast/nav/icon/fmt`), copied into each app's web/ by its build.rs.
- New app: `tools/dev/tauri-scaffold.py NAME Title "desc" W H '[asset scope]' [extra deps]`, then src/main.rs
  with `fn dispatch(ch, args)` + `torii_web::app("org.torii.Name", tauri::generate_context!(), dispatch)`.
- WebKit renderer: `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` (set by torii-web). The legacy path leaves blank
  areas; never use CSS backdrop-filter on the transparent window (paints blank).
- Decorii (Workshop/MotionBGs/MoeWalls), Storii (eShop-style), Mendii (plain-words troubleshooter,
  "check while I'm away" timer), Gamii (tweak a game, task manager, suggested tweaks), Tunii (look and feel
  presets + sliders, display keep-or-revert, devices, startup/default apps, shortcuts), Termii (app hub,
  commands with Try it, ricing steps). Keybinds in skel hyprland.lua carry `description =` for Tunii.
- Tests: `tools/test-apps.sh` (Debian rustc). Dev loop: `tools/dev/builder.sh APP`, `WAIT=6 tools/dev/shot.sh APP`.
- `torii-iridium`: installs Sarods2D's Iridium Shell on Torii (Debian names, pinned+sha256 extras, Arch path
  shims, `--undo`). awww is built into the ISO (pinned Rust 1.89, build machine only). Missing: Google Sans (fallback font is used).

## Updates for installed PCs: the Torii apt repo (2026-12-08)
- `build/build-deb.sh` compiles rofi 2.x, mpvpaper, awww (pinned Rust 1.89 via rustup, build machine only) and
  the apps, and packs them with `overlay/usr` into ONE package, `torii-desktop` (version 0.1.<UTC date+time>).
  The ISO build installs that .deb (dpkg owns the files), so later versions replace them cleanly.
- Ship an update: `tools/publish-repo.sh` (= `build/podman-build.sh repo` + sign + force-push one commit to
  the gh-pages branch). Served at https://langdomthemaker.github.io/Torii/ (flat repo, `Suites: ./`).
- Installs read it via `/etc/apt/sources.list.d/torii.sources` (shipped in the package as a conffile, plus
  `preferences.d/torii-repo` = only torii-* packages may come from there, and `52torii-unattended` = updates
  overnight). torii-update + Storii's Updates page pick it up; Storii labels it "Torii apps and tools".
- Signing key: ed25519 `7765AE65CB8DDA87388F8FFADDF29D68D4B3A716`, private half in `~/.local/share/torii-repo`
  (NOT in git; the user must back it up). Public half: `overlay/usr/share/keyrings/torii-archive-keyring.gpg`.
- A PC installed before the repo existed: download the .deb from the Pages site, `sudo apt install ./torii-desktop_*.deb`.
- /etc changes (skel, hypr defaults, sysctl) still only reach new installs.

## Torii apps (2026-12-07): one look, all Rust, all on torii-kit (SUPERSEDED: see above)
Goal: included apps that help a new Linux user learn -> all four built, -ii names, unslop UI,
one theme, very lightweight, newbie-easy. All in `apps/` (workspace), installed by build-iso.sh step 0.
- `apps/kit` (torii-kit): the shared unslop CSS (light + dark ink ramp, slate accent), label/text/page/
  keycaps/dot helpers, `run()` (no shell) and `background()` (off the UI thread). Every app uses it, incl.
  Termii, Storii, Decorii, Setup.
- Mendii (fix-it): internet, sound, disk, half-done dpkg, failed units, Bluetooth; Fix buttons; details show
  the exact commands. Memorii (time machine): snapper copies with "Before installing X" headlines (dpkg status
  diff of pre/post), "Go back to this" = pkexec torii-timemachine N (bootctl set-oneshot) + reboot; snapper
  reads /.snapshots directly (root:sudo 750, set by torii-boot-install); snapper itself stays root-only. Gamii (game doctor): driver incl.
  NVIDIA-blocked-by-Secure-Boot, 32-bit Vulkan, GameMode, MangoHud; Steam games + Proton from VDF files;
  launch-option Copy buttons; PROTON_LOG error lines. Tunii (settings): display (15 s revert), sound, Bluetooth,
  pointer/scroll/layout, power mode, brightness, dark mode; writes ~/.config/hypr/tunii.conf -> tunii.lua
  (loaded last by hyprland.lua under pcall) + hyprctl reload.
- Each ~0.5 MB, ~45 MB RSS (mostly shared GTK). Nothing runs in the background.
- Icons: one family in overlay/usr/share/icons/hicolor/scalable/apps. Rofi shows GenericName and matches
  keywords, so "settings"/"fix"/"undo"/"games" find them. Tap Super = launcher (release bind).
- Screenshots without a VM: Broadway container + `cdp-shot.mjs` (CDP; the browser must be attached BEFORE the
  app starts, Broadway doesn't repaint changes made with no client). Tests: `tools/test-apps.sh` (all pass).
- NOT yet tested on a real Hyprland session: Tunii display/sound/Bluetooth pages, Memorii's go-back, Gamii on
  a real Steam library. See TESTING.md 3c. Night light needs `hyprsunset` (not added: ask first).

## State at 2026-12-07 evening (read this first in a new session)
- App lineup (user's decisions): Torii Setup, Tunii, Storii, Decorii, Mendii, Gamii, Termii. Memorii was MERGED
  into Mendii (`apps/mendii/src/timemachine.rs`, "Go back in time" section under the checks; env
  MENDII_SNAPSHOTS for tests). EZCMD was RENAMED Termii. No "Torii Hub": Termii's first page "Your Torii
  apps" is the hub (it opens once at first login). Night light = hyprsunset (approved) in Tunii > Display.
- Security pass done (commit 3b0664e): snapper ALLOW_GROUPS removed (read-only /.snapshots root:sudo 750),
  NVIDIA keyring checksummed at runtime, untrusted names markup-escaped.
- out/torii-0.1-amd64.iso (built 2026-12-07) is from BEFORE the Mendii+Memorii merge and the Termii apps
  page; the next build includes them. User is install-testing that ISO in a visible VM:
  `~/.cache/torii-vm/you/run.sh fresh|<none>` (no /dev/kvm on this PC -> slow software mode).
- Portii (was Sinch, the Switch recompiler) ships in the NEXT update. Another Claude session owns it
  (~/Downloads/sinch-xlate); do not edit there. To integrate: copy `~/Downloads/sinch-xlate/app/portii` ->
  `apps/portii` (change torii-kit path to "../kit"), add to workspace + build-iso.sh app loop, install its
  portii.desktop + portii.svg into overlay, ship sinch-xlate minus build/ and app/ at /usr/lib/portii/sinch,
  user data ~/.local/share/portii. Keep torii-sinch-setup for runtime deps (python3, python3-cryptography,
  clang, lld, libsdl2, Vulkan loader, libavcodec/libavformat); ask the user before adding any to the ISO.
  Point Termii's commands.dat Gaming entry + "Your Torii apps" page at Portii.
- Tooling: screenshots via Broadway container `torii-ui` + CDP (see "Torii apps" above); release build in a
  debian:trixie container (same as build-iso); `tools/test-apps.sh` runs all app tests.

## State at 2026-12-07 late (installer asks for the account; Torii Setup REMOVED)
- User's call: Torii Setup "looks AI", so it's gone (apps/setup, torii-setup-apply, its polkit rule, the
  setup-apps/cleanup units, /usr/share/torii/setup). Like CachyOS, Calamares has a Users page again
  (users.conf: name, login, `${login}-torii` hostname, password >= 6, "Log in automatically" ticked by
  default -> autologin group -> torii-boot-install runs `torii-autologin USER`, replacing the live drop-in). Desktop starts at hyprlock
  only when the tty1 autologin drop-in exists. First login opens `termii --welcome` (existing). The
  "Setup" notes below are history. Looks get refined later (glass mockups in the scratchpad were put on hold).
- NEXT: Decorii themes apps + desktop from the wallpaper like the user's matugen setup (Material You via the
  `material-colors` crate, not matugen: not in Debian).

## State at 2026-12-07 night (pen test pass)
- New logo: traditional myojin torii (upturned kasagi) in clay #b06a55 (user's pick); installer accent
  #9c5b48; fastfetch shows it (`/etc/xdg/fastfetch/config.jsonc` + `branding/torii.txt`).
- Host PC now has SVM on (KVM works): test VMs `~/.cache/torii-vm/cal/run.sh` use `-accel kvm`.
- Pen test on a real GUI install (hidden VM, user "sam"): only resolved on 127.0.0.53/54, ufw deny-in,
  no ssh/avahi/cups, 16 standard setuid files, no world-writable files, home 700, root locked, /boot 0077,
  dmesg/kptr restricted, lockdown=integrity, tty logins ask a password, killing hyprlock keeps it locked.
  FIXED: (1) boot-menu Time machine entries rolled back with no password (also reachable by any user
  process via logind set-reboot-to-boot-loader-entry): now only Mendii -> `torii-timemachine N` ->
  `TORII_RESTORE=N torii-boot-sync` writes a one-shot entry, the next sync removes it (verified in VM).
  (2) boot race: autologin let Super+Q open a terminal before hyprlock grabbed the keyboard (USB
  keystroke-injector risk): session starts in an empty submap "torii-starting", reset after hyprlock
  exits (verified: 240 shortcut presses during boot, nothing opened). (3) a crashed hyprlock left the
  "lockscreen died" screen: `allow_session_lock_restore` + Super+L works while locked (verified).
  Left as-is on purpose (daily driver): no disk encryption by default (installer has the checkbox), no
  firmware password, Flatpak installs/updates without a password for the active user (Debian default).

## Next, in order
1. ~~Wire Rust Termii into the build~~ DONE (f048053): podman-build installs cargo/rustc/gtk/adw dev
   packages, build-iso.sh step 0 runs `cargo build --release --locked` (cache in `cache/cargo*`), installs
   `/usr/lib/torii/termii-app`; Python app deleted; desktop.list uses libgtk-4-1 + libadwaita-1-0.
2. ~~Termii dotfiles lesson~~ DONE as lesson + link (16e97e2): cards "What are dotfiles?", "Borrow someone
   else's setup", "Showcase · Iridium Shell" (credit Sarods2D, MIT, links to
   github.com/sarodscommits/IridumShell-IridiumDots). User chose LINK ONLY for now (2026-12-06): the
   one-click port is bigger than planned. Findings for later: Iridium also needs its own hyprland.lua +
   Python scripts (`~/dotfiles/config/hypr/scripts`), matugen + awww (not in Debian), pywal16, 4 AUR fonts
   (Material Symbols Rounded = 292 icons); weather is wired into 19 files. In Debian: quickshell 0.3.0
   (backports), cava, ffmpeg, mpv, wf-recorder, jq, playerctl. LICENSE is in `~/dotfiles/LICENSE`.
3. ~~Prism in Rust~~ v1 DONE (7cd2346), RENAMED to **Decorii** 2026-12-07 (c65a72f, user's pick: matches
   Torii/Storii, no clash with Prism Launcher; command `decorii`, `~/.config/decorii`): `apps/decorii` (GTK4, exits when closed) picks pictures/videos in
   `~/Wallpapers` (+ button copies files in; folder is watched), ffmpeg thumbnails, swaybg for pictures,
   mpvpaper (built from pinned 1.9 in build step 0) for videos with a swaybg still underneath, 30 fps cap,
   hwdec auto-safe, `-p` auto-pause. Settings: video sound, pause during games, fill/fit
   (`~/.config/prism/settings`, key=value). `prism --restore` runs at login (does nothing if Prism was never
   used, so a hand-edited swaybg line survives); `--stop`; `--gamewatch` = game mode on Hyprland's socket2
   (kills mpvpaper while a game is on a visible workspace, back 4 s after). Termii wallpaper card opens Prism.
   libmpv2 + ffmpeg added (approved). UI checked headless (Broadway + headless chromium).
   LATER: Steam Workshop (lib/steam_ugc.py), MotionBGs/MoeWalls sources, span, linux-wallpaperengine.
4. ~~Storii~~ v1 DONE (60027e7 + 8d2a8c6): `apps/storii`. Packages (approved): appstream, flatpak,
   xdg-desktop-portal-gtk; apt conf enables DEP-11 64px icons; Flathub remote added in post-10 from the
   pinned `overlay/usr/share/torii/flathub.flatpakrepo` (no download at build; its ~110 MB catalog is fetched
   on the user's PC by Storii's "Get app lists" / refresh button: `pkexec apt-get update` +
   `flatpak update --appstream`). Search + home shelves (games/launchers, chat & music, create, everyday)
   via `appstreamcli --details`; Debian wins when an app is in both; installs via
   `pkexec apt-get install -y --no-install-recommends` or `flatpak install -y flathub ID`; names validated
   before reaching root. Refresh = `pkexec torii-catalog-refresh` (apt update + Flathub list, one password).
   Live ISO verified: Debian catalog + 2144 icons, Flathub 3400 icons, Discord/VLC resolve for the user.
   NOT yet tested: an actual install through the GUI password prompt; no screenshots or updates page yet.
5. Laptop + external monitor: lid bind DONE (1971e31): `switch:on:Lid Switch` disables eDP/LVDS when
   another monitor is on, `switch:off` re-enables it (logind default HandleLidSwitchDocked=ignore kept).
   Lua parses; NOT tested on a real lid. Still open: flat mouse accel for mice (needs device names),
   hotplug test, NVIDIA laptop HDMI-on-dGPU (AQ_DRM_DEVICES) on real hardware.
6. ~~Sinch~~ DONE on demand (86b6ee1): `torii-sinch-setup [--check]` installs python3 python3-cryptography
   clang lld llvm libvulkan-dev libsdl2-2.0-0 libpulse0 (~650 MB on bare trixie); Termii Gaming entry.
7. Daily-driver gaps (cdd2c91): user picked Dolphin (+94 MB; `/etc/xdg/menus/applications.menu` so Open
   With isn't empty off-Plasma) and "whatever screenshotter" -> grim + slurp + wl-clipboard (Print = area to
   clipboard, Shift+Print = full screen to ~/Pictures/Screenshots). NOT chosen: notifications (mako),
   pavucontrol/blueman, xdg-desktop-portal-gtk. Spectacle is `kde-spectacle` in Debian (+54 MB) if wanted.
8. Calamares GUI test IN PROGRESS (cb15676): live GUI test found + fixed: installer couldn't open on
   Hyprland (now `torii-install`, qt6-wayland live-only, autostarts in the live session, floats), broken SVG
   icons everywhere (librsvg2-common was missing), no emoji font (fonts-noto-color-emoji). Drive the VM with
   `~/.cache/torii-vm/qmp.py` (screendump/keys/click; type slowly, the emulated VM autorepeats).
   Then: rest of the Calamares GUI install test, NVIDIA MOK flow on real hardware, boot-time measurement, docs.
   2026-12-07 GUI install found 5 install-blockers (the scripted test had dodged them), all fixed:
   every password failed (no cracklib list -> `dictcheck=0`), sidebar unreadable (3.3 renamed the style
   keys), `@@ROOT@@` -> `${ROOT}` (3.3), squashfs-tools missing (unpackfs; approved, live-only + removed
   after install), packages.conf removed 5 packages the ISO never had (apt exit 100; build now checks).
   Slideshow keys fixed (Super+Q terminal, Super+F1 Termii). Strong-password check left ON (pwquality,
   >= 6 chars, not too simple).
   VM driving: `~/.cache/torii-vm/cal/run.sh fresh|disk`. The emulated VM's key repeat garbles typing:
   first run `hyprctl eval 'hl.config({ input = { repeat_delay = 30000 } })'` in the VM, or serve a
   script from the host (`python3 -m http.server --bind 127.0.0.1`, VM: `curl 10.0.2.2:PORT/f | sh`).
   A failed Calamares run leaves the target mounted (Erase disk disappears): `umount -R /tmp/calamares-root-*`.

## State at 2026-12-07 night 2 (design loop + wallpaper theming)

- **Installer autologin bug found + fixed**: first boot after a GUI install showed "Authentication failure" on
  tty1 because the live USB's getty drop-in (`--autologin live`) was copied into the install. The
  `shellprocess@torii-user` step is gone; `torii-boot-install` now reads the `autologin` group (ticked box) and runs
  `torii-autologin USER`, else `torii-autologin --off`. Verified by hand in the dev VM (lookup + torii-autologin ->
  boots to hyprlock with the installer's full name). NOT yet verified through a fresh ISO install: do that next build.
- **Design loop, no ISO rebuild** (`tools/dev/`, see its README): persistent hidden dev VM in ~/.cache/torii-vm/dev
  (installed from the 568723a ISO, login kept in ~/.cache/torii-vm/dev, not in git; autologin), `shot.sh APP` = incremental build in the
  `torii-rust` image -> run in the VM -> window screenshot -> notification + Gwenview on the user's desktop
  (~40 s incl. build). `screen.sh`, `run.sh`, `put.sh`. Agent lives only in the dev VM's ~/.config/hypr/hyprland.lua.
- **Wallpaper theming (Decorii)**: `apps/decorii/src/theme.rs`, material-colors 0.4 (matugen's maths: Celebi +
  Score + TonalSpot), pixels via ffmpeg. Runs on every apply, on `--stop`, and on `--restore` when
  ~/.config/torii/colors.css is missing (first login). ~290 ms in the VM. Writes torii/colors{,-dark}.css (torii-kit
  watches the dir and reloads live), hypr/torii-colors.lua (borders; hyprland.lua pcall-loads it before tunii.lua,
  then `hyprctl reload`), hypr/hyprlock-colors.conf, rofi/colors.rasi, foot/colors.ini (ANSI hues stay in
  foot.ini), gtk-{3,4}.0/gtk.css only if absent or ours. Skel ships default copies of each include.
- **Next**: Torii Quickshell shell (approved: lightweight, removable; /usr/share/torii/shell, user's
  ~/.config/quickshell wins, `torii-shell off`), themed from the same palette; then polish the apps with the user
  via shot.sh; Kvantum/kdeglobals for Qt apps not done yet.

## State at 2026-12-08 early (app redesign: frosted glass family)

- torii-kit now has the shared look: `Shell` (frosted window, glass sidebar with brand/sections/nav counts/footer,
  top bar + close), `glass_window`, `page_head`, `chips`, `search_pill`, `pill_button`, glass CSS, settings cards.
  Window is transparent + Hyprland blur (skel blur now size 7 / passes 3 / popups). Dark by default:
  /usr/share/glib-2.0/schemas/90_torii.gschema.override (compiled in post-10-system.sh with libglib's own
  glib-compile-schemas; Torii has no `gsettings` CLI).
- Decorii = Prism layout (library grid, On screen/Live badges, Now playing, settings with wallpaper swatches).
  Storii = Bazaar-style (featured carousel with screenshots from the catalog, cached in ~/.cache/storii, chips,
  tiles, app page with info cards). Tunii = Noctalia-style (accent pill tabs, section badge, full-width cards).
  Termii/Mendii/Gamii on the Shell. fastfetch: 20-col logo + short lines (fits ~60 columns).
- Screens: ~/.cache/torii-vm/preview/all-apps.png. Light mode of the glass look not reviewed yet.
- Needs an ISO rebuild for blur, dark default, fastfetch and the apps; the dev VM already has them by hand.
