//! The wallpaper engine (no UI): swaybg for pictures, mpvpaper for live videos, a still frame under videos,
//! one wallpaper per screen or spanned across them, smart pause/mute rules, rotation and colors from the wallpaper (theme.rs).
//! `decorii --restore|--stop|--gamewatch` and the app both drive it through the key=value settings file.
use crate::theme;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const TORII_WALLPAPER: &str = "/usr/share/torii/branding/wallpaper.jpg";
pub const VIDEO_EXT: [&str; 4] = ["mp4", "webm", "mkv", "mov"];
pub const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

// ---------- paths ----------
pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/tmp".into())
}
pub fn wallpapers() -> PathBuf {
    std::env::var_os("DECORII_WALLPAPERS").map(PathBuf::from).unwrap_or_else(|| home().join("Wallpapers"))
}
pub fn config_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("decorii/settings")
}
pub fn cache() -> PathBuf {
    let d = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("decorii");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn suspended_flag() -> PathBuf {
    cache().join("suspended")
}

// ---------- settings: plain key=value lines (Gamii reads current= and game_mode=) ----------
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// the wallpaper on every screen (screens=same|span|stretch), and the first screen's for older readers
    pub current: Option<PathBuf>,
    /// screens=per: each screen's own wallpaper (screens not listed show `current`)
    pub outputs: Vec<(String, PathBuf)>,
    /// same | per | span (one wide picture across screens, keeps its shape) | stretch (ignores its shape)
    pub screens: String,
    /// fill | fit | stretch | center | tile (tile is pictures only; videos fit)
    pub fit: String,
    pub sound: bool,
    pub volume: u32,
    /// the screen whose video plays sound ("" = the first one)
    pub sound_on: String,
    /// pause live wallpapers while a game is on screen
    pub game_mode: bool,
    pub pause_fullscreen: bool,
    pub pause_battery: bool,
    pub mute_game: bool,
    pub mute_fullscreen: bool,
    /// change to the next wallpaper in ~/Wallpapers every N minutes (0 = never)
    pub rotate_min: u32,
    pub auto_theme: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { current: None, outputs: vec![], screens: "same".into(), fit: "fill".into(), sound: false, volume: 40, sound_on: String::new(),
            game_mode: true, pause_fullscreen: false, pause_battery: true, mute_game: true, mute_fullscreen: false, rotate_min: 0, auto_theme: true }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        let on = |v: &str| v == "true";
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "current" if !v.is_empty() => s.current = Some(v.into()),
                "out" => {
                    if let Some((name, file)) = v.split_once('|').filter(|(n, f)| !n.is_empty() && !f.is_empty()) {
                        s.outputs.push((name.into(), file.into()));
                    }
                }
                "screens" if ["same", "per", "span", "stretch"].contains(&v) => s.screens = v.into(),
                "fit" if ["fill", "fit", "stretch", "center", "tile"].contains(&v) => s.fit = v.into(),
                "fill" => s.fit = if on(v) { "fill" } else { "fit" }.into(), // before 2026-12-09
                "sound" => s.sound = on(v),
                "volume" => s.volume = v.parse::<u32>().unwrap_or(40).min(100),
                "sound_on" => s.sound_on = v.into(),
                "game_mode" => s.game_mode = on(v),
                "pause_fullscreen" => s.pause_fullscreen = on(v),
                "pause_battery" => s.pause_battery = on(v),
                "mute_game" => s.mute_game = on(v),
                "mute_fullscreen" => s.mute_fullscreen = on(v),
                "rotate_min" => s.rotate_min = v.parse().unwrap_or(0),
                "auto_theme" => s.auto_theme = on(v),
                _ => {}
            }
        }
        s
    }
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(config_file()).unwrap_or_default())
    }
    pub fn text(&self) -> String {
        let cur = self.current.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut t = format!(
            "current={cur}\nscreens={}\nfit={}\nsound={}\nvolume={}\nsound_on={}\ngame_mode={}\npause_fullscreen={}\npause_battery={}\nmute_game={}\nmute_fullscreen={}\nrotate_min={}\nauto_theme={}\n",
            self.screens, self.fit, self.sound, self.volume, self.sound_on, self.game_mode, self.pause_fullscreen, self.pause_battery,
            self.mute_game, self.mute_fullscreen, self.rotate_min, self.auto_theme
        );
        for (n, f) in &self.outputs {
            t.push_str(&format!("out={n}|{}\n", f.to_string_lossy()));
        }
        t
    }
    pub fn save(&self) {
        let f = config_file();
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, self.text()).is_ok() {
            let _ = std::fs::rename(tmp, f);
        }
    }
    /// The watcher has a job: a live video to pause/mute, or wallpapers to rotate.
    pub fn needs_watcher(&self, has_video: bool) -> bool {
        self.rotate_min > 0 || (has_video && (self.game_mode || self.pause_fullscreen || self.pause_battery || (self.sound && (self.mute_game || self.mute_fullscreen))))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Image,
    Video,
}

pub fn kind(p: &Path) -> Option<Kind> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    if VIDEO_EXT.contains(&ext.as_str()) {
        Some(Kind::Video)
    } else if IMAGE_EXT.contains(&ext.as_str()) {
        Some(Kind::Image)
    } else {
        None
    }
}

/// Pictures and videos in ~/Wallpapers (top level), newest first.
pub fn library() -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(wallpapers())
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| kind(p).is_some() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
                .map(|p| (p.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

/// One frame of a picture or video via ffmpeg, cached by path + mtime. `width` 0 = full size.
fn frame_path(p: &Path, width: u32) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (p, p.metadata().and_then(|m| m.modified()).ok(), width).hash(&mut h);
    cache().join("frames").join(format!("{:016x}.{}", h.finish(), if width > 0 { "jpg" } else { "png" }))
}

/// The still if it was made already (never runs ffmpeg: for listing the library fast).
pub fn cached_frame(p: &Path, width: u32) -> Option<PathBuf> {
    Some(frame_path(p, width)).filter(|f| f.exists())
}

pub fn frame(p: &Path, width: u32) -> Option<PathBuf> {
    let out = frame_path(p, width);
    if out.exists() {
        return Some(out);
    }
    let _ = std::fs::create_dir_all(out.parent()?);
    // `thumbnail` picks a representative frame from the start instead of a black first frame
    let vf = if width > 0 { format!("thumbnail,scale={width}:-2") } else { "thumbnail".into() };
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(p)
        .args(["-vf", &vf, "-frames:v", "1", "-update", "1"])
        .arg(&out)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(out)
}

// ---------- renderers ----------
/// Start a program in its own process group so it outlives Decorii; low priority (games first).
pub fn launch(argv: &[&str]) {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new("nice");
    c.arg("-n").arg("10").args(argv).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// Our own processes with this exact name (never matches by command line, so it can't hit the caller).
pub fn pids_named(name: &str) -> Vec<i32> {
    use std::os::unix::fs::MetadataExt;
    let me = unsafe { libc::getuid() };
    std::fs::read_dir("/proc")
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let pid: i32 = e.file_name().to_str()?.parse().ok()?;
                    let mine = e.metadata().ok()?.uid() == me;
                    let comm = std::fs::read_to_string(e.path().join("comm")).ok()?;
                    (mine && comm.trim_end() == name && pid != std::process::id() as i32).then_some(pid)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn kill_all(name: &str) {
    for pid in pids_named(name) {
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
}

/// A screen in Hyprland's layout: logical position/size (what spanning lines up) and its real pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Mon {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub px_w: u32,
    pub px_h: u32,
}

pub fn monitors() -> Vec<Mon> {
    hyprctl("monitors")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|m| {
            let (pw, ph) = (m["width"].as_u64()? as u32, m["height"].as_u64()? as u32);
            let sc = m["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
            // rotated screens (transform 1/3/5/7) are taller than wide
            let rot = m["transform"].as_i64().unwrap_or(0) % 2 == 1;
            let (pw, ph) = if rot { (ph, pw) } else { (pw, ph) };
            Some(Mon { name: m["name"].as_str()?.into(), x: m["x"].as_f64()?, y: m["y"].as_f64()?, w: pw as f64 / sc, h: ph as f64 / sc, px_w: pw, px_h: ph })
        })
        .collect()
}

/// Part of the source (in its pixels) that lands on one screen when a wallpaper spans several.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub w: u32,
    pub h: u32,
    pub x: u32,
    pub y: u32,
}

/// One wallpaper over every screen's area: `stretch` ignores its shape, otherwise it covers the area (cropping edges).
pub fn span_crops(src_w: u32, src_h: u32, mons: &[Mon], stretch: bool) -> Vec<(String, Crop)> {
    if mons.is_empty() || src_w == 0 || src_h == 0 {
        return vec![];
    }
    let bx = mons.iter().map(|m| m.x).fold(f64::MAX, f64::min);
    let by = mons.iter().map(|m| m.y).fold(f64::MAX, f64::min);
    let bw = mons.iter().map(|m| m.x + m.w).fold(f64::MIN, f64::max) - bx;
    let bh = mons.iter().map(|m| m.y + m.h).fold(f64::MIN, f64::max) - by;
    let (sw, sh) = (src_w as f64, src_h as f64);
    let (kx, ky, ox, oy) = if stretch {
        (bw / sw, bh / sh, 0.0, 0.0)
    } else {
        let k = (bw / sw).max(bh / sh);
        (k, k, (sw - bw / k) / 2.0, (sh - bh / k) / 2.0)
    };
    mons.iter()
        .map(|m| {
            let x = (ox + (m.x - bx) / kx).round().max(0.0);
            let y = (oy + (m.y - by) / ky).round().max(0.0);
            let w = (m.w / kx).round().min(sw - x).max(2.0);
            let h = (m.h / ky).round().min(sh - y).max(2.0);
            (m.name.clone(), Crop { w: w as u32 & !1, h: h as u32 & !1, x: x as u32, y: y as u32 })
        })
        .collect()
}

pub fn media_size(p: &Path) -> Option<(u32, u32)> {
    let out = Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x"]).arg(p)
        .stdin(Stdio::null()).output().ok()?;
    let t = String::from_utf8_lossy(&out.stdout);
    let (w, h) = t.lines().next()?.trim().split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// What each screen shows: (screen, file, crop for spanning).
pub fn plan(s: &Settings, mons: &[Mon]) -> Vec<(String, PathBuf, Option<Crop>)> {
    let ok = |p: &PathBuf| p.exists() && kind(p).is_some();
    let cur = s.current.clone().filter(ok);
    match s.screens.as_str() {
        "span" | "stretch" if mons.len() >= 2 => {
            let Some(file) = cur else { return vec![] };
            let Some((w, h)) = media_size(&file) else { return mons.iter().map(|m| (m.name.clone(), file.clone(), None)).collect() };
            span_crops(w, h, mons, s.screens == "stretch").into_iter().map(|(n, c)| (n, file.clone(), Some(c))).collect()
        }
        "per" => mons
            .iter()
            .filter_map(|m| {
                let own = s.outputs.iter().find(|(n, _)| *n == m.name).map(|(_, f)| f.clone()).filter(ok);
                own.or_else(|| cur.clone()).map(|f| (m.name.clone(), f, None))
            })
            .collect(),
        _ => cur.map(|f| mons.iter().map(|m| (m.name.clone(), f.clone(), None)).collect()).unwrap_or_default(),
    }
}

pub fn mpv_socket(output: &str) -> PathBuf {
    cache().join(format!("mpv-{}.sock", output.replace(['/', ' '], "_")))
}

pub fn mpv_options(s: &Settings, crop: Option<Crop>, audio: bool, output: &str) -> String {
    let mut o = format!(
        // lean: GPU decode with no filter (a vf would copy every frame back to RAM) and a small cache for a local loop
        "loop-file=inf hwdec=auto-safe no-osc no-osd-bar osd-level=0 input-default-bindings=no keep-open=yes \
         vd-lavc-threads=2 msg-level=all=warn cache=no demuxer-max-bytes=8MiB demuxer-max-back-bytes=0 \
         video-sync=display-desync framedrop=decoder+vo input-ipc-server={}",
        mpv_socket(output).to_string_lossy()
    );
    if let Some(c) = crop {
        o.push_str(&format!(" video-crop={}x{}+{}+{} panscan=1.0", c.w, c.h, c.x, c.y));
    } else {
        o.push_str(match s.fit.as_str() {
            "fill" => " panscan=1.0",
            "stretch" => " keepaspect=no",
            "center" => " video-unscaled=downscale-big",
            _ => "",
        });
    }
    if audio {
        o.push_str(&format!(" volume={}", s.volume.min(100)));
    } else {
        o.push_str(" no-audio");
    }
    o
}

/// Live videos on their screens. Sound comes from one screen only (the chosen one, else the first video).
pub fn start_videos(s: &Settings, plan: &[(String, PathBuf, Option<Crop>)]) {
    kill_all("mpvpaper");
    let vids: Vec<_> = plan.iter().filter(|(_, f, _)| kind(f) == Some(Kind::Video)).collect();
    let loud = if !s.sound { None } else { vids.iter().find(|(n, _, _)| *n == s.sound_on).or(vids.first()).map(|(n, _, _)| n.clone()) };
    let one_file = vids.windows(2).all(|w| w[0].1 == w[1].1) && vids.iter().all(|(_, _, c)| c.is_none());
    if !vids.is_empty() && one_file && loud.is_none() && vids.len() == plan.len() {
        // the same silent video everywhere: one mpvpaper for every screen
        let opts = mpv_options(s, None, false, "ALL");
        launch(&["mpvpaper", "-p", "-o", &opts, "ALL", &vids[0].1.to_string_lossy()]);
        return;
    }
    for (name, file, crop) in vids {
        let opts = mpv_options(s, *crop, loud.as_deref() == Some(name.as_str()), name);
        // -p: mpvpaper pauses by itself while the wallpaper is fully covered
        launch(&["mpvpaper", "-p", "-o", &opts, name, &file.to_string_lossy()]);
    }
}

/// A picture cut to one screen's part of a spanned wallpaper (cached by source, crop and size).
fn crop_still(src: &Path, c: Crop, m: &Mon) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    (src, src.metadata().and_then(|m| m.modified()).ok(), c.w, c.h, c.x, c.y, m.px_w, m.px_h).hash(&mut hs);
    let out = cache().join("frames").join(format!("span-{:016x}.png", hs.finish()));
    if out.exists() {
        return Some(out);
    }
    let _ = std::fs::create_dir_all(out.parent()?);
    let vf = format!("crop={}:{}:{}:{},scale={}:{}", c.w, c.h, c.x, c.y, m.px_w, m.px_h);
    let ok = Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(src).args(["-vf", &vf, "-frames:v", "1", "-update", "1"]).arg(&out)
        .stdin(Stdio::null()).status().is_ok_and(|s| s.success());
    ok.then_some(out)
}

/// Pictures (and stills under videos) on every screen, in one swaybg.
fn stills(s: &Settings, plan: &[(String, PathBuf, Option<Crop>)], mons: &[Mon]) {
    let mut args: Vec<String> = Vec::new();
    for (name, file, crop) in plan {
        let still = match kind(file) {
            Some(Kind::Video) => frame(file, 0),
            _ => Some(file.clone()),
        };
        let Some(mut still) = still else { continue };
        let mut mode = if kind(file) == Some(Kind::Video) && s.fit == "tile" { "fit".to_string() } else { s.fit.clone() };
        if let (Some(c), Some(m)) = (crop, mons.iter().find(|m| m.name == *name)) {
            // a video's still is a frame, so scale its crop from the video's size to the frame's (they match: full-size frame)
            if let Some(cut) = crop_still(&still, *c, m) {
                still = cut;
                mode = "fill".into();
            }
        }
        args.extend(["-o".into(), name.clone(), "-i".into(), still.to_string_lossy().into_owned(), "-m".into(), mode]);
    }
    kill_all("swaybg");
    if args.is_empty() {
        launch(&["swaybg", "-i", TORII_WALLPAPER, "-m", "fill", "-c", "000000"]);
    } else {
        let mut argv: Vec<&str> = vec!["swaybg"];
        argv.extend(args.iter().map(String::as_str));
        argv.extend(["-c", "000000"]);
        launch(&argv);
    }
}

/// Show the saved wallpapers. Videos get a still frame underneath (no black flash, and it stays while paused).
pub fn apply(s: &Settings) {
    // one apply at a time: login's --restore and fast clicks can overlap, and each would start its own renderers
    let _lock = std::fs::File::create(cache().join("apply.lock")).inspect(|f| {
        use std::os::fd::AsRawFd;
        unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) };
    });
    let mons = monitors();
    let plan = plan(s, &mons);
    stills(s, &plan, &mons);
    let has_video = plan.iter().any(|(_, f, _)| kind(f) == Some(Kind::Video));
    let _ = std::fs::remove_file(suspended_flag());
    let _ = std::fs::remove_file(muted_flag());
    if has_video {
        start_videos(s, &plan);
    } else {
        kill_all("mpvpaper");
    }
    if s.needs_watcher(has_video) && !gamewatch_running() {
        if let Ok(me) = std::env::current_exe() {
            launch(&[&me.to_string_lossy(), "--gamewatch"]);
        }
    }
}

/// Apps + desktop colors from the wallpaper on screen (the Torii photo when nothing is picked).
pub fn retheme(s: &Settings) {
    let p = s.current.clone().filter(|p| p.exists()).unwrap_or_else(|| TORII_WALLPAPER.into());
    theme::apply_from(&p);
}

// ---------- game mode ----------
pub fn gamewatch_pidfile() -> PathBuf {
    cache().join("gamewatch.pid")
}

pub fn gamewatch_running() -> bool {
    std::fs::read_to_string(gamewatch_pidfile())
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .is_some_and(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim_end() == "decorii"))
}

/// Steam/Proton/Wine/gamescope windows, plus common native games.
pub fn is_game(class: &str) -> bool {
    let c = class.to_ascii_lowercase();
    let native = ["minecraft", "net-minecraft", "osu", "factorio", "terraria", "hl2_linux", "cs2", "dota2", "valheim", "rocketleague", "retroarch", "lutris"];
    c.strip_prefix("steam_app_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        || c == "gamescope"
        || c.ends_with(".exe")
        || native.iter().any(|n| c.starts_with(n))
}

/// Fullscreen windows that are NOT games: the wallpaper keeps running for these.
pub fn is_not_game(class: &str) -> bool {
    let c = class.to_ascii_lowercase();
    let apps = ["zen", "firefox", "librewolf", "chrom", "brave", "vivaldi", "mpv", "vlc", "celluloid", "kitty", "alacritty", "foot", "wezterm", "code",
        "obsidian", "discord", "vesktop", "spotify", "decorii", "prismlauncher", "termii", "electron", "steamwebhelper", "nautilus", "dolphin", "thunar",
        "imv", "feh", "loupe", "okular", "evince", "libreoffice"];
    c.ends_with("steam") || apps.iter().any(|a| c.contains(a))
}

pub fn hyprctl(what: &str) -> Option<serde_json::Value> {
    let out = Command::new("hyprctl").args([what, "-j"]).stderr(Stdio::null()).output().ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

pub fn game_on_screen(monitors: &serde_json::Value, clients: &serde_json::Value) -> bool {
    let mut visible = Vec::new();
    for m in monitors.as_array().into_iter().flatten() {
        for key in ["activeWorkspace", "specialWorkspace"] {
            if let Some(id) = m[key]["id"].as_i64().filter(|&id| id != 0) {
                visible.push(id);
            }
        }
    }
    clients.as_array().into_iter().flatten().any(|c| {
        let class = c["class"].as_str().unwrap_or("");
        c["mapped"].as_bool() == Some(true)
            && c["hidden"].as_bool() != Some(true)
            && c["workspace"]["id"].as_i64().is_some_and(|id| visible.contains(&id))
            && (is_game(class) || (c["fullscreen"].as_i64().unwrap_or(0) > 0 && !is_not_game(class)))
    })
}

pub fn muted_flag() -> PathBuf {
    cache().join("muted")
}

/// Something fullscreen (any app, not just games) on a screen you can see; Decorii itself doesn't count.
pub fn fullscreen_on_screen(monitors: &serde_json::Value, clients: &serde_json::Value) -> bool {
    let visible: Vec<i64> = monitors.as_array().into_iter().flatten().filter_map(|m| m["activeWorkspace"]["id"].as_i64()).collect();
    clients.as_array().into_iter().flatten().any(|c| {
        c["mapped"].as_bool() == Some(true)
            && c["fullscreen"].as_i64().unwrap_or(0) > 0
            && c["workspace"]["id"].as_i64().is_some_and(|id| visible.contains(&id))
            && !c["class"].as_str().unwrap_or("").to_ascii_lowercase().contains("decorii")
    })
}

/// Running on battery: a battery is discharging and no charger is plugged in.
pub fn on_battery() -> bool {
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    let mut discharging = false;
    for e in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten() {
        let d = e.path();
        match read(d.join("type")).as_str() {
            "Mains" | "USB" if read(d.join("online")) == "1" => return false,
            "Battery" if read(d.join("scope")) != "Device" && read(d.join("status")) == "Discharging" => discharging = true,
            _ => {}
        }
    }
    discharging
}

/// Tell every running mpvpaper to (un)mute through its IPC socket.
fn set_mute(on: bool) {
    use std::io::Write;
    for e in std::fs::read_dir(cache()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("mpv-") && n.ends_with(".sock") {
            if let Ok(mut st) = std::os::unix::net::UnixStream::connect(e.path()) {
                let _ = st.write_all(format!("{{\"command\":[\"set_property\",\"mute\",{on}]}}\n").as_bytes());
            }
        }
    }
}

/// The next wallpaper for rotation: the one after `cur` in ~/Wallpapers (newest first), wrapping around.
pub fn next_wallpaper(list: &[PathBuf], cur: Option<&Path>) -> Option<PathBuf> {
    if list.is_empty() {
        return None;
    }
    let i = cur.and_then(|c| list.iter().position(|p| p == c)).map(|i| (i + 1) % list.len()).unwrap_or(0);
    Some(list[i].clone())
}

/// Listens to Hyprland's event socket and decides, whenever windows change (and every 30 s):
/// pause live wallpapers for games / fullscreen apps / battery (the still frame stays, the GPU is free),
/// mute their sound for games / fullscreen apps, and rotate wallpapers. Exits when it has nothing to do.
pub fn gamewatch() {
    if gamewatch_running() {
        return;
    }
    let _ = std::fs::write(gamewatch_pidfile(), std::process::id().to_string());
    let (Some(rt), Some(sig)) = (std::env::var_os("XDG_RUNTIME_DIR"), std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")) else { return };
    let sock = PathBuf::from(rt).join("hypr").join(sig).join(".socket2.sock");
    let Ok(stream) = std::os::unix::net::UnixStream::connect(sock) else { return };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let mut reader = BufReader::new(stream);
    let (mut line, mut dirty, mut gone_since) = (String::new(), true, None::<Instant>);
    let (mut tick, mut rotated) = (Instant::now(), Instant::now());
    let events = ["fullscreen", "activewindow", "openwindow", "closewindow", "movewindow", "workspace", "focusedmon", "minimized", "monitoradded", "monitorremoved"];
    loop {
        match reader.read_line(&mut line) {
            Ok(0) => break, // Hyprland quit (logout)
            Ok(_) => {
                // a screen plugged in or out: lay the wallpapers out again
                if line.starts_with("monitoradded") || line.starts_with("monitorremoved") {
                    std::thread::sleep(Duration::from_millis(800));
                    apply(&Settings::load());
                }
                dirty |= events.iter().any(|e| line.starts_with(e));
                line.clear();
                continue; // drain the burst, decide once it's quiet
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        if tick.elapsed() >= Duration::from_secs(30) {
            tick = Instant::now();
            dirty = true;
        }
        if !dirty {
            continue;
        }
        dirty = false;
        let mut s = Settings::load();
        if s.rotate_min > 0 && rotated.elapsed() >= Duration::from_secs(s.rotate_min as u64 * 60) {
            rotated = Instant::now();
            if let Some(next) = next_wallpaper(&library(), s.current.as_deref()) {
                s.current = Some(next);
                if s.screens == "per" {
                    s.screens = "same".into();
                }
                s.save();
                apply(&s);
                if s.auto_theme {
                    retheme(&s);
                }
                continue;
            }
        }
        let mons = monitors();
        let plan = plan(&s, &mons);
        let has_video = plan.iter().any(|(_, f, _)| kind(f) == Some(Kind::Video));
        if !s.needs_watcher(has_video) {
            break;
        }
        if !has_video {
            continue; // only rotating
        }
        let (game, fs) = match (hyprctl("monitors"), hyprctl("clients")) {
            (Some(m), Some(c)) => (game_on_screen(&m, &c), fullscreen_on_screen(&m, &c)),
            _ => (false, false),
        };
        let pause = (s.game_mode && game) || (s.pause_fullscreen && fs) || (s.pause_battery && on_battery());
        let suspended = suspended_flag().exists();
        if pause {
            gone_since = None;
            if !suspended {
                let _ = std::fs::write(suspended_flag(), "");
                kill_all("mpvpaper");
            }
            continue;
        }
        if suspended {
            let since = *gone_since.get_or_insert_with(Instant::now);
            if since.elapsed() < Duration::from_secs(4) {
                dirty = true; // look again in a moment
                continue;
            }
            gone_since = None;
            let _ = std::fs::remove_file(suspended_flag());
            let _ = std::fs::remove_file(muted_flag());
            start_videos(&s, &plan);
            std::thread::sleep(Duration::from_millis(600)); // let mpv open its socket before a mute
        }
        let mute = s.sound && ((s.mute_game && game) || (s.mute_fullscreen && fs));
        if mute != muted_flag().exists() {
            set_mute(mute);
            if mute {
                let _ = std::fs::write(muted_flag(), "");
            } else {
                let _ = std::fs::remove_file(muted_flag());
            }
        }
    }
    // leaving: never strand a paused or muted wallpaper
    if suspended_flag().exists() || muted_flag().exists() {
        let s = Settings::load();
        let _ = std::fs::remove_file(suspended_flag());
        let _ = std::fs::remove_file(muted_flag());
        let plan = plan(&s, &monitors());
        if plan.iter().any(|(_, f, _)| kind(f) == Some(Kind::Video)) {
            start_videos(&s, &plan);
        }
    }
    let _ = std::fs::remove_file(gamewatch_pidfile());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        assert_eq!(Settings::parse(""), Settings::default());
        // an older settings file (fill=false) still loads
        let s = Settings::parse("current=/home/a/Wallpapers/x.mp4\nsound=true\ngame_mode=false\nfill=false\njunk\n");
        assert_eq!(s.current.as_deref(), Some(Path::new("/home/a/Wallpapers/x.mp4")));
        assert!(s.sound && !s.game_mode && s.fit == "fit");
        let mut n = Settings::default();
        n.screens = "per".into();
        n.outputs = vec![("DP-1".into(), "/w/a.mp4".into()), ("HDMI-A-1".into(), "/w/b.jpg".into())];
        n.volume = 70;
        n.rotate_min = 30;
        assert_eq!(Settings::parse(&n.text()), n);
        assert_eq!(Settings::parse("screens=bogus\nfit=nope\nvolume=900").screens, "same");
        assert_eq!(Settings::parse("volume=900").volume, 100);
    }

    #[test]
    fn kinds_by_extension() {
        assert_eq!(kind(Path::new("a.MP4")), Some(Kind::Video));
        assert_eq!(kind(Path::new("a.webp")), Some(Kind::Image));
        assert_eq!(kind(Path::new("a.txt")), None);
        assert_eq!(kind(Path::new("noext")), None);
    }

    #[test]
    fn game_classes() {
        assert!(is_game("steam_app_1245620") && is_game("gamescope") && is_game("FortniteClient-Win64-Shipping.exe") && is_game("Minecraft 1.21"));
        assert!(!is_game("steam_app_") && !is_game("steam") && !is_game("firefox"));
        assert!(is_not_game("steam") && is_not_game("org.mozilla.firefox") && is_not_game("foot") && !is_not_game("hollow_knight"));
    }

    #[test]
    fn game_detection_needs_a_visible_workspace() {
        let mons = serde_json::json!([{ "activeWorkspace": { "id": 1 }, "specialWorkspace": { "id": 0 } }]);
        let game = |ws: i64, class: &str, fs: i64| serde_json::json!([{ "mapped": true, "hidden": false, "workspace": { "id": ws }, "class": class, "fullscreen": fs }]);
        assert!(game_on_screen(&mons, &game(1, "steam_app_570", 0)));
        assert!(!game_on_screen(&mons, &game(2, "steam_app_570", 0)), "game on a hidden workspace");
        assert!(game_on_screen(&mons, &game(1, "hollow_knight", 2)), "unknown fullscreen app counts as a game");
        assert!(!game_on_screen(&mons, &game(1, "firefox", 2)), "fullscreen browser is not a game");
    }

    #[test]
    fn mpv_options_follow_settings() {
        let mut s = Settings::parse("");
        assert!(mpv_options(&s, None, false, "DP-1").ends_with("panscan=1.0 no-audio"));
        s.fit = "fit".into();
        let o = mpv_options(&s, None, true, "DP-1");
        assert!(o.contains("volume=40") && !o.contains("panscan") && o.contains("demuxer-max-bytes=8MiB") && !o.contains("vf=") && o.contains("mpv-DP-1.sock"));
        let o = mpv_options(&s, Some(Crop { w: 1920, h: 1080, x: 1920, y: 0 }), false, "HDMI-A-1");
        assert!(o.contains("video-crop=1920x1080+1920+0 panscan=1.0"));
    }

    fn mon(name: &str, x: f64, w: f64, h: f64) -> Mon {
        Mon { name: name.into(), x, y: 0.0, w, h, px_w: w as u32, px_h: h as u32 }
    }

    #[test]
    fn span_splits_a_dual_screen_wallpaper() {
        // a 3840x1080 "dual" wallpaper over two 1080p screens: each gets its exact half
        let m = [mon("L", 0.0, 1920.0, 1080.0), mon("R", 1920.0, 1920.0, 1080.0)];
        let c = span_crops(3840, 1080, &m, false);
        assert_eq!(c[0].1, Crop { w: 1920, h: 1080, x: 0, y: 0 });
        assert_eq!(c[1].1, Crop { w: 1920, h: 1080, x: 1920, y: 0 });
        // a normal 16:9 picture covers the 32:9 area: full width, middle band
        let c = span_crops(1920, 1080, &m, false);
        assert_eq!((c[0].1.w, c[0].1.x, c[1].1.x), (960, 0, 960));
        assert_eq!((c[0].1.h, c[0].1.y), (540, 270));
        // stretch keeps all of it, squashed
        let c = span_crops(1920, 1080, &m, true);
        assert_eq!((c[0].1.w, c[0].1.h, c[1].1.x), (960, 1080, 960));
        assert!(span_crops(0, 0, &m, false).is_empty());
    }

    #[test]
    fn rotation_wraps_around() {
        let l: Vec<PathBuf> = ["a.jpg", "b.mp4", "c.png"].iter().map(PathBuf::from).collect();
        assert_eq!(next_wallpaper(&l, Some(Path::new("b.mp4"))), Some("c.png".into()));
        assert_eq!(next_wallpaper(&l, Some(Path::new("c.png"))), Some("a.jpg".into()));
        assert_eq!(next_wallpaper(&l, None), Some("a.jpg".into()));
        assert_eq!(next_wallpaper(&[], None), None);
    }

    #[test]
    fn fullscreen_counts_any_app_but_decorii() {
        let mons = serde_json::json!([{ "activeWorkspace": { "id": 1 } }]);
        let c = |class: &str, fs: i64, ws: i64| serde_json::json!([{ "mapped": true, "workspace": { "id": ws }, "class": class, "fullscreen": fs }]);
        assert!(fullscreen_on_screen(&mons, &c("firefox", 2, 1)));
        assert!(!fullscreen_on_screen(&mons, &c("firefox", 0, 1)));
        assert!(!fullscreen_on_screen(&mons, &c("firefox", 2, 3)));
        assert!(!fullscreen_on_screen(&mons, &c("org.torii.Decorii", 2, 1)));
    }

    #[test]
    fn watcher_only_when_needed() {
        let mut s = Settings::default();
        assert!(s.needs_watcher(true) && !s.needs_watcher(false));
        s.game_mode = false;
        s.pause_battery = false;
        assert!(!s.needs_watcher(true), "sound off: mute rules don't need it");
        s.rotate_min = 15;
        assert!(s.needs_watcher(false));
    }
}
