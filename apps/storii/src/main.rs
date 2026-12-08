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

/// Storii's own pieces (Bazaar-style store front); the shared Torii look comes from torii-kit.
const CSS: &str = r#"
entry.store-search { min-height: 42px; border-radius: 999px; font-size: 15px; }
.banner { border-radius: 24px; padding: 30px 34px; min-height: 250px; box-shadow: inset 0 0 0 1px alpha(white, 0.10); }
.banner .bname { font-size: 34px; font-weight: 800; color: white; }
.banner .bsum { font-size: 16px; color: alpha(white, 0.82); }
.banner .bdev { font-size: 13px; font-weight: 600; color: alpha(white, 0.65); }
.banner .kicker { font-size: 11px; font-weight: 800; letter-spacing: 1.6px; color: alpha(white, 0.75); }
.banner button.white-btn { background: white; color: #111; border-radius: 999px; padding: 0 22px; min-height: 40px; font-weight: 700; }
.banner button.ghost-btn { background: alpha(white, 0.16); color: white; border-radius: 999px; padding: 0 18px; min-height: 40px; font-weight: 600; }
.bshot { border-radius: 14px; box-shadow: 0 16px 40px alpha(black, 0.45); }
.feat-0 { background-image: linear-gradient(120deg, #1b2a47, #3c5a9a 60%, #6f8fd6); }
.feat-1 { background-image: linear-gradient(120deg, #2b1b4a, #5a3cc4 60%, #9a7cf0); }
.feat-2 { background-image: linear-gradient(120deg, #3a1d2b, #9c3d5a 60%, #e0806b); }
.feat-3 { background-image: linear-gradient(120deg, #123a33, #1f7a64 60%, #5cc2a0); }
carouselindicatordots { color: @window_fg_color; }
.shelf-title { font-size: 21px; font-weight: 700; }
.shelf-sub { font-size: 13px; color: alpha(@window_fg_color, 0.55); }
button.apptile { padding: 14px; border-radius: 18px; background: alpha(@window_fg_color, 0.05);
  box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.07); }
button.apptile:hover { background: alpha(@window_fg_color, 0.09); box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.45); }
.apptile .tname { font-weight: 700; font-size: 15px; }
.apptile .tsum { font-size: 13px; font-weight: 400; color: alpha(@window_fg_color, 0.62); }
.banner .bsum, .banner .bdev { font-weight: 500; }
.source { font-size: 11px; font-weight: 700; padding: 2px 9px; border-radius: 999px;
          background: alpha(@accent_bg_color, 0.16); color: @accent_color; }
.source.flathub { background: alpha(#4a90d9, 0.18); color: #8cc0ff; }
.hero-name { font-size: 34px; font-weight: 800; }
.hero-dev { font-size: 15px; font-weight: 600; color: @accent_color; }
.shot-big { border-radius: 18px; box-shadow: 0 18px 44px alpha(black, 0.40); }
.info { padding: 14px 16px; border-radius: 16px; background: alpha(@window_fg_color, 0.05); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.07); }
.info .k { font-size: 11px; font-weight: 700; letter-spacing: 1.2px; color: alpha(@window_fg_color, 0.50); }
.info .v { font-size: 14px; font-weight: 600; }
.desc { font-size: 15px; line-height: 1.5; color: alpha(@window_fg_color, 0.84); }
"#;

/// Home page shelves: AppStream IDs. Missing ones (catalog not fetched yet, app gone) are skipped.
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

/// A screenshot, downloaded once into ~/.cache/storii (only https links from the catalog).
fn screenshot_file(url: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    if !url.starts_with("https://") {
        return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("storii");
    let out = dir.join(format!("{:016x}.img", h.finish()));
    if out.exists() {
        return Some(out);
    }
    let _ = std::fs::create_dir_all(&dir);
    let tmp = out.with_extension("part");
    let ok = Command::new("curl").args(["-fsSL", "--max-time", "20", "--proto", "=https", "-o"]).arg(&tmp).arg(url)
        .stdin(Stdio::null()).status().is_ok_and(|s| s.success());
    (ok && std::fs::rename(&tmp, &out).is_ok()).then_some(out)
}

// ---------- UI ----------
struct Ui {
    toasts: adw::ToastOverlay,
    nav: adw::NavigationView,
    home: gtk::Box,
    results: gtk::Box,
    stack: gtk::Stack,
}

type R = std::rc::Rc<Ui>;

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
    torii_kit::style(CSS);
    let home = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(26).build();
    let results = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
    let wrap = |b: &gtk::Box| torii_kit::scroll_page(&adw::Clamp::builder().maximum_size(1160).tightening_threshold(1160).child(b).build());
    stack.add_named(&wrap(&home), Some("home"));
    stack.add_named(&wrap(&results), Some("results"));
    let nav = adw::NavigationView::new();
    nav.add(&adw::NavigationPage::builder().title("Storii").tag("home").child(&stack).build());

    let (win, toasts, top) = torii_kit::glass_window(app, "Storii", 1240, 820, &nav);
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").css_classes(["glass-btn"]).visible(false).valign(gtk::Align::Center).build();
    top.append(&back);
    top.append(&torii_kit::brand("Storii", "storii"));
    let search = gtk::SearchEntry::builder().placeholder_text("Search apps and games").css_classes(["pill", "store-search"])
        .hexpand(true).margin_start(40).margin_end(40).valign(gtk::Align::Center).build();
    top.append(&search);
    let refresh_btn = torii_kit::pill_button("Refresh", Some("view-refresh-symbolic"), "glass");
    refresh_btn.set_tooltip_text(Some("Get the newest app lists"));
    top.append(&refresh_btn);

    let ui = std::rc::Rc::new(Ui { toasts, nav: nav.clone(), home, results, stack });
    let n = nav.clone();
    back.connect_clicked(move |_| {
        n.pop();
    });
    let b = back.clone();
    nav.connect_visible_page_notify(move |n| b.set_visible(n.visible_page().and_then(|p| p.tag()).as_deref() != Some("home")));
    let u = ui.clone();
    search.connect_search_changed(move |e| {
        let term = e.text().trim().to_string();
        u.nav.pop_to_tag("home");
        if term.is_empty() {
            u.stack.set_visible_child_name("home");
        } else if term.len() >= 2 {
            show_search(&u, term);
        }
    });
    let u = ui.clone();
    refresh_btn.connect_clicked(move |b| do_refresh(&u, b));

    show_home(&ui);
    win.present();
    gtk::prelude::GtkWindowExt::set_focus(&win, None::<&gtk::Widget>);
}

fn clear(list: &gtk::Box) {
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
}

fn do_refresh(ui: &R, b: &gtk::Button) {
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

fn load_picture(pic: &gtk::Picture, url: Option<String>) {
    let Some(url) = url else { return };
    let pic = pic.clone();
    glib::spawn_future_local(async move {
        if let Ok(Some(f)) = gio::spawn_blocking(move || screenshot_file(&url)).await {
            pic.set_filename(Some(&f));
        }
    });
}

fn banner(ui: &R, i: usize, kicker: &str, app: App) -> gtk::Widget {
    let b = gtk::Box::builder().spacing(28).css_classes(["banner", &format!("feat-{}", i % 4)]).hexpand(true).build();
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).valign(gtk::Align::Center).hexpand(true).build();
    col.append(&torii_kit::text(&kicker.to_uppercase(), "kicker"));
    let row = gtk::Box::builder().spacing(16).build();
    row.append(&app_icon(&app, 72));
    let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
    names.append(&torii_kit::text(&app.name, "bname"));
    names.append(&torii_kit::text(if app.developer.is_empty() { app.source() } else { &app.developer }, "bdev"));
    row.append(&names);
    col.append(&row);
    let sum = torii_kit::text(&app.summary, "bsum");
    sum.set_max_width_chars(42);
    col.append(&sum);
    let btns = gtk::Box::builder().spacing(10).margin_top(10).build();
    let inst = gtk::Button::builder().label(if installed(&app) { "Open details" } else { "Install" }).css_classes(["white-btn"]).build();
    let more = gtk::Button::builder().label("Learn more").css_classes(["ghost-btn"]).build();
    btns.append(&inst);
    btns.append(&more);
    col.append(&btns);
    b.append(&col);
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).css_classes(["bshot"]).valign(gtk::Align::Center).build();
    pic.set_overflow(gtk::Overflow::Hidden);
    load_picture(&pic, app.screenshot.clone());
    b.append(&adw::Clamp::builder().maximum_size(420).tightening_threshold(420).child(&{
        let f = gtk::AspectFrame::builder().ratio(16.0 / 10.0).obey_child(false).child(&pic).width_request(380).build();
        f
    }).build());
    for btn in [inst, more] {
        let (u, a) = (ui.clone(), app.clone());
        btn.connect_clicked(move |_| show_details(&u, &a));
    }
    b.upcast()
}

fn shelf(ui: &R, title: &str, sub: &str, apps: Vec<App>) -> gtk::Box {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    let head = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    head.append(&torii_kit::text(title, "shelf-title"));
    if !sub.is_empty() {
        head.append(&torii_kit::text(sub, "shelf-sub"));
    }
    b.append(&head);
    let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(1)
        .max_children_per_line(3).column_spacing(12).row_spacing(12).build();
    for a in apps {
        flow.append(&app_tile(ui, a));
    }
    b.append(&flow);
    b
}

fn show_home(ui: &R) {
    clear(&ui.home);
    ui.stack.set_visible_child_name("home");
    let (debian, flathub) = catalogs_present();
    if !debian && !flathub {
        let page = adw::StatusPage::builder()
            .icon_name("system-software-install-symbolic")
            .title("Let's get the app lists")
            .description("Storii needs to download the list of apps once (Debian's and Flathub's). It asks for your password once.")
            .build();
        let b = torii_kit::pill_button("Get app lists", None, "accent");
        b.set_halign(gtk::Align::Center);
        let u = ui.clone();
        b.connect_clicked(move |b| do_refresh(&u, b));
        page.set_child(Some(&b));
        ui.home.append(&page);
        return;
    }
    let u = ui.clone();
    glib::spawn_future_local(async move {
        let (feat, shelves) = gio::spawn_blocking(|| {
            let feat: Vec<(String, App)> = FEATURED.iter().filter_map(|(id, k)| get(id).map(|a| (k.to_string(), a))).collect();
            let shelves: Vec<(String, String, Vec<App>)> =
                SHELVES.iter().map(|(t, sub, ids)| (t.to_string(), sub.to_string(), ids.iter().filter_map(|id| get(id)).collect())).collect();
            (feat, shelves)
        })
        .await
        .unwrap_or_default();
        if !feat.is_empty() {
            let car = adw::Carousel::builder().spacing(16).allow_scroll_wheel(false).build();
            for (i, (k, a)) in feat.into_iter().enumerate() {
                car.append(&banner(&u, i, &k, a));
            }
            let dots = adw::CarouselIndicatorDots::builder().carousel(&car).build();
            let fb = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
            fb.append(&car);
            fb.append(&dots);
            u.home.append(&fb);
            // rotate every 7 s like a store front
            let c = car.downgrade();
            glib::timeout_add_seconds_local(7, move || {
                let Some(c) = c.upgrade() else { return glib::ControlFlow::Break };
                let n = c.n_pages();
                if n > 1 && c.is_mapped() {
                    c.scroll_to(&c.nth_page(((c.position().round() as u32) + 1) % n), true);
                }
                glib::ControlFlow::Continue
            });
        }
        let shelves: Vec<_> = shelves.into_iter().filter(|(_, _, a)| !a.is_empty()).collect();
        let names: Vec<String> = std::iter::once("Everything".to_string()).chain(shelves.iter().map(|(t, _, _)| t.clone())).collect();
        let boxes: Vec<gtk::Box> = shelves.into_iter().map(|(t, sub, a)| shelf(&u, &t, &sub, a)).collect();
        let bx = boxes.clone();
        let names_ref: Vec<&str> = names.iter().map(String::as_str).collect();
        u.home.append(&torii_kit::chips(&names_ref, move |i| {
            for (j, b) in bx.iter().enumerate() {
                b.set_visible(i == 0 || i == j + 1);
            }
        }));
        for b in boxes {
            u.home.append(&b);
        }
    });
}

fn show_search(ui: &R, term: String) {
    let u = ui.clone();
    glib::spawn_future_local(async move {
        let t = term.clone();
        let apps = gio::spawn_blocking(move || search(&t)).await.unwrap_or_default();
        clear(&u.results);
        u.stack.set_visible_child_name("results");
        if apps.is_empty() {
            u.results.append(&adw::StatusPage::builder().icon_name("system-search-symbolic").title("Nothing found").description(format!("No app matches “{term}”.")).build());
            return;
        }
        let n = apps.len();
        u.results.append(&shelf(&u, &format!("Results for “{term}”"), &format!("{n} app{}", if n == 1 { "" } else { "s" }), apps));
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

fn source_badge(app: &App) -> gtk::Label {
    let l = gtk::Label::builder().label(app.source()).css_classes(["source"]).valign(gtk::Align::Center).halign(gtk::Align::Start).build();
    if app.package.is_none() {
        l.add_css_class("flathub");
    }
    l
}

fn app_tile(ui: &R, app: App) -> gtk::Widget {
    let row = gtk::Box::builder().spacing(14).build();
    row.append(&app_icon(&app, 56));
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).hexpand(true).valign(gtk::Align::Center).build();
    let name = torii_kit::text(&app.name, "tname");
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.set_wrap(false);
    text.append(&name);
    let sum = torii_kit::text(&app.summary, "tsum");
    sum.set_lines(2);
    sum.set_ellipsize(gtk::pango::EllipsizeMode::End);
    sum.set_max_width_chars(30);
    text.append(&sum);
    text.append(&source_badge(&app));
    row.append(&text);
    let btn = gtk::Button::builder().child(&row).css_classes(["apptile"]).build();
    let u = ui.clone();
    btn.connect_clicked(move |_| show_details(&u, &app));
    btn.upcast()
}

fn info(k: &str, v: &str) -> gtk::Box {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["info"]).hexpand(true).build();
    b.append(&torii_kit::text(&k.to_uppercase(), "k"));
    let l = torii_kit::text(v, "v");
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.set_wrap(false);
    b.append(&l);
    b
}

fn show_details(ui: &R, app: &App) {
    // search results have no long description: fetch the full record
    let full = get(&app.id).filter(|a| a.package == app.package && a.flatpak == app.flatpak).unwrap_or_else(|| app.clone());
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(24).build();
    let top = gtk::Box::builder().spacing(22).build();
    top.append(&app_icon(&full, 112));
    let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).valign(gtk::Align::Center).build();
    names.append(&torii_kit::text(&full.name, "hero-name"));
    if !full.developer.is_empty() {
        names.append(&torii_kit::text(&full.developer, "hero-dev"));
    }
    let sum = torii_kit::text(&full.summary, "page-head-sub");
    names.append(&sum);
    names.append(&source_badge(&full));
    top.append(&names);
    let action = gtk::Button::builder().css_classes(["accent-btn"]).valign(gtk::Align::Center).build();
    top.append(&action);
    body.append(&top);

    if full.screenshot.is_some() {
        let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).css_classes(["shot-big"]).halign(gtk::Align::Center).build();
        pic.set_overflow(gtk::Overflow::Hidden);
        load_picture(&pic, full.screenshot.clone());
        body.append(&adw::Clamp::builder().maximum_size(860).child(&gtk::AspectFrame::builder().ratio(16.0 / 10.0).obey_child(false).child(&pic).build()).build());
    }
    let infos = gtk::Box::builder().spacing(12).homogeneous(true).build();
    infos.append(&info("Source", match (&full.package, &full.flatpak) {
        (Some(_), _) => "Debian, updates with Torii",
        _ => "Flathub, sandboxed",
    }));
    infos.append(&info(if full.package.is_some() { "Package" } else { "App ID" }, full.package.as_deref().or(full.flatpak.as_deref()).unwrap_or("")));
    let license = match full.license.as_str() {
        "" => "Unknown",
        l if l.starts_with("LicenseRef-proprietary") => "Proprietary",
        l => l,
    };
    infos.append(&info("License", license));
    infos.append(&info("Website", full.homepage.trim_start_matches("https://").trim_end_matches('/')));
    body.append(&infos);
    if !full.description.is_empty() {
        let d = torii_kit::text(full.description.trim_end(), "desc");
        d.set_selectable(true);
        body.append(&d);
    }

    let set_state = |b: &gtk::Button, inst: bool| {
        b.set_label(if inst { "Remove" } else { "Install" });
        b.set_css_classes(if inst { &["glass-btn"] } else { &["accent-btn"] });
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
                (true, true) => format!("{} is installed. Tap Super to find it.", app.name),
                (true, false) => format!("{} was removed.", app.name),
                (false, _) => "That didn't work (cancelled, or no internet?)".to_string(),
            };
            toasts.add_toast(adw::Toast::new(&msg));
        });
    });

    let page = torii_kit::scroll_page(&adw::Clamp::builder().maximum_size(1000).tightening_threshold(1000).child(&body).build());
    ui.nav.push(&adw::NavigationPage::builder().title(&app.name).child(&page).build());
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
