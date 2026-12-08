//! Storii: Torii's app store, eShop-style. Debian's apps (apt) and Flathub's (flatpak) in one search.
//!
//! Reads the AppStream catalog through `appstreamcli` (it already merges Debian + Flathub), installs with
//! `pkexec apt-get` (never Recommends, same as the rest of Torii) or `flatpak`. Debian wins when an app is
//! in both: signed by Debian and updated with the rest of the system. The window is web/ (Tauri, torii-web).
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use torii_web::{json, Value};

const SHELVES: [(&str, &str, &[&str]); 4] = [
    ("Games & launchers", "Steam, Epic, GOG and Minecraft, ready for Proton", &["com.valvesoftware.Steam", "com.heroicgameslauncher.hgl", "net.lutris.Lutris", "org.prismlauncher.PrismLauncher", "net.davidotek.pupgui2", "io.github.ilya_zlobintsev.LACT"]),
    ("Chat & music", "Talk to friends and play your music", &["com.discordapp.Discord", "com.spotify.Client", "org.telegram.desktop", "com.github.IsmaelMartinez.teams_for_linux", "im.riot.Riot", "io.bassi.Amberol"]),
    ("Create", "Stream, edit and draw", &["com.obsproject.Studio", "org.kde.kdenlive", "org.gimp.GIMP", "org.kde.krita", "org.blender.Blender", "org.audacityteam.Audacity"]),
    ("Everyday", "The basics, done well", &["org.videolan.VLC", "org.libreoffice.LibreOffice", "org.mozilla.Thunderbird", "org.gnome.Loupe", "org.gnome.Calculator", "md.obsidian.Obsidian"]),
];

/// The big banners at the top (they rotate). Each gets its own color, like a store front.
const FEATURED: [(&str, &str); 4] = [
    ("com.valvesoftware.Steam", "Game night"),
    ("com.obsproject.Studio", "Start streaming"),
    ("com.discordapp.Discord", "Your friends are here"),
    ("org.blender.Blender", "Make something"),
];

#[derive(Clone, Debug, Default, PartialEq)]
struct App {
    id: String,
    name: String,
    summary: String,
    package: Option<String>, // Debian package
    flatpak: Option<String>, // Flathub app ID
    icon: Option<String>,
    description: String,
    developer: String,
    license: String,
    homepage: String,
    screenshot: Option<String>,
}

impl App {
    fn source(&self) -> &'static str {
        if self.package.is_some() {
            "Debian"
        } else {
            "Flathub"
        }
    }
}

/// `appstreamcli ... --details` output: records split by `---`, `Key: value` lines, indented continuations.
/// Only real apps (desktop-application) are kept; fonts, addons and drivers are not what people browse for.
fn parse_records(text: &str) -> Vec<App> {
    let mut out = Vec::new();
    for rec in text.split("\n---") {
        let (mut app, mut is_app, mut key) = (App::default(), false, String::new());
        for line in rec.lines() {
            if line.starts_with(' ') {
                if key == "Default Screenshot URL" && app.screenshot.is_none() && line.trim().starts_with("https://") {
                    app.screenshot = Some(line.trim().to_string());
                    continue;
                }
                if key == "Description" {
                    // appstreamcli wraps at ~100 columns: rejoin lines, keep paragraphs and bullets
                    let (l, d) = (line.trim(), &mut app.description);
                    if l.is_empty() {
                        if !d.is_empty() && !d.ends_with("\n\n") {
                            d.push_str("\n\n");
                        }
                    } else {
                        if l.starts_with('•') && !d.is_empty() && !d.ends_with('\n') {
                            d.push('\n');
                        } else if !d.is_empty() && !d.ends_with('\n') {
                            d.push(' ');
                        }
                        d.push_str(l);
                    }
                }
                continue;
            }
            let Some((k, v)) = line.split_once(':') else { continue };
            let v = v.trim();
            key = k.to_string();
            match k {
                "Identifier" => {
                    is_app = v.ends_with("[desktop-application]");
                    app.id = v.split(' ').next().unwrap_or("").to_string();
                }
                "Name" => app.name = v.to_string(),
                "Summary" => app.summary = v.to_string(),
                "Package" => app.package = Some(v.to_string()),
                "Bundle" => {
                    // flatpak:app/com.discordapp.Discord/x86_64/stable
                    if let Some(id) = v.strip_prefix("flatpak:app/").and_then(|r| r.split('/').next()) {
                        app.flatpak = Some(id.to_string());
                    }
                }
                "Icon" if app.icon.is_none() && !v.is_empty() => app.icon = Some(v.to_string()),
                "Developer" => app.developer = v.to_string(),
                "License" => app.license = v.to_string(),
                "Homepage" => app.homepage = v.to_string(),
                "Default Screenshot URL" if v.starts_with("https://") => app.screenshot = Some(v.to_string()),
                _ => {}
            }
        }
        if is_app && !app.name.is_empty() && (app.package.is_some() || app.flatpak.is_some()) {
            out.push(app);
        }
    }
    // the same app from both sources: keep one card (Debian's, it's first in the sort below)
    out.sort_by_key(|a| a.package.is_none());
    let mut seen = std::collections::HashSet::new();
    out.retain(|a| seen.insert(a.name.to_lowercase()));
    out
}

fn appstream(args: &[&str]) -> String {
    Command::new("appstreamcli")
        .args(args)
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn search(term: &str) -> Vec<App> {
    let mut v = parse_records(&appstream(&["search", "--details", term]));
    v.truncate(60);
    v
}

fn get(id: &str) -> Option<App> {
    parse_records(&appstream(&["get", "--details", id])).into_iter().next()
}

/// Icons from the Debian or Flathub catalog cache; None = use a stock icon.
fn icon_file(name: &str) -> Option<PathBuf> {
    if !name.ends_with(".png") {
        return None;
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir("/var/lib/swcatalog/icons")
        .map(|d| d.flatten().map(|e| e.path().join("64x64")).collect())
        .unwrap_or_default();
    dirs.push("/var/lib/flatpak/appstream/flathub/x86_64/active/icons/64x64".into());
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.exists())
}

fn catalogs_present() -> (bool, bool) {
    let debian = std::fs::read_dir("/var/lib/swcatalog/yaml").is_ok_and(|mut d| d.next().is_some());
    let flathub = Path::new("/var/lib/flatpak/appstream/flathub/x86_64/active/appstream.xml.gz").exists();
    (debian, flathub)
}

fn installed(app: &App) -> bool {
    if let Some(p) = &app.package {
        Command::new("dpkg-query")
            .args(["-W", "-f=${Status}", p])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("install ok installed"))
    } else if let Some(id) = &app.flatpak {
        Command::new("flatpak").args(["info", id]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    } else {
        false
    }
}

/// The command that installs or removes an app. Debian needs root (pkexec asks for the password);
/// flatpak asks polkit by itself.
fn action_cmd(app: &App, install: bool) -> Vec<String> {
    // names go to apt/flatpak as arguments as root: anything that could read as an option is refused
    let safe = |n: &String| !n.is_empty() && !n.starts_with('-') && n.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    if app.package.as_ref().is_some_and(|p| !safe(p)) || app.flatpak.as_ref().is_some_and(|f| !safe(f)) {
        return vec![];
    }
    let v: Vec<&str> = match (&app.package, &app.flatpak, install) {
        (Some(p), _, true) => vec!["pkexec", "apt-get", "install", "-y", "--no-install-recommends", p],
        (Some(p), _, false) => vec!["pkexec", "apt-get", "remove", "-y", p],
        (None, Some(id), true) => vec!["flatpak", "install", "-y", "--noninteractive", "flathub", id],
        (None, Some(id), false) => vec!["flatpak", "uninstall", "-y", "--noninteractive", id],
        _ => vec![],
    };
    v.into_iter().map(String::from).collect()
}

fn run(argv: &[String]) -> bool {
    !argv.is_empty() && Command::new(&argv[0]).args(&argv[1..]).stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Fetch both catalogs with one password: torii-catalog-refresh runs apt update + Flathub's list as root.
fn refresh() -> bool {
    run(&["pkexec".into(), "/usr/local/bin/torii-catalog-refresh".into()])
}

impl App {
    fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "summary": self.summary, "source": self.source(),
                "package": self.package, "flatpak": self.flatpak, "description": self.description,
                "developer": self.developer, "license": if self.license == "LicenseRef-proprietary" { "Proprietary" } else { &self.license },
                "homepage": self.homepage, "screenshot": self.screenshot,
                "icon": self.icon.as_deref().and_then(icon_file).map(|p| torii_web::asset(&p)) })
    }
}

fn from_json(v: &Value) -> App {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    App { id: s("id"), name: s("name"), package: v["package"].as_str().map(String::from), flatpak: v["flatpak"].as_str().map(String::from), ..Default::default() }
}

/// Installed apps you'd open from the launcher: Debian's .desktop files + Flathub apps.
fn installed_apps() -> Vec<Value> {
    let mut out = Vec::new();
    let flat = Command::new("flatpak").args(["list", "--app", "--columns=application,name,size"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    for l in flat.lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() >= 2 {
            out.push(json!({ "id": c[0], "name": c[1], "flatpak": c[0], "source": "Flathub", "size": c.get(2).copied().unwrap_or(""), "desktop": c[0] }));
        }
    }
    if let Ok(rd) = std::fs::read_dir("/usr/share/applications") {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            let get = |k: &str| text.lines().take_while(|l| !l.starts_with("[Desktop Action")).find_map(|l| l.strip_prefix(&format!("{k}="))).map(str::trim).map(String::from);
            if get("NoDisplay").as_deref() == Some("true") || get("Type").as_deref() != Some("Application") || get("Terminal").as_deref() == Some("true") {
                continue;
            }
            let id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            out.push(json!({ "id": id, "name": get("Name").unwrap_or_else(|| id.clone()), "source": "Debian", "desktop": id,
                             "summary": get("Comment").unwrap_or_default(), "file": p, "icon": get("Icon").as_deref().and_then(theme_icon).map(|i| torii_web::asset(&i)) }));
        }
    }
    out.sort_by_key(|a| a["name"].as_str().unwrap_or_default().to_lowercase());
    out
}

/// A launcher icon by name from the hicolor/Papirus themes (absolute paths are used as they are).
fn theme_icon(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.exists());
    }
    for dir in ["/usr/share/icons/hicolor/scalable/apps", "/usr/share/icons/hicolor/128x128/apps", "/usr/share/icons/hicolor/64x64/apps", "/usr/share/icons/hicolor/48x48/apps", "/usr/share/pixmaps"] {
        for ext in ["svg", "png"] {
            let p = Path::new(dir).join(format!("{name}.{ext}"));
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// The Debian package that owns a .desktop file (for Remove).
fn owner(file: &str) -> Option<String> {
    let (ok, out) = torii_web::sh(&["dpkg-query", "-S", file]);
    ok.then(|| out.split(':').next().unwrap_or_default().trim().to_string()).filter(|p| !p.is_empty() && !p.contains(' '))
}

/// Pending updates: Debian packages (from the last catalog refresh) + Flathub apps.
fn updates() -> Value {
    let (_, apt) = torii_web::sh(&["apt", "list", "--upgradable"]);
    let debian: Vec<Value> = apt.lines().filter(|l| l.contains("[upgradable from")).map(|l| {
        let name = l.split('/').next().unwrap_or_default();
        let ver = l.split_whitespace().nth(1).unwrap_or_default();
        // torii-desktop comes from the Torii repo: new Torii apps and fixes
        let source = if name.starts_with("torii-") { "Torii" } else { "Debian" };
        json!({ "name": if name == "torii-desktop" { "Torii apps and tools" } else { name }, "version": ver, "source": source })
    }).collect();
    let (_, fl) = torii_web::sh(&["flatpak", "remote-ls", "--updates", "--app", "--columns=name,application,version"]);
    let flathub: Vec<Value> = fl.lines().filter(|l| l.contains('\t')).map(|l| {
        let c: Vec<&str> = l.split('\t').collect();
        json!({ "name": c[0], "id": c.get(1), "version": c.get(2), "source": "Flathub" })
    }).collect();
    json!({ "debian": debian, "flathub": flathub })
}

/// Open an installed app through Hyprland (it detaches it from Storii).
fn launch(desktop: &str, flatpak: Option<&str>) -> Result<(), String> {
    if let Some(id) = flatpak {
        torii_web::spawn(&["flatpak", "run", id]);
        return Ok(());
    }
    if desktop.is_empty() || desktop.contains('/') {
        return Err("bad app".into());
    }
    let text = std::fs::read_to_string(format!("/usr/share/applications/{desktop}.desktop")).map_err(|_| "Not installed")?;
    let exec = text.lines().find_map(|l| l.strip_prefix("Exec=")).ok_or("No command in its launcher")?;
    // field codes (%U, %f ...) are for files the launcher passes; Storii passes none
    let cmd: String = exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect::<Vec<_>>().join(" ");
    torii_web::spawn(&["hyprctl", "dispatch", "exec", &cmd]);
    Ok(())
}

fn shelves() -> Value {
    let all: Vec<&str> = SHELVES.iter().flat_map(|s| s.2.iter().copied()).chain(FEATURED.iter().map(|f| f.0)).collect();
    // one appstreamcli call per id is slow-ish; they run in parallel threads
    let found: std::collections::HashMap<String, Value> = std::thread::scope(|s| {
        let hs: Vec<_> = all.iter().map(|id| s.spawn(move || get(id).map(|a| (id.to_string(), a.to_json())))).collect();
        hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    });
    let featured: Vec<Value> = FEATURED.iter().filter_map(|(id, kicker)| found.get(*id).map(|a| { let mut a = a.clone(); a["kicker"] = json!(kicker); a })).collect();
    let shelves: Vec<Value> = SHELVES.iter().map(|(t, sub, ids)| json!({ "title": t, "sub": sub, "apps": ids.iter().filter_map(|i| found.get(*i)).collect::<Vec<_>>() })).collect();
    let (debian, flathub) = catalogs_present();
    json!({ "featured": featured, "shelves": shelves, "catalogs": { "debian": debian, "flathub": flathub } })
}

fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    Ok(match ch {
        "home" => shelves(),
        "search" => json!(search(arg.as_str().unwrap_or_default()).iter().map(App::to_json).collect::<Vec<_>>()),
        "details" => {
            let app = get(arg.as_str().unwrap_or_default()).ok_or("That app isn't in the catalog any more")?;
            let mut v = app.to_json();
            v["installed"] = json!(installed(&app));
            v
        }
        "install" | "remove" => {
            let app = from_json(&arg);
            let cmd = action_cmd(&app, ch == "install");
            if cmd.is_empty() {
                return Err("Storii won't run that".into());
            }
            if !run(&cmd) {
                return Err(if ch == "install" { "Install didn't finish (cancelled, or no connection)".into() } else { "Remove didn't finish".into() });
            }
            json!(installed(&app))
        }
        "installed" => json!(installed_apps()),
        "removeInstalled" => {
            let app = if let Some(id) = arg["flatpak"].as_str() {
                App { flatpak: Some(id.into()), ..Default::default() }
            } else {
                let pkg = owner(arg["file"].as_str().unwrap_or_default()).ok_or("Couldn't tell which package that is")?;
                App { package: Some(pkg), ..Default::default() }
            };
            let cmd = action_cmd(&app, false);
            if cmd.is_empty() || !run(&cmd) {
                return Err("Remove didn't finish".into());
            }
            json!(installed_apps())
        }
        "launch" => {
            launch(arg["desktop"].as_str().unwrap_or_default(), arg["flatpak"].as_str())?;
            Value::Null
        }
        "updates" => updates(),
        "updateAll" => {
            // torii-update: snapshot first, then Debian; Flathub after (polkit asks once for each)
            let deb = run(&["pkexec".into(), "/usr/local/bin/torii-update".into()]);
            let fl = run(&["flatpak".into(), "update".into(), "-y".into(), "--noninteractive".into()]);
            json!({ "debian": deb, "flathub": fl, "left": updates() })
        }
        "refresh" => json!(refresh()),
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    torii_web::app("org.torii.Storii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Identifier: firefox-esr.desktop [desktop-application]
Name: Firefox ESR
Summary: Browse the web
Package: firefox-esr
Icon: firefox-esr_firefox-esr.png
Description: \n  Fast, private\n  browsing.\n  \n  Features:\n   • Tabs\n   • Sync your\n     bookmarks\n  Made by Mozilla.
---
Identifier: org.postmarketos.mobile_config_firefox [addon]
Name: Mobile Config for Firefox
Summary: tweaks
Package: firefox-esr-mobile-config
---
Identifier: com.discordapp.Discord [desktop-application]
Name: Discord
Summary: Talk, play, hang out
Bundle: flatpak:app/com.discordapp.Discord/x86_64/stable
Icon: com.discordapp.Discord.png
---
Identifier: org.videolan.VLC [desktop-application]
Name: VLC
Summary: flatpak copy
Bundle: flatpak:app/org.videolan.VLC/x86_64/stable
---
Identifier: org.videolan.VLC [desktop-application]
Name: VLC
Summary: debian copy
Package: vlc
";

    #[test]
    fn parses_apps_and_skips_addons() {
        let v = parse_records(SAMPLE);
        let names: Vec<&str> = v.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Firefox ESR", "VLC", "Discord"]);
        assert_eq!(v[0].package.as_deref(), Some("firefox-esr"));
        assert_eq!(v[0].description, "Fast, private browsing.\n\nFeatures:\n• Tabs\n• Sync your bookmarks Made by Mozilla.");
        assert_eq!(v[2].flatpak.as_deref(), Some("com.discordapp.Discord"));
        assert_eq!(v[2].icon.as_deref(), Some("com.discordapp.Discord.png"));
    }

    #[test]
    fn debian_wins_over_flathub() {
        let vlc = parse_records(SAMPLE).into_iter().find(|a| a.name == "VLC").unwrap();
        assert_eq!((vlc.source(), vlc.summary.as_str()), ("Debian", "debian copy"));
    }

    #[test]
    fn commands_never_pull_recommends() {
        let deb = App { package: Some("vlc".into()), ..Default::default() };
        assert_eq!(action_cmd(&deb, true).join(" "), "pkexec apt-get install -y --no-install-recommends vlc");
        assert_eq!(action_cmd(&deb, false).join(" "), "pkexec apt-get remove -y vlc");
        let fp = App { flatpak: Some("com.spotify.Client".into()), ..Default::default() };
        assert_eq!(action_cmd(&fp, true).join(" "), "flatpak install -y --noninteractive flathub com.spotify.Client");
        assert!(action_cmd(&App::default(), true).is_empty());
        assert!(action_cmd(&App { package: Some("-o=APT::x".into()), ..Default::default() }, true).is_empty());
        assert!(action_cmd(&App { package: Some("vlc; rm".into()), ..Default::default() }, true).is_empty());
    }
}
