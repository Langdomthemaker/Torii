-- This is an example Hyprland Lua config file.
-- Refer to the wiki for more information.
-- https://wiki.hypr.land/Configuring/Start/

-- Please note not all available settings / options are set here.
-- For a full list, see the wiki

-- You can (and should!!) split this configuration into multiple files
-- Create your files separately and then require them like this:
-- require("myColors")


------------------
---- MONITORS ----
------------------

-- See https://wiki.hypr.land/Configuring/Basics/Monitors/
hl.monitor({
    output   = "",
    mode     = "highrr",   -- Torii: highest refresh rate (stock "preferred" often means 60 Hz on 144 Hz laptops)
    position = "auto",
    scale    = "auto",
})


---------------------
---- MY PROGRAMS ----
---------------------

-- Set programs that you use
local terminal    = "foot"
local fileManager = "dolphin"
local menu        = "pkill -x rofi || rofi -show drun"   -- Torii: rofi launcher; pressing again closes it


-------------------
---- AUTOSTART ----
-------------------

-- See https://wiki.hypr.land/Configuring/Basics/Autostart/

-- Autostart necessary processes (like notifications daemons, status bars, etc.)
-- Or execute your favorite apps at launch like this:
--
-- hl.on("hyprland.start", function () 
--   hl.exec_cmd(terminal)
--   hl.exec_cmd("nm-applet")
--   hl.exec_cmd("waybar & hyprpaper & firefox")
-- end)


-------------------------------
---- ENVIRONMENT VARIABLES ----
-------------------------------

-- See https://wiki.hypr.land/Configuring/Advanced-and-Cool/Environment-variables/

hl.env("XCURSOR_SIZE", "24")
hl.env("HYPRCURSOR_SIZE", "24")


-----------------------
----- PERMISSIONS -----
-----------------------

-- See https://wiki.hypr.land/Configuring/Advanced-and-Cool/Permissions/
-- Please note permission changes here require a Hyprland restart and are not applied on-the-fly
-- for security reasons

-- hl.config({
--   ecosystem = {
--     enforce_permissions = true,
--   },
-- })

-- hl.permission("/usr/(bin|local/bin)/grim", "screencopy", "allow")
-- hl.permission("/usr/(lib|libexec|lib64)/xdg-desktop-portal-hyprland", "screencopy", "allow")
-- hl.permission("/usr/(bin|local/bin)/hyprpm", "plugin", "allow")


-----------------------
---- LOOK AND FEEL ----
-----------------------

-- Refer to https://wiki.hypr.land/Configuring/Basics/Variables/
hl.config({
    general = {
        gaps_in  = 5,
        gaps_out = 20,

        border_size = 2,

        col = {
            active_border   = { colors = {"rgba(33ccffee)", "rgba(00ff99ee)"}, angle = 45 },
            inactive_border = "rgba(595959aa)",
        },

        -- Set to true to enable resizing windows by clicking and dragging on borders and gaps
        resize_on_border = false,

        -- Please see https://wiki.hypr.land/Configuring/Advanced-and-Cool/Tearing/ before you turn this on
        allow_tearing = true,    -- Torii: lets fullscreen games skip the compositor (rule at the bottom)

        layout = "dwindle",
    },

    decoration = {
        rounding       = 10,
        rounding_power = 2,

        -- Change transparency of focused and unfocused windows
        active_opacity   = 1.0,
        inactive_opacity = 1.0,

        shadow = {
            enabled      = true,
            range        = 4,
            render_power = 3,
            color        = 0xee1a1a1a,
        },

        blur = {   -- Torii: frosted glass behind the Torii apps, rofi and the shell (fullscreen games skip it)
            enabled   = true,
            size      = 6,
            passes    = 3,
            noise     = 0.015,
            contrast  = 1.0,
            brightness = 0.95,
            vibrancy  = 0.55,
            vibrancy_darkness = 0.3,
            popups    = true,
        },
    },

    animations = {
        enabled = true,
    },
})

-- Default curves and animations, see https://wiki.hypr.land/Configuring/Advanced-and-Cool/Animations/
hl.curve("easeOutQuint",   { type = "bezier", points = { {0.23, 1},    {0.32, 1}    } })
hl.curve("easeInOutCubic", { type = "bezier", points = { {0.65, 0.05}, {0.36, 1}    } })
hl.curve("linear",         { type = "bezier", points = { {0, 0},       {1, 1}       } })
hl.curve("almostLinear",   { type = "bezier", points = { {0.5, 0.5},   {0.75, 1}    } })
hl.curve("quick",          { type = "bezier", points = { {0.15, 0},    {0.1, 1}     } })

-- Default springs
hl.curve("easy",           { type = "spring", mass = 1, stiffness = 71.2633, dampening = 15.8273644 })

hl.animation({ leaf = "global",        enabled = true,  speed = 10,   bezier = "default" })
hl.animation({ leaf = "border",        enabled = true,  speed = 5.39, bezier = "easeOutQuint" })
hl.animation({ leaf = "windows",       enabled = true,  speed = 4.79, spring = "easy" })
hl.animation({ leaf = "windowsIn",     enabled = true,  speed = 4.1,  spring = "easy",         style = "popin 87%" })
hl.animation({ leaf = "windowsOut",    enabled = true,  speed = 2.5,  bezier = "easeOutQuint", style = "popin 87%" })  -- Torii: eases out instead of a linear stop
hl.animation({ leaf = "fadeIn",        enabled = true,  speed = 1.73, bezier = "almostLinear" })
hl.animation({ leaf = "fadeOut",       enabled = true,  speed = 1.46, bezier = "almostLinear" })
hl.animation({ leaf = "fade",          enabled = true,  speed = 3.03, bezier = "quick" })
hl.animation({ leaf = "layers",        enabled = true,  speed = 4,    spring = "easy" })  -- Torii: launcher/popups move on a spring
hl.animation({ leaf = "layersIn",      enabled = true,  speed = 4,    spring = "easy",         style = "popin 90%" })
hl.animation({ leaf = "layersOut",     enabled = true,  speed = 2.5,  bezier = "easeOutQuint", style = "fade" })
hl.animation({ leaf = "fadeLayersIn",  enabled = true,  speed = 2.5,  bezier = "easeOutQuint" })
hl.animation({ leaf = "fadeLayersOut", enabled = true,  speed = 2,    bezier = "easeOutQuint" })
hl.animation({ leaf = "workspaces",    enabled = true,  speed = 4,    bezier = "easeOutQuint", style = "slide" })  -- Torii: glide between workspaces
hl.animation({ leaf = "workspacesIn",  enabled = true,  speed = 4,    bezier = "easeOutQuint", style = "slide" })
hl.animation({ leaf = "workspacesOut", enabled = true,  speed = 4,    bezier = "easeOutQuint", style = "slide" })
hl.animation({ leaf = "zoomFactor",    enabled = true,  speed = 7,    bezier = "quick" })

-- Ref https://wiki.hypr.land/Configuring/Basics/Workspace-Rules/
-- "Smart gaps" / "No gaps when only"
-- uncomment all if you wish to use that.
-- hl.workspace_rule({ workspace = "w[tv1]", gaps_out = 0, gaps_in = 0 })
-- hl.workspace_rule({ workspace = "f[1]",   gaps_out = 0, gaps_in = 0 })
-- hl.window_rule({
--     name  = "no-gaps-wtv1",
--     match = { float = false, workspace = "w[tv1]" },
--     border_size = 0,
--     rounding    = 0,
-- })
-- hl.window_rule({
--     name  = "no-gaps-f1",
--     match = { float = false, workspace = "f[1]" },
--     border_size = 0,
--     rounding    = 0,
-- })

-- See https://wiki.hypr.land/Configuring/Layouts/Dwindle-Layout/ for more
hl.config({
    dwindle = {
        preserve_split = true, -- You probably want this
    },
})

-- See https://wiki.hypr.land/Configuring/Layouts/Master-Layout/ for more
hl.config({
    master = {
        new_status = "master",
    },
})

-- See https://wiki.hypr.land/Configuring/Layouts/Scrolling-Layout/ for more
hl.config({
    scrolling = {
        fullscreen_on_one_column = true,
    },
})

----------------
----  MISC  ----
----------------

hl.config({
    misc = {
        force_default_wallpaper = 0,     -- Torii: Debian ships without the mascot wallpapers; swaybg sets ours    -- Set to 0 or 1 to disable the anime mascot wallpapers
        disable_hyprland_logo   = false, -- If true disables the random hyprland logo / anime girl background. :(
        allow_session_lock_restore = true, -- Torii: if the lock screen crashes, Super+L brings it back (still needs the password)
    },
})


---------------
---- INPUT ----
---------------

-- Torii: type with the keyboard layout picked in the installer (/etc/default/keyboard); Tunii can change it
local kb_layout, kb_variant = "us", ""
local kbf = io.open("/etc/default/keyboard")
if kbf then
    for line in kbf:lines() do
        kb_layout = line:match('^XKBLAYOUT="?([^"]*)"?') or kb_layout
        kb_variant = line:match('^XKBVARIANT="?([^"]*)"?') or kb_variant
    end
    kbf:close()
end
if kb_layout == "" then kb_layout = "us" end

hl.config({
    input = {
        kb_layout  = kb_layout,
        kb_variant = kb_variant,
        kb_model   = "",
        kb_options = "",
        kb_rules   = "",

        follow_mouse = 1,

        sensitivity = 0, -- -1.0 - 1.0, 0 means no modification.

        touchpad = {
            natural_scroll = false,
        },
    },
})

hl.gesture({
    fingers = 3,
    direction = "horizontal",
    action = "workspace"
})

-- Example per-device config
-- See https://wiki.hypr.land/Configuring/Advanced-and-Cool/Devices/ for more
hl.device({
    name        = "epic-mouse-v1",
    sensitivity = -0.5,
})


---------------------
---- KEYBINDINGS ----
---------------------

local mainMod = "SUPER" -- Sets "Windows" key as main modifier

-- Example binds, see https://wiki.hypr.land/Configuring/Basics/Binds/ for more
hl.bind(mainMod .. " + Q", hl.dsp.exec_cmd(terminal), { description = "Open the terminal" })
local closeWindowBind = hl.bind(mainMod .. " + C", hl.dsp.window.close(), { description = "Close the window" })
-- closeWindowBind:set_enabled(false)
hl.bind(mainMod .. " + M", hl.dsp.exec_cmd("command -v hyprshutdown >/dev/null 2>&1 && hyprshutdown || hyprctl dispatch 'hl.dsp.exit()'"), { description = "Log out" })
hl.bind(mainMod .. " + E", hl.dsp.exec_cmd(fileManager), { description = "Open Files" })
hl.bind(mainMod .. " + V", hl.dsp.window.float({ action = "toggle" }), { description = "Float or tile the window" })
-- Torii: tap Super on its own for the launcher (fires on release, only if no other key went with it)
hl.bind(mainMod .. " + Super_L", hl.dsp.exec_cmd(menu), { release = true , description = "Open the app launcher" })
hl.bind(mainMod .. " + L", hl.dsp.exec_cmd("pidof hyprlock || hyprlock"), { locked = true , description = "Lock the screen" })   -- lock; works while locked so a crashed lock screen can be brought back
hl.bind(mainMod .. " + P", hl.dsp.window.pseudo(), { description = "Keep the window its own size" })
hl.bind(mainMod .. " + SHIFT + slash", hl.dsp.exec_cmd("pkill -x rofi || tunii --keys | rofi -dmenu -i -p Shortcuts -no-custom"), { description = "Show all shortcuts" })
hl.bind(mainMod .. " + J", hl.dsp.layout("togglesplit"), { description = "Split the other way" })    -- dwindle only

-- Move focus with mainMod + arrow keys
hl.bind(mainMod .. " + left",  hl.dsp.focus({ direction = "left" }), { description = "Focus the window on the left" })
hl.bind(mainMod .. " + right", hl.dsp.focus({ direction = "right" }), { description = "Focus the window on the right" })
hl.bind(mainMod .. " + up",    hl.dsp.focus({ direction = "up" }), { description = "Focus the window above" })
hl.bind(mainMod .. " + down",  hl.dsp.focus({ direction = "down" }), { description = "Focus the window below" })

-- Switch workspaces with mainMod + [0-9]
-- Move active window to a workspace with mainMod + SHIFT + [0-9]
for i = 1, 10 do
    local key = i % 10 -- 10 maps to key 0
    hl.bind(mainMod .. " + " .. key,             hl.dsp.focus({ workspace = i}), { description = "Go to workspace " .. i })
    hl.bind(mainMod .. " + SHIFT + " .. key,     hl.dsp.window.move({ workspace = i }), { description = "Move the window to workspace " .. i })
end

-- Example special workspace (scratchpad)
hl.bind(mainMod .. " + S",         hl.dsp.workspace.toggle_special("magic"), { description = "Show or hide the scratchpad" })
hl.bind(mainMod .. " + SHIFT + S", hl.dsp.window.move({ workspace = "special:magic" }), { description = "Move the window to the scratchpad" })

-- Scroll through existing workspaces with mainMod + scroll
hl.bind(mainMod .. " + mouse_down", hl.dsp.focus({ workspace = "e+1" }), { description = "Next workspace" })
hl.bind(mainMod .. " + mouse_up",   hl.dsp.focus({ workspace = "e-1" }), { description = "Previous workspace" })

-- Move/resize windows with mainMod + LMB/RMB and dragging
hl.bind(mainMod .. " + mouse:272", hl.dsp.window.drag(),   { mouse = true , description = "Move the window" })
hl.bind(mainMod .. " + mouse:273", hl.dsp.window.resize(), { mouse = true , description = "Resize the window" })

-- Laptop multimedia keys for volume and LCD brightness
-- Screenshots: Print = drag an area, copied to the clipboard; Shift+Print = whole screen, saved + copied
hl.bind("Print", hl.dsp.exec_cmd([[sh -c 'grim -g "$(slurp)" - | wl-copy']]), { description = "Screenshot an area (copied)" })
hl.bind("SHIFT + Print", hl.dsp.exec_cmd([[sh -c 'd="$HOME/Pictures/Screenshots"; mkdir -p "$d"; f="$d/$(date +%F_%H-%M-%S).png"; grim "$f" && wl-copy < "$f"']]), { description = "Screenshot the screen (saved to Pictures)" })
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"), { locked = true, repeating = true , description = "Volume up" })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"),      { locked = true, repeating = true , description = "Volume down" })
hl.bind("XF86AudioMute",        hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"),     { locked = true, repeating = true , description = "Mute" })
hl.bind("XF86AudioMicMute",     hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"),   { locked = true, repeating = true , description = "Mute the microphone" })
hl.bind("XF86MonBrightnessUp",  hl.dsp.exec_cmd("brightnessctl -e4 -n2 set 5%+"),                  { locked = true, repeating = true , description = "Brighter" })
hl.bind("XF86MonBrightnessDown",hl.dsp.exec_cmd("brightnessctl -e4 -n2 set 5%-"),                  { locked = true, repeating = true , description = "Dimmer" })

-- Requires playerctl
hl.bind("XF86AudioNext",  hl.dsp.exec_cmd("playerctl next"),       { locked = true , description = "Next track" })
hl.bind("XF86AudioPause", hl.dsp.exec_cmd("playerctl play-pause"), { locked = true , description = "Play or pause" })
hl.bind("XF86AudioPlay",  hl.dsp.exec_cmd("playerctl play-pause"), { locked = true , description = "Play or pause" })
hl.bind("XF86AudioPrev",  hl.dsp.exec_cmd("playerctl previous"),   { locked = true , description = "Previous track" })


--------------------------------
---- WINDOWS AND WORKSPACES ----
--------------------------------

-- See https://wiki.hypr.land/Configuring/Basics/Window-Rules/
-- and https://wiki.hypr.land/Configuring/Basics/Workspace-Rules/

-- Example window rules that are useful

local suppressMaximizeRule = hl.window_rule({
    -- Ignore maximize requests from all apps. You'll probably like this.
    name  = "suppress-maximize-events",
    match = { class = ".*" },

    suppress_event = "maximize",
})
-- suppressMaximizeRule:set_enabled(false)

hl.window_rule({
    -- Fix some dragging issues with XWayland
    name  = "fix-xwayland-drags",
    match = {
        class      = "^$",
        title      = "^$",
        xwayland   = true,
        float      = true,
        fullscreen = false,
        pin        = false,
    },

    no_focus = true,
})

-- Layer rules also return a handle.
-- local overlayLayerRule = hl.layer_rule({
--     name  = "no-anim-overlay",
--     match = { namespace = "^my-overlay$" },
--     no_anim = true,
-- })
-- overlayLayerRule:set_enabled(false)

-- Torii: the installer opens as a big centered window instead of a cramped tile
hl.window_rule({
    name   = "torii-installer",
    match  = { class = "(?i).*calamares.*" },
    float  = true,
    size   = "monitor_w*0.8 monitor_h*0.85",
    center = true,
})

-- Hyprland-run windowrule
hl.window_rule({
    name  = "move-hyprland-run",
    match = { class = "hyprland-run" },

    move  = "20 monitor_h-120",
    float = true,
})


------------------------------------------------------------------------
---- TORII ADDITIONS (everything above is the stock Hyprland config) ----
------------------------------------------------------------------------

-- Until the first unlock no shortcut works: autologin starts the desktop a moment before hyprlock grabs the
-- keyboard, and a fast typist (or a USB "keyboard" gadget) could open a terminal in that gap.
hl.define_submap("torii-starting", function()
    hl.bind("catchall", function() end)
end)

-- Wallpaper, password pop-ups for admin tasks, screen lock when idle
hl.on("hyprland.start", function()
    if os.getenv("USER") ~= "live" then hl.dispatch(hl.dsp.submap("torii-starting")) end
    hl.exec_cmd("swaybg -i /usr/share/torii/branding/wallpaper.jpg -m fill")
    hl.exec_cmd("decorii --restore")   -- the wallpaper picked in Decorii (if any) replaces the default
    hl.exec_cmd("lxpolkit")
    hl.exec_cmd([[sh -c '[ "$USER" = live ] || exec hypridle']])  -- no auto-lock on the live USB
    -- With auto-login (the installer's "Log in automatically", on by default) tty1 logs in by itself, so the
    -- session starts locked: hyprlock is the password screen. Without it the text login already asked.
    -- Shortcuts come back only when hyprlock exits after the right password. If the lock screen can't start
    -- (a broken hyprlock.conf), a plain built-in one is tried; if that fails too, the session ends instead of
    -- opening: tty1 logs in again and locks again.
    hl.exec_cmd([[sh -c 'reset() { hyprctl eval "hl.dispatch(hl.dsp.submap(\"reset\"))" >/dev/null; }; [ "$USER" = live ] && exit; if [ -e /etc/systemd/system/getty@tty1.service.d/torii-autologin.conf ]; then { hyprlock --immediate-render || hyprlock --immediate-render -c /usr/share/torii/hyprlock-safe.conf; } && reset || hyprctl dispatch "hl.dsp.exit()"; else reset; fi']])
    hl.exec_cmd([[sh -c '[ "$USER" != live ] || exec torii-install']])  -- live USB: open the installer
end)

-- Laptop + external monitor: closing the lid turns the laptop screen off and keeps going on the monitor
-- (logind ignores the lid while a monitor is plugged in). Opening it brings the laptop screen back.
local lidPanel = nil
hl.bind("switch:on:Lid Switch", function()
    local mons = hl.get_monitors()
    if #mons < 2 then return end   -- no external screen: logind handles the lid (sleep)
    for _, m in ipairs(mons) do
        if m.name:match("^eDP") or m.name:match("^LVDS") then
            lidPanel = m.name
            hl.monitor({ output = m.name, disabled = true })
        end
    end
end, { locked = true })
hl.bind("switch:off:Lid Switch", function()
    if lidPanel then
        hl.monitor({ output = lidPanel, mode = "highrr", position = "auto", scale = "auto" })
        lidPanel = nil
    end
end, { locked = true })

-- Games: keep compiled shaders between runs = fewer stutters the second time (Mesa + NVIDIA)
hl.env("MESA_SHADER_CACHE_MAX_SIZE", "12G")
hl.env("__GL_SHADER_DISK_CACHE_SIZE", "12000000000")
hl.env("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1")

-- Steam games (Proton windows are "steam_app_<id>"): draw frames immediately, no compositor wait
hl.window_rule({ name = "torii-games-no-wait", match = { class = "^(steam_app_.*)$" }, immediate = true })

-- Launcher (rofi): frosted glass + a soft pop-in when it opens
hl.layer_rule({ match = { namespace = "rofi" }, blur = true, ignore_alpha = 0.2, animation = "popin 90%" })

-- Smoothness for games: variable refresh rate + direct scanout when a game is fullscreen
hl.config({
    misc   = { vrr = 2 },             -- 2 = VRR only for fullscreen apps (no desktop flicker)
    render = { direct_scanout = 2 },  -- 2 = let fullscreen games skip compositing automatically
})

-- First login: Termii opens once as a welcome (like CachyOS Hello)
hl.on("hyprland.start", function() hl.exec_cmd("termii --welcome") end)

-- Termii: the "I forgot the command" app
hl.bind(mainMod .. " + F1", hl.dsp.exec_cmd("termii"), { description = "Open Termii (help)" })


-- Torii: window border colors from your wallpaper (Decorii writes torii-colors.lua; delete it to keep these)
local colors = (os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")) .. "/hypr/torii-colors.lua"
local cf = io.open(colors)
if cf then
    cf:close()
    pcall(dofile, colors)
end

-- Torii: Tunii (the settings app) saves your choices in tunii.lua; they go last so they win.
-- A broken tunii.lua is skipped instead of breaking the desktop (delete it to start over).
local tunii = (os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")) .. "/hypr/tunii.lua"
local tf = io.open(tunii)
if tf then
    tf:close()
    pcall(dofile, tunii)
end
