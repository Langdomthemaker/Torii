# Sinch audit (2026-12-09, from Torii's side)

Read-only review of ~/Downloads/sinch-xlate at 62a7286. Sinch's own session owns that code; this is a list
for it, ranked by frames gained per hour of work. Where things stand: Skyward Sword HD reaches gameplay,
~171 fps uncapped in a window, 55 fps capped with 27-43 ms worst frames. The CPU side is 1.3-1.7x native.

## The approach is right

Ahead-of-time ARM64 -> C -> clang, plus a low-level GPU (Maxwell registers -> Vulkan) is the correct split:
- AOT beats a JIT for a fixed game: no translation hitches, clang's optimizer for free.
- Hooking NVN (Nintendo's graphics API) instead of the GPU registers looks faster on paper, but NVN's
  headers are under NDA: an open project can't build on them. Register level (as deko3d documents) is the
  legal road, and it works.

## Faster, in order

1. **Build for this CPU.** `sinch.py` compiles with plain `-O2`. Portii builds on the PC that plays the game, so
   add `-march=native` (AVX2 for the translated NEON code) and `-flto=thin` across the per-function C files.
   Cheap, likely 5-15% on vector-heavy code. Portii rebuilds if the folder moves to another PC.
2. **Profile-guided builds.** The thing an AOT translator can do that emulators can't: play 10 minutes with
   `-fprofile-generate`, then rebuild with `-fprofile-use`. Hot paths get laid out and inlined for this game.
   Commonly 10-30% on branchy game code. Portii can offer it as "Optimize this game".
3. **Textures stay compressed on the GPU.** vk.c decodes every texture on the CPU to RGBA32F: 16 bytes per
   texel (4x RGBA8, 16-32x the BC original). PC GPUs read BC1-BC7 natively: upload those as-is. ASTC needs a
   decode; do it in a compute shader (or to RGBA8/BC7, not 32-bit float). Saves VRAM, upload time and CPU
   time, and is a likely cause of the 27-43 ms spikes when new areas load.
4. **Descriptors** (already "next" in the roadmap): ~35k new sets per 100 frames. Push descriptors
   (VK_KHR_push_descriptor) or descriptor buffers remove the allocation entirely.
5. **Shader hitches.** The disk pipeline cache helps the second time only. Add: compile new pipelines on a
   worker thread and skip that draw for a frame (what DXVK's async and Steam's pre-caching hide), and
   VK_EXT_graphics_pipeline_library to link pipelines from pre-built parts. Ship the cache with backups.
6. **Calls between known functions as C parameters** (roadmap "next"): the remaining CPU cost in recursion.

## Correctness

- Bindless tables bind only the first 8 entries (`shortcut:` in spirv.c): the desert cutscene rectangle.
- No blending, points/lines or MSAA yet (vk.c header): visible glitches in most games will come from these.
- Audio in movies: the game feeds ~30 buffers/s at the movie's 30 fps. Worth checking whether the movie
  decoder's timing (nvdec/VIC) is what holds the job thread to 25-35 ms.
- Link bug: with no Vulkan headers, the no-Vulkan build fails on undefined `vk_stall_ns`. Torii always has
  the headers, so Portii isn't affected.

## Switch 1 consoles playing at PC frame rates

Done the practical way in Portii ("Play on Switch", docs/PORTII-SWITCH.md): the PC runs the Sinch build
and streams it to Moonlight-Switch on a modded Switch. The console's chip can't run these games faster
itself; streaming is the only way the Switch screen shows 60 fps in games the console runs at 30.
Switch 2 games: different GPU and system, out of Sinch's reach.
