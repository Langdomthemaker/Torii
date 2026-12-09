# Portii and the Switch

The goal: a modded Switch 1 (Picofly + Atmosphère) that feels like part of Torii. The PC does the heavy
lifting, the Switch is the screen and controller, and saves follow you between the two.

## Stage 1: streaming (in Portii now)

`apps/portii/src/stream.rs`, page "Play on Switch".

- PC: Sunshine (Flathub `dev.lizardbyte.app.Sunshine`). Portii writes one Sunshine entry per finished
  game into `apps.json` (`portii --play ID --handheld`) and keeps everything else the user added there.
- Switch: Moonlight-Switch homebrew (`/switch/moonlight.nro`).
- `portii --play ID [--handheld]` runs one game and waits for it, so the stream ends when the game does.
  `--handheld` drops TV mode: the Switch screen is 720p, so the PC renders less and gets more frames.
- Firewall: Sunshine's ports (47984-48010) are opened for private address ranges only.

Limits today: Sunshine captures the whole screen (the game also shows on the PC monitor). With the Flatpak
on Hyprland, capture goes through wlr-screencopy; KMS capture needs Sunshine's extra setup with root.

## Stage 2: saves that follow you

Atmosphère homebrew can serve the SD card over FTP (sys-ftpd, ftpd). JKSV exports a game's save as plain
files in `/JKSV/<title>/`. Portii would pull and push those to `~/.local/share/portii/saves/<id>` before
and after play, with a copy kept before every overwrite. Open question: Sinch's save layout must match
the console's save files one to one (check with the Sinch session).

## Stage 3: a Portii app on the Switch

A homebrew client of our own instead of Moonlight: shows the PC's Portii library with covers, wakes the
PC (Wake-on-LAN), syncs saves itself, and streams with lower latency (hardware H.264/HEVC decode on the
Tegra, controller input sent straight back). Later: a sysmodule so the Switch's own Home menu lists PC games.

## What it can't do

Sinch translates Switch 1 games. Switch 2 games use different hardware and aren't in reach of Sinch;
streaming can only send what the PC can run.
