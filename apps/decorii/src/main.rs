//! Decorii: Torii's wallpaper app. Prism's UI (web/) in a Tauri window; the Linux engine is engine.rs.
//!   decorii              the window (one at a time: a second launch focuses the first)
//!   decorii --restore    login: show the saved wallpaper, theme the desktop on first login
//!   decorii --stop       back to Torii's own wallpaper
//!   decorii --gamewatch  pause live wallpapers while a game is on screen (started by --restore)
mod app;
mod engine;
mod sources;
mod theme;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--restore") => {
            // nothing chosen in Decorii yet: leave the wallpaper from hyprland.lua alone
            let s = engine::Settings::load();
            if s.current.is_some() {
                engine::apply(&s);
            }
            if !theme::has_theme() {
                engine::retheme(&s); // first login: apps + desktop take their colors from the wallpaper
            }
        }
        Some("--stop") => {
            let mut s = engine::Settings::load();
            s.current = None;
            s.save();
            engine::apply(&s);
            engine::retheme(&s);
        }
        Some("--gamewatch") => engine::gamewatch(),
        _ => {
            if already_open() {
                let _ = std::process::Command::new("hyprctl").args(["dispatch", "focuswindow", "class:org.torii.Decorii"]).output();
                return;
            }
            app::run();
        }
    }
}

/// One window: a pidfile in the runtime dir (no D-Bus single-instance crate needed).
fn already_open() -> bool {
    let f = engine::cache().join("window.pid");
    let alive = std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<i32>().ok())
        .is_some_and(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "decorii"));
    if !alive {
        let _ = std::fs::create_dir_all(engine::cache());
        let _ = std::fs::write(&f, std::process::id().to_string());
    }
    alive
}
