//! The shared shell of the Torii apps (Tauri). An app gives its id, its generated context and one handler:
//! `torii_web::app("org.torii.Storii", tauri::generate_context!(), dispatch)`.
//! The page talks to the handler with `torii.call(channel, ...args)` (web/kit.js). Built in, before the handler:
//!   accent  the wallpaper's accent that Decorii wrote (also pushed as the "accent" event when it changes)
//!   win     min | max | close
//!   open    an https:// or steam:// link, or a local folder, in the right app
pub use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};
use tauri::{Emitter, Manager};

pub type Handler = fn(&str, &[Value]) -> Result<Value, String>;
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static HANDLER: OnceLock<Handler> = OnceLock::new();

pub fn emit(ch: &str, v: Value) {
    if let Some(a) = APP.get() {
        let _ = a.emit(ch, v);
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/tmp".into())
}
pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}
pub fn cache_dir(app: &str) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join(app)
}

/// A local file as a URL the page may load (only inside the app's asset scope in tauri.conf.json).
pub fn asset(p: &Path) -> String {
    let enc: String = p.to_string_lossy().bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("asset://localhost/{enc}")
}

/// Run a program (no shell): (succeeded, stdout + stderr).
pub fn sh(argv: &[&str]) -> (bool, String) {
    match Command::new(argv[0]).args(&argv[1..]).stdin(Stdio::null()).output() {
        Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
        Err(e) => (false, e.to_string()),
    }
}

/// Run a program (no shell): its stdout, or its stderr as the error (what most fixes want to show).
pub fn run(argv: &[&str]) -> Result<String, String> {
    let out = Command::new(argv[0]).args(&argv[1..]).stdin(Stdio::null()).output().map_err(|e| format!("{}: {e}", argv[0]))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("{} failed ({})", argv[0], out.status) } else { err })
    }
}

/// Start a program and forget it.
pub fn spawn(argv: &[&str]) {
    let _ = Command::new(argv[0]).args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn colors_file() -> PathBuf {
    config_dir().join("torii/colors-dark.css")
}

/// {"bg": "#rrggbb", "fg": "#rrggbb"} from Decorii's colors file (nulls before the first theme: the page keeps its default).
pub fn accent() -> Value {
    let css = std::fs::read_to_string(colors_file()).unwrap_or_default();
    let get = |name: &str| css.lines().find_map(|l| l.strip_prefix(&format!("@define-color {name} "))).map(|v| v.trim_end_matches(';').to_string());
    json!({ "bg": get("accent_bg_color"), "fg": get("accent_fg_color") })
}

fn open(target: &str) {
    let local = target.starts_with('/') && Path::new(target).is_dir();
    if target.starts_with("https://") || target.starts_with("steam://") || local {
        spawn(&["xdg-open", target]);
    }
}

fn builtin(ch: &str, a: &[Value]) -> Option<Value> {
    let arg = a.first().and_then(Value::as_str).unwrap_or_default();
    match ch {
        "accent" => Some(accent()),
        "open" => {
            open(arg);
            Some(Value::Null)
        }
        "win" => {
            if let Some(w) = APP.get().and_then(|a| a.get_webview_window("main")) {
                // Hyprland has no minimize/maximize for tiled windows: fullscreen toggles, minimize parks the window on a
                // hidden workspace (Super+Shift+M shows it again). Anywhere else the normal window calls.
                let _ = match arg {
                    "min" if hypr("hl.dsp.window.move({ workspace = \"special:minimized\" })") => Ok(()),
                    "min" => w.minimize(),
                    "max" if hypr("hl.dsp.window.fullscreen({ action = \"toggle\", mode = \"fullscreen\" })") => Ok(()),
                    "max" => if w.is_maximized().unwrap_or(false) { w.unmaximize() } else { w.maximize() },
                    "close" => w.close(),
                    _ => Ok(()),
                };
            }
            Some(Value::Null)
        }
        _ => None,
    }
}

#[tauri::command]
async fn call(ch: String, args: Vec<Value>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || match builtin(&ch, &args) {
        Some(v) => Ok(v),
        None => (HANDLER.get().ok_or("not ready")?)(&ch, &args),
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One window per app: a second launch focuses the first one and exits.
fn already_open(id: &str) -> bool {
    let name = id.rsplit('.').next().unwrap_or(id).to_lowercase();
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| cache_dir("torii"));
    let f = dir.join(format!("torii-{name}.pid"));
    let mine = std::fs::read_to_string("/proc/self/comm").unwrap_or_default();
    let alive = std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<i32>().ok())
        .filter(|pid| *pid != std::process::id() as i32)
        .is_some_and(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c == mine));
    if alive {
        spawn(&["hyprctl", "dispatch", "focuswindow", &format!("class:{id}")]);
    } else {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&f, std::process::id().to_string());
    }
    alive
}

fn mtime(p: &Path) -> u64 {
    p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn app(id: &'static str, ctx: tauri::Context<tauri::Wry>, handler: Handler) {
    if already_open(id) {
        return;
    }
    let _ = HANDLER.set(handler);
    // WebKit's modern renderer with plain shared-memory buffers: no GPU needed (NVIDIA-safe), redraws correctly.
    // (The old non-dmabuf path saves ~120 MB but leaves a see-through window blank around a blinking caret.)
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() && std::env::var_os("WEBKIT_DMABUF_RENDERER_FORCE_SHM").is_none() {
        std::env::set_var("WEBKIT_DMABUF_RENDERER_FORCE_SHM", "1");
    }
    // Wayland app_id = GLib's program name: window rules and .desktop files use org.torii.<App>
    extern "C" {
        fn g_set_prgname(name: *const std::ffi::c_char);
    }
    let c = std::ffi::CString::new(id).expect("app id");
    unsafe { g_set_prgname(c.as_ptr()) };
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![call])
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            if let Some(w) = app.get_webview_window("main") {
                w.on_window_event(|e| {
                    if let tauri::WindowEvent::Focused(f) = e {
                        emit("focus", json!(f));
                    }
                });
            }
            // Decorii recolored the desktop: follow it (one stat every 2 s, no watcher thread pool)
            std::thread::spawn(|| {
                let mut last = mtime(&colors_file());
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let m = mtime(&colors_file());
                    if m != last {
                        last = m;
                        emit("accent", accent());
                    }
                }
            });
            Ok(())
        })
        .run(ctx)
        .expect("Torii app window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_and_builtins() {
        assert_eq!(asset(Path::new("/a b/c.png")), "asset://localhost/%2Fa%20b%2Fc.png");
        assert!(builtin("accent", &[]).is_some());
        assert!(builtin("nope", &[]).is_none());
        assert!(sh(&["true"]).0 && !sh(&["false"]).0);
    }
}

/// Run a Hyprland Lua dispatcher on the focused window; false when Hyprland isn't running or refuses.
fn hypr(expr: &str) -> bool {
    std::process::Command::new("hyprctl").args(["dispatch", expr]).output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "ok")
}
