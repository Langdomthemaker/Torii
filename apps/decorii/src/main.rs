//! Decorii: Torii's wallpaper app. Pictures (swaybg) and live videos (mpvpaper) from ~/Wallpapers.
//!
//!   decorii            open the picker (it closes fully when you close it; wallpapers keep running)
//!   decorii --restore  put the saved wallpaper back (Hyprland runs this at login); colors it all if never done
//!   decorii --stop     back to the Torii wallpaper
//!   decorii --gamewatch pause live wallpapers while a game is on screen (Decorii starts this itself)
//!
//! GTK4 + libadwaita, limited to what Debian 13 ships (GTK 4.18, libadwaita 1.7).

mod theme;

use adw::prelude::*;
use gtk::{gio, glib};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TORII_WALLPAPER: &str = "/usr/share/torii/branding/wallpaper.jpg";
const VIDEO_EXT: [&str; 4] = ["mp4", "webm", "mkv", "mov"];
const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
// shortcut: fixed 30 fps cap for videos (saves GPU for games), make it a setting if anyone asks
const FPS: u32 = 30;
/// Decorii's own pieces; the shared Torii look comes from torii-kit.
const CSS: &str = r#"
.thumb { border-radius: 12px; }
.badge { font-size: 12px; font-weight: 500; padding: 2px 8px; border-radius: 6px; margin: 8px;
         background: alpha(black, 0.55); color: white; }
.current { outline: 3px solid @accent_bg_color; outline-offset: 2px; border-radius: 12px; }
"#;

// ---------- paths ----------
fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/tmp".into())
}
fn wallpapers() -> PathBuf {
    std::env::var_os("DECORII_WALLPAPERS").map(PathBuf::from).unwrap_or_else(|| home().join("Wallpapers"))
}
fn config_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("decorii/settings")
}
fn cache() -> PathBuf {
    let d = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("decorii");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn suspended_flag() -> PathBuf {
    cache().join("suspended")
}

// ---------- settings: plain key=value lines ----------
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
    fn save(&self) {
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

/// Pictures and videos in ~/Wallpapers (top level), newest first.
fn library() -> Vec<PathBuf> {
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
fn frame(p: &Path, width: u32) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (p, p.metadata().and_then(|m| m.modified()).ok(), width).hash(&mut h);
    let out = cache().join("frames").join(format!("{:016x}.{}", h.finish(), if width > 0 { "jpg" } else { "png" }));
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
fn launch(argv: &[&str]) {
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
fn pids_named(name: &str) -> Vec<i32> {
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

fn kill_all(name: &str) {
    for pid in pids_named(name) {
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
}

fn mpv_options(s: &Settings) -> String {
    let mut o = format!(
        "loop-file=inf hwdec=auto-safe no-osc no-osd-bar osd-level=0 input-default-bindings=no keep-open=yes \
         vd-lavc-threads=2 msg-level=all=warn vf=lavfi=[fps={FPS}]"
    );
    if s.fill {
        o.push_str(" panscan=1.0");
    }
    o.push_str(if s.sound { " volume=40" } else { " no-audio" });
    o
}

fn start_video(s: &Settings, file: &Path) {
    kill_all("mpvpaper");
    let opts = mpv_options(s);
    // -p: mpvpaper pauses by itself while the wallpaper is fully covered
    launch(&["mpvpaper", "-p", "-o", &opts, "ALL", &file.to_string_lossy()]);
}

fn swaybg(file: &str, fill: bool) {
    kill_all("swaybg");
    launch(&["swaybg", "-i", file, "-m", if fill { "fill" } else { "fit" }, "-c", "000000"]);
}

/// Show the saved wallpaper. Videos get a still frame underneath (no black flash, and it stays while paused).
fn apply(s: &Settings) {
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
fn retheme(s: &Settings) {
    let p = s.current.clone().filter(|p| p.exists()).unwrap_or_else(|| TORII_WALLPAPER.into());
    theme::apply_from(&p);
}

// ---------- game mode ----------
fn gamewatch_pidfile() -> PathBuf {
    cache().join("gamewatch.pid")
}

fn gamewatch_running() -> bool {
    std::fs::read_to_string(gamewatch_pidfile())
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .is_some_and(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim_end() == "decorii"))
}

/// Steam/Proton/Wine/gamescope windows, plus common native games.
fn is_game(class: &str) -> bool {
    let c = class.to_ascii_lowercase();
    let native = ["minecraft", "net-minecraft", "osu", "factorio", "terraria", "hl2_linux", "cs2", "dota2", "valheim", "rocketleague", "retroarch", "lutris"];
    c.strip_prefix("steam_app_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        || c == "gamescope"
        || c.ends_with(".exe")
        || native.iter().any(|n| c.starts_with(n))
}

/// Fullscreen windows that are NOT games: the wallpaper keeps running for these.
fn is_not_game(class: &str) -> bool {
    let c = class.to_ascii_lowercase();
    let apps = ["zen", "firefox", "chrom", "brave", "vivaldi", "mpv", "vlc", "celluloid", "kitty", "alacritty", "foot", "wezterm", "code",
        "obsidian", "discord", "vesktop", "spotify", "decorii", "prismlauncher", "termii", "electron", "steamwebhelper", "nautilus", "dolphin", "thunar",
        "imv", "feh", "loupe", "okular", "evince", "libreoffice"];
    c.ends_with("steam") || apps.iter().any(|a| c.contains(a))
}

fn hyprctl(what: &str) -> Option<serde_json::Value> {
    let out = Command::new("hyprctl").args([what, "-j"]).stderr(Stdio::null()).output().ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

fn game_on_screen(monitors: &serde_json::Value, clients: &serde_json::Value) -> bool {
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
fn gamewatch() {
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

// ---------- the picker ----------
fn main() -> glib::ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--restore") => {
            // nothing chosen in Decorii yet: leave the wallpaper from hyprland.lua alone
            let s = Settings::load();
            if s.current.is_some() {
                apply(&s);
            }
            if !theme::has_theme() {
                retheme(&s); // first login: apps + desktop take their colors from the wallpaper
            }
            return glib::ExitCode::SUCCESS;
        }
        Some("--stop") => {
            let mut s = Settings::load();
            s.current = None;
            s.save();
            apply(&s);
            retheme(&s);
            return glib::ExitCode::SUCCESS;
        }
        Some("--gamewatch") => {
            gamewatch();
            return glib::ExitCode::SUCCESS;
        }
        _ => {}
    }
    let app = adw::Application::builder().application_id("org.torii.Decorii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
        } else {
            build(app);
        }
    });
    app.run_with_args::<&str>(&[])
}

/// Apply off the UI thread (ffmpeg makes the still), then toast.
fn apply_async(s: Settings, toasts: &adw::ToastOverlay, msg: &str) {
    s.save();
    let (toasts, msg) = (toasts.clone(), msg.to_string());
    glib::spawn_future_local(async move {
        let _ = gio::spawn_blocking(move || {
            apply(&s);
            retheme(&s);
        })
        .await;
        if !msg.is_empty() {
            toasts.add_toast(adw::Toast::new(&msg));
        }
    });
}

fn build(app: &adw::Application) {
    torii_kit::style(CSS);

    let toasts = adw::ToastOverlay::new();
    let header = adw::HeaderBar::new();
    let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text("Add pictures or videos").build();
    header.pack_start(&add);

    // settings menu: three switches + back-to-default
    let s0 = Settings::load();
    let menu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(8).margin_bottom(8).margin_start(8).margin_end(8).build();
    let switch_row = |label: &str, on: bool| {
        let row = gtk::Box::builder().spacing(24).build();
        row.append(&gtk::Label::builder().label(label).xalign(0.0).hexpand(true).build());
        let sw = gtk::Switch::builder().active(on).valign(gtk::Align::Center).build();
        row.append(&sw);
        menu.append(&row);
        sw
    };
    let sound = switch_row("Video sound", s0.sound);
    let game = switch_row("Pause during games", s0.game_mode);
    let fill = switch_row("Fill the screen (crop edges)", s0.fill);
    let reset = gtk::Button::builder().label("Back to the Torii wallpaper").css_classes(["flat"]).build();
    menu.append(&reset);
    let pop = gtk::Popover::builder().child(&menu).build();
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").popover(&pop).build());

    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(6)
        .column_spacing(14)
        .row_spacing(14)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .valign(gtk::Align::Start)
        .build();
    let empty = adw::StatusPage::builder()
        .icon_name("image-x-generic-symbolic")
        .title("No wallpapers yet")
        .description("Press + to add pictures or videos.\nThey're kept in your Wallpapers folder.")
        .build();
    let stack = gtk::Stack::new();
    stack.add_named(&gtk::ScrolledWindow::builder().child(&flow).vexpand(true).build(), Some("grid"));
    stack.add_named(&empty, Some("empty"));

    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    body.append(&header);
    body.append(&stack);
    toasts.set_child(Some(&body));
    let win = adw::ApplicationWindow::builder().application(app).title("Decorii").default_width(980).default_height(640).content(&toasts).build();

    // (re)fill the grid from ~/Wallpapers
    let refill: std::rc::Rc<dyn Fn()> = {
        let (flow, stack, toasts) = (flow.clone(), stack.clone(), toasts.clone());
        std::rc::Rc::new(move || {
            while let Some(c) = flow.first_child() {
                flow.remove(&c);
            }
            let items = library();
            stack.set_visible_child_name(if items.is_empty() { "empty" } else { "grid" });
            let current = Settings::load().current;
            for p in items {
                flow.append(&card(&p, current.as_ref() == Some(&p), &toasts, &flow));
            }
        })
    };
    refill();

    let t = toasts.clone();
    sound.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.sound = sw.is_active();
        apply_async(s, &t, "");
    });
    let t = toasts.clone();
    game.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.game_mode = sw.is_active();
        apply_async(s, &t, "");
    });
    let t = toasts.clone();
    fill.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.fill = sw.is_active();
        apply_async(s, &t, "");
    });
    let (t, r, p) = (toasts.clone(), refill.clone(), pop.clone());
    reset.connect_clicked(move |_| {
        p.popdown();
        let mut s = Settings::load();
        s.current = None;
        apply_async(s, &t, "Back to the Torii wallpaper");
        r();
    });

    // + : copy chosen files into ~/Wallpapers
    let (w, t, r) = (win.clone(), toasts.clone(), refill.clone());
    add.connect_clicked(move |_| {
        let filt = gtk::FileFilter::new();
        filt.set_name(Some("Pictures and videos"));
        for m in ["image/png", "image/jpeg", "image/webp", "video/mp4", "video/webm", "video/x-matroska", "video/quicktime"] {
            filt.add_mime_type(m);
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filt);
        let dialog = gtk::FileDialog::builder().title("Add wallpapers").filters(&filters).build();
        let (t, r) = (t.clone(), r.clone());
        dialog.open_multiple(Some(&w), None::<&gio::Cancellable>, move |res| {
            let Ok(files) = res else { return };
            let dir = wallpapers();
            let _ = std::fs::create_dir_all(&dir);
            let mut n = 0;
            for f in files.iter::<gio::File>().flatten() {
                if let Some(src) = f.path() {
                    if kind(&src).is_some() && src.parent() != Some(dir.as_path()) {
                        n += std::fs::copy(&src, dir.join(src.file_name().unwrap())).is_ok() as u32;
                    }
                }
            }
            t.add_toast(adw::Toast::new(&format!("Added {n} to ~/Wallpapers")));
            r();
        });
    });

    // files dropped into ~/Wallpapers by hand show up too
    let _ = std::fs::create_dir_all(wallpapers());
    if let Ok(mon) = gio::File::for_path(wallpapers()).monitor_directory(gio::FileMonitorFlags::NONE, None::<&gio::Cancellable>) {
        let r = refill.clone();
        mon.connect_changed(move |_, _, _, ev| {
            if matches!(ev, gio::FileMonitorEvent::Created | gio::FileMonitorEvent::Deleted | gio::FileMonitorEvent::MovedIn | gio::FileMonitorEvent::MovedOut) {
                r();
            }
        });
        unsafe { win.set_data("monitor", mon) }; // keep it alive with the window
    }
    win.present();
}

fn card(p: &Path, current: bool, toasts: &adw::ToastOverlay, flow: &gtk::FlowBox) -> gtk::Widget {
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).width_request(220).height_request(124).css_classes(["thumb"]).build();
    let overlay = gtk::Overlay::builder().child(&pic).build();
    if kind(p) == Some(Kind::Video) {
        overlay.add_overlay(&gtk::Label::builder().label("LIVE").css_classes(["badge"]).halign(gtk::Align::Start).valign(gtk::Align::Start).build());
    }
    let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let btn = gtk::Button::builder().child(&overlay).tooltip_text(&name).css_classes(["flat"]).build();
    if current {
        pic.add_css_class("current");
    }
    // shortcut: one ffmpeg per thumbnail on GLib's worker pool, fine for a few hundred files; add a queue if libraries get huge
    let (path, pic2) = (p.to_path_buf(), pic.clone());
    glib::spawn_future_local(async move {
        if let Ok(Some(t)) = gio::spawn_blocking(move || frame(&path, 360)).await {
            pic2.set_filename(Some(&t));
        }
    });
    let (path, toasts, flow) = (p.to_path_buf(), toasts.clone(), flow.clone());
    btn.connect_clicked(move |b| {
        let mut s = Settings::load();
        s.current = Some(path.clone());
        apply_async(s, &toasts, "Wallpaper set");
        // move the highlight
        let mut c = flow.first_child();
        while let Some(w) = c {
            if let Some(pic) = w.first_child().and_then(|b| b.first_child()).and_then(|o| o.first_child()) {
                pic.remove_css_class("current");
            }
            c = w.next_sibling();
        }
        if let Some(pic) = b.child().and_then(|o| o.first_child()) {
            pic.add_css_class("current");
        }
    });
    btn.upcast()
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
        assert!(o.contains("volume=40") && !o.contains("panscan") && o.contains("fps=30"));
    }
}
