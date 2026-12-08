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
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

const TORII_WALLPAPER: &str = "/usr/share/torii/branding/wallpaper.jpg";
const VIDEO_EXT: [&str; 4] = ["mp4", "webm", "mkv", "mov"];
const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
// shortcut: fixed 30 fps cap for videos (saves GPU for games), make it a setting if anyone asks
const FPS: u32 = 30;
/// Decorii's own pieces; the shared Torii look comes from torii-kit.
const CSS: &str = r#"
.wcard { border-radius: 18px; background: alpha(black, 0.30); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.10); }
.wcard:hover { box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.55), 0 10px 28px alpha(black, 0.30); }
.wcard.current { box-shadow: inset 0 0 0 2px @accent_bg_color, 0 0 0 4px alpha(@accent_bg_color, 0.22); }
.namebar { margin: 10px; padding: 8px 8px 8px 14px; border-radius: 13px; background: alpha(#0b0d14, 0.62);
           box-shadow: inset 0 0 0 1px alpha(white, 0.10); }
.namebar .wname { color: white; font-weight: 600; font-size: 14px; }
.namebar .wkind { color: alpha(white, 0.62); font-size: 12px; }
.play { min-width: 34px; min-height: 34px; padding: 0; border-radius: 10px; color: #10131c;
        background-image: linear-gradient(135deg, #7cf5ff, shade(@accent_bg_color, 1.15) 45%, #ff8ad8); }
.now-thumb { border-radius: 8px; }
.now-name { font-weight: 600; font-size: 13px; }
.swatch { min-width: 54px; min-height: 54px; border-radius: 14px; box-shadow: inset 0 0 0 1px alpha(white, 0.12); }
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

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Pictures,
    Live,
}

struct Ui {
    sh: Rc<torii_kit::Shell>,
    flow: gtk::FlowBox,
    sub: gtk::Label,
    title: gtk::Label,
    stack: gtk::Stack,
    counts: [gtk::Label; 3],
    now: gtk::Box,
    filter: Cell<Filter>,
    az: Cell<bool>,
    query: RefCell<String>,
}

fn build(app: &adw::Application) {
    use torii_kit::{chips, page_head, pill_button, scroll_page, search_pill, Shell};
    torii_kit::style(CSS);
    let sh = Shell::new(app, "Decorii", "live wallpapers", "decorii", 1180, 760);

    // library page: heading + grid, or an empty state
    let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(1)
        .max_children_per_line(8).column_spacing(16).row_spacing(16).valign(gtk::Align::Start).halign(gtk::Align::Start).build();
    let empty = adw::StatusPage::builder().icon_name("image-x-generic-symbolic").title("No wallpapers yet")
        .description("Import pictures or videos. They're kept in your Wallpapers folder.").vexpand(true).build();
    let stack = gtk::Stack::new();
    stack.add_named(&flow, Some("grid"));
    stack.add_named(&empty, Some("empty"));
    let (head, sub) = page_head("Your library", "", None);
    let title = head.first_child().and_then(|c| c.first_child()).and_downcast::<gtk::Label>().unwrap();
    let lib = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    lib.append(&head);
    lib.append(&stack);
    let lib = scroll_page(&lib);

    sh.section("Library");
    let c_all = sh.nav("all", "view-grid-symbolic", "All wallpapers", Some(lib.upcast_ref()));
    let c_pic = sh.nav("pictures", "image-x-generic-symbolic", "Pictures", None);
    let c_live = sh.nav("live", "media-playback-start-symbolic", "Live wallpapers", None);
    sh.section("System");
    sh.nav("settings", "emblem-system-symbolic", "Settings", Some(settings_page(&sh).upcast_ref()));

    let now = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
    sh.foot.append(&torii_kit::text("NOW PLAYING", "nav-label"));
    sh.foot.append(&now);
    sh.foot.set_visible(true);

    let ui = Rc::new(Ui { sh: sh.clone(), flow, sub, title, stack, counts: [c_all, c_pic, c_live], now, filter: Cell::new(Filter::All),
        az: Cell::new(false), query: RefCell::new(String::new()) });

    // top bar: search, sort, import
    let q = search_pill("Search your library…");
    let u = ui.clone();
    q.connect_search_changed(move |e| {
        *u.query.borrow_mut() = e.text().to_lowercase();
        refill(&u);
    });
    sh.top.append(&q);
    let u = ui.clone();
    sh.top.append(&chips(&["Recent", "A–Z"], move |i| {
        u.az.set(i == 1);
        refill(&u);
    }));
    sh.top.append(&gtk::Box::builder().hexpand(true).build());
    let import = pill_button("Import", Some("list-add-symbolic"), "glass");
    sh.top.append(&import);

    let u = ui.clone();
    sh.connect_nav(move |id| {
        let f = match id {
            "pictures" => Filter::Pictures,
            "live" => Filter::Live,
            "all" => Filter::All,
            _ => return,
        };
        u.filter.set(f);
        u.sh.stack.set_visible_child_name("all");
        refill(&u);
    });
    sh.select("all");
    refill(&ui);

    // Import: copy chosen files into ~/Wallpapers
    let u = ui.clone();
    import.connect_clicked(move |_| {
        let filt = gtk::FileFilter::new();
        filt.set_name(Some("Pictures and videos"));
        for m in ["image/png", "image/jpeg", "image/webp", "video/mp4", "video/webm", "video/x-matroska", "video/quicktime"] {
            filt.add_mime_type(m);
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filt);
        let dialog = gtk::FileDialog::builder().title("Import wallpapers").filters(&filters).build();
        let u2 = u.clone();
        dialog.open_multiple(Some(&u.sh.win), None::<&gio::Cancellable>, move |res| {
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
            u2.sh.toast(&format!("Added {n} to ~/Wallpapers"));
            refill(&u2);
        });
    });

    // files dropped into ~/Wallpapers by hand show up too
    let _ = std::fs::create_dir_all(wallpapers());
    if let Ok(mon) = gio::File::for_path(wallpapers()).monitor_directory(gio::FileMonitorFlags::NONE, None::<&gio::Cancellable>) {
        let u = ui.clone();
        mon.connect_changed(move |_, _, _, ev| {
            if matches!(ev, gio::FileMonitorEvent::Created | gio::FileMonitorEvent::Deleted | gio::FileMonitorEvent::MovedIn | gio::FileMonitorEvent::MovedOut) {
                refill(&u);
            }
        });
        unsafe { sh.win.set_data("monitor", mon) }; // keep it alive with the window
    }
    sh.win.present();
    gtk::prelude::GtkWindowExt::set_focus(&sh.win, None::<&gtk::Widget>);
}

fn pretty(p: &Path) -> String {
    let s = p.file_stem().unwrap_or_default().to_string_lossy().replace(['_', '-'], " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Rebuild the grid, counts and "Now playing" from ~/Wallpapers and the current filter.
fn refill(ui: &Rc<Ui>) {
    let all = library();
    let n = |k: Option<Kind>| all.iter().filter(|p| k.is_none() || kind(p) == k).count();
    for (l, c) in ui.counts.iter().zip([n(None), n(Some(Kind::Image)), n(Some(Kind::Video))]) {
        l.set_label(&c.to_string());
    }
    let q = ui.query.borrow().clone();
    let mut items: Vec<PathBuf> = all
        .into_iter()
        .filter(|p| match ui.filter.get() {
            Filter::All => true,
            Filter::Pictures => kind(p) == Some(Kind::Image),
            Filter::Live => kind(p) == Some(Kind::Video),
        })
        .filter(|p| q.is_empty() || pretty(p).to_lowercase().contains(&q))
        .collect();
    if ui.az.get() {
        items.sort_by_key(|p| pretty(p).to_lowercase());
    }
    ui.title.set_label(match ui.filter.get() {
        Filter::All => "Your library",
        Filter::Pictures => "Pictures",
        Filter::Live => "Live wallpapers",
    });
    ui.sub.set_label(&format!("{} wallpaper{} · kept in your Wallpapers folder · live ones pause while you game", items.len(), if items.len() == 1 { "" } else { "s" }));
    ui.sub.set_visible(true);
    while let Some(c) = ui.flow.first_child() {
        ui.flow.remove(&c);
    }
    ui.stack.set_visible_child_name(if items.is_empty() { "empty" } else { "grid" });
    let current = Settings::load().current;
    for p in items {
        ui.flow.append(&card(ui, &p, current.as_ref() == Some(&p)));
    }
    now_playing(ui, current.as_deref());
}

fn thumb_into(pic: &gtk::Picture, p: &Path, width: u32) {
    // shortcut: one ffmpeg per thumbnail on GLib's worker pool, fine for a few hundred files; add a queue if libraries get huge
    let (path, pic) = (p.to_path_buf(), pic.clone());
    glib::spawn_future_local(async move {
        if let Ok(Some(t)) = gio::spawn_blocking(move || frame(&path, width)).await {
            pic.set_filename(Some(&t));
        }
    });
}

fn now_playing(ui: &Rc<Ui>, current: Option<&Path>) {
    while let Some(c) = ui.now.first_child() {
        ui.now.remove(&c);
    }
    let row = gtk::Box::builder().spacing(10).build();
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).width_request(64).height_request(40).css_classes(["now-thumb"]).build();
    pic.set_overflow(gtk::Overflow::Hidden);
    let (name, what) = match current.filter(|p| p.exists()) {
        Some(p) => {
            thumb_into(&pic, p, 64);
            (pretty(p), if kind(p) == Some(Kind::Video) { "Live · all screens" } else { "Picture · all screens" })
        }
        None => {
            thumb_into(&pic, Path::new(TORII_WALLPAPER), 64);
            ("Torii".to_string(), "Picture · default")
        }
    };
    row.append(&pic);
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
    let nl = torii_kit::text(&name, "now-name");
    nl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    nl.set_max_width_chars(16);
    col.append(&nl);
    let st = gtk::Box::builder().spacing(6).build();
    st.append(&torii_kit::dot("ok"));
    st.append(&torii_kit::text(what, "count"));
    col.append(&st);
    row.append(&col);
    ui.now.append(&row);
}

fn card(ui: &Rc<Ui>, p: &Path, current: bool) -> gtk::Widget {
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).build();
    thumb_into(&pic, p, 480);
    let overlay = gtk::Overlay::builder().child(&pic).css_classes(["wcard"]).build();
    overlay.set_overflow(gtk::Overflow::Hidden);
    if current {
        overlay.add_css_class("current");
    }
    let video = kind(p) == Some(Kind::Video);
    if current || video {
        let badge = gtk::Box::builder().spacing(6).css_classes(["badge-live"]).halign(gtk::Align::Start).valign(gtk::Align::Start)
            .margin_top(12).margin_start(12).build();
        if current {
            badge.append(&torii_kit::dot("ok"));
        }
        badge.append(&gtk::Label::new(Some(if current { "On screen" } else { "Live" })));
        overlay.add_overlay(&badge);
    }
    let bar = gtk::Box::builder().spacing(10).css_classes(["namebar"]).valign(gtk::Align::End).build();
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
    let name = torii_kit::text(&pretty(p), "wname");
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    col.append(&name);
    col.append(&torii_kit::text(if video { "Live wallpaper · Wallpapers folder" } else { "Picture · Wallpapers folder" }, "wkind"));
    bar.append(&col);
    let play = gtk::Button::builder().icon_name("media-playback-start-symbolic").css_classes(["play"]).tooltip_text("Set as wallpaper").build();
    bar.append(&play);
    overlay.add_overlay(&bar);

    let set = {
        let (ui, path) = (ui.clone(), p.to_path_buf());
        move || {
            let mut s = Settings::load();
            s.current = Some(path.clone());
            apply_async(s, &ui.sh.toasts, "Wallpaper set · colors follow it");
            refill(&ui);
        }
    };
    let set2 = set.clone();
    play.connect_clicked(move |_| set2());
    let click = gtk::GestureClick::new();
    click.connect_released(move |_, _, _, _| set());
    overlay.add_controller(click);
    overlay.set_cursor_from_name(Some("pointer"));
    overlay.set_size_request(276, 176);
    // a thumbnail's natural width is its pixel width (480): clamp it, or the grid fits one card per row
    adw::Clamp::builder().maximum_size(276).tightening_threshold(276).child(&overlay).build().upcast()
}

/// Read the accent/surface colors Decorii wrote from the wallpaper (for the swatches).
fn palette_now() -> Vec<(String, String)> {
    let f = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("torii/colors-dark.css");
    let text = std::fs::read_to_string(f).unwrap_or_default();
    [("accent_bg_color", "Accent"), ("window_bg_color", "Background"), ("card_bg_color", "Cards"), ("accent_fg_color", "On accent"), ("window_fg_color", "Text")]
        .iter()
        .filter_map(|(k, n)| {
            let line = text.lines().find(|l| l.contains(&format!(" {k} ")))?;
            Some((n.to_string(), line.split_whitespace().nth(2)?.trim_end_matches(';').to_string()))
        })
        .collect()
}

fn settings_page(sh: &Rc<torii_kit::Shell>) -> gtk::ScrolledWindow {
    let s0 = Settings::load();
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(22).build();
    col.append(&torii_kit::page_head("Settings", "How wallpapers play, and the colors they give your desktop", None).0);

    let colors = adw::PreferencesGroup::builder().title("Colors from your wallpaper")
        .description("Apps, window borders, the lock screen, the launcher and the terminal follow the wallpaper on screen").build();
    let sw_row = gtk::Box::builder().spacing(14).margin_top(4).build();
    for (name, hex) in palette_now() {
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        let sw = gtk::Box::builder().css_classes(["swatch"]).build();
        let prov = gtk::CssProvider::new();
        prov.load_from_string(&format!("box {{ background: {hex}; }}"));
        #[allow(deprecated)]
        sw.style_context().add_provider(&prov, gtk::STYLE_PROVIDER_PRIORITY_USER);
        b.append(&sw);
        b.append(&torii_kit::label(&name, "count"));
        sw_row.append(&b);
    }
    colors.add(&sw_row);
    col.append(&colors);

    let play = adw::PreferencesGroup::builder().title("Playback").build();
    let row = |title: &str, sub: &str, on: bool| {
        let r = adw::SwitchRow::builder().title(title).subtitle(sub).active(on).build();
        play.add(&r);
        r
    };
    let sound = row("Video sound", "Live wallpapers play their audio quietly", s0.sound);
    let game = row("Pause during games", "Live wallpapers stop while a game is on screen, so the GPU is all yours", s0.game_mode);
    let fill = row("Fill the screen", "Crop the edges instead of black bars", s0.fill);
    col.append(&play);

    let reset_g = adw::PreferencesGroup::new();
    let reset = adw::ActionRow::builder().title("Back to the Torii wallpaper").subtitle("The torii gate at sea, and its calm colors").activatable(true).build();
    reset.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    reset_g.add(&reset);
    col.append(&reset_g);

    let t = sh.toasts.clone();
    sound.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.sound = sw.is_active();
        apply_async(s, &t, "");
    });
    let t = sh.toasts.clone();
    game.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.game_mode = sw.is_active();
        apply_async(s, &t, "");
    });
    let t = sh.toasts.clone();
    fill.connect_active_notify(move |sw| {
        let mut s = Settings::load();
        s.fill = sw.is_active();
        apply_async(s, &t, "");
    });
    let t = sh.toasts.clone();
    reset.connect_activated(move |_| {
        let mut s = Settings::load();
        s.current = None;
        apply_async(s, &t, "Back to the Torii wallpaper");
    });
    torii_kit::scroll_page(&adw::Clamp::builder().maximum_size(820).tightening_threshold(820).child(&col).halign(gtk::Align::Start).build())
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
