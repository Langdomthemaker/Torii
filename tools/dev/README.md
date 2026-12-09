# Design loop: change an app, see it in seconds (no ISO rebuild)

Fastest, no VM at all: `tools/dev/look.sh APP [PAGE]` renders an app's web/ page with sample data
(`look/fixtures/APP.js`) over the blurred Torii wallpaper in a hidden Chromium and pops the PNG up. ~2 s a shot.

    tools/dev/look.sh gamii tasks
    tools/dev/look.sh storii "js=details('org.gimp.GIMP')"

It's Chromium, not WebKitGTK: check the final look once in the dev VM below.

    tools/dev/devvm.sh start          # hidden test VM with Torii installed (KVM, muted, nice 19)
    tools/dev/shot.sh decorii         # rebuild one app, run it in the VM, screenshot its window
    tools/dev/shot.sh tunii --page display
    tools/dev/run.sh 'hyprctl reload' # any command in the VM (as the user), output printed here
    tools/dev/screen.sh desktop 'foot &'   # whole screen, after an optional setup command
    tools/dev/put.sh FILE DEST        # copy a file into the VM (e.g. a CSS or a hypr config)
    tools/dev/devvm.sh stop

- The screenshot lands in `~/.cache/torii-vm/preview/<app>.png`, pops up as a desktop notification and opens in
  Gwenview (`current.png`, which Gwenview reloads on every new shot).
- `builder.sh` keeps a `torii-rust` container image (Debian 13's own Rust + GTK dev files), so a rebuild is
  incremental: seconds, not the minute a fresh container needs. It shares `cache/cargo*` with the ISO build.
- The VM half: `agent.sh` runs inside the test VM's Hyprland session (started from its hyprland.lua) and polls
  `hostsrv.py` on 10.0.2.2:8765 (QEMU's host, loopback-only on this side). It exists ONLY in the test VM.
- First-time VM setup (once, after installing Torii in it): `tools/dev/devvm.sh install-agent`.
