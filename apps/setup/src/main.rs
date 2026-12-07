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

const CSS: &str = r#"
@define-color accent_bg_color #5e81ac;
@define-color accent_color #4c6f99;
@define-color accent_fg_color #ffffff;
.hello { font-size: 64px; font-weight: 300; }
.dot { min-width: 8px; min-height: 8px; border-radius: 99px; background: alpha(currentColor, 0.2); }
.dot.on { background: @accent_bg_color; }
.pill-big { padding: 10px 36px; font-size: 1.1em; }
.look { padding: 10px; border-radius: 14px; }
.tile { min-width: 180px; min-height: 112px; border-radius: 10px; border: 1px solid alpha(black, 0.15); }
.tile.light { background: linear-gradient(#f6f4ef, #dfe6ec); }
.tile.dark { background: linear-gradient(#2e3440, #1d2128); }
.error { color: @error_color; }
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
fn suggest_user(full: &str) -> String {
    let first = full.split_whitespace().next().unwrap_or("");
    let u: String = first.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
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
    } else if TAKEN.contains(&u) {
        Some("That name is taken by the system, try another")
    } else {
        None
    }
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

/// A centered page: optional icon, title, subtitle, then the page's own content.
fn page(icon: Option<&str>, title: &str, subtitle: &str, content: Option<&gtk::Widget>) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).valign(gtk::Align::Center).margin_top(24).margin_bottom(24).build();
    if let Some(i) = icon {
        b.append(&gtk::Image::builder().icon_name(i).pixel_size(64).css_classes(["dim-label"]).build());
    }
    b.append(&label(title, "title-1"));
    if !subtitle.is_empty() {
        b.append(&label(subtitle, "dim-label"));
    }
    if let Some(c) = content {
        c.set_margin_top(16);
        b.append(c);
    }
    let clamp = adw::Clamp::builder().maximum_size(560).child(&b).margin_start(24).margin_end(24).build();
    gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build().upcast()
}

struct Ui {
    win: adw::ApplicationWindow,
    stack: gtk::Stack,
    back: gtk::Button,
    next: gtk::Button,
    bar: gtk::CenterBox,
    dots: Vec<gtk::Box>,
    you_error: gtk::Label,
    done_title: gtk::Label,
    a: RefCell<Answers>,
}

impl Ui {
    fn index(&self) -> usize {
        let name = self.stack.visible_child_name().unwrap_or_default();
        PAGES.iter().position(|p| *p == name.as_str()).unwrap_or(0)
    }

    fn go(&self, i: usize) {
        self.stack.set_visible_child_name(PAGES[i]);
        self.refresh();
    }

    /// Buttons, dots and the "You" page's hint follow the current page and answers.
    fn refresh(&self) {
        let i = self.index();
        let a = self.a.borrow();
        self.bar.set_visible(i > 0);
        self.back.set_sensitive(i > 1);
        for (n, d) in self.dots.iter().enumerate() {
            if n == i { d.add_css_class("on") } else { d.remove_css_class("on") }
        }
        let problem = user_problem(&a.user).or_else(|| password_problem(&a.password, &a.confirm, &a.user))
            .or(if a.full_name.trim().is_empty() { Some("Type your name") }
                else if a.full_name.contains([':', ',', '=']) { Some("Your name can't contain : , or =") } else { None });
        let typed = !a.password.is_empty() || !a.confirm.is_empty();
        self.you_error.set_label(if typed { problem.unwrap_or("") } else { "" });
        self.next.set_sensitive(PAGES[i] != "you" || problem.is_none());
        self.next.set_label(if PAGES[i] == "done" { "Start using Torii" } else { "Continue" });
        let first = a.full_name.split_whitespace().next().unwrap_or("").to_string();
        self.done_title.set_label(&if first.is_empty() { "You're all set".to_string() } else { format!("You're all set, {first}") });
    }
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Setup").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { w.present() } else { build(app) }
    });
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application) {
    let prov = gtk::CssProvider::new();
    prov.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("display"), &prov, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight);

    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::SlideLeftRight).transition_duration(350).vexpand(true).build();
    let back = gtk::Button::builder().label("Back").css_classes(["flat"]).build();
    let next = gtk::Button::builder().label("Continue").css_classes(["suggested-action", "pill", "pill-big"]).build();
    let dots_box = gtk::Box::builder().spacing(8).valign(gtk::Align::Center).build();
    let dots: Vec<gtk::Box> = PAGES.iter().map(|_| { let d = gtk::Box::builder().css_classes(["dot"]).build(); dots_box.append(&d); d }).collect();
    let bar = gtk::CenterBox::builder().margin_start(32).margin_end(32).margin_bottom(28).margin_top(8).build();
    bar.set_start_widget(Some(&back));
    bar.set_center_widget(Some(&dots_box));
    bar.set_end_widget(Some(&next));
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    body.append(&stack);
    body.append(&bar);
    let win = adw::ApplicationWindow::builder().application(app).title("Torii Setup").content(&body).default_width(1100).default_height(720).build();

    let ui = Rc::new(Ui {
        win, stack, back, next, bar, dots,
        you_error: label("", "error"),
        done_title: label("You're all set", "title-1"),
        a: RefCell::new(Answers::default()),
    });

    // 1. Hello
    let hello = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    hello.append(&gtk::Image::builder().file(LOGO).pixel_size(120).build());
    hello.append(&label("Hello", "hello"));
    hello.append(&label("Let's set up your new computer. It only takes a minute.", "dim-label"));
    let start = gtk::Button::builder().label("Get started").css_classes(["suggested-action", "pill", "pill-big"]).halign(gtk::Align::Center).margin_top(24).build();
    hello.append(&start);
    ui.stack.add_named(&hello, Some("hello"));
    let u = ui.clone();
    start.connect_clicked(move |_| u.go(1));

    // 2. Wi-Fi
    ui.stack.add_named(&wifi_page(&ui), Some("wifi"));

    // 3. You
    ui.stack.add_named(&you_page(&ui), Some("you"));

    // 4. Look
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
    ui.stack.add_named(&page(Some("folder-download-symbolic"), "Get some apps", "Steam and Firefox are already here. Pick anything else you want: it installs in the background once you're in. More later in Storii.", Some(group.upcast_ref())), Some("apps"));

    // 6. All set
    let done = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    done.append(&gtk::Image::builder().icon_name("emblem-ok-symbolic").pixel_size(72).css_classes(["accent"]).build());
    done.append(&ui.done_title);
    done.append(&label("Super + R opens your apps. Super + F1 opens EZCMD whenever you forget how to do something.", "dim-label"));
    let status = gtk::Box::builder().spacing(10).halign(gtk::Align::Center).margin_top(12).build();
    let spinner = gtk::Spinner::new();
    let status_text = label("", "dim-label");
    status.append(&spinner);
    status.append(&status_text);
    done.append(&status);
    ui.stack.add_named(&done, Some("done"));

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
        status_text.set_label("Setting things up…");
        let input = apply_input(&u.a.borrow());
        let (u, spinner, status_text) = (u.clone(), spinner.clone(), status_text.clone());
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || run_apply(input)).await.unwrap_or(Err("crashed".into()));
            match r {
                Ok(()) => status_text.set_label("Starting your desktop…"), // the helper restarts the login manager
                Err(e) => {
                    spinner.stop();
                    status_text.add_css_class("error");
                    status_text.set_label(&format!("Something went wrong: {e}"));
                    u.refresh();
                }
            }
        });
    });

    ui.go(0);
    ui.win.fullscreen();
    ui.win.present();
}

fn wifi_page(ui: &Rc<Ui>) -> gtk::Widget {
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    let state = label("Looking for networks…", "dim-label");
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    let pw = adw::PasswordEntryRow::builder().title("Wi-Fi password").build();
    let pw_group = adw::PreferencesGroup::new();
    pw_group.add(&pw);
    pw_group.set_visible(false);
    let rescan = gtk::Button::builder().label("Look again").css_classes(["flat"]).halign(gtk::Align::Center).build();
    content.append(&state);
    content.append(&list);
    content.append(&pw_group);
    content.append(&rescan);
    let chosen: Rc<RefCell<Option<Net>>> = Rc::default();

    let connect = {
        let (state, chosen, pw, pw_group, ui) = (state.clone(), chosen.clone(), pw.clone(), pw_group.clone(), ui.clone());
        Rc::new(move || {
            let Some(net) = chosen.borrow().clone() else { return };
            let password = pw.text().to_string();
            state.set_label(&format!("Connecting to {}…", net.ssid));
            let (state, pw_group, ui) = (state.clone(), pw_group.clone(), ui.clone());
            glib::spawn_future_local(async move {
                let ssid = net.ssid.clone();
                match gio::spawn_blocking(move || wifi_connect(&ssid, &password)).await.unwrap_or(Err("crashed".into())) {
                    Ok(()) => {
                        state.set_label(&format!("Connected to {}", net.ssid));
                        pw_group.set_visible(false);
                        ui.go(2);
                    }
                    Err(e) => state.set_label(&format!("Couldn't connect: {e}")),
                }
            });
        })
    };
    let c = connect.clone();
    pw.connect_apply(move |_| c());
    pw.set_show_apply_button(true);

    let scan = {
        let (state, list, ui, chosen, pw, pw_group, connect) = (state.clone(), list.clone(), ui.clone(), chosen.clone(), pw.clone(), pw_group.clone(), connect.clone());
        Rc::new(move || {
            let (state, list, ui, chosen, pw, pw_group, connect) = (state.clone(), list.clone(), ui.clone(), chosen.clone(), pw.clone(), pw_group.clone(), connect.clone());
            state.set_label("Looking for networks…");
            glib::spawn_future_local(async move {
                let (on, nets) = gio::spawn_blocking(|| (online(), wifi_list())).await.unwrap_or((false, vec![]));
                list.remove_all();
                list.set_visible(!nets.is_empty());
                state.set_label(match (on, nets.is_empty()) {
                    (true, _) => "You're online. You can also pick a Wi-Fi network for later.",
                    (false, true) => "No Wi-Fi found. Plug in a network cable, or set it up later.",
                    (false, false) => "Choose your Wi-Fi network",
                });
                for n in nets {
                    let row = adw::ActionRow::builder().title(glib::markup_escape_text(&n.ssid).as_str()).activatable(true).build();
                    row.add_suffix(&gtk::Image::from_icon_name(signal_icon(n.signal)));
                    if n.secure {
                        row.add_suffix(&gtk::Image::from_icon_name("system-lock-screen-symbolic"));
                    }
                    let (chosen, pw, pw_group, connect, _ui) = (chosen.clone(), pw.clone(), pw_group.clone(), connect.clone(), ui.clone());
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
    // scan when the page is first shown (not at startup: the Hello page should appear instantly)
    let s = scan.clone();
    let scanned = std::cell::Cell::new(false);
    ui.stack.connect_visible_child_name_notify(move |st| {
        if st.visible_child_name().as_deref() == Some("wifi") && !scanned.replace(true) {
            s();
        }
    });
    page(Some("network-wireless-symbolic"), "Get online", "", Some(content.upcast_ref()))
}

fn you_page(ui: &Rc<Ui>) -> gtk::Widget {
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).build();
    let avatar = adw::Avatar::new(112, None, true);
    let photo = gtk::Button::builder().label("Choose a photo").css_classes(["flat"]).halign(gtk::Align::Center).build();
    let name = adw::EntryRow::builder().title("Your name").build();
    let user = adw::EntryRow::builder().title("Account name").build();
    let pw = adw::PasswordEntryRow::builder().title("Password").build();
    let confirm = adw::PasswordEntryRow::builder().title("Password again").build();
    let group = adw::PreferencesGroup::new();
    for r in [name.upcast_ref::<gtk::Widget>(), user.upcast_ref(), pw.upcast_ref(), confirm.upcast_ref()] {
        group.add(r);
    }
    content.append(&avatar);
    content.append(&photo);
    content.append(&group);
    content.append(&ui.you_error);

    // account name follows the full name until it's edited by hand
    let user_edited = Rc::new(std::cell::Cell::new(false));
    let (u, av, user_row, edited) = (ui.clone(), avatar.clone(), user.clone(), user_edited.clone());
    name.connect_changed(move |e| {
        let full = e.text().to_string();
        av.set_text(Some(&full));
        u.a.borrow_mut().full_name = full.clone();
        if !edited.get() {
            user_row.set_text(&suggest_user(&full));
        }
        u.refresh();
    });
    let (u, edited, name_row) = (ui.clone(), user_edited.clone(), name.clone());
    user.connect_changed(move |e| {
        let t = e.text().to_string();
        if t != suggest_user(&name_row.text()) { edited.set(true) }
        u.a.borrow_mut().user = t;
        u.refresh();
    });
    let u = ui.clone();
    pw.connect_changed(move |e| { u.a.borrow_mut().password = e.text().to_string(); u.refresh(); });
    let u = ui.clone();
    confirm.connect_changed(move |e| { u.a.borrow_mut().confirm = e.text().to_string(); u.refresh(); });

    let u = ui.clone();
    photo.connect_clicked(move |_| {
        let f = gtk::FileFilter::new();
        f.set_name(Some("Pictures"));
        for m in ["image/png", "image/jpeg", "image/webp"] { f.add_mime_type(m) }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&f);
        let dialog = gtk::FileDialog::builder().title("Choose a photo").filters(&filters).build();
        let (u, av) = (u.clone(), avatar.clone());
        dialog.open(Some(&u.win.clone()), gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else { return };
            if let (Ok(tex), Some(path)) = (gdk::Texture::from_file(&file), file.path()) {
                av.set_custom_image(Some(&tex));
                u.a.borrow_mut().photo = Some(path.to_string_lossy().into_owned());
            }
        });
    });
    page(None, "Create your account", "This is how you'll sign in to Torii.", Some(content.upcast_ref()))
}

fn look_page(ui: &Rc<Ui>) -> gtk::Widget {
    let row = gtk::Box::builder().spacing(24).halign(gtk::Align::Center).build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (name, dark) in [("Light", false), ("Dark", true)] {
        let inner = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
        inner.append(&gtk::Box::builder().css_classes(["tile", if dark { "dark" } else { "light" }]).build());
        inner.append(&gtk::Label::new(Some(name)));
        let b = gtk::ToggleButton::builder().child(&inner).css_classes(["flat", "look"]).active(!dark).build();
        if let Some(f) = &first { b.set_group(Some(f)) } else { first = Some(b.clone()) }
        let u = ui.clone();
        b.connect_toggled(move |b| {
            if !b.is_active() { return }
            u.a.borrow_mut().dark = dark;
            // preview it right here
            adw::StyleManager::default().set_color_scheme(if dark { adw::ColorScheme::ForceDark } else { adw::ColorScheme::ForceLight });
        });
        row.append(&b);
    }
    page(Some("applications-graphics-symbolic"), "Choose your look", "You can change it any time.", Some(row.upcast_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_names() {
        assert_eq!(suggest_user("Alex Smith"), "alex");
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
