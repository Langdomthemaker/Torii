# Handoff: getting Sinch ready for Portii on Torii

For the agent that owns Sinch (~/Downloads/sinch-xlate) from 2026-12-09 on. Read Sinch's own
HANDOFF.md and ROADMAP.md too; this file is about what Portii and Torii need from Sinch, in order.

## 0. Before you start

- Sinch's rules (its HANDOFF.md): headless, `nice -n 19`, no visible windows (the user games on this PC),
  never screenshot the desktop, never `pkill -f` a pattern in your own command line, copied saves only.
  Suite: `nice -n 19 bash tests/run_recomp_test.sh > build/test_all.txt` (10+ min, must say 61 passed).
  Commit as `git -c user.name="Sinch dev" -c user.email="sinch@localhost" commit` + Co-Authored-By line.
- Uncommitted work left by the Torii session (keep, finish or drop; run the suite first):
  - `sinch.py` `opt_flags()`: `-march=native` (SINCH_PORTABLE=1 skips it) and SINCH_PGO=gen|use play-profile
    builds. A flags stamp (obj/flags.txt) rebuilds objects when flags change. Measured: no fps gain on
    Skyward Sword HD, so it's optional; PGO is untested.
  - `runtime/sinch_rt.c`: `at_quick_exit(profile_flush)` so a PGO build saves its profile (every exit is quick_exit).
  - `runtime/vk.c`: the no-Vulkan stub now defines `vk_stall_ns` / `vk_stall_n` (fixes the link error).
- This CachyOS host has NO /usr/include/vulkan. Without headers Sinch silently builds a CPU-only game.
  Build here with `CPATH=~/Downloads/sinch-win-deps/Vulkan-Headers-1.4.369/include`. Torii has
  libvulkan-dev, so Portii's builds there are fine.
- The user's Skyward Sword HD build: build/01002DA013484000 (rebuilt 12-09 with the flags above, Vulkan on).

## 1. The contract Portii depends on (don't break it; tell the Torii session if it must change)

Installed layout (`tools/portii-sinch-snapshot.sh` copies it from Sinch's git HEAD, then
`build/build-portii-deb.sh` packs it): `/usr/lib/portii/sinch/` = `sinch*.py` (not sinch_test.py),
`runtime/`, `LICENSE`, `COMMIT`. Root-owned and read-only.
- **Sinch must never write next to itself** (HERE/build, HERE/deps, caches). Everything goes in `-o OUT`.
  Portii sets PYTHONDONTWRITEBYTECODE=1.

Commands Portii runs (`apps/portii/src/main.rs` build_game), stdout+stderr into OUT/build.log:
```
nice -n 10 python3 sinch.py extract DUMP [--keys K] [--title-keys T] [--update U] -o OUT
nice -n 10 python3 sinch.py build OUT
```
- Exit 0 = success. On failure Portii shows the last 6 log lines: make the last lines a plain-English reason.
- Progress: Portii shows the last line of build.log (split on \n and \r), minus a leading "[sinch] ".
  Keep lines short and human ("compiling 428 files 25% ~18 min left").
- Results Portii checks: OUT/game, OUT/image.bin; OUT/romfs.bin if present.

How Portii runs a game: `[gamemoderun] OUT/game OUT/image.bin` with env
`SINCH_SAVE=~/.local/share/portii/saves/<id>`, `SINCH_ROMFS=OUT/romfs.bin`, `SINCH_THREADS=1`,
`SINCH_UNCAP=1` (per-game toggle), `SINCH_DOCKED=1` (TV mode setting; not set for `--handheld` streaming).
Output to OUT/play.log. Stop = SIGTERM (must end cleanly within a few seconds). Exit code != 0 = Portii
shows the last 4 lines of play.log as the error.

Packages Portii's .deb pulls in: python3, python3-cryptography, clang, lld, llvm, libvulkan-dev,
libavcodec-dev, libsdl2-2.0-0, libpulse0. Need another? Ask the user (Torii rule), then tell the Torii session.

## 2. Must fix before Portii is "it just works" (in this order)

1. **Audio is choppy in Skyward Sword HD** (the user's top complaint, still true 12-09). Known: the game
   mixes its own audio and appends ~30 audout buffers/s in movies (needs ~47). audout itself was checked and
   is correct, vsync is a steady 60 Hz. Unknown: what wakes job thread 23 every 25-35 ms, and whether
   gameplay (no movie) audio is also choppy. Measure both with SINCH_AUDIO_STATS=1 + SINCH_AUDIO_WAV.
   Aim for a fix that helps every game, not a per-game hack.
2. **Fail loudly without Vulkan**: a CPU-only build runs at a fraction of the speed and looks broken. If the
   headers are missing, say so in build.log (or refuse unless SINCH_ALLOW_CPU=1).
3. **Window and input on a real desktop**: fullscreen toggle (Portii tells users Super+F), resize/minimize
   (HANDOFF: untested), controller hot-plug, keyboard fallback. Hyprland on Wayland is the target.
4. **Graceful stop**: SIGTERM ends the game and saves are flushed (Portii's Stop button and Sunshine both use it).

## 3. Speed (ranked; details in ~/Projects/torii/docs/SINCH-AUDIT.md)

1. **One GPU wait per frame**: SS HD reports 5482 flushes in 5482 frames, so the CPU and GPU take turns and
   half the frames are 1.5x slower than average. Keep 2-3 frames in flight; only wait when the CPU reads.
2. Descriptors: push descriptors or descriptor buffers (~35k new sets per 100 frames now).
3. Textures stay compressed on the GPU (BC1-7 as-is; ASTC decoded on the GPU, not to RGBA32F on the CPU).
4. Pipelines compiled on a worker thread (skip a draw for a frame instead of a 300 ms hitch).
5. Calls between known functions as C parameters (roadmap "next").

## 4. What Portii wants next from Sinch (nice to have)

- Game name and icon from the NACP (Portii names games from file names now): e.g. OUT/nacp.json + OUT/icon.jpg.
- A machine-readable progress line (or OUT/progress.json) so Portii can draw a real progress bar.
- An fps number Portii can show (it already prints `[fps]` with SINCH_FPS=1).
- Saves in the console's layout, one to one, so Portii can sync them with a modded Switch over FTP (JKSV
  exports): see ~/Projects/torii/docs/PORTII-SWITCH.md stage 2.
- A small compatibility list (title id -> works / starts / doesn't) Portii can show before building.

## 5. Shipping a Sinch update to Torii users

1. Commit in sinch-xlate (suite passes).
2. In ~/Projects/torii: `tools/portii-sinch-snapshot.sh` (takes HEAD, never uncommitted changes),
   then `./build/podman-build.sh repo` and `tools/publish-repo.sh`. Torii PCs update torii-portii overnight.
3. Test in a clean Debian 13 container with only Portii's packages: extract + build + run a homebrew .nro
   headless (that's how the Torii session verified 0.2.0).
4. Shared checkout rules: commit only your files in ~/Projects/torii, check `git log origin/main..`, ask the
   user before pushing.

## 6. Later: Switch 2

Dumping Switch 2 games is possible now (the user confirmed). Portii plays the user's own dumps.
The ARM64 CPU translator carries over; the GPU (Ampere-class, new command set), system services and
file/crypto formats are new. Keep the GPU and service layers generic so a Switch 2 backend can slot in,
and study what the open Switch 2 emulation projects document before starting. Switch 1 games first.
