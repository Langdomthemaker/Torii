//! Memorii: Torii's time machine. Lists the system copies snapper makes before every install and update,
//! says in plain words what changed since ("Before installing VLC"), and can start the computer from one.
//! Restoring is done at boot by the torii-restore initramfs script; the current system is kept, and /home
//! is a separate subvolume, so personal files are never touched.
use adw::prelude::*;
use gtk::glib;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use torii_kit::{background, label, run, text};

const SNAPS: &str = "/.snapshots";

#[derive(Clone, Debug, PartialEq)]
struct Snap {
    n: u32,
    kind: String,       // single, pre, post
    date: String,       // "2026-12-07 21:21:42", UTC
    desc: String,       // "apt", "boot", or what someone typed
    pre: Option<u32>,   // a post snapshot's pre
}

fn tag(xml: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(xml[start..end].to_string())
}

fn parse_info(xml: &str) -> Option<Snap> {
    Some(Snap {
        n: tag(xml, "num")?.parse().ok()?,
        kind: tag(xml, "type")?,
        date: tag(xml, "date")?,
        desc: tag(xml, "description").unwrap_or_default(),
        pre: tag(xml, "pre_num").and_then(|s| s.parse().ok()),
    })
}

/// Every snapshot, newest first (number 0 is "now" and has no info.xml).
fn snapshots(root: &Path) -> Vec<Snap> {
    let mut v: Vec<Snap> = std::fs::read_dir(root).into_iter().flatten().flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("info.xml")).ok())
        .filter_map(|x| parse_info(&x))
        .collect();
    v.sort_by(|a, b| b.n.cmp(&a.n));
    v
}

/// Installed packages in a dpkg status file: name -> version.
fn installed(status: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for stanza in status.split("\n\n") {
        let (mut name, mut ver, mut ok) = ("", "", false);
        for l in stanza.lines() {
            if let Some(v) = l.strip_prefix("Package: ") { name = v }
            else if let Some(v) = l.strip_prefix("Version: ") { ver = v }
            else if let Some(v) = l.strip_prefix("Status: ") { ok = v.ends_with(" installed") }
        }
        if ok && !name.is_empty() {
            out.insert(name.to_string(), ver.to_string());
        }
    }
    out
}

#[derive(Debug, Default, PartialEq)]
struct Changes { added: Vec<String>, updated: Vec<String>, removed: Vec<String> }

fn diff(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Changes {
    let mut c = Changes::default();
    for (k, v) in after {
        match before.get(k) {
            None => c.added.push(k.clone()),
            Some(old) if old != v => c.updated.push(k.clone()),
            _ => {}
        }
    }
    c.removed = before.keys().filter(|k| !after.contains_key(*k)).cloned().collect();
    c
}

/// Libraries, data and fonts that come along with what someone actually installed.
fn noisy(n: &str) -> bool {
    n.starts_with("lib") || n.ends_with("-common") || n.ends_with("-data") || n.contains("-dev") || n.starts_with("fonts-")
}

/// Real apps first, helpers after.
fn plainest(names: &[String]) -> Vec<String> {
    let mut v = names.to_vec();
    v.sort_by_key(|n| noisy(n));
    v
}

/// "vlc", "vlc and obs-studio", "vlc and 3 more": helpers only count when nothing else changed.
fn list(names: &[String]) -> String {
    let apps: Vec<&String> = names.iter().filter(|n| !noisy(n)).collect();
    let p: Vec<&String> = if apps.is_empty() { names.iter().collect() } else { apps };
    match p.len() {
        0 => String::new(),
        1 => p[0].clone(),
        2 => format!("{} and {}", p[0], p[1]),
        n => format!("{} and {} more", p[0], n - 1),
    }
}

/// The headline for a copy, from what happened right after it.
fn headline(s: &Snap, c: Option<&Changes>) -> String {
    match (s.desc.as_str(), c) {
        ("boot", _) => "At startup".into(),
        ("apt", Some(c)) if !c.added.is_empty() => format!("Before installing {}", list(&c.added)),
        ("apt", Some(c)) if !c.removed.is_empty() => format!("Before removing {}", list(&c.removed)),
        ("apt", Some(c)) if c.updated.len() == 1 => format!("Before updating {}", c.updated[0]),
        ("apt", Some(c)) if !c.updated.is_empty() => format!("Before updating {} packages", c.updated.len()),
        ("apt", _) => "Before installing or updating apps".into(),
        ("", _) => format!("Copy {}", s.n),
        (d, _) => d.to_string(),
    }
}

fn status_of(snap_dir: &Path) -> Option<BTreeMap<String, String>> {
    std::fs::read_to_string(snap_dir.join("snapshot/var/lib/dpkg/status")).ok().map(|s| installed(&s))
}

/// What changed after pre snapshot `s`: compared with its post snapshot, else with the system now.
fn changes(root: &Path, all: &[Snap], s: &Snap) -> Option<Changes> {
    let before = status_of(&root.join(s.n.to_string()))?;
    let after = match all.iter().find(|p| p.pre == Some(s.n)) {
        Some(p) => status_of(&root.join(p.n.to_string()))?,
        None => installed(&std::fs::read_to_string("/var/lib/dpkg/status").ok()?),
    };
    Some(diff(&before, &after))
}

/// Can the boot menu start this copy? It needs the drivers of a kernel that is still installed.
fn bootable(root: &Path, n: u32) -> bool {
    let kernels: Vec<String> = std::fs::read_dir("/usr/lib/modules").into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    kernels.iter().any(|k| root.join(n.to_string()).join("snapshot/usr/lib/modules").join(k).is_dir())
}

/// "Today, 14:02" / "Yesterday, 09:10" / "Mon 7 Dec, 18:30", in local time.
fn when(utc: &str) -> String {
    let iso = format!("{}Z", utc.replace(' ', "T"));
    let Ok(t) = glib::DateTime::from_iso8601(&iso, None).and_then(|t| t.to_local()) else { return utc.into() };
    let Ok(now) = glib::DateTime::now_local() else { return utc.into() };
    let days = now.ymd();
    let day = if t.ymd() == days { "Today".to_string() }
        else if now.add_days(-1).map(|y| y.ymd()).ok() == Some(t.ymd()) { "Yesterday".to_string() }
        else { t.format("%a %-d %b").map(|s| s.to_string()).unwrap_or_default() };
    format!("{day}, {}", t.format("%H:%M").map(|s| s.to_string()).unwrap_or_default())
}

// ---------- UI ----------
struct Item { snap: Snap, headline: String, details: Vec<String>, bootable: bool }

fn load(root: PathBuf) -> Vec<Item> {
    let all = snapshots(&root);
    all.iter().filter(|s| s.kind != "post").take(20).map(|s| {
        let c = if s.desc == "apt" { changes(&root, &all, s) } else { None };
        let mut details = Vec::new();
        if let Some(c) = &c {
            for (what, names) in [("Installed after it", &c.added), ("Updated after it", &c.updated), ("Removed after it", &c.removed)] {
                if !names.is_empty() {
                    details.push(format!("{what}: {}", plainest(names).join(", ")));
                }
            }
        }
        Item { headline: headline(s, c.as_ref()), details, bootable: bootable(&root, s.n), snap: s.clone() }
    }).collect()
}

fn go_back(win: &adw::ApplicationWindow, item_n: u32, headline: &str, status: &gtk::Label) {
    let d = adw::AlertDialog::new(Some("Go back to this copy?"), Some(&format!(
        "The computer restarts as it was: {headline}.\n\nYour files in Home stay as they are. The system you have now is kept, so this can be undone from the boot menu.")));
    d.add_responses(&[("cancel", "Cancel"), ("go", "Restart and go back")]);
    d.set_response_appearance("go", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("cancel"));
    let status = status.clone();
    d.connect_response(None, move |_, r| {
        if r != "go" { return }
        status.set_label("Getting the copy ready");
        let n = item_n.to_string();
        let status = status.clone();
        background(move || run(&["pkexec", "/usr/sbin/torii-timemachine", &n]).and_then(|_| run(&["systemctl", "reboot"])), move |r| {
            if let Err(e) = r {
                status.set_label(&format!("Didn't go back: {e}"));
            }
        });
    });
    d.present(Some(win));
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Memorii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { return w.present() }
        torii_kit::style("");
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
        let win = adw::ApplicationWindow::builder().application(app).title("Memorii").default_width(760).default_height(680).content(&view).build();

        let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).visible(false).build();
        let status = text("", "fine");
        status.set_halign(gtk::Align::Center);
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
        content.append(&list);
        content.append(&status);
        let lead = label("Torii keeps a copy of the system from before every install and update. Your files are never touched.", "lead");
        view.set_content(Some(&torii_kit::page("Go back in time", &lead, &content, 600)));
        status.set_label("Looking for copies");

        let root = std::env::var_os("MEMORII_SNAPSHOTS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(SNAPS));
        let w = win.clone();
        background(move || load(root), move |items| {
            status.set_label(if items.is_empty() { "No copies yet. Torii makes one the first time you install or update something." } else { "" });
            list.set_visible(!items.is_empty());
            for it in items {
                let row = adw::ExpanderRow::builder().title(glib::markup_escape_text(&it.headline).as_str()).subtitle(when(&it.snap.date)).build();
                let inner = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(12).margin_bottom(12).margin_start(16).margin_end(16).build();
                for d in &it.details {
                    inner.append(&text(d, "fine"));
                }
                if it.bootable {
                    let b = gtk::Button::builder().label("Go back to this").css_classes(["secondary"]).halign(gtk::Align::Start).build();
                    let (w, h, n, st) = (w.clone(), it.headline.clone(), it.snap.n, status.clone());
                    b.connect_clicked(move |_| go_back(&w, n, &h, &st));
                    inner.append(&b);
                } else {
                    inner.append(&text("This copy can't be started any more: its system kernel has been removed.", "fine"));
                }
                row.add_row(&inner);
                list.append(&row);
            }
        });
        win.present();
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "<?xml version=\"1.0\"?>\n<snapshot>\n  <type>pre</type>\n  <num>14</num>\n  <date>2026-12-07 21:21:42</date>\n  <description>apt</description>\n  <cleanup>number</cleanup>\n</snapshot>\n";

    #[test]
    fn reads_snapper_info() {
        let s = parse_info(INFO).unwrap();
        assert_eq!((s.n, s.kind.as_str(), s.desc.as_str(), s.pre), (14, "pre", "apt", None));
        let post = parse_info(&INFO.replace("<type>pre</type>", "<type>post</type><pre_num>14</pre_num>")).unwrap();
        assert_eq!(post.pre, Some(14));
        assert_eq!(parse_info("<snapshot></snapshot>"), None);
    }

    #[test]
    fn finds_what_an_install_changed() {
        let before = installed("Package: a\nStatus: install ok installed\nVersion: 1\n\nPackage: gone\nStatus: install ok installed\nVersion: 1\n\nPackage: half\nStatus: deinstall ok config-files\nVersion: 1\n");
        let after = installed("Package: a\nStatus: install ok installed\nVersion: 2\n\nPackage: libvlc5\nStatus: install ok installed\nVersion: 3\n\nPackage: vlc\nStatus: install ok installed\nVersion: 3\n");
        assert!(!before.contains_key("half"));
        let c = diff(&before, &after);
        assert_eq!(c, Changes { added: vec!["libvlc5".into(), "vlc".into()], updated: vec!["a".into()], removed: vec!["gone".into()] });
        let s = parse_info(INFO).unwrap();
        assert_eq!(headline(&s, Some(&c)), "Before installing vlc");
        assert_eq!(headline(&s, Some(&Changes { updated: vec!["x".into(), "y".into()], ..Default::default() })), "Before updating 2 packages");
        assert_eq!(headline(&s, None), "Before installing or updating apps");
    }

    #[test]
    fn loads_a_snapshot_folder() {
        let root = std::env::temp_dir().join(format!("memorii-test-{}", std::process::id()));
        let st = |pkgs: &str| pkgs.split(' ').map(|p| format!("Package: {p}\nStatus: install ok installed\nVersion: 1\n\n")).collect::<String>();
        for (n, kind, extra, pkgs) in [(2, "pre", "", "a"), (3, "post", "<pre_num>2</pre_num>", "a vlc")] {
            let d = root.join(n.to_string());
            std::fs::create_dir_all(d.join("snapshot/var/lib/dpkg")).unwrap();
            std::fs::write(d.join("info.xml"), INFO.replace("<num>14</num>", &format!("<num>{n}</num>")).replace("<type>pre</type>", &format!("<type>{kind}</type>{extra}"))).unwrap();
            std::fs::write(d.join("snapshot/var/lib/dpkg/status"), st(pkgs)).unwrap();
        }
        let items = load(root.clone());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].headline, "Before installing vlc");
        assert_eq!(list(&["libx".into(), "liby".into()]), "libx and liby");
    }

    #[test]
    fn local_times() {
        assert!(when("2020-01-02 03:04:05").contains("Jan"));
        assert_eq!(when("nonsense"), "nonsense");
    }
}
