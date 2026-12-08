//! The wallpaper engine (no UI): swaybg for pictures, mpvpaper for live videos, a still frame under videos,
//! game mode (pause live wallpapers while a game is on screen) and colors from the wallpaper (theme.rs).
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

// ---------- settings: plain key=value lines ----------
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub current: Option<PathBuf>,
    pub sound: bool,
    pub game_mode: bool,
    pub fill: bool,
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Settings { current: None, sound: false, game_mode: true, fill: true };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "current" if !v.is_empty() => s.current = Some(v.into()),
                "sound" => s.sound = v == "true",
                "game_mode" => s.game_mode = v == "true",
                "fill" => s.fill = v == "true",
                _ => {}
            }
        }
        s
    }
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(config_file()).unwrap_or_default())
    }
    pub fn save(&self) {
        let cur = self.current.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let text = format!("current={cur}\nsound={}\ngame_mode={}\nfill={}\n", self.sound, self.game_mode, self.fill);
        let f = config_file();
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, f);
        }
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

pub fn mpv_options(s: &Settings) -> String {
    let mut o = format!(
        // lean: GPU decode with no filter (a vf would copy every frame back to RAM) and a small cache for a local loop
        "loop-file=inf hwdec=auto-safe no-osc no-osd-bar osd-level=0 input-default-bindings=no keep-open=yes \
         vd-lavc-threads=2 msg-level=all=warn cache=no demuxer-max-bytes=8MiB demuxer-max-back-bytes=0 \
         video-sync=display-desync framedrop=decoder+vo"
    );
    if s.fill {
        o.push_str(" panscan=1.0");
    }
    o.push_str(if s.sound { " volume=40" } else { " no-audio" });
    o
}

pub fn start_video(s: &Settings, file: &Path) {
    kill_all("mpvpaper");
    let opts = mpv_options(s);
    // -p: mpvpaper pauses by itself while the wallpaper is fully covered
    launch(&["mpvpaper", "-p", "-o", &opts, "ALL", &file.to_string_lossy()]);
}

pub fn swaybg(file: &str, fill: bool) {
    kill_all("swaybg");
    launch(&["swaybg", "-i", file, "-m", if fill { "fill" } else { "fit" }, "-c", "000000"]);
}

/// Show the saved wallpaper. Videos get a still frame underneath (no black flash, and it stays while paused).
pub fn apply(s: &Settings) {
    // one apply at a time: login's --restore and fast clicks can overlap, and each would start its own renderers
    let _lock = std::fs::File::create(cache().join("apply.lock")).inspect(|f| {
        use std::os::fd::AsRawFd;
        unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) };
    });
    let cur = s.current.as_ref().filter(|p| p.exists());
    match cur.and_then(|p| kind(p).map(|k| (p, k))) {
        Some((p, Kind::Image)) => {
            kill_all("mpvpaper");
            swaybg(&p.to_string_lossy(), s.fill);
        }
        Some((p, Kind::Video)) => {
            if let Some(still) = frame(p, 0) {
                swaybg(&still.to_string_lossy(), s.fill);
            }
            let _ = std::fs::remove_file(suspended_flag());
            start_video(s, p);
            if s.game_mode && !gamewatch_running() {
                if let Ok(me) = std::env::current_exe() {
                    launch(&[&me.to_string_lossy(), "--gamewatch"]);
                }
            }
        }
        None => {
            kill_all("mpvpaper");
            swaybg(TORII_WALLPAPER, true);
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
    let apps = ["zen", "firefox", "chrom", "brave", "vivaldi", "mpv", "vlc", "celluloid", "kitty", "alacritty", "foot", "wezterm", "code",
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

/// Listens to Hyprland's event socket. A game on screen stops the video (frees GPU + CPU for the game,
/// the still frame stays); ~4 s after it's gone the video comes back. Exits when it has nothing to do.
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
    let (mut line, mut dirty, mut gone_since): (String, bool, Option<Instant>) = (String::new(), true, None);
    let events = ["fullscreen", "activewindow", "openwindow", "closewindow", "movewindow", "workspace", "focusedmon", "minimized"];
    loop {
        match reader.read_line(&mut line) {
            Ok(0) => break, // Hyprland quit (logout)
            Ok(_) => {
                dirty |= events.iter().any(|e| line.starts_with(e));
                line.clear();
                continue; // drain the burst, decide once it's quiet
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        if !dirty {
            continue;
        }
        dirty = false;
        let s = Settings::load();
        let video = s.current.as_ref().filter(|p| kind(p) == Some(Kind::Video) && p.exists());
        let Some(video) = video.filter(|_| s.game_mode) else { break };
        let suspended = suspended_flag().exists();
        let game = match (hyprctl("monitors"), hyprctl("clients")) {
            (Some(m), Some(c)) => game_on_screen(&m, &c),
            _ => false,
        };
        if game {
            gone_since = None;
            if !suspended {
                let _ = std::fs::write(suspended_flag(), "");
                kill_all("mpvpaper");
            }
        } else if suspended {
            let since = *gone_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(4) {
                gone_since = None;
                let _ = std::fs::remove_file(suspended_flag());
                start_video(&s, video);
            } else {
                dirty = true; // look again in a moment
            }
        }
    }
    // leaving: never strand a paused wallpaper
    if suspended_flag().exists() {
        let _ = std::fs::remove_file(suspended_flag());
        let s = Settings::load();
        if let Some(v) = s.current.as_ref().filter(|p| kind(p) == Some(Kind::Video)) {
            start_video(&s, v);
        }
    }
    let _ = std::fs::remove_file(gamewatch_pidfile());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        let d = Settings::parse("");
        assert_eq!(d, Settings { current: None, sound: false, game_mode: true, fill: true });
        let s = Settings::parse("current=/home/a/Wallpapers/x.mp4\nsound=true\ngame_mode=false\nfill=false\njunk\n");
        assert_eq!(s.current.as_deref(), Some(Path::new("/home/a/Wallpapers/x.mp4")));
        assert!(s.sound && !s.game_mode && !s.fill);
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
        assert!(mpv_options(&s).ends_with("panscan=1.0 no-audio"));
        s.sound = true;
        s.fill = false;
        let o = mpv_options(&s);
        assert!(o.contains("volume=40") && !o.contains("panscan") && o.contains("demuxer-max-bytes=8MiB") && !o.contains("vf="));
    }
}
