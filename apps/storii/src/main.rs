//! Storii: Torii's app store. Debian's apps (apt) and Flathub's (flatpak) in one search.
//!
//! Reads the AppStream catalog through `appstreamcli` (it already merges Debian + Flathub), installs with
//! `pkexec apt-get` (never Recommends, same as the rest of Torii) or `flatpak`. Debian wins when an app is
//! in both: signed by Debian and updated with the rest of the system.
//! GTK4 + libadwaita, limited to what Debian 13 ships (GTK 4.18, libadwaita 1.7).

use adw::prelude::*;
use gtk::{gio, glib};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CSS: &str = r#"
@define-color accent_bg_color #5e81ac;
@define-color accent_color #4c6f99;
@define-color accent_fg_color #ffffff;
.appcard { padding: 12px 14px; }
.source { font-size: 0.75em; font-weight: bold; padding: 1px 8px; border-radius: 99px;
          background: alpha(@accent_bg_color, 0.15); color: @accent_color; }
.shelf { font-size: 1.15em; font-weight: bold; margin-top: 10px; }
"#;

/// Home page shelves: AppStream IDs. Missing ones (catalog not fetched yet, app gone) are skipped.
const SHELVES: [(&str, &[&str]); 4] = [
    ("Games & launchers", &["com.heroicgameslauncher.hgl", "net.lutris.Lutris", "org.prismlauncher.PrismLauncher", "net.davidotek.pupgui2"]),
    ("Chat & music", &["com.discordapp.Discord", "com.spotify.Client", "org.telegram.desktop", "com.github.IsmaelMartinez.teams_for_linux"]),
    ("Create", &["com.obsproject.Studio", "org.kde.kdenlive", "org.gimp.GIMP", "org.kde.krita"]),
    ("Everyday", &["org.videolan.VLC", "org.libreoffice.LibreOffice", "org.mozilla.Thunderbird", "org.gnome.Loupe"]),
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

/// Fetch both catalogs: apt update (needs the password) and Flathub's list (no password).
fn refresh() -> bool {
    let apt = run(&["pkexec".into(), "apt-get".into(), "update".into()]);
    let flat = run(&["flatpak".into(), "update".into(), "--appstream".into()]);
    let _ = Command::new("appstreamcli").arg("refresh-cache").stdout(Stdio::null()).stderr(Stdio::null()).status();
    apt || flat
}

// ---------- UI ----------
struct Ui {
    win: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    list: gtk::Box,
    nav: adw::NavigationView,
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Storii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
        } else {
            build(app);
        }
    });
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application) {
    let prov = gtk::CssProvider::new();
    prov.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("display"), &prov, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let search_entry = gtk::SearchEntry::builder().placeholder_text("Search apps and games").hexpand(true).build();
    let header = adw::HeaderBar::builder().title_widget(&search_entry).build();
    let refresh_btn = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("Get the newest app lists").build();
    header.pack_end(&refresh_btn);

    let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(12).margin_bottom(16).margin_start(16).margin_end(16).build();
    let clamp = adw::Clamp::builder().maximum_size(900).child(&list).build();
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    body.append(&header);
    body.append(&gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).build());
    let home = adw::NavigationPage::builder().title("Storii").child(&body).build();
    let nav = adw::NavigationView::new();
    nav.add(&home);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&nav));
    let win = adw::ApplicationWindow::builder().application(app).title("Storii").default_width(900).default_height(680).content(&toasts).build();
    let ui = std::rc::Rc::new(Ui { win, toasts, list, nav });

    let u = ui.clone();
    search_entry.connect_search_changed(move |e| {
        let term = e.text().trim().to_string();
        if term.is_empty() {
            show_home(&u);
        } else if term.len() >= 2 {
            show_search(&u, term);
        }
    });
    let u = ui.clone();
    refresh_btn.connect_clicked(move |b| do_refresh(&u, b));

    show_home(&ui);
    ui.win.present();
}

fn clear(list: &gtk::Box) {
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
}

fn do_refresh(ui: &std::rc::Rc<Ui>, b: &gtk::Button) {
    b.set_sensitive(false);
    ui.toasts.add_toast(adw::Toast::new("Getting the newest app lists…"));
    let (u, b) = (ui.clone(), b.clone());
    glib::spawn_future_local(async move {
        let ok = gio::spawn_blocking(refresh).await.unwrap_or(false);
        b.set_sensitive(true);
        u.toasts.add_toast(adw::Toast::new(if ok { "App lists are up to date" } else { "Couldn't get the app lists (offline?)" }));
        show_home(&u);
    });
}

fn show_home(ui: &std::rc::Rc<Ui>) {
    clear(&ui.list);
    let (debian, flathub) = catalogs_present();
    if !debian && !flathub {
        let page = adw::StatusPage::builder()
            .icon_name("system-software-install-symbolic")
            .title("Let's get the app lists")
            .description("Storii needs to download the list of apps once (Debian's and Flathub's). It asks for your password for the Debian part.")
            .build();
        let b = gtk::Button::builder().label("Get app lists").css_classes(["suggested-action", "pill"]).halign(gtk::Align::Center).build();
        let u = ui.clone();
        b.connect_clicked(move |b| do_refresh(&u, b));
        page.set_child(Some(&b));
        ui.list.append(&page);
        return;
    }
    let u = ui.clone();
    glib::spawn_future_local(async move {
        let shelves = gio::spawn_blocking(|| {
            SHELVES.iter().map(|(t, ids)| (t.to_string(), ids.iter().filter_map(|id| get(id)).collect::<Vec<_>>())).collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        for (title, apps) in shelves.into_iter().filter(|(_, a)| !a.is_empty()) {
            u.list.append(&gtk::Label::builder().label(&title).xalign(0.0).css_classes(["shelf"]).build());
            let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(1).max_children_per_line(2).column_spacing(8).row_spacing(8).build();
            for a in apps {
                flow.append(&app_card(&u, a));
            }
            u.list.append(&flow);
        }
    });
}

fn show_search(ui: &std::rc::Rc<Ui>, term: String) {
    let u = ui.clone();
    glib::spawn_future_local(async move {
        let t = term.clone();
        let apps = gio::spawn_blocking(move || search(&t)).await.unwrap_or_default();
        clear(&u.list);
        if apps.is_empty() {
            u.list.append(&adw::StatusPage::builder().icon_name("system-search-symbolic").title("Nothing found").description(format!("No app matches “{term}”.")).build());
        }
        for a in apps {
            u.list.append(&app_card(&u, a));
        }
    });
}

fn app_icon(app: &App, size: i32) -> gtk::Image {
    let img = match app.icon.as_deref().and_then(icon_file) {
        Some(f) => gtk::Image::from_file(f),
        None => gtk::Image::from_icon_name(app.icon.as_deref().filter(|i| !i.ends_with(".png")).unwrap_or("application-x-executable")),
    };
    img.set_pixel_size(size);
    img
}

fn app_card(ui: &std::rc::Rc<Ui>, app: App) -> gtk::Widget {
    let row = gtk::Box::builder().spacing(12).css_classes(["card", "appcard"]).build();
    row.append(&app_icon(&app, 48));
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).valign(gtk::Align::Center).build();
    let top = gtk::Box::builder().spacing(8).build();
    top.append(&gtk::Label::builder().label(&app.name).xalign(0.0).css_classes(["heading"]).ellipsize(gtk::pango::EllipsizeMode::End).build());
    top.append(&gtk::Label::builder().label(app.source()).css_classes(["source"]).valign(gtk::Align::Center).build());
    text.append(&top);
    text.append(&gtk::Label::builder().label(&app.summary).xalign(0.0).css_classes(["dim-label"]).ellipsize(gtk::pango::EllipsizeMode::End).build());
    row.append(&text);
    let btn = gtk::Button::builder().child(&row).css_classes(["flat"]).build();
    let u = ui.clone();
    btn.connect_clicked(move |_| show_details(&u, &app));
    btn.upcast()
}

fn show_details(ui: &std::rc::Rc<Ui>, app: &App) {
    // search results have no long description: fetch the full record
    let full = get(&app.id).filter(|a| a.package == app.package && a.flatpak == app.flatpak).unwrap_or_else(|| app.clone());
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).margin_top(24).margin_bottom(24).margin_start(24).margin_end(24).build();
    let top = gtk::Box::builder().spacing(16).build();
    top.append(&app_icon(&full, 96));
    let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).valign(gtk::Align::Center).build();
    names.append(&gtk::Label::builder().label(&full.name).xalign(0.0).css_classes(["title-1"]).wrap(true).build());
    names.append(&gtk::Label::builder().label(&full.summary).xalign(0.0).wrap(true).css_classes(["dim-label"]).build());
    let src = match (&full.package, &full.flatpak) {
        (Some(p), _) => format!("From Debian · package {p}"),
        (None, Some(id)) => format!("From Flathub · {id}"),
        _ => String::new(),
    };
    names.append(&gtk::Label::builder().label(&src).xalign(0.0).css_classes(["caption"]).build());
    top.append(&names);
    let action = gtk::Button::builder().css_classes(["pill"]).valign(gtk::Align::Center).build();
    top.append(&action);
    body.append(&top);
    if !full.description.is_empty() {
        body.append(&gtk::Label::builder().label(full.description.trim_end()).xalign(0.0).wrap(true).selectable(true).build());
    }

    let set_state = |b: &gtk::Button, inst: bool| {
        b.set_label(if inst { "Remove" } else { "Install" });
        b.set_css_classes(if inst { &["pill", "destructive-action"] } else { &["pill", "suggested-action"] });
        b.set_sensitive(true);
    };
    set_state(&action, installed(&full));
    let toasts = ui.toasts.clone();
    action.connect_clicked(move |b| {
        let install = b.label().as_deref() == Some("Install");
        b.set_sensitive(false);
        b.set_label(if install { "Installing…" } else { "Removing…" });
        let (b, toasts, app) = (b.clone(), toasts.clone(), full.clone());
        glib::spawn_future_local(async move {
            let a = app.clone();
            let ok = gio::spawn_blocking(move || run(&action_cmd(&a, install))).await.unwrap_or(false);
            let now = installed(&app);
            set_state(&b, now);
            let msg = match (ok, install) {
                (true, true) => format!("{} is installed. Find it with Super+R.", app.name),
                (true, false) => format!("{} was removed.", app.name),
                (false, _) => "That didn't work (cancelled, or no internet?)".to_string(),
            };
            toasts.add_toast(adw::Toast::new(&msg));
        });
    });

    let header = adw::HeaderBar::new();
    let page_body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    page_body.append(&header);
    page_body.append(&gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(800).child(&body).build()).vexpand(true).build());
    ui.nav.push(&adw::NavigationPage::builder().title(&app.name).child(&page_body).build());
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
