//! Torii Setup: the first thing a new Torii PC shows, like a new Mac's Setup Assistant.
//!
//! Runs full screen in a throwaway "torii-setup" session that SDDM logs in by itself on the first boot.
//! Pages: Hello, Wi-Fi, You, Look, Apps, All set. "Start using Torii" hands the answers on stdin to
//! /usr/lib/torii/torii-setup-apply (root through pkexec; a polkit rule allows only the setup account), which
//! makes the account and logs it straight into the desktop. The helper re-checks everything itself.
//! GTK4 + libadwaita, limited to what Debian 13 ships (GTK 4.18, libadwaita 1.7).

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::RefCell;
use std::io::Write;
use std::process::{Command, Stdio};
use std::rc::Rc;

const APPLY: &str = "/usr/lib/torii/torii-setup-apply";
const LOGO: &str = "/usr/share/torii/branding/logo.svg";
const WALLPAPER: &str = "/usr/share/torii/branding/wallpaper.jpg";
const PAGES: [&str; 6] = ["hello", "wifi", "you", "look", "apps", "done"];

/// Apps page: (Flathub ID, name, what it is). Keep in sync with APPS in torii-setup-apply (it only takes these).
const APPS: [(&str, &str, &str); 6] = [
    ("com.discordapp.Discord", "Discord", "Chat and voice with friends"),
    ("com.spotify.Client", "Spotify", "Music"),
    ("org.prismlauncher.PrismLauncher", "Minecraft", "Java edition, through Prism Launcher"),
    ("com.heroicgameslauncher.hgl", "Heroic", "Your Epic Games and GOG games"),
    ("com.obsproject.Studio", "OBS Studio", "Record and stream"),
    ("org.videolan.VLC", "VLC", "Plays any video file"),
];

// Design: unslop pass (github.com/heydamir/unslop, CC BY 4.0 by Damir Sokolovsky). Direction: dawn at the sea
// torii: an "ink" neutral ramp, Torii's slate accent, one rich moment per screen (the photo on Hello, real
// desktop previews on Look), the gate mark + step count as the signature. 4px grid, weights 400-500.
const CSS: &str = r#"
@define-color accent_bg_color #4c6f99;
@define-color accent_color #3f5f86;
@define-color accent_fg_color #ffffff;
@define-color window_bg_color #f5f7fa;
@define-color window_fg_color #111827;
@define-color view_bg_color #ffffff;
@define-color card_bg_color #ffffff;
.step { font-size: 13px; color: alpha(@window_fg_color, 0.56); font-feature-settings: "tnum"; }
.page-title { font-size: 32px; font-weight: 500; }
.lead { font-size: 17px; color: alpha(@window_fg_color, 0.68); }
.fine { font-size: 13px; color: alpha(@window_fg_color, 0.58); }
.wordmark { font-size: 17px; font-weight: 500; color: #111827; }
.greeting { font-size: 72px; font-weight: 400; letter-spacing: -0.03em; color: #0b0d14; }
.hero-lead { font-size: 19px; color: rgba(11, 13, 20, 0.72); }
.primary { min-height: 44px; min-width: 176px; padding: 0 20px; border-radius: 10px; font-weight: 500; font-size: 15px; }
.secondary { min-height: 44px; padding: 0 20px; border-radius: 10px; font-weight: 500; font-size: 15px;
             background: alpha(@window_fg_color, 0.04); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.08); }
.secondary:hover { background: alpha(@window_fg_color, 0.08); }
.text-btn { font-size: 14px; font-weight: 500; color: @accent_color; padding: 4px 8px; min-height: 0; }
.avatar-btn avatar { background-image: none; background-color: alpha(@accent_bg_color, 0.16); color: @accent_color; }
.avatar-btn { padding: 0; border-radius: 999px; background: none; box-shadow: none; }
.keycap { font-family: monospace; font-size: 12px; padding: 2px 8px; border-radius: 6px; background: @card_bg_color;
          box-shadow: inset 0 -1px 0 alpha(@window_fg_color, 0.14), 0 0 0 1px alpha(@window_fg_color, 0.08); }
.look { padding: 8px; border-radius: 20px; background: none; box-shadow: none; }
.look:hover { background: alpha(@window_fg_color, 0.04); }
.look:checked { background: none; box-shadow: inset 0 0 0 2px @accent_bg_color; }
.preview { border-radius: 12px; background-image: url("file:///usr/share/torii/branding/wallpaper.jpg"); background-size: cover; background-position: center; }
.mini-win { border-radius: 6px; background: #ffffff; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18); }
.mini-win.dark { background: #1c1f26; }
.mini-bar { min-height: 12px; border-radius: 6px 6px 0 0; background: rgba(17, 24, 39, 0.06); }
.mini-win.dark .mini-bar { background: rgba(255, 255, 255, 0.06); }
.mini-line { min-height: 6px; border-radius: 3px; background: rgba(17, 24, 39, 0.14); }
.mini-win.dark .mini-line { background: rgba(255, 255, 255, 0.16); }
.mini-line.short { margin-right: 36px; }
.error { color: @error_color; font-size: 13px; }
"#;

/// Dark look: the same roles from the dark "ink" ramp; swapped in when Dark is picked.
const CSS_DARK: &str = r#"
@define-color accent_color #9db8db;
@define-color window_bg_color #0b0d14;
@define-color window_fg_color #eef0f5;
@define-color view_bg_color #11141c;
@define-color card_bg_color #11141c;
.mark { filter: invert(1); }
"#;

#[derive(Default, Debug)]
struct Answers {
    full_name: String,
    user: String,
    password: String,
    confirm: String,
    photo: Option<String>,
    dark: bool,
    apps: Vec<String>,
}

/// Account name from a full name: first word, lowercase, a-z/0-9 only ("Álex Smith" -> "lex" is fine to edit).
/// Latin letters with marks -> plain ASCII, so "José" -> "jose" and "Çağrı" -> "cagri" (not "jos", "ar").
fn plain(c: char) -> Option<&'static str> {
    Some(match c.to_lowercase().next()? {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
        'ğ' => "g",
        'ì' | 'í' | 'î' | 'ï' | 'ı' | 'ī' | 'į' => "i",
        'ł' | 'ľ' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ő' => "o",
        'œ' => "oe",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'ß' => "ss",
        'ť' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

fn suggest_user(full: &str) -> String {
    let first = full.split_whitespace().next().unwrap_or("");
    let u: String = first.chars().filter_map(|c| {
        if c.is_ascii_alphanumeric() { Some(c.to_ascii_lowercase().to_string()) } else { plain(c).map(String::from) }
    }).collect();
    let u = u.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take(32).collect::<String>();
    if u.is_empty() { "user".into() } else { u }
}

/// Same rules as the helper: what useradd accepts and isn't a system name.
fn user_problem(u: &str) -> Option<&'static str> {
    const TAKEN: [&str; 6] = ["root", "torii-setup", "live", "admin", "daemon", "nobody"];
    let ok_chars = u.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if u.is_empty() {
        Some("Pick an account name")
    } else if !u.starts_with(|c: char| c.is_ascii_lowercase()) || !ok_chars || u.len() > 32 {
        Some("Account names use a–z, 0–9, - and _, and start with a letter")
    } else if TAKEN.contains(&u) || on_system(u) {
        Some("That name is taken by the system, try another")
    } else {
        None
    }
}

/// An existing account or group (useradd also makes a group with the same name).
fn on_system(u: &str) -> bool {
    ["/etc/passwd", "/etc/group"].iter().any(|f| {
        std::fs::read_to_string(f).unwrap_or_default().lines().any(|l| l.split(':').next() == Some(u))
    })
}

fn password_problem(p: &str, confirm: &str, user: &str) -> Option<&'static str> {
    if p.chars().count() < 6 {
        Some("Use at least 6 characters")
    } else if p == user || p.chars().all(|c| Some(c) == p.chars().next()) {
        Some("That password is too easy to guess")
    } else if p != confirm {
        Some("The passwords don't match")
    } else {
        None
    }
}

/// What the helper reads on stdin: key=value lines. Newlines can't sneak in (entries are single-line,
/// and the helper rejects anything odd anyway).
fn apply_input(a: &Answers) -> String {
    let clean = |s: &str| s.replace(['\n', '\r'], " ");
    format!(
        "full_name={}\nuser={}\nphoto={}\nscheme={}\napps={}\npassword={}\n",
        clean(a.full_name.trim()),
        a.user,
        clean(a.photo.as_deref().unwrap_or("")),
        if a.dark { "dark" } else { "light" },
        a.apps.join(" "),
        clean(&a.password)
    )
}

// ---------- network (NetworkManager's nmcli) ----------
fn nmcli(args: &[&str]) -> Option<String> {
    let out = Command::new("nmcli").args(args).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn online() -> bool {
    nmcli(&["-t", "-f", "CONNECTIVITY", "general"]).is_some_and(|s| s.trim() == "full")
}

/// `nmcli -t` line -> fields; it escapes ':' inside values as "\:".
fn split_terse(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut esc) = (Vec::new(), String::new(), false);
    for c in line.chars() {
        match (esc, c) {
            (true, _) => { cur.push(c); esc = false; }
            (false, '\\') => esc = true,
            (false, ':') => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

#[derive(Clone, Debug, PartialEq)]
struct Net { ssid: String, signal: u8, secure: bool }

/// Networks nearby, strongest first, one row per name.
fn wifi_list() -> Vec<Net> {
    let text = nmcli(&["-t", "-f", "SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "yes"]).unwrap_or_default();
    let mut nets: Vec<Net> = Vec::new();
    for f in text.lines().map(split_terse) {
        if f.len() < 3 || f[0].is_empty() { continue; }
        let n = Net { ssid: f[0].clone(), signal: f[1].parse().unwrap_or(0), secure: !f[2].is_empty() && f[2] != "--" };
        match nets.iter_mut().find(|x| x.ssid == n.ssid) {
            Some(x) if x.signal < n.signal => *x = n,
            Some(_) => {}
            None => nets.push(n),
        }
    }
    nets.sort_by(|a, b| b.signal.cmp(&a.signal));
    nets
}

fn wifi_connect(ssid: &str, password: &str) -> Result<(), String> {
    // shortcut: the Wi-Fi password is an nmcli argument (visible in ps for a moment); only the setup account
    // exists at this point. Move to `nmcli --ask` over a pty if more accounts could be logged in.
    let mut args = vec!["device", "wifi", "connect", ssid];
    if !password.is_empty() {
        args.extend(["password", password]);
    }
    let out = Command::new("nmcli").args(&args).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().replace("Error: ", "")) }
}

fn signal_icon(s: u8) -> &'static str {
    match s {
        75.. => "network-wireless-signal-excellent-symbolic",
        50.. => "network-wireless-signal-good-symbolic",
        25.. => "network-wireless-signal-ok-symbolic",
        _ => "network-wireless-signal-weak-symbolic",
    }
}

fn run_apply(input: String) -> Result<(), String> {
    let mut child = Command::new("pkexec").arg(APPLY).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())
        .spawn().map_err(|e| e.to_string())?;
    child.stdin.take().ok_or("no stdin")?.write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

// ---------- UI ----------
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).wrap(true).justify(gtk::Justification::Center).build();
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}

/// A content page: title, one line under it, then the page's own content. Same rhythm on every step.
fn page(title: &str, lead: &gtk::Label, content: &gtk::Widget) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Center).margin_top(32).margin_bottom(32).build();
    b.append(&label(title, "page-title"));
    lead.set_max_width_chars(48);
    b.append(lead);
    content.set_margin_top(32);
    b.append(content);
    let clamp = adw::Clamp::builder().maximum_size(480).child(&b).margin_start(24).margin_end(24).build();
    gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build().upcast()
}

fn lead(text: &str) -> gtk::Label {
    label(text, "lead")
}

/// The Torii photo, cropped to fill whatever size it gets.
fn photo() -> gtk::Picture {
    gtk::Picture::builder().file(&gio::File::for_path(WALLPAPER)).content_fit(gtk::ContentFit::Cover).can_shrink(true).build()
}

fn keycaps(keys: &[&str]) -> gtk::Box {
    let b = gtk::Box::builder().spacing(4).halign(gtk::Align::End).build();
    for k in keys {
        b.append(&label(k, "keycap"));
    }
    b
}

struct Ui {
    win: adw::ApplicationWindow,
    stack: gtk::Stack,
    header: gtk::Box,
    step: gtk::Label,
    back: gtk::Button,
    next: gtk::Button,
    bar: gtk::CenterBox,
    you_error: gtk::Label,
    done_lead: gtk::Label,
    a: RefCell<Answers>,
}

impl Ui {
    fn index(&self) -> usize {
        let name = self.stack.visible_child_name().unwrap_or_default();
        PAGES.iter().position(|p| *p == name.as_str()).unwrap_or(0)
    }

    fn go(&self, i: usize) {
        self.stack.set_transition_type(if i >= self.index() { gtk::StackTransitionType::SlideLeft } else { gtk::StackTransitionType::SlideRight });
        self.stack.set_visible_child_name(PAGES[i]);
        self.refresh();
    }

    /// Header, buttons and the account page's hint follow the current page and answers.
    fn refresh(&self) {
        let i = self.index();
        let a = self.a.borrow();
        self.header.set_visible(i > 0);
        self.bar.set_visible(i > 0);
        self.step.set_label(&format!("{i} of {}", PAGES.len() - 1));
        self.back.set_opacity(if i > 1 { 1.0 } else { 0.0 }); // keeps its space so Continue never moves
        self.back.set_sensitive(i > 1);
        let problem = user_problem(&a.user).or_else(|| password_problem(&a.password, &a.confirm, &a.user))
            .or(if a.full_name.trim().is_empty() { Some("Type your name") }
                else if a.full_name.contains([':', ',', '=']) { Some("Your name can't contain : , or =") } else { None });
        let typed = !a.password.is_empty() || !a.confirm.is_empty();
        self.you_error.set_label(if typed { problem.unwrap_or("") } else { "" });
        self.next.set_sensitive(PAGES[i] != "you" || problem.is_none());
        self.next.set_label(if PAGES[i] == "done" { "Start using Torii" } else { "Continue" });
        self.done_lead.set_label(&format!("Your account name is {}", a.user));
    }
}

fn main() -> glib::ExitCode {
    // run by torii-setup-apply as the new user: torii-setup --color-scheme prefer-dark|default
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--color-scheme") {
        let scheme = args.get(2).map(String::as_str).unwrap_or("");
        if !["prefer-dark", "default"].contains(&scheme) {
            eprintln!("usage: torii-setup --color-scheme prefer-dark|default");
            return glib::ExitCode::FAILURE;
        }
        let s = gio::Settings::new("org.gnome.desktop.interface");
        let ok = s.set_string("color-scheme", scheme).is_ok();
        gio::Settings::sync(); // dconf writes asynchronously; flush before the bus goes away
        return if ok { glib::ExitCode::SUCCESS } else { glib::ExitCode::FAILURE };
    }
    let app = adw::Application::builder().application_id("org.torii.Setup").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { w.present() } else { build(app) }
    });
    app.run_with_args::<&str>(&[])
}

/// "Hello" in a few languages, crossfading slowly (Noto Sans covers all of these scripts).
const GREETINGS: [&str; 10] = ["Hello", "Hola", "Bonjour", "Merhaba", "Hallo", "Ciao", "Olá", "Привет", "Γεια σου", "Hej"];

fn build(app: &adw::Application) {
    let display = gdk::Display::default().expect("display");
    let prov = gtk::CssProvider::new();
    prov.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&display, &prov, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let dark = gtk::CssProvider::new();
    dark.load_from_string(CSS_DARK);
    let sm = adw::StyleManager::default();
    sm.set_color_scheme(adw::ColorScheme::ForceLight);
    sm.connect_dark_notify(move |sm| {
        if sm.is_dark() {
            gtk::style_context_add_provider_for_display(&display, &dark, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        } else {
            gtk::style_context_remove_provider_for_display(&display, &dark);
        }
    });

    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::SlideLeft).transition_duration(400).vexpand(true).build();
    // signature: the gate mark and where you are, top left on every step
    let header = gtk::Box::builder().spacing(12).margin_start(40).margin_top(32).build();
    header.append(&gtk::Image::builder().file(LOGO).pixel_size(20).css_classes(["mark"]).build());
    let step = label("", "step");
    header.append(&step);
    let back = gtk::Button::builder().label("Back").css_classes(["secondary"]).build();
    let next = gtk::Button::builder().label("Continue").css_classes(["suggested-action", "primary"]).build();
    let bar = gtk::CenterBox::builder().margin_start(40).margin_end(40).margin_bottom(40).margin_top(16).build();
    bar.set_start_widget(Some(&back));
    bar.set_end_widget(Some(&next));
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    body.append(&header);
    body.append(&stack);
    body.append(&bar);
    let win = adw::ApplicationWindow::builder().application(app).title("Torii Setup").content(&body).default_width(1100).default_height(720).build();

    let ui = Rc::new(Ui {
        win, stack, header, step, back, next, bar,
        you_error: label("", "error"),
        done_lead: lead(""),
        a: RefCell::new(Answers::default()),
    });

    // 1. Hello: the Torii photo, the greeting on its calm sky, the gate off to the right
    let hello = gtk::Overlay::new();
    hello.set_child(Some(&photo()));
    let words = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(900).hhomogeneous(false).build();
    for w in GREETINGS {
        let l = label(w, "greeting");
        l.set_xalign(0.0);
        words.add_named(&l, Some(w));
    }
    let n = std::cell::Cell::new(0usize);
    let w = words.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(3000), move || {
        n.set((n.get() + 1) % GREETINGS.len());
        w.set_visible_child_name(GREETINGS[n.get()]);
        glib::ControlFlow::Continue
    });
    let wordmark = gtk::Box::builder().spacing(8).halign(gtk::Align::Start).valign(gtk::Align::Start).margin_start(40).margin_top(32).build();
    wordmark.append(&gtk::Image::builder().file(LOGO).pixel_size(20).build());
    wordmark.append(&label("Torii", "wordmark"));
    hello.add_overlay(&wordmark);
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).halign(gtk::Align::Start).valign(gtk::Align::Start).margin_start(96).margin_top(136).build();
    text.append(&words);
    let sub = label("Let's get your computer ready. It takes about a minute.", "hero-lead");
    sub.set_xalign(0.0);
    text.append(&sub);
    let start = gtk::Button::builder().label("Get started").css_classes(["suggested-action", "primary"]).halign(gtk::Align::Start).margin_top(32).build();
    text.append(&start);
    hello.add_overlay(&text);
    ui.stack.add_named(&hello, Some("hello"));
    let u = ui.clone();
    start.connect_clicked(move |_| u.go(1));

    ui.stack.add_named(&wifi_page(&ui), Some("wifi"));
    ui.stack.add_named(&you_page(&ui), Some("you"));
    ui.stack.add_named(&look_page(&ui), Some("look"));

    // 5. Apps
    let group = adw::PreferencesGroup::new();
    for (id, name, what) in APPS {
        let row = adw::SwitchRow::builder().title(name).subtitle(what).build();
        let u = ui.clone();
        row.connect_active_notify(move |r| {
            let mut a = u.a.borrow_mut();
            a.apps.retain(|x| x != id);
            if r.is_active() { a.apps.push(id.to_string()) }
        });
        group.add(&row);
    }
    let apps = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
    apps.append(&group);
    let more = label("Steam and Firefox come with Torii. Storii has thousands more.", "fine");
    apps.append(&more);
    ui.stack.add_named(&page("Add your apps", &lead("They download in the background after setup"), apps.upcast_ref()), Some("apps"));

    // 6. Ready
    let keys = gtk::Grid::builder().column_spacing(16).row_spacing(12).halign(gtk::Align::Center).build();
    for (r, (k, what)) in [(&["Super"][..], "Tap to open your apps"), (&["Super", "F1"][..], "Help with anything"), (&["Super", "L"][..], "Lock your computer")].into_iter().enumerate() {
        keys.attach(&keycaps(k), 0, r as i32, 1, 1);
        let l = label(what, "fine");
        l.set_xalign(0.0);
        keys.attach(&l, 1, r as i32, 1, 1);
    }
    let ready = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(24).build();
    ready.append(&keys);
    let status = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    let spinner = gtk::Spinner::new();
    let status_text = label("", "fine");
    status.append(&spinner);
    status.append(&status_text);
    ready.append(&status);
    ui.stack.add_named(&page("Your Torii is ready", &ui.done_lead, ready.upcast_ref()), Some("done"));

    let u = ui.clone();
    ui.back.connect_clicked(move |_| { let i = u.index(); if i > 1 { u.go(i - 1) } });
    let u = ui.clone();
    ui.next.connect_clicked(move |_| {
        let i = u.index();
        if i + 1 < PAGES.len() {
            u.go(i + 1);
            return;
        }
        // last page: make the account
        u.next.set_sensitive(false);
        u.back.set_sensitive(false);
        spinner.start();
        status_text.remove_css_class("error");
        status_text.set_label("Setting up your account");
        let input = apply_input(&u.a.borrow());
        let (u, spinner, status_text) = (u.clone(), spinner.clone(), status_text.clone());
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || run_apply(input)).await.unwrap_or(Err("crashed".into()));
            match r {
                Ok(()) => status_text.set_label("Opening your desktop"), // the helper restarts tty1 into the new account
                Err(e) => {
                    spinner.stop();
                    status_text.add_css_class("error");
                    status_text.set_label(&format!("Setup stopped: {e}"));
                    u.refresh();
                }
            }
        });
    });

    // dev: TORII_SETUP_PAGE=look opens on that page (screenshots); TORII_SETUP_DARK=1 previews the dark look
    let first = std::env::var("TORII_SETUP_PAGE").ok().and_then(|p| PAGES.iter().position(|x| *x == p)).unwrap_or(0);
    if std::env::var_os("TORII_SETUP_DARK").is_some() {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    }
    ui.go(first);
    ui.win.fullscreen();
    ui.win.present();
}

fn wifi_page(ui: &Rc<Ui>) -> gtk::Widget {
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
    let state = lead("Looking for networks");
    let list = gtk::ListBox::builder().visible(false).css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    let pw = adw::PasswordEntryRow::builder().title("Password").show_apply_button(true).build();
    let pw_group = adw::PreferencesGroup::new();
    pw_group.add(&pw);
    pw_group.set_visible(false);
    let rescan = gtk::Button::builder().label("Scan again").css_classes(["flat", "text-btn"]).halign(gtk::Align::Center).build();
    content.append(&list);
    content.append(&pw_group);
    content.append(&rescan);
    let chosen: Rc<RefCell<Option<Net>>> = Rc::default();

    let connect = {
        let (state, chosen, pw, pw_group, ui) = (state.clone(), chosen.clone(), pw.clone(), pw_group.clone(), ui.clone());
        Rc::new(move || {
            let Some(net) = chosen.borrow().clone() else { return };
            let password = pw.text().to_string();
            state.set_label(&format!("Joining {}", net.ssid));
            let (state, pw_group, ui) = (state.clone(), pw_group.clone(), ui.clone());
            glib::spawn_future_local(async move {
                let ssid = net.ssid.clone();
                match gio::spawn_blocking(move || wifi_connect(&ssid, &password)).await.unwrap_or(Err("crashed".into())) {
                    Ok(()) => {
                        state.set_label(&format!("Connected to {}", net.ssid));
                        pw_group.set_visible(false);
                        ui.go(2);
                    }
                    Err(e) => state.set_label(&format!("Couldn't join {}: {e}", net.ssid)),
                }
            });
        })
    };
    let c = connect.clone();
    pw.connect_apply(move |_| c());

    let scan = {
        let (state, list, chosen, pw, pw_group, connect) = (state.clone(), list.clone(), chosen.clone(), pw.clone(), pw_group.clone(), connect.clone());
        Rc::new(move || {
            let (state, list, chosen, pw, pw_group, connect) = (state.clone(), list.clone(), chosen.clone(), pw.clone(), pw_group.clone(), connect.clone());
            state.set_label("Looking for networks");
            glib::spawn_future_local(async move {
                let (on, nets) = gio::spawn_blocking(|| (online(), wifi_list())).await.unwrap_or((false, vec![]));
                list.remove_all();
                list.set_visible(!nets.is_empty());
                state.set_label(match (on, nets.is_empty()) {
                    (true, true) => "You're online through a cable",
                    (true, false) => "You're online. Add Wi-Fi for when you unplug.",
                    (false, true) => "No networks found. Plug in a cable, or skip this for now.",
                    (false, false) => "Choose your network",
                });
                for n in nets {
                    let row = adw::ActionRow::builder().title(glib::markup_escape_text(&n.ssid).as_str()).activatable(true).build();
                    if n.secure {
                        row.add_suffix(&gtk::Image::builder().icon_name("system-lock-screen-symbolic").pixel_size(16).css_classes(["dim-label"]).build());
                    }
                    row.add_suffix(&gtk::Image::builder().icon_name(signal_icon(n.signal)).pixel_size(16).css_classes(["dim-label"]).build());
                    let (chosen, pw, pw_group, connect) = (chosen.clone(), pw.clone(), pw_group.clone(), connect.clone());
                    row.connect_activated(move |_| {
                        *chosen.borrow_mut() = Some(n.clone());
                        pw.set_text("");
                        if n.secure {
                            pw.set_title(&format!("Password for {}", n.ssid));
                            pw_group.set_visible(true);
                            pw.grab_focus();
                        } else {
                            pw_group.set_visible(false);
                            connect();
                        }
                    });
                    list.append(&row);
                }
            });
        })
    };
    let s = scan.clone();
    rescan.connect_clicked(move |_| s());
    // scan when the page is first shown, so Hello appears instantly
    let s = scan.clone();
    let scanned = std::cell::Cell::new(false);
    ui.stack.connect_visible_child_name_notify(move |st| {
        if st.visible_child_name().as_deref() == Some("wifi") && !scanned.replace(true) {
            s();
        }
    });
    page("Connect to Wi-Fi", &state, content.upcast_ref())
}

fn you_page(ui: &Rc<Ui>) -> gtk::Widget {
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
    let avatar = adw::Avatar::new(96, None, true);
    let avatar_btn = gtk::Button::builder().child(&avatar).css_classes(["avatar-btn"]).halign(gtk::Align::Center).tooltip_text("Choose a photo").build();
    let photo_link = gtk::Button::builder().label("Add photo").css_classes(["flat", "text-btn"]).halign(gtk::Align::Center).build();
    let top = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
    top.append(&avatar_btn);
    top.append(&photo_link);
    let name = adw::EntryRow::builder().title("Full name").build();
    let user = adw::EntryRow::builder().title("Account name").build();
    let pw = adw::PasswordEntryRow::builder().title("Password").build();
    let confirm = adw::PasswordEntryRow::builder().title("Confirm password").build();
    let who = adw::PreferencesGroup::new();
    who.add(&name);
    who.add(&user);
    let secret = adw::PreferencesGroup::new();
    secret.add(&pw);
    secret.add(&confirm);
    content.append(&top);
    content.append(&who);
    content.append(&secret);
    ui.you_error.set_xalign(0.0);
    content.append(&ui.you_error);

    // account name follows the full name until it's edited by hand
    // (set_text emits "changed" for the clear and the insert, so our own updates are flagged by `syncing`)
    let user_edited = Rc::new(std::cell::Cell::new(false));
    let syncing = Rc::new(std::cell::Cell::new(false));
    let (u, av, user_row, edited, sync) = (ui.clone(), avatar.clone(), user.clone(), user_edited.clone(), syncing.clone());
    name.connect_changed(move |e| {
        let full = e.text().to_string();
        av.set_text(Some(&full));
        u.a.borrow_mut().full_name = full.clone();
        if !edited.get() {
            sync.set(true);
            user_row.set_text(&suggest_user(&full));
            sync.set(false);
        }
        u.refresh();
    });
    let (u, edited, sync) = (ui.clone(), user_edited.clone(), syncing.clone());
    user.connect_changed(move |e| {
        let t = e.text().to_string();
        if !sync.get() { edited.set(true) }
        u.a.borrow_mut().user = t;
        u.refresh();
    });
    let u = ui.clone();
    pw.connect_changed(move |e| { u.a.borrow_mut().password = e.text().to_string(); u.refresh(); });
    let u = ui.clone();
    confirm.connect_changed(move |e| { u.a.borrow_mut().confirm = e.text().to_string(); u.refresh(); });

    let choose = {
        let (u, av, link) = (ui.clone(), avatar.clone(), photo_link.clone());
        Rc::new(move || {
            let f = gtk::FileFilter::new();
            f.set_name(Some("Pictures"));
            for m in ["image/png", "image/jpeg", "image/webp"] { f.add_mime_type(m) }
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&f);
            let dialog = gtk::FileDialog::builder().title("Choose a photo").filters(&filters).build();
            let (u2, av, link) = (u.clone(), av.clone(), link.clone());
            dialog.open(Some(&u.win), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else { return };
                if let (Ok(tex), Some(path)) = (gdk::Texture::from_file(&file), file.path()) {
                    av.set_custom_image(Some(&tex));
                    link.set_label("Change photo");
                    u2.a.borrow_mut().photo = Some(path.to_string_lossy().into_owned());
                }
            });
        })
    };
    let c = choose.clone();
    avatar_btn.connect_clicked(move |_| c());
    photo_link.connect_clicked(move |_| choose());
    page("Create your account", &lead("This password unlocks your computer"), content.upcast_ref())
}

/// A small, true preview of the desktop: the Torii photo with a window on it, light or dark.
fn desktop_preview(dark: bool) -> gtk::Widget {
    let o = gtk::Overlay::builder().css_classes(["preview"]).overflow(gtk::Overflow::Hidden).build();
    o.set_child(Some(&gtk::Box::builder().width_request(208).height_request(124).build()));
    let win = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).width_request(112).height_request(68)
        .halign(gtk::Align::Center).valign(gtk::Align::Center).css_classes(["mini-win"]).build();
    if dark {
        win.add_css_class("dark");
    }
    win.append(&gtk::Box::builder().css_classes(["mini-bar"]).build());
    for short in [false, true] {
        let l = gtk::Box::builder().css_classes(["mini-line"]).margin_start(12).margin_end(12).build();
        if short { l.add_css_class("short") }
        win.append(&l);
    }
    o.add_overlay(&win);
    o.upcast()
}

fn look_page(ui: &Rc<Ui>) -> gtk::Widget {
    let row = gtk::Box::builder().spacing(16).halign(gtk::Align::Center).homogeneous(true).build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (name, dark) in [("Light", false), ("Dark", true)] {
        let inner = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        inner.append(&desktop_preview(dark));
        inner.append(&gtk::Label::new(Some(name)));
        let b = gtk::ToggleButton::builder().child(&inner).css_classes(["look"]).active(!dark).build();
        if let Some(f) = &first { b.set_group(Some(f)) } else { first = Some(b.clone()) }
        let u = ui.clone();
        b.connect_toggled(move |b| {
            if !b.is_active() { return }
            u.a.borrow_mut().dark = dark;
            // the whole setup switches too, so the choice is seen at full size
            adw::StyleManager::default().set_color_scheme(if dark { adw::ColorScheme::ForceDark } else { adw::ColorScheme::ForceLight });
        });
        row.append(&b);
    }
    page("Choose your look", &lead("Apps follow it. You can switch any time."), row.upcast_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_names() {
        assert_eq!(suggest_user("Alex Smith"), "alex");
        assert_eq!(suggest_user("José García"), "jose");
        assert_eq!(suggest_user("Çağrı Öz"), "cagri");
        assert_eq!(suggest_user("Søren"), "soren");
        assert_eq!(suggest_user("李"), "user");
        assert!(user_problem("audio").is_some(), "a system group name must be refused (useradd would fail)");
        assert_eq!(suggest_user("  "), "user");
        assert_eq!(suggest_user("2Pac Shakur"), "pac");
        assert_eq!(user_problem("alex"), None);
        assert!(user_problem("Alex").is_some());
        assert!(user_problem("root").is_some());
        assert!(user_problem("9lives").is_some());
        assert!(user_problem("a b").is_some());
    }

    #[test]
    fn passwords() {
        assert_eq!(password_problem("Gate7River", "Gate7River", "alex"), None);
        assert!(password_problem("abc", "abc", "alex").is_some());
        assert!(password_problem("aaaaaaa", "aaaaaaa", "alex").is_some());
        assert!(password_problem("alexalex", "alexalex", "alexalex").is_some());
        assert!(password_problem("Gate7River", "Gate7Rivr", "alex").is_some());
    }

    #[test]
    fn helper_input_is_one_value_per_line() {
        let a = Answers { full_name: "Alex\nuser=root".into(), user: "alex".into(), password: "pw\nx".into(), dark: true,
                          apps: vec!["org.videolan.VLC".into()], ..Default::default() };
        let s = apply_input(&a);
        assert_eq!(s.lines().count(), 6);
        assert!(s.contains("user=alex\n") && !s.contains("\nuser=root"));
        assert!(s.contains("scheme=dark\n") && s.contains("apps=org.videolan.VLC\n"));
    }

    #[test]
    fn nmcli_terse_lines() {
        assert_eq!(split_terse(r"Cafe\:Guest:72:WPA2"), vec!["Cafe:Guest", "72", "WPA2"]);
        assert_eq!(split_terse("Home::"), vec!["Home", "", ""]);
    }
}
