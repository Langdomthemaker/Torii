-- Torii Hyprland config: calm, light, fast. SUPER = the Windows key.
-- Lua format (Hyprland 0.55+); the old hyprland.conf format is "legacy" and may be dropped upstream.

hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })

local terminal = "foot"
local menu     = "fuzzel"

-- Games: keep compiled shaders between runs = fewer stutters the second time (Mesa + NVIDIA)
hl.env("MESA_SHADER_CACHE_MAX_SIZE", "12G")
hl.env("__GL_SHADER_DISK_CACHE_SIZE", "12000000000")
hl.env("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1")

hl.on("hyprland.start", function()
    hl.exec_cmd("waybar")
    hl.exec_cmd("swaybg -i /usr/share/torii/branding/wallpaper-4k.png -m fill")
    hl.exec_cmd("lxpolkit")
    hl.exec_cmd("hypridle")
end)

hl.config({
    general = {
        gaps_in = 4,
        gaps_out = 8,
        border_size = 2,
        col = {
            active_border   = { colors = { "rgba(7f9c8eff)", "rgba(c9d3d6ff)" }, angle = 45 },
            inactive_border = "rgba(d9d4c7aa)",
        },
        layout = "dwindle",
        -- lets fullscreen games skip the compositor (rule below): lowest input lag
        allow_tearing = true,
    },
    decoration = {
        rounding = 8,
        -- blur and shadows cost GPU time; off = snappier + more FPS for games
        blur   = { enabled = false },
        shadow = { enabled = false },
    },
    animations = { enabled = true },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
    },
    input = {
        kb_layout = "us",
        follow_mouse = 1,
        touchpad = { natural_scroll = true, tap_to_click = true },
    },
    dwindle = { preserve_split = true },
})

-- snappy, short animations (they stay on: they make the desktop feel smooth, not slow)
hl.curve("snap", { type = "bezier", points = { { 0.2, 1 }, { 0.3, 1 } } })
hl.animation({ leaf = "windows",    enabled = true, speed = 3, bezier = "snap", style = "popin 85%" })
hl.animation({ leaf = "fade",       enabled = true, speed = 3, bezier = "snap" })
hl.animation({ leaf = "workspaces", enabled = true, speed = 3, bezier = "snap", style = "slide" })

-- Steam games (Proton windows are "steam_app_<id>"): draw frames immediately, no compositor wait
hl.window_rule({ name = "games-no-wait", match = { class = "^(steam_app_.*)$" }, immediate = true })

-- --- keys ---
local mod = "SUPER"
hl.bind(mod .. " + Return", hl.dsp.exec_cmd(terminal))
hl.bind(mod .. " + D",      hl.dsp.exec_cmd(menu))
hl.bind(mod .. " + Q",      hl.dsp.window.close())
hl.bind(mod .. " + F",      hl.dsp.window.fullscreen())
hl.bind(mod .. " + V",      hl.dsp.window.float({ action = "toggle" }))
hl.bind(mod .. " + L",      hl.dsp.exec_cmd("hyprlock"))
hl.bind(mod .. " + SHIFT + E", hl.dsp.exit())
-- EZCMD: the "I forgot the command" button (also on the top bar)
hl.bind(mod .. " + F1",     hl.dsp.exec_cmd(terminal .. " -e ezcmd"))

hl.bind(mod .. " + left",  hl.dsp.focus({ direction = "left" }))
hl.bind(mod .. " + right", hl.dsp.focus({ direction = "right" }))
hl.bind(mod .. " + up",    hl.dsp.focus({ direction = "up" }))
hl.bind(mod .. " + down",  hl.dsp.focus({ direction = "down" }))

for i = 1, 4 do
    hl.bind(mod .. " + " .. i,         hl.dsp.focus({ workspace = i }))
    hl.bind(mod .. " + SHIFT + " .. i, hl.dsp.window.move({ workspace = i }))
end

hl.bind(mod .. " + mouse:272", hl.dsp.window.drag(),   { mouse = true })
hl.bind(mod .. " + mouse:273", hl.dsp.window.resize(), { mouse = true })

hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"), { locked = true, repeating = true })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"),      { locked = true, repeating = true })
hl.bind("XF86AudioMute",        hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"),     { locked = true })
