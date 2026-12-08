//! decorii-engine.exe: runs Decorii's wallpaper on Windows 11. Decorii.exe (the UI, app/) writes the settings file.
//!
//!   decorii-engine.exe --run   put the saved wallpaper up and keep a live one playing (also started at login)
//!   decorii-engine.exe --stop  stop the live wallpaper and the login autostart
//!
//! Live wallpapers are mpv.exe (shipped next to decorii.exe) drawing into the desktop's WorkerW window,
//! behind the icons. A fullscreen app on top pauses the video, like Torii's game mode.
#![windows_subsystem = "windows"]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const VIDEO_EXT: [&str; 5] = ["mp4", "webm", "mkv", "mov", "gif"]; // gif: animated Workshop previews
const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const FPS: u32 = 30; // shortcut: fixed cap for videos (saves GPU for games), make it a setting if anyone asks
const PIPE: &str = r"\\.\pipe\decorii-mpv";
const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW: no console flash for reg.exe/taskkill
const LOW_PRIORITY: u32 = 0x0000_4000; // BELOW_NORMAL_PRIORITY_CLASS: games first

// ---------- paths ----------
fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}
fn config_file() -> PathBuf {
    env_dir("APPDATA").join("decorii").join("settings")
}
fn cache() -> PathBuf {
    let d = env_dir("LOCALAPPDATA").join("decorii");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn mpv_exe() -> PathBuf {
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("mpv.exe")));
    here.filter(|p| p.exists()).unwrap_or_else(|| "mpv.exe".into()) // else from PATH
}

// ---------- settings: plain key=value lines (same file format as Torii's Decorii) ----------
#[derive(Clone, Debug, PartialEq)]
struct Settings {
    current: Option<PathBuf>,
    sound: bool,
    game_mode: bool,
    fill: bool,
}

impl Settings {
    fn parse(text: &str) -> Self {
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
    fn load() -> Self {
        Self::parse(&std::fs::read_to_string(config_file()).unwrap_or_default())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Image,
    Video,
}

fn kind(p: &Path) -> Option<Kind> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    if VIDEO_EXT.contains(&ext.as_str()) {
        Some(Kind::Video)
    } else if IMAGE_EXT.contains(&ext.as_str()) {
        Some(Kind::Image)
    } else {
        None
    }
}

/// One frame of a picture or video via mpv's image output, cached by path + mtime. `width` 0 = full size.
fn frame(p: &Path, width: u32) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (p, p.metadata().and_then(|m| m.modified()).ok(), width).hash(&mut h);
    let name = format!("{:016x}", h.finish());
    let out = cache().join("frames").join(format!("{name}.jpg"));
    if out.exists() {
        return Some(out);
    }
    let tmp = cache().join("frames").join(format!("{name}.tmp"));
    let _ = std::fs::create_dir_all(&tmp);
    let mut c = Command::new(mpv_exe());
    c.args(["--no-config", "--no-audio", "--frames=1", "--vo=image", "--vo-image-format=jpg", "--vo-image-jpeg-quality=92"])
        .arg(format!("--vo-image-outdir={}", tmp.display()));
    if kind(p) == Some(Kind::Video) {
        c.arg("--start=10%"); // past the black intro frames
    }
    if width > 0 {
        c.arg(format!("--vf=scale={width}:-2"));
    }
    let ok = c.arg(p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    let made = std::fs::read_dir(&tmp).ok()?.flatten().next().map(|e| e.path());
    let res = match made {
        Some(f) if ok => std::fs::rename(f, &out).ok().map(|_| out),
        _ => None,
    };
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

// ---------- Windows bits ----------
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn quiet(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status();
}

/// The normal Windows wallpaper (pictures, and the still under a live video).
fn set_picture(p: &Path, fill: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    // WallpaperStyle 10 = Fill (crop), 6 = Fit
    quiet("reg", &["add", r"HKCU\Control Panel\Desktop", "/v", "WallpaperStyle", "/t", "REG_SZ", "/d", if fill { "10" } else { "6" }, "/f"]);
    quiet("reg", &["add", r"HKCU\Control Panel\Desktop", "/v", "TileWallpaper", "/t", "REG_SZ", "/d", "0", "/f"]);
    let w = wide(&p.to_string_lossy());
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_ptr() as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
}

/// The window behind the desktop icons that live wallpapers draw into.
fn desktop_host() -> Option<isize> {
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn find(top: HWND, out: LPARAM) -> BOOL {
        // before Windows 11 24H2: the WorkerW right after the top window that holds the icons
        if !FindWindowExW(top, std::ptr::null_mut(), wide("SHELLDLL_DefView").as_ptr(), std::ptr::null()).is_null() {
            *(out as *mut HWND) = FindWindowExW(std::ptr::null_mut(), top, wide("WorkerW").as_ptr(), std::ptr::null());
        }
        1
    }
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), std::ptr::null());
        if progman.is_null() {
            return None;
        }
        // asks Explorer to create the WorkerW layer
        SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, std::ptr::null_mut());
        // Windows 11 24H2+: the WorkerW is a child of Progman
        let mut host = FindWindowExW(progman, std::ptr::null_mut(), wide("WorkerW").as_ptr(), std::ptr::null());
        if host.is_null() {
            EnumWindows(Some(find), &mut host as *mut HWND as LPARAM);
        }
        (!host.is_null()).then_some(host as isize)
    }
}

/// Something fullscreen (a game, mostly) covers the monitor it's on.
fn fullscreen_app() -> bool {
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() || w == GetShellWindow() || w == GetDesktopWindow() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(w, class.as_mut_ptr(), 64) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetWindowRect(w, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn mpv_args(s: &Settings, host: isize) -> Vec<String> {
    let mut a: Vec<String> = [
        "--no-config", "--loop-file=inf", "--hwdec=auto-safe", "--no-osc", "--osd-level=0", "--no-input-default-bindings",
        "--no-input-cursor", "--cursor-autohide=no", "--keep-open=yes", "--msg-level=all=warn",
    ]
    .map(String::from)
    .to_vec();
    a.push(format!("--vf=lavfi=[fps={FPS}]"));
    a.push(format!("--wid={host}"));
    a.push(format!("--input-ipc-server={PIPE}"));
    if s.fill {
        a.push("--panscan=1.0".into());
    }
    a.push(if s.sound { "--volume=40" } else { "--no-audio" }.into());
    a
}

fn mpv_pause(on: bool) {
    use std::io::Write;
    if let Ok(mut pipe) = std::fs::OpenOptions::new().write(true).open(PIPE) {
        let _ = writeln!(pipe, r#"{{"command":["set_property","pause",{on}]}}"#);
    }
}

// ---------- the background runner ----------
fn pidfile() -> PathBuf {
    cache().join("running.pids")
}

/// Stop the last runner and its mpv (only if those PIDs still belong to decorii/mpv).
fn stop_running() {
    let me = std::process::id();
    for pid in std::fs::read_to_string(pidfile()).unwrap_or_default().split_whitespace() {
        if pid.parse::<u32>().is_ok_and(|p| p != me) {
            for exe in ["decorii-engine.exe", "mpv.exe"] {
                quiet("taskkill", &["/F", "/FI", &format!("PID eq {pid}"), "/FI", &format!("IMAGENAME eq {exe}")]);
            }
        }
    }
    let _ = std::fs::remove_file(pidfile());
}

fn autostart(on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    match std::env::current_exe() {
        Ok(me) if on => quiet("reg", &["add", key, "/v", "Decorii", "/t", "REG_SZ", "/d", &format!("\"{}\" --run", me.display()), "/f"]),
        _ => quiet("reg", &["delete", key, "/v", "Decorii", "/f"]),
    }
}

fn run() {
    stop_running();
    let s = Settings::load();
    let Some(cur) = s.current.clone().filter(|p| p.exists()) else { return };
    autostart(true);
    match kind(&cur) {
        Some(Kind::Image) => set_picture(&cur, s.fill),
        Some(Kind::Video) => {
            if let Some(still) = frame(&cur, 0) {
                set_picture(&still, s.fill); // shows while paused, and if mpv can't start
            }
            let Some(host) = desktop_host() else { return };
            let child = Command::new(mpv_exe()).args(mpv_args(&s, host)).arg(&cur).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                .creation_flags(NO_WINDOW | LOW_PRIORITY).spawn();
            let Ok(child) = child else { return };
            let _ = std::fs::write(pidfile(), format!("{} {}", std::process::id(), child.id()));
            watch(child, s.game_mode);
        }
        None => {}
    }
}

/// Pause while a fullscreen app is up; resume ~4 s after it's gone. Ends when mpv does.
fn watch(mut child: Child, game_mode: bool) {
    let (mut paused, mut gone_since): (bool, Option<Instant>) = (false, None);
    while child.try_wait().is_ok_and(|done| done.is_none()) {
        std::thread::sleep(Duration::from_millis(1500));
        if !game_mode {
            continue;
        }
        if fullscreen_app() {
            gone_since = None;
            if !paused {
                mpv_pause(true);
                paused = true;
            }
        } else if paused && gone_since.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(4) {
            mpv_pause(false);
            (paused, gone_since) = (false, None);
        }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--run") => run(),
        Some("--stop") => {
            stop_running();
            autostart(false);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        assert_eq!(Settings::parse(""), Settings { current: None, sound: false, game_mode: true, fill: true });
        let s = Settings::parse("current=C:\\Users\\a\\Pictures\\Wallpapers\\x.mp4\nsound=true\ngame_mode=false\nfill=false\njunk\n");
        assert_eq!(s.current.as_deref(), Some(Path::new(r"C:\Users\a\Pictures\Wallpapers\x.mp4")));
        assert!(s.sound && !s.game_mode && !s.fill);
    }

    #[test]
    fn kinds_by_extension() {
        assert_eq!(kind(Path::new("a.MP4")), Some(Kind::Video));
        assert_eq!(kind(Path::new("a.webp")), Some(Kind::Image));
        assert_eq!(kind(Path::new("a.txt")), None);
    }

    #[test]
    fn mpv_args_follow_settings() {
        let mut s = Settings::parse("");
        let a = mpv_args(&s, 42);
        assert!(a.contains(&"--wid=42".into()) && a.contains(&"--panscan=1.0".into()) && a.contains(&"--no-audio".into()));
        s.sound = true;
        s.fill = false;
        let a = mpv_args(&s, 42);
        assert!(a.contains(&"--volume=40".into()) && !a.iter().any(|x| x.contains("panscan")));
    }
}
