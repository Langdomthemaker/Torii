-- Torii Setup session (first boot only): just the setup app, full screen, over the Torii wallpaper.
-- The torii-setup account's ~/.config/hypr/hyprland.lua points here.

hl.monitor({ output = "", mode = "highrr", position = "auto", scale = "auto" })

-- type with the keyboard layout picked in the installer (/etc/default/keyboard)
local layout = "us"
local f = io.open("/etc/default/keyboard")
if f then
    for line in f:lines() do
        local v = line:match('^XKBLAYOUT="?([^"]*)"?')
        if v and v ~= "" then layout = v end
    end
    f:close()
end

hl.config({
    input = { kb_layout = layout, follow_mouse = 1 },
    general = { gaps_in = 0, gaps_out = 0, border_size = 0 },
    decoration = { rounding = 0 },
    misc = { disable_hyprland_logo = true, disable_splash_rendering = true },
})

hl.on("hyprland.start", function()
    hl.exec_cmd("swaybg -i /usr/share/torii/branding/wallpaper.jpg -m fill")
    -- if the app ever closes or crashes, it comes back (setup must be finished to leave this session)
    hl.exec_cmd([[sh -c 'while :; do torii-setup; sleep 1; done']])
end)
