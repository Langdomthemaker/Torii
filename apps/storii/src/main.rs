//! Storii: Torii's app store, eShop-style. Debian's apps (apt) and Flathub's (flatpak) in one search.
//!
//! Reads the AppStream catalog through `appstreamcli` (it already merges Debian + Flathub), installs with
//! `pkexec apt-get` (never Recommends, same as the rest of Torii) or `flatpak`. Debian wins when an app is
//! in both: signed by Debian and updated with the rest of the system. The window is web/ (Tauri, torii-web).
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use torii_web::{json, Value};

const SHELVES: [(&str, &str, &[&str]); 4] = [
    ("Games & launchers", "Steam, Epic, GOG and Minecraft, ready for Proton", &["com.valvesoftware.Steam", "com.heroicgameslauncher.hgl", "net.lutris.Lutris", "org.prismlauncher.PrismLauncher", "com.modrinth.ModrinthApp", "org.vinegarhq.Sober", "net.davidotek.pupgui2", "io.github.ilya_zlobintsev.LACT"]),
    ("Chat & music", "Talk to friends and play your music", &["com.discordapp.Discord", "com.spotify.Client", "org.tryliner.Liner", "org.telegram.desktop", "com.github.IsmaelMartinez.teams_for_linux", "im.riot.Riot", "io.bassi.Amberol"]),
    ("Create", "Stream, edit and draw", &["com.obsproject.Studio", "org.kde.kdenlive", "org.gimp.GIMP", "org.kde.krita", "org.blender.Blender", "org.audacityteam.Audacity"]),
    ("Everyday", "The basics, done well", &["org.videolan.VLC", "org.libreoffice.LibreOffice", "org.mozilla.Thunderbird", "org.gnome.Loupe", "org.gnome.Calculator", "md.obsidian.Obsidian"]),
];

/// Torii's own optional apps, from the Torii repo (not in the AppStream catalogs): id, name, summary, package, about, search words.
const TORII_APPS: [(&str, &str, &str, &str, &str, &str); 1] = [
    ("org.torii.Portii", "Portii", "Play Switch games you dumped from your own console, as PC games", "torii-portii",
     "Portii turns a game you dumped from your own Switch into a PC program once, then it's one click to play. Saves are kept per game. \
      It's a beta built on Sinch, Torii's Switch-to-PC recompiler: some games run, many don't yet, and it gets better with Torii updates. \
      Needs your console's keys (Portii explains how). About 500 MB with the compiler it uses.", "switch nintendo nsp xci nsz homebrew emulator games portii sinch"),
];

/// Apps that are in neither Debian nor Flathub but publish a .deb + SHA256SUMS.txt on GitHub releases:
/// id, name, summary, Debian package name, GitHub repo, about, search words. Storii downloads and checks it, then apt installs it.
const WEB_APPS: [(&str, &str, &str, &str, &str, &str, &str); 1] = [
    ("org.tryliner.Liner", "Liner", "A music player", "liner", "tryliner/desktop",
     "Liner (tryliner.fun) is a desktop music player. It isn't in Debian's or Flathub's catalogs, so Storii downloads the official .deb from its GitHub releases, \
      checks it against the checksums published next to it, and installs it. It doesn't update by itself: install it again here for a newer version.", "music player audio liner songs"),
];

fn web_app(t: &(&str, &str, &str, &str, &str, &str, &str)) -> App {
    App { id: t.0.into(), name: t.1.into(), summary: t.2.into(), package: Some(t.3.into()), web: Some(t.4.into()), description: t.5.into(),
          developer: t.4.split('/').next().unwrap_or_default().into(), license: "".into(), homepage: format!("https://github.com/{}", t.4), ..Default::default() }
}

/// Download a web app's newest amd64 .deb into the cache and check its SHA256 against the release's SHA256SUMS.txt; returns the path.
fn fetch_deb(repo: &str) -> Result<String, String> {
    let rel = torii_web::run(&["curl", "-fsSL", "--max-time", "30", &format!("https://api.github.com/repos/{repo}/releases/latest")])
        .map_err(|_| "Couldn't reach GitHub: check the connection")?;
    let rel: Value = serde_json::from_str(&rel).map_err(|_| "GitHub's answer wasn't readable")?;
    let prefix = format!("https://github.com/{repo}/releases/download/");
    let asset = |ok: &dyn Fn(&str) -> bool| rel["assets"].as_array().into_iter().flatten().find_map(|a| {
        let (n, u) = (a["name"].as_str()?, a["browser_download_url"].as_str()?);
        // the name becomes a file name and the URL must stay inside the project's releases
        (ok(n) && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c)) && u.starts_with(&prefix)).then(|| (n.to_string(), u.to_string()))
    });
    let (name, url) = asset(&|n| n.ends_with("_amd64.deb")).ok_or("That release has no Debian package")?;
    let (_, sums_url) = asset(&|n| n == "SHA256SUMS.txt").ok_or("That release has no checksum list, so Storii won't install it")?;
    let dir = torii_web::cache_dir("storii");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&name);
    let path = path.to_string_lossy().into_owned();
    torii_web::run(&["curl", "-fsSL", "--max-time", "1200", "-o", &path, &url]).map_err(|_| "The download didn't finish")?;
    let sums = torii_web::run(&["curl", "-fsSL", "--max-time", "30", &sums_url]).map_err(|_| "Couldn't get the checksum list")?;
    let want = sums.lines().find_map(|l| { let (h, f) = l.split_once(char::is_whitespace)?; (f.trim().trim_start_matches('*') == name).then(|| h.to_lowercase()) });
    let got = torii_web::run(&["sha256sum", &path]).map(|o| o.split_whitespace().next().unwrap_or_default().to_lowercase()).unwrap_or_default();
    if want.as_deref() != Some(got.as_str()) || got.len() != 64 {
        let _ = std::fs::remove_file(&path);
        return Err("The download didn't match its published checksum, so it wasn't installed".into());
    }
    Ok(path)
}

fn torii_app(t: &(&str, &str, &str, &str, &str, &str)) -> App {
    App { id: t.0.into(), name: t.1.into(), summary: t.2.into(), package: Some(t.3.into()), description: t.4.into(), developer: "Torii".into(),
          license: "MIT".into(), homepage: "https://github.com/Langdomthemaker/Torii".into(), ..Default::default() }
}

/// The big banners at the top (they rotate). Each gets its own color, like a store front.
const FEATURED: [(&str, &str); 5] = [
    ("org.torii.Portii", "New from Torii"),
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
    web: Option<String>, // GitHub repo whose release .deb is the source (WEB_APPS)
}

impl App {
    fn source(&self) -> &'static str {
        if self.package.as_deref().is_some_and(|p| p.starts_with("torii-")) {
            "Torii"
        } else if self.web.is_some() {
            "GitHub"
        } else if self.package.is_some() {
            "Debian"
        } else {
            "Flathub"
        }
    }
}

/// `appstreamcli ... --details` output: records split by `---`, `Key: value` lines, indented continuations.
/// Only real apps (desktop-application) are kept; fonts, addons and drivers are not what people browse for.
#[cfg(test)]
fn parse_records(text: &str) -> Vec<App> {
    parse_with(text, false)
}

fn parse_with(text: &str, prefer_flathub: bool) -> Vec<App> {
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
    // the same app from both sources: keep one card (Debian's unless Settings prefer Flathub)
    out.sort_by_key(|a| a.package.is_none() != prefer_flathub);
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

// ---------- settings (~/.config/storii/settings.json) ----------
#[derive(Clone, Debug, PartialEq)]
struct Prefs {
    flathub: bool,
    prefer_flathub: bool,
    hide_proprietary: bool,
    remove_data: bool,
    flatpak_with_updates: bool,
    updates_first: bool,
}

impl Prefs {
    fn file() -> PathBuf {
        torii_web::config_dir().join("storii/settings.json")
    }
    fn from(v: &Value) -> Self {
        let b = |k: &str, d: bool| v[k].as_bool().unwrap_or(d);
        Prefs { flathub: b("flathub", true), prefer_flathub: b("preferFlathub", false), hide_proprietary: b("hideProprietary", false),
                remove_data: b("removeData", true), flatpak_with_updates: b("flatpakWithUpdates", true), updates_first: b("updatesFirst", false) }
    }
    fn load() -> Self {
        Self::from(&std::fs::read_to_string(Self::file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null))
    }
    fn to_json(&self) -> Value {
        json!({ "flathub": self.flathub, "preferFlathub": self.prefer_flathub, "hideProprietary": self.hide_proprietary,
                "removeData": self.remove_data, "flatpakWithUpdates": self.flatpak_with_updates, "updatesFirst": self.updates_first })
    }
    /// Apps these settings let through (Flathub off, proprietary hidden).
    fn allows(&self, a: &App) -> bool {
        (self.flathub || a.package.is_some()) && !(self.hide_proprietary && a.license.contains("proprietary"))
    }
}

fn search(term: &str) -> Vec<App> {
    let p = Prefs::load();
    let t = term.to_lowercase();
    let mut v: Vec<App> = TORII_APPS.iter().filter(|a| !t.is_empty() && (a.1.to_lowercase().contains(&t) || a.5.split(' ').any(|w| w.starts_with(&t) || t.split_whitespace().any(|x| x == w))))
        .map(torii_app).collect();
    v.extend(WEB_APPS.iter().filter(|a| !t.is_empty() && (a.1.to_lowercase().contains(&t) || a.6.split(' ').any(|w| w.starts_with(&t) || t.split_whitespace().any(|x| x == w)))).map(web_app));
    v.extend(parse_with(&appstream(&["search", "--details", term]), p.prefer_flathub).into_iter().filter(|a| p.allows(a)));
    v.truncate(60);
    v
}

fn get(id: &str) -> Option<App> {
    if let Some(t) = TORII_APPS.iter().find(|t| t.0 == id) {
        return Some(torii_app(t));
    }
    if let Some(w) = WEB_APPS.iter().find(|w| w.0 == id) {
        return Some(web_app(w));
    }
    let p = Prefs::load();
    parse_with(&appstream(&["get", "--details", id]), p.prefer_flathub).into_iter().find(|a| p.allows(a))
}

/// Browse by kind: each category is a few searches merged (appstreamcli has no category listing).
const CATEGORIES: [(&str, &str, &str, &[&str], &str); 8] = [
    ("games", "Games", "Launchers, emulators and games", &["game", "emulator", "launcher"], "Steam, Lutris, Heroic, Modrinth, Sober"),
    ("music", "Music & video", "Players, editors and streaming", &["music", "video player", "audio"], "Spotify, VLC, Liner, Amberol"),
    ("create", "Create", "Draw, paint, model and edit", &["photo", "drawing", "3d", "video editor"], "Blender, Krita, GIMP, Kdenlive, OBS"),
    ("chat", "Chat", "Friends, voice and messages", &["chat", "messenger", "voice"], "Discord, Telegram, Element"),
    ("work", "Work", "Documents, notes and email", &["office", "notes", "email"], "LibreOffice, Obsidian, Thunderbird"),
    ("internet", "Internet", "Browsers, downloads and sharing", &["browser", "download", "torrent"], "Browsers, qBittorrent, Transmission"),
    ("code", "Code", "Editors and developer tools", &["code editor", "ide", "git"], "VS Code, Neovim, Git tools"),
    ("tools", "Tools", "Little helpers for your computer", &["utility", "system monitor", "backup"], "Htop, Bitwarden, Timeshift"),
];

fn category(id: &str) -> Value {
    let Some((_, title, sub, words, _)) = CATEGORIES.iter().find(|c| c.0 == id) else { return json!({ "title": "", "apps": [] }) };
    let mut seen = std::collections::HashSet::new();
    let apps: Vec<Value> = std::thread::scope(|sc| {
        let hs: Vec<_> = words.iter().map(|w| sc.spawn(move || search(w))).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).filter(|a| seen.insert(a.name.to_lowercase())).take(60).map(|a| a.to_json()).collect()
    });
    json!({ "title": title, "sub": sub, "apps": apps })
}

// ---------- removing completely: the package, what only it needed, and its folders in your home ----------
/// Your own settings, never offered for removal even when a name matches.
const KEEP: [&str; 34] = ["torii", "hypr", "quickshell", "rofi", "foot", "fontconfig", "gtk-2.0", "gtk-3.0", "gtk-4.0", "dconf", "systemd", "pulse",
    "pipewire", "wireplumber", "autostart", "applications", "icons", "themes", "fonts", "trash", "keyrings", "flatpak", "mime", "nautilus", "dolphin",
    "kde", "ssh", "gnupg", "local", "config", "cache", "share", "bin", "decorii"];

fn home() -> PathBuf {
    torii_web::home()
}

/// Names an app's folders usually go by: its package, its launcher file, its program and its name.
fn folder_names(pkg: &str, desktop: &str, exec: &str, name: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let last = desktop.rsplit('.').next().unwrap_or(desktop);
    for n in [pkg, desktop, last, exec, name, &name.replace(' ', ""), &name.replace(' ', "-")] {
        let n = n.trim().to_lowercase();
        if n.len() >= 3 && !KEEP.contains(&n.as_str()) && !n.contains('/') && !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

/// Folders in your home that belong to an app (exact name match, case ignored), with their size.
fn app_folders(names: &[String]) -> Vec<Value> {
    let h = home();
    let mut out = Vec::new();
    let roots = [h.join(".config"), h.join(".local/share"), h.join(".local/state"), h.join(".cache"), h.clone()];
    for root in &roots {
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let fname = e.file_name().to_string_lossy().into_owned();
            let bare = if *root == h { match fname.strip_prefix('.') { Some(b) => b.to_string(), None => continue } } else { fname.clone() };
            if !names.contains(&bare.to_lowercase()) {
                continue;
            }
            let p = e.path();
            out.push(json!({ "path": p, "show": p.to_string_lossy().replacen(&*h.to_string_lossy(), "~", 1), "size": du(&p) }));
        }
    }
    out
}

fn du(p: &Path) -> u64 {
    // a huge folder (a game library) must not hang the dialog: give up after 4 s and say "big"
    let o = Command::new("timeout").args(["4", "du", "-sb"]).arg(p).stderr(Stdio::null()).output();
    o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next()?.parse().ok()).unwrap_or(u64::MAX)
}

/// Packages that a purge would take with it (apt's simulation, no root needed).
fn purge_list(pkg: &str) -> Vec<String> {
    let (_, out) = torii_web::sh(&["apt-get", "-s", "purge", "--autoremove", pkg]);
    out.lines().filter_map(|l| l.strip_prefix("Purg ")).filter_map(|l| l.split_whitespace().next()).map(String::from).collect()
}

/// Torii itself must survive any removal.
fn protected(pkg: &str) -> bool {
    ["torii-desktop", "foot", "rofi", "dolphin", "xdg-utils", "grim", "slurp", "hyprland", "systemd", "apt", "dpkg", "linux-image-amd64", "pipewire", "network-manager", "sudo", "polkitd", "flatpak", "snapper", "shim-signed", "systemd-boot", "hyprlock", "hypridle", "lxpolkit", "bubblewrap"].contains(&pkg)
        || pkg.starts_with("linux-image-")
}

/// A plain apt remove that would take part of Torii with it (the package itself or anything that needs it).
fn remove_blocked(app: &App) -> Option<String> {
    let p = app.package.as_ref()?;
    purge_list(p).into_iter().chain([p.clone()]).find(|x| protected(x)).map(|x| format!("Removing it would also take {x}, which Torii needs"))
}

fn safe_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('-') && n.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

fn desktop_exec(file: &str) -> String {
    let t = std::fs::read_to_string(file).unwrap_or_default();
    t.lines().find_map(|l| l.strip_prefix("Exec=")).and_then(|e| e.split_whitespace().find(|w| !w.contains('='))).map(|e| e.rsplit('/').next().unwrap_or(e).to_string()).unwrap_or_default()
}

/// What "Remove completely" would do, shown before anything happens.
fn remove_plan(entry: &Value) -> Result<Value, String> {
    if let Some(id) = entry["flatpak"].as_str().filter(|i| safe_name(i)) {
        let data = home().join(".var/app").join(id);
        let folders = if data.exists() { vec![json!({ "path": data, "show": format!("~/.var/app/{id}"), "size": du(&data) })] } else { vec![] };
        return Ok(json!({ "kind": "flatpak", "packages": [id], "folders": folders, "blocked": Value::Null }));
    }
    let file = entry["file"].as_str().unwrap_or_default();
    let pkg = owner(file).ok_or("Couldn't tell which package that is")?;
    let packages = purge_list(&pkg);
    let blocked = packages.iter().find(|p| protected(p)).map(|p| format!("Removing it would also take {p}, which Torii needs"));
    let names = folder_names(&pkg, entry["desktop"].as_str().unwrap_or_default(), &desktop_exec(file), entry["name"].as_str().unwrap_or_default());
    Ok(json!({ "kind": "debian", "package": pkg, "packages": packages, "folders": app_folders(&names), "blocked": blocked }))
}

/// Remove an app and the folders the page ticked (only ones the plan itself listed: paths from the page aren't trusted).
fn remove_completely(entry: &Value, ticked: &[String]) -> Result<Value, String> {
    let plan = remove_plan(entry)?;
    if let Some(b) = plan["blocked"].as_str() {
        return Err(b.to_string());
    }
    let ok = if plan["kind"] == "flatpak" {
        let id = entry["flatpak"].as_str().unwrap_or_default();
        let del = ticked.iter().any(|t| t.ends_with(&format!("/.var/app/{id}")));
        let mut cmd = vec!["flatpak", "uninstall", "-y", "--noninteractive"];
        if del {
            cmd.push("--delete-data");
        }
        cmd.push(id);
        let ok = torii_web::sh(&cmd).0;
        // runtimes nothing uses any more go too (no orphans)
        let _ = torii_web::sh(&["flatpak", "uninstall", "-y", "--noninteractive", "--unused"]);
        ok
    } else {
        let pkg = plan["package"].as_str().unwrap_or_default();
        safe_name(pkg) && torii_web::sh(&["pkexec", "apt-get", "purge", "-y", "--autoremove", pkg]).0
    };
    if !ok {
        return Err("Remove didn't finish (cancelled?)".into());
    }
    let mut gone = 0;
    use std::os::unix::fs::MetadataExt;
    let me = home().metadata().map(|m| m.uid()).unwrap_or(u32::MAX);
    for f in plan["folders"].as_array().into_iter().flatten() {
        let p = PathBuf::from(f["path"].as_str().unwrap_or_default());
        if !ticked.iter().any(|t| Path::new(t) == p) || !p.starts_with(home()) || !p.exists() {
            continue;
        }
        let Ok(md) = p.symlink_metadata() else { continue };
        if md.uid() != me {
            continue;
        }
        // a link is removed, never followed
        let r = if md.file_type().is_symlink() || md.is_file() { std::fs::remove_file(&p) } else { std::fs::remove_dir_all(&p) };
        gone += r.is_ok() as u32;
    }
    Ok(json!({ "folders": gone, "list": installed_apps() }))
}

// ---------- Clean up: what's left behind ----------
fn leftovers() -> Value {
    let (_, sim) = torii_web::sh(&["apt-get", "-s", "autoremove"]);
    let autoremove: Vec<String> = sim.lines().filter_map(|l| l.strip_prefix("Remv ")).filter_map(|l| l.split_whitespace().next()).map(String::from).collect();
    let (_, st) = torii_web::sh(&["dpkg-query", "-W", "-f=${db:Status-Abbrev} ${Package}\n"]);
    let configs: Vec<String> = st.lines().filter_map(|l| l.strip_prefix("rc ")).map(|p| p.trim().to_string()).filter(|p| safe_name(p)).collect();
    let apps: std::collections::HashSet<String> = Command::new("flatpak").args(["list", "--app", "--columns=application"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect()).unwrap_or_default();
    let orphans: Vec<Value> = std::fs::read_dir(home().join(".var/app")).into_iter().flatten().flatten()
        .filter(|e| !apps.contains(&*e.file_name().to_string_lossy()))
        .map(|e| json!({ "id": e.file_name().to_string_lossy(), "size": du(&e.path()) })).collect();
    let cache: u64 = std::fs::read_dir("/var/cache/apt/archives").into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "deb")).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
    json!({ "autoremove": autoremove, "configs": configs, "orphans": orphans, "aptCache": cache })
}

fn cleanup(what: &str) -> Result<Value, String> {
    let ok = match what {
        "autoremove" => torii_web::sh(&["pkexec", "apt-get", "-y", "autoremove", "--purge"]).0,
        "configs" => {
            let l = leftovers();
            let names: Vec<&str> = l["configs"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|p| !protected(p)).collect();
            names.is_empty() || {
                let mut cmd = vec!["pkexec", "apt-get", "-y", "purge"];
                cmd.extend(names);
                torii_web::sh(&cmd).0
            }
        }
        "flatpak" => torii_web::sh(&["flatpak", "uninstall", "-y", "--noninteractive", "--unused"]).0,
        "orphans" => {
            for o in leftovers()["orphans"].as_array().into_iter().flatten() {
                let id = o["id"].as_str().unwrap_or_default();
                if safe_name(id) {
                    let _ = std::fs::remove_dir_all(home().join(".var/app").join(id));
                }
            }
            true
        }
        "cache" => torii_web::sh(&["pkexec", "apt-get", "clean"]).0,
        _ => return Err("Storii can't clean that".into()),
    };
    if !ok {
        return Err("That didn't finish (cancelled?)".into());
    }
    Ok(leftovers())
}

/// When the catalog was last fetched (unix seconds), for Settings.
fn catalog_age() -> Value {
    let t = ["/var/lib/swcatalog/yaml", "/var/lib/flatpak/appstream/flathub/x86_64/active"].iter()
        .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).max();
    json!(t.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()))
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
    // a Flathub you switched off in Settings isn't "missing"
    let flathub = Path::new("/var/lib/flatpak/appstream/flathub/x86_64/active/appstream.xml.gz").exists() || !Prefs::load().flathub;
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
        // Torii's own apps: refresh just the Torii source first, so a brand-new app is always found
        (Some(p), _, true) if p.starts_with("torii-") => vec!["pkexec", "sh", "-c",
            "apt-get update -o Dir::Etc::sourcelist=sources.list.d/torii.sources -o Dir::Etc::sourceparts=- -o APT::Get::List-Cleanup=0 && apt-get install -y --no-install-recommends \"$1\"",
            "sh", p],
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
                "icon": if self.source() == "Torii" || self.web.is_some() { Some(format!("torii/{}.svg", self.name.to_lowercase())) } else { self.icon.as_deref().and_then(icon_file).map(|p| torii_web::asset(&p)) } })
    }
}

fn from_json(v: &Value) -> App {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    if let Some(w) = WEB_APPS.iter().find(|w| w.0 == s("id")) { return web_app(w) }   // repo and package come from the table, never the page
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
    // /usr/local/share/applications first: Torii's copies there rename Foot to Terminal and hide its client/server helpers
    let mut seen = std::collections::HashSet::new();
    for dir in ["/usr/local/share/applications", "/usr/share/applications"] {
      let Ok(rd) = std::fs::read_dir(dir) else { continue };
      {
        for e in rd.flatten() {
            let p = e.path();
            if !seen.insert(p.file_name().map(|n| n.to_owned()).unwrap_or_default()) { continue }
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
    // a real .desktop path only: dpkg-query -S also takes patterns (*, ?, [)
    if !file.starts_with('/') || !file.ends_with(".desktop") || file.contains(['*', '?', '[']) { return None }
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
        "catalogs" => { let (debian, flathub) = catalogs_present(); json!({ "debian": debian, "flathub": flathub }) }
        "search" => json!(search(arg.as_str().unwrap_or_default()).iter().map(App::to_json).collect::<Vec<_>>()),
        "details" => {
            let app = get(arg.as_str().unwrap_or_default()).ok_or("That app isn't in the catalog any more")?;
            let mut v = app.to_json();
            v["installed"] = json!(installed(&app));
            v
        }
        "install" | "remove" => {
            let app = from_json(&arg);
            if ch == "remove" { if let Some(why) = remove_blocked(&app) { return Err(why) } }
            let cmd = match (&app.web, ch == "install") {
                (Some(repo), true) => vec!["pkexec".into(), "apt-get".into(), "install".into(), "-y".into(), "--no-install-recommends".into(), fetch_deb(repo)?],
                _ => action_cmd(&app, ch == "install"),
            };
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
            if let Some(why) = remove_blocked(&app) { return Err(why) }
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
        "categories" => json!(CATEGORIES.iter().map(|(id, t, sub, _, eg)| json!({ "id": id, "title": t, "sub": sub, "examples": eg.split(", ").collect::<Vec<_>>() })).collect::<Vec<_>>()),
        "category" => category(arg.as_str().unwrap_or_default()),
        "removePlan" => remove_plan(&arg)?,
        "removeCompletely" => {
            let ticked: Vec<String> = a.get(1).and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            remove_completely(&arg, &ticked)?
        }
        "leftovers" => leftovers(),
        "cleanup" => cleanup(arg.as_str().unwrap_or_default())?,
        "prefs" => json!({ "prefs": Prefs::load().to_json(), "catalog": catalog_age() }),
        "setPrefs" => {
            let mut v = Prefs::load().to_json();
            for (k, val) in arg.as_object().into_iter().flatten() {
                if v.get(k).is_some() && val.is_boolean() {
                    v[k] = val.clone();
                }
            }
            let f = Prefs::file();
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            std::fs::write(&f, v.to_string()).map_err(|e| e.to_string())?;
            json!({ "prefs": Prefs::from(&v).to_json(), "catalog": catalog_age() })
        }
        "updateAll" => {
            // torii-update: snapshot first, then Debian; Flathub after (polkit asks once for each)
            let deb = run(&["pkexec".into(), "/usr/local/bin/torii-update".into()]);
            let fl = !Prefs::load().flatpak_with_updates || run(&["flatpak".into(), "update".into(), "-y".into(), "--noninteractive".into()]);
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
    fn prefer_flathub_flips_the_pick() {
        let vlc = parse_with(SAMPLE, true).into_iter().find(|a| a.name == "VLC").unwrap();
        assert_eq!(vlc.source(), "Flathub");
    }

    #[test]
    fn prefs_defaults_and_filters() {
        let p = Prefs::from(&Value::Null);
        assert!(p.flathub && !p.prefer_flathub && p.remove_data && p.flatpak_with_updates);
        let off = Prefs::from(&json!({ "flathub": false, "hideProprietary": true }));
        assert!(!off.allows(&App { flatpak: Some("x".into()), ..Default::default() }));
        assert!(off.allows(&App { package: Some("vlc".into()), ..Default::default() }));
        assert!(!off.allows(&App { package: Some("x".into()), license: "LicenseRef-proprietary".into(), ..Default::default() }));
    }

    #[test]
    fn folder_names_skip_shared_settings() {
        let n = folder_names("gimp", "org.gimp.GIMP", "gimp-2.10", "GNU Image Manipulation Program");
        assert!(n.contains(&"gimp".to_string()) && n.contains(&"org.gimp.gimp".to_string()) && n.contains(&"gimp-2.10".to_string()));
        assert!(folder_names("hypr", "foot", "rofi", "Torii").is_empty(), "never your desktop's own settings");
        assert!(folder_names("ab", "", "", "").is_empty(), "too short to be sure");
    }

    #[test]
    fn torii_is_protected() {
        assert!(protected("torii-desktop") && protected("linux-image-6.12.48-amd64") && protected("hyprland"));
        assert!(!protected("gimp"));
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

    #[test]
    fn torii_apps_are_found_and_installed_safely() {
        let a = get("org.torii.Portii").unwrap();
        assert_eq!((a.source(), a.package.as_deref()), ("Torii", Some("torii-portii")));
        let cmd = action_cmd(&a, true);
        assert_eq!(cmd.last().map(String::as_str), Some("torii-portii"), "the name is an argument, never part of the script");
        assert!(cmd[3].contains("\"$1\"") && !cmd[3].contains("torii-portii"));
    }
}
