//! Gamii: Torii's game doctor. Checks the gaming setup (graphics driver, 32-bit Vulkan, GameMode, FPS overlay),
//! lists installed Steam games with the Proton each one uses, hands out launch options with a Copy button,
//! and shows the errors from a Proton log when a game won't start. Reads Steam's files only; changes nothing.
use adw::prelude::*;
use gtk::{gdk, glib};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use torii_kit::{background, dot, label, text};

// ---------- Steam's VDF files ----------
#[derive(Debug, Clone, PartialEq)]
enum Vdf { Str(String), Map(BTreeMap<String, Vdf>) }

impl Vdf {
    fn get(&self, k: &str) -> Option<&Vdf> {
        match self { Vdf::Map(m) => m.iter().find(|(key, _)| key.eq_ignore_ascii_case(k)).map(|(_, v)| v), _ => None }
    }
    fn str(&self) -> Option<&str> { if let Vdf::Str(s) = self { Some(s) } else { None } }
    fn path(&self, keys: &[&str]) -> Option<&Vdf> { keys.iter().try_fold(self, |v, k| v.get(k)) }
}

/// Valve's KeyValues text: "key" "value" or "key" { ... }. Lenient: stops quietly on junk.
fn parse_vdf(s: &str) -> Vdf {
    fn tokens(s: &str) -> Vec<String> {
        let (mut out, mut it) = (Vec::new(), s.chars().peekable());
        while let Some(c) = it.next() {
            match c {
                '"' => {
                    let mut t = String::new();
                    while let Some(c) = it.next() {
                        match c { '\\' => { if let Some(n) = it.next() { t.push(n) } } '"' => break, _ => t.push(c) }
                    }
                    out.push(t);
                }
                '{' | '}' => out.push(c.to_string()),
                '/' if it.peek() == Some(&'/') => { while it.next().is_some_and(|c| c != '\n') {} }
                _ => {}
            }
        }
        out
    }
    fn map(t: &[String], i: &mut usize) -> BTreeMap<String, Vdf> {
        let mut m = BTreeMap::new();
        while *i < t.len() && t[*i] != "}" {
            let k = t[*i].clone();
            *i += 1;
            if *i >= t.len() { break }
            if t[*i] == "{" {
                *i += 1;
                m.insert(k, Vdf::Map(map(t, i)));
                *i += 1; // the closing }
            } else {
                m.insert(k, Vdf::Str(t[*i].clone()));
                *i += 1;
            }
        }
        m
    }
    let t = tokens(s);
    Vdf::Map(map(&t, &mut 0))
}

// ---------- games ----------
#[derive(Debug, Clone, PartialEq)]
struct Game { appid: String, name: String, bytes: u64, library: PathBuf }

fn steam_root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/data/Steam"].iter()
        .map(|p| home.join(p)).find(|p| p.join("steamapps").is_dir())
}

/// Steam's own tools that show up as "apps": not games.
fn is_tool(name: &str) -> bool {
    ["Proton", "Steam Linux Runtime", "Steamworks Common", "Steam Audio"].iter().any(|t| name.starts_with(t))
}

fn games(root: &Path) -> Vec<Game> {
    let lf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).map(|s| parse_vdf(&s)).ok();
    let mut libs: Vec<PathBuf> = vec![root.to_path_buf()];
    if let Some(Vdf::Map(m)) = lf.as_ref().and_then(|v| v.get("libraryfolders")) {
        libs.extend(m.values().filter_map(|l| l.get("path")?.str().map(PathBuf::from)));
    }
    libs.sort();
    libs.dedup();
    let mut out = Vec::new();
    for lib in libs {
        for e in std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) { continue }
            let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
            let v = parse_vdf(&text);
            let s = |k: &str| v.path(&["AppState", k]).and_then(Vdf::str).unwrap_or("").to_string();
            let name = s("name");
            if name.is_empty() || is_tool(&name) { continue }
            out.push(Game { appid: s("appid"), name, bytes: s("SizeOnDisk").parse().unwrap_or(0), library: lib.clone() });
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out.dedup_by(|a, b| a.appid == b.appid);
    out
}

/// appid -> the Proton picked for it in Steam (Properties > Compatibility), if any.
fn proton_choices(root: &Path) -> BTreeMap<String, String> {
    let Ok(text) = std::fs::read_to_string(root.join("config/config.vdf")) else { return BTreeMap::new() };
    let v = parse_vdf(&text);
    let Some(Vdf::Map(m)) = v.path(&["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping"]) else { return BTreeMap::new() };
    m.iter().filter_map(|(id, t)| Some((id.clone(), t.get("name")?.str()?.to_string()))).filter(|(_, n)| !n.is_empty()).collect()
}

/// "proton_9" -> "Proton 9", "proton_experimental" -> "Proton Experimental", "GE-Proton9-20" stays.
fn proton_name(tool: &str) -> String {
    match tool.strip_prefix("proton_") {
        Some(v) => format!("Proton {}", v.split('_').map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        }).collect::<Vec<_>>().join(" ")),
        None => tool.to_string(),
    }
}

/// Error lines from a Proton log (PROTON_LOG=1 writes ~/steam-APPID.log), last few, de-duplicated.
fn log_errors(text: &str, max: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let errs: Vec<String> = text.lines()
        .filter(|l| l.contains("err:") || l.contains("Unhandled exception") || l.contains("wine: "))
        .map(|l| l.split_once(':').filter(|(pid, _)| pid.chars().all(|c| c.is_ascii_hexdigit() || c == '.')).map_or(l, |(_, rest)| rest).trim().to_string())
        .filter(|l| seen.insert(l.clone()))
        .collect();
    errs[errs.len().saturating_sub(max)..].to_vec()
}

// ---------- setup checks ----------
struct Check { title: &'static str, state: &'static str, summary: String }

fn pci_vendors() -> Vec<String> {
    std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().filter(|d| {
        std::fs::read_to_string(d.path().join("class")).is_ok_and(|c| c.starts_with("0x03"))
    }).filter_map(|d| std::fs::read_to_string(d.path().join("vendor")).ok()).map(|v| v.trim().to_string()).collect()
}

fn setup_checks() -> Vec<Check> {
    let mut out = Vec::new();
    let gpus = pci_vendors();
    let nvidia = gpus.iter().any(|v| v == "0x10de");
    let icds: Vec<String> = std::fs::read_dir("/usr/share/vulkan/icd.d").into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    out.push(if nvidia && !Path::new("/sys/module/nvidia").exists() {
        Check { title: "Graphics driver", state: "bad", summary: "The NVIDIA driver isn't running. With Secure Boot on, it has to be approved once: restart, pick \"Enroll MOK\" on the blue screen and type the password you set.".into() }
    } else if icds.is_empty() {
        Check { title: "Graphics driver", state: "bad", summary: "No Vulkan driver found, so games can't use the graphics card".into() }
    } else {
        let kind = if nvidia { "NVIDIA" } else if gpus.iter().any(|v| v == "0x1002") { "AMD" } else if gpus.iter().any(|v| v == "0x8086") { "Intel" } else { "Vulkan" };
        Check { title: "Graphics driver", state: "ok", summary: format!("{kind} driver running") }
    });
    let lib32 = ["/usr/lib/i386-linux-gnu/libvulkan.so.1"].iter().any(|p| Path::new(p).exists());
    out.push(Check { title: "32-bit games", state: if lib32 { "ok" } else { "bad" },
        summary: if lib32 { "Ready (older and Windows games need this)".into() } else { "32-bit Vulkan is missing, so many Windows games won't start".into() } });
    let has = |p: &str| Path::new(p).exists();
    out.push(Check { title: "GameMode", state: if has("/usr/bin/gamemoderun") { "ok" } else { "warn" },
        summary: if has("/usr/bin/gamemoderun") { "Installed: add it to a game's launch options below".into() } else { "Not installed".into() } });
    out.push(Check { title: "FPS overlay", state: if has("/usr/bin/mangohud") { "ok" } else { "" },
        summary: if has("/usr/bin/mangohud") { "MangoHud is installed".into() } else { "MangoHud isn't installed. Storii has it.".into() } });
    out
}

// ---------- UI ----------
const RECIPES: [(&str, &str); 4] = [
    ("Run with GameMode", "gamemoderun %command%"),
    ("Show FPS", "mangohud %command%"),
    ("Both", "gamemoderun mangohud %command%"),
    ("Log problems (if it won't start)", "PROTON_LOG=1 %command%"),
];

fn gb(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", b / 1_000_000) }
}

fn copy_row(title: &str, cmd: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).subtitle(glib::markup_escape_text(cmd).as_str()).subtitle_selectable(true).build();
    row.add_css_class("property");
    let b = gtk::Button::builder().label("Copy").css_classes(["secondary"]).valign(gtk::Align::Center).build();
    let cmd = cmd.to_string();
    b.connect_clicked(move |b| {
        if let Some(d) = gdk::Display::default() { d.clipboard().set_text(&cmd) }
        b.set_label("Copied");
    });
    row.add_suffix(&b);
    row
}

fn game_row(g: &Game, proton: Option<&String>) -> adw::ExpanderRow {
    let runs = proton.map_or("Steam's default Proton".to_string(), |p| proton_name(p));
    let row = adw::ExpanderRow::builder().title(glib::markup_escape_text(&g.name).as_str())
        .subtitle(glib::markup_escape_text(&format!("{runs} · {}", gb(g.bytes))).as_str()).build();
    let how = text("In Steam: right-click the game, Properties, then paste into Launch options", "fine");
    how.set_margin_start(16);
    how.set_margin_end(16);
    how.set_margin_top(12);
    row.add_row(&how);
    for (t, c) in RECIPES {
        row.add_row(&copy_row(t, c));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if let Ok(log) = std::fs::read_to_string(home.join(format!("steam-{}.log", g.appid))) {
        let errs = log_errors(&log, 8);
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(12).margin_bottom(12).margin_start(16).margin_end(16).build();
        b.append(&text(&format!("Errors from the last run (~/steam-{}.log)", g.appid), "fine"));
        let body = text(if errs.is_empty() { "No errors logged" } else { "" }, "code");
        if !errs.is_empty() { body.set_label(&errs.join("\n")) }
        body.set_selectable(true);
        b.append(&body);
        b.append(&text("Search the first error online with the game's name: someone has usually solved it", "fine"));
        row.add_row(&b);
    }
    row
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Gamii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { return w.present() }
        torii_kit::style("");
        let setup = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
        let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).visible(false).build();
        let status = text("Looking for games", "fine");
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        content.append(&text("Your setup", "section-title"));
        content.append(&setup);
        let games_title = text("Installed games", "section-title");
        games_title.set_margin_top(24);
        content.append(&games_title);
        content.append(&list);
        content.append(&status);
        let lead = label("Checks that games can run well here, and helps when one won't start", "lead");
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
        view.set_content(Some(&torii_kit::page("Games", &lead, &content, 640)));

        background(setup_checks, move |checks| {
            for c in checks {
                let row = adw::ActionRow::builder().title(c.title).subtitle(glib::markup_escape_text(&c.summary).as_str()).build();
                row.add_prefix(&dot(c.state));
                setup.append(&row);
            }
        });
        background(|| steam_root().map(|r| (games(&r), proton_choices(&r))), move |found| {
            match found {
                None => status.set_label("Steam isn't set up yet. Open Steam once and sign in, then come back."),
                Some((gs, _)) if gs.is_empty() => status.set_label("No games installed yet"),
                Some((gs, protons)) => {
                    status.set_visible(false);
                    list.set_visible(true);
                    for g in &gs {
                        list.append(&game_row(g, protons.get(&g.appid)));
                    }
                }
            }
        });
        adw::ApplicationWindow::builder().application(app).title("Gamii").default_width(780).default_height(720).content(&view).build().present();
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_files() {
        let v = parse_vdf(r#""AppState" { "appid" "570" "name" "Dota \"2\"" // comment
            "SizeOnDisk" "123" "UserConfig" { "language" "english" } }"#);
        assert_eq!(v.path(&["AppState", "appid"]).and_then(Vdf::str), Some("570"));
        assert_eq!(v.path(&["appstate", "NAME"]).and_then(Vdf::str), Some("Dota \"2\""));
        assert_eq!(v.path(&["AppState", "UserConfig", "language"]).and_then(Vdf::str), Some("english"));
        assert_eq!(parse_vdf("\"a\" {"), Vdf::Map([("a".to_string(), Vdf::Map(BTreeMap::new()))].into()));
        assert_eq!(parse_vdf(""), Vdf::Map(BTreeMap::new()));
    }

    #[test]
    fn finds_games_and_proton() {
        let root = std::env::temp_dir().join(format!("gamii-test-{}", std::process::id()));
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        let acf = |id: &str, name: &str| format!("\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"SizeOnDisk\" \"2500000000\" }}");
        std::fs::write(root.join("steamapps/appmanifest_1.acf"), acf("1", "Zed Game")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_2.acf"), acf("2", "Proton 9.0")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_3.acf"), acf("3", "alpha")).unwrap();
        std::fs::write(root.join("config/config.vdf"), r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "1" { "name" "proton_experimental" } "3" { "name" "" } } } } } }"#).unwrap();
        let g = games(&root);
        let p = proton_choices(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["alpha", "Zed Game"]);
        assert_eq!(p.get("1").map(|s| proton_name(s)).as_deref(), Some("Proton Experimental"));
        assert!(!p.contains_key("3"));
        assert_eq!(proton_name("GE-Proton9-20"), "GE-Proton9-20");
        assert_eq!(gb(2_500_000_000), "2.5 GB");
    }

    #[test]
    fn picks_errors_out_of_a_proton_log() {
        let log = "0024:err:module:import_dll Library d3dx9_43.dll not found\n0024:fixme:x\n0030:err:module:import_dll Library d3dx9_43.dll not found\nwine: Unhandled page fault\n";
        assert_eq!(log_errors(log, 8), vec!["err:module:import_dll Library d3dx9_43.dll not found", "wine: Unhandled page fault"]);
        assert_eq!(log_errors(log, 1), vec!["wine: Unhandled page fault"]);
    }
}
