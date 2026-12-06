//! EZCMD: Torii's "I forgot the command" app.
//!
//! Browse commands by topic, search, copy, run the safe example right here, rank up.
//! "Make it yours" teaches ricing: backups, wallpaper, the Hyprland config, dotfiles.
//! Shares data + progress with the terminal version (`ezcmd --cli`).
//! GTK4 + libadwaita, limited to what Debian 13 ships (GTK 4.18, libadwaita 1.7).

use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const RICE: &str = "Make it yours";
const CSS: &str = r#"
/* Torii accent: the slate blue of the torii photo (sea + sky) */
@define-color accent_bg_color #5e81ac;
@define-color accent_color #4c6f99;
@define-color accent_fg_color #ffffff;
window { font-size: 11pt; }
.cmd { font-family: monospace; font-size: 1.2em; font-weight: bold; }
.levelpill { font-size: 0.8em; padding: 1px 8px; border-radius: 99px;
        background: alpha(@accent_bg_color, 0.15); color: @accent_color; }
.tried { color: @success_color; font-weight: bold; font-size: 0.85em; }
.picture { font-style: italic; opacity: 0.85; }
.output { font-family: monospace; font-size: 0.9em; padding: 10px;
          background: alpha(@view_fg_color, 0.06); border-radius: 8px; }
.cmdcard { padding: 16px 18px; }
.rank { font-weight: bold; }
.hero { font-size: 1.3em; font-weight: bold; }
"#;

#[derive(Clone)]
struct Entry {
    level: String,
    cat: String,
    cmd: String,
    what: String,
    pic: String,
    tryit: String,
}

// ---------- paths + data (same files as the terminal version) ----------
fn home() -> PathBuf {
    glib::home_dir()
}
fn share() -> PathBuf {
    std::env::var_os("TORII_SHARE").map(PathBuf::from).unwrap_or_else(|| "/usr/share/torii".into())
}
fn state_dir() -> PathBuf {
    glib::user_data_dir().join("torii")
}
fn tried_file() -> PathBuf {
    state_dir().join("ezcmd-tried")
}
fn hypr() -> PathBuf {
    home().join(".config/hypr")
}

fn parse_entries(text: &str) -> Vec<Entry> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split("@@").collect();
            (f.len() >= 6).then(|| Entry {
                level: f[0].into(),
                cat: f[1].into(),
                cmd: f[2].into(),
                what: f[3].into(),
                pic: f[4].into(),
                tryit: f[5].into(),
            })
        })
        .collect()
}

fn tried_set() -> HashSet<String> {
    std::fs::read_to_string(tried_file())
        .map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

fn rank_for(n: usize) -> &'static str {
    // same ranks as the terminal version
    match n {
        40.. => "Galactic Genius",
        25.. => "Certified Genius",
        10.. => "Mad Scientist",
        3.. => "Lab Assistant",
        _ => "Fresh Intern",
    }
}

fn level_name(l: &str) -> &'static str {
    match l {
        "1" => "starter",
        "2" => "builder",
        _ => "power move",
    }
}

fn cat_icon(name: &str) -> &'static str {
    // symbolic icons that ship with GTK/Adwaita
    match name {
        RICE => "applications-graphics-symbolic",
        "Look around" => "find-location-symbolic",
        "Files" => "folder-symbolic",
        "Search" => "system-search-symbolic",
        "Power moves" => "starred-symbolic",
        "Network" => "network-wireless-symbolic",
        "Software" => "system-software-install-symbolic",
        "Torii" => "emblem-system-symbolic",
        "System" | "Your computer" => "computer-symbolic",
        "Gaming" => "input-gaming-symbolic",
        _ => "utilities-terminal-symbolic",
    }
}

fn praise() -> String {
    let lines: Vec<String> = std::fs::read_to_string(share().join("ezcmd/praise.txt"))
        .map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect())
        .unwrap_or_default();
    if lines.is_empty() {
        return "Genius move.".into();
    }
    lines[glib::random_int_range(0, lines.len() as i32) as usize].clone()
}

/// Start a program detached from the app (terminal, editor...). A thread reaps it.
fn spawn(argv: &[&str]) {
    use std::os::unix::process::CommandExt;
    let mut c = std::process::Command::new(argv[0]);
    c.args(&argv[1..]).process_group(0).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let (s, d) = (e.path(), dst.join(e.file_name()));
        if e.file_type()?.is_dir() {
            copy_dir(&s, &d)?;
        } else {
            std::fs::copy(&s, &d)?;
        }
    }
    Ok(())
}

/// Point the config's `swaybg -i <path>` at a new picture. Returns false if no swaybg line exists.
fn set_swaybg_path(conf: &str, new_path: &str) -> Option<String> {
    let key = "swaybg -i ";
    let start = conf.find(key)? + key.len();
    let end = conf[start..].find([' ', '"', '\'']).map(|i| start + i).unwrap_or(conf.len());
    Some(format!("{}{}{}", &conf[..start], new_path, &conf[end..]))
}

/// `torii-drivers --status` prints {"text":"...","tooltip":"..."}: pull one field out.
fn json_field(json: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\":\"");
    let start = json.find(&k)? + k.len();
    let end = json[start..].find('"')? + start;
    Some(json[start..end].to_string()).filter(|s| !s.is_empty())
}

// ---------- the app ----------
struct Ui {
    entries: Vec<Entry>,
    win: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    split: adw::NavigationSplitView,
    search: gtk::SearchEntry,
    cat_list: gtk::ListBox,
    content_title: adw::WindowTitle,
    content_page: adw::NavigationPage,
    scroller: gtk::ScrolledWindow,
    banner: adw::Banner,
    rank_label: gtk::Label,
    rank_sub: gtk::Label,
    rank_bar: gtk::LevelBar,
}

type App = Rc<RefCell<Option<Rc<Ui>>>>;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Ezcmd").build();
    let holder: App = Rc::new(RefCell::new(None));
    app.connect_activate(move |app| {
        if let Some(ui) = holder.borrow().as_ref() {
            ui.win.present();
            return;
        }
        let ui = build(app);
        *holder.borrow_mut() = Some(ui);
    });
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application) -> Rc<Ui> {
    let prov = gtk::CssProvider::new();
    prov.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().expect("display"),
        &prov,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let entries = parse_entries(&std::fs::read_to_string(share().join("ezcmd/commands.dat")).unwrap_or_default());
    let mut cats: Vec<String> = Vec::new();
    for e in &entries {
        if !cats.contains(&e.cat) {
            cats.push(e.cat.clone());
        }
    }

    let win = adw::ApplicationWindow::builder().application(app).title("EZCMD").default_width(1000).default_height(680).build();
    let toasts = adw::ToastOverlay::new();
    let split = adw::NavigationSplitView::builder().min_sidebar_width(230.0).max_sidebar_width(280.0).build();

    // --- sidebar: search, topics, rank card ---
    let side_tv = adw::ToolbarView::new();
    let side_hb = adw::HeaderBar::new();
    side_hb.set_title_widget(Some(&adw::WindowTitle::new("EZCMD", "forgot a command? normal.")));
    side_tv.add_top_bar(&side_hb);
    let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_start(8).margin_end(8).margin_top(4).build();
    let search = gtk::SearchEntry::builder().placeholder_text("Search: copy, wifi, update...").build();
    side.append(&search);
    let cat_list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).vexpand(true).build();
    for name in std::iter::once(RICE.to_string()).chain(cats.iter().cloned()) {
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&name);
        let h = gtk::Box::builder().spacing(10).margin_top(6).margin_bottom(6).margin_start(6).build();
        h.append(&gtk::Image::from_icon_name(cat_icon(&name)));
        h.append(&gtk::Label::builder().label(&name).xalign(0.0).build());
        row.set_child(Some(&h));
        cat_list.append(&row);
    }
    let sw = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&cat_list).build();
    side.append(&sw);
    let rank_card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["card"]).margin_bottom(10).margin_top(4).build();
    let inner = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).margin_start(12).margin_end(12).margin_top(10).margin_bottom(10).build();
    let rank_label = gtk::Label::builder().xalign(0.0).css_classes(["rank"]).build();
    let rank_sub = gtk::Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let rank_bar = gtk::LevelBar::builder().min_value(0.0).max_value(1.0).build();
    inner.append(&rank_label);
    inner.append(&rank_bar);
    inner.append(&rank_sub);
    rank_card.append(&inner);
    side.append(&rank_card);
    side_tv.set_content(Some(&side));
    split.set_sidebar(Some(&adw::NavigationPage::new(&side_tv, "EZCMD")));

    // --- content: title, drivers banner, scrolling cards ---
    let tv = adw::ToolbarView::new();
    let hb = adw::HeaderBar::new();
    let content_title = adw::WindowTitle::new("", "");
    hb.set_title_widget(Some(&content_title));
    tv.add_top_bar(&hb);
    let banner = adw::Banner::new("");
    banner.connect_button_clicked(|_| spawn(&["foot", "-e", "sh", "-c", "torii-drivers; echo; read -p 'Press Enter to close' x"]));
    tv.add_top_bar(&banner);
    let scroller = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).build();
    tv.set_content(Some(&scroller));
    let content_page = adw::NavigationPage::new(&tv, "Commands");
    split.set_content(Some(&content_page));

    toasts.set_child(Some(&split));
    win.set_content(Some(&toasts));
    // narrow window: sidebar and content become two pages
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 640sp").expect("breakpoint"));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    win.add_breakpoint(bp);

    let ui = Rc::new(Ui {
        entries,
        win,
        toasts,
        split,
        search,
        cat_list,
        content_title,
        content_page,
        scroller,
        banner,
        rank_label,
        rank_sub,
        rank_bar,
    });

    let u = ui.clone();
    ui.cat_list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            show_category(&u, &row.widget_name());
        }
    });
    let u = ui.clone();
    ui.search.connect_search_changed(move |s| on_search(&u, &s.text()));

    update_rank(&ui);
    ui.win.present();
    ui.cat_list.select_row(ui.cat_list.row_at_index(0).as_ref());
    check_drivers(&ui);
    ui
}

fn show(ui: &Rc<Ui>, title: &str, subtitle: &str, widgets: Vec<gtk::Widget>) {
    ui.content_title.set_title(title);
    ui.content_title.set_subtitle(subtitle);
    ui.content_page.set_title(title);
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    for w in widgets {
        col.append(&w);
    }
    let clamp = adw::Clamp::builder().maximum_size(760).margin_start(16).margin_end(16).margin_top(12).margin_bottom(24).child(&col).build();
    ui.scroller.set_child(Some(&clamp));
    ui.scroller.vadjustment().set_value(0.0);
}

fn show_category(ui: &Rc<Ui>, name: &str) {
    if !ui.search.text().is_empty() {
        ui.search.set_text("");
    }
    if name == RICE {
        show(ui, RICE, "your desktop, your rules", rice_cards(ui));
    } else {
        let cards: Vec<gtk::Widget> = ui.entries.iter().filter(|e| e.cat == name).map(|e| cmd_card(ui, e).upcast()).collect();
        show(ui, name, &format!("{} commands", cards.len()), cards);
    }
    ui.split.set_show_content(true);
}

fn on_search(ui: &Rc<Ui>, text: &str) {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        if let Some(row) = ui.cat_list.selected_row() {
            show_category(ui, &row.widget_name());
        }
        return;
    }
    let hits: Vec<gtk::Widget> = ui
        .entries
        .iter()
        .filter(|e| format!("{} {} {}", e.cmd, e.what, e.cat).to_lowercase().contains(&q))
        .map(|e| cmd_card(ui, e).upcast())
        .collect();
    let title = format!("“{q}”");
    if hits.is_empty() {
        let sp = adw::StatusPage::builder()
            .icon_name("system-search-symbolic")
            .title("Nothing yet")
            .description("Try a simpler word, like “copy”, “folder” or “wifi”.")
            .build();
        show(ui, &title, "", vec![sp.upcast()]);
    } else {
        let n = hits.len();
        show(ui, &title, &format!("{n} found"), hits);
    }
}

// ---------- command card ----------
fn cmd_card(ui: &Rc<Ui>, e: &Entry) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "cmdcard"]).build();
    let top = gtk::Box::builder().spacing(8).build();
    top.append(&gtk::Label::builder().label(&e.cmd).xalign(0.0).selectable(true).css_classes(["cmd"]).hexpand(true).wrap(true).build());
    top.append(&gtk::Label::builder().label(level_name(&e.level)).css_classes(["levelpill"]).valign(gtk::Align::Center).build());
    let tried = gtk::Label::builder().label("✓ tried").css_classes(["tried"]).valign(gtk::Align::Center).visible(tried_set().contains(&e.cmd)).build();
    top.append(&tried);
    card.append(&top);
    card.append(&gtk::Label::builder().label(&e.what).xalign(0.0).wrap(true).build());
    card.append(&gtk::Label::builder().label(format!("💡 {}", e.pic)).xalign(0.0).wrap(true).css_classes(["picture"]).build());

    let out = gtk::Label::builder().xalign(0.0).yalign(0.0).selectable(true).wrap(true).css_classes(["output"]).visible(false).build();
    let btns = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    let copy = gtk::Button::builder().label("Copy").css_classes(["flat"]).tooltip_text("Copy the command, then paste it in a terminal").build();
    let (u, cmd) = (ui.clone(), e.cmd.clone());
    copy.connect_clicked(move |_| copy_text(&u, &cmd));
    btns.append(&copy);
    if e.tryit != "-" {
        let run = gtk::Button::builder()
            .label("Try it")
            .css_classes(["suggested-action", "pill"])
            .tooltip_text(format!("Runs a safe example:  {}", e.tryit))
            .build();
        let (u, e2, out2, tried2) = (ui.clone(), e.clone(), out.clone(), tried.clone());
        run.connect_clicked(move |b| try_it(&u, &e2, &out2, &tried2, b));
        btns.append(&run);
    } else {
        btns.append(&gtk::Label::builder().label("best tried live in a terminal").css_classes(["dim-label", "caption"]).build());
    }
    card.append(&btns);
    card.append(&out);
    card
}

fn copy_text(ui: &Rc<Ui>, text: &str) {
    ui.win.clipboard().set_text(text);
    toast(ui, "Copied! Paste it in a terminal with Ctrl+Shift+V");
}

fn toast(ui: &Rc<Ui>, text: &str) {
    ui.toasts.add_toast(adw::Toast::builder().title(text).timeout(3).build());
}

fn try_it(ui: &Rc<Ui>, e: &Entry, out: &gtk::Label, tried_label: &gtk::Label, button: &gtk::Button) {
    button.set_sensitive(false);
    out.set_visible(true);
    out.set_label(&format!("$ {}\n…", e.tryit));
    let proc = match gio::Subprocess::newv(
        &["bash".as_ref(), "-c".as_ref(), std::ffi::OsStr::new(&e.tryit)],
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE,
    ) {
        Ok(p) => p,
        Err(err) => {
            out.set_label(&format!("$ {}\n{}", e.tryit, err.message()));
            button.set_sensitive(true);
            return;
        }
    };
    let (u, e, out, tried_label, button, p) = (ui.clone(), e.clone(), out.clone(), tried_label.clone(), button.clone(), proc.clone());
    proc.communicate_utf8_async(None, None::<&gio::Cancellable>, move |res| {
        button.set_sensitive(true);
        let stdout = match res {
            Ok((o, _)) => o.map(|s| s.to_string()).unwrap_or_default(),
            Err(err) => {
                out.set_label(&format!("$ {}\n{}", e.tryit, err.message()));
                return;
            }
        };
        let mut text = stdout.trim_end().to_string();
        if text.len() > 4000 {
            let cut = (0..=4000).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
            text.truncate(cut);
            text.push_str("\n…");
        }
        out.set_label(&if text.is_empty() { format!("$ {}\n(done, no output)", e.tryit) } else { format!("$ {}\n{}", e.tryit, text) });
        if p.is_successful() {
            let before = rank_for(tried_set().len());
            let _ = std::fs::create_dir_all(state_dir());
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(tried_file()) {
                let _ = writeln!(f, "{}", e.cmd);
            }
            let after = rank_for(tried_set().len());
            tried_label.set_visible(true);
            update_rank(&u);
            toast(&u, &if after != before { format!("⭐ RANK UP: {after}!") } else { praise() });
        } else {
            toast(&u, "That one errored here. Errors are just feedback: try another!");
        }
    });
}

fn update_rank(ui: &Rc<Ui>) {
    let (n, total) = (tried_set().len(), ui.entries.len());
    ui.rank_label.set_label(rank_for(n));
    ui.rank_sub.set_label(&format!("{n} of {total} commands tried"));
    ui.rank_bar.set_value((n as f64 / total.max(1) as f64).min(1.0));
}

// ---------- drivers banner (torii-drivers --status) ----------
fn check_drivers(ui: &Rc<Ui>) {
    let Ok(proc) = gio::Subprocess::newv(&["torii-drivers".as_ref(), "--status".as_ref()], gio::SubprocessFlags::STDOUT_PIPE) else {
        return; // not on Torii (no torii-drivers): no banner
    };
    let u = ui.clone();
    proc.communicate_utf8_async(None, None::<&gio::Cancellable>, move |res| {
        let Ok((Some(out), _)) = res else { return };
        if let Some(text) = json_field(&out, "text") {
            u.banner.set_title(&json_field(&out, "tooltip").unwrap_or(text));
            u.banner.set_button_label(Some("Set up"));
            u.banner.set_revealed(true);
        }
    });
}

// ---------- "Make it yours": ricing ----------
fn rice_card(title: &str, body: &str, button: Option<(&str, Box<dyn Fn() + 'static>)>, icon: &str) -> gtk::Widget {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "cmdcard"]).build();
    let top = gtk::Box::builder().spacing(10).build();
    top.append(&gtk::Image::from_icon_name(icon));
    top.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["heading"]).hexpand(true).build());
    card.append(&top);
    card.append(&gtk::Label::builder().label(body).xalign(0.0).wrap(true).use_markup(true).build());
    if let Some((label, action)) = button {
        let b = gtk::Button::builder().label(label).css_classes(["suggested-action", "pill"]).halign(gtk::Align::End).build();
        b.connect_clicked(move |_| action());
        card.append(&b);
    }
    card.upcast()
}

fn rice_cards(ui: &Rc<Ui>) -> Vec<gtk::Widget> {
    let hero = gtk::Label::builder()
        .label("Ricing = making your desktop look and feel exactly how YOU want.")
        .xalign(0.0)
        .wrap(true)
        .css_classes(["hero"])
        .build();
    let sub = gtk::Label::builder()
        .label("Nothing here can break Torii: back up first, experiment freely, restore if you don't like it. Every legendary setup started as a default one.")
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let (u1, u2, u3, u4, u5, u6, u7) = (ui.clone(), ui.clone(), ui.clone(), ui.clone(), ui.clone(), ui.clone(), ui.clone());
    vec![
        hero.upcast(),
        sub.upcast(),
        rice_card(
            "1 · Save a backup of your look",
            "Copies your whole desktop config to a dated folder in your home. Do this before big experiments.",
            Some(("Back up now", Box::new(move || backup(&u1)))),
            "document-save-symbolic",
        ),
        rice_card(
            "2 · Change the wallpaper",
            "Pick any picture. EZCMD copies it to <tt>~/.config/hypr/</tt> and updates your config.",
            Some(("Choose a picture…", Box::new(move || pick_wallpaper(&u2)))),
            "image-x-generic-symbolic",
        ),
        rice_card(
            "3 · Edit your desktop config",
            "Everything about the look lives in <tt>~/.config/hypr/hyprland.lua</tt>: gaps, colors, corners, blur, \
             animations, keys. Change a number, save with <b>Ctrl+O</b>, and Hyprland updates <i>instantly</i>. \
             Try <tt>rounding = 10</tt> → <tt>20</tt> first. The launcher's look is in <tt>~/.config/rofi/config.rasi</tt>.",
            Some((
                "Open the config",
                Box::new(|| {
                    let p = hypr().join("hyprland.lua");
                    spawn(&["foot", "-e", "nano", &p.to_string_lossy()]);
                }),
            )),
            "document-edit-symbolic",
        ),
        rice_card(
            "4 · Add a top bar",
            "Stock Hyprland has no bar, so the screen is all yours. Want one? <tt>sudo apt install waybar</tt>, then \
             add <tt>hl.exec_cmd(\"waybar\")</tt> to the start section of your config. Its look is set in \
             <tt>~/.config/waybar/style.css</tt>.",
            Some(("Copy the install command", Box::new(move || copy_text(&u3, "sudo apt install waybar")))),
            "view-app-grid-symbolic",
        ),
        rice_card(
            "5 · What are dotfiles?",
            "Your whole look is a handful of plain text files in <tt>~/.config</tt>: one folder per app \
             (<tt>hypr</tt>, <tt>rofi</tt>, …). They're called <i>dotfiles</i> because the old ones start with a dot, \
             like <tt>~/.bashrc</tt>, which hides them. Since they're just text, people share their setups on GitHub \
             and anyone can copy them.",
            None,
            "folder-documents-symbolic",
        ),
        rice_card(
            "6 · Borrow someone else's setup",
            "Back up first (card 1). Read the setup's README, then copy <b>one folder at a time</b> into \
             <tt>~/.config</tt> so you know what changed what. Most setups are made for Arch Linux: their install \
             scripts won't run on Torii, but the config files usually do. If something breaks, restore (card 8).",
            Some((
                "Browse Hyprland setups",
                Box::new(move || gtk::UriLauncher::new("https://github.com/topics/hyprland-dotfiles").launch(Some(&u6.win), None::<&gio::Cancellable>, |_| {})),
            )),
            "system-search-symbolic",
        ),
        rice_card(
            "Showcase · Iridium Shell",
            "A full desktop shell built on Quickshell: island bar, control center, launcher, lockscreen, \
             wallpaper picker, gaming panel and built-in apps. Made by <b>Sarods2D</b>, free under the MIT license.",
            Some((
                "See Iridium Shell",
                Box::new(move || gtk::UriLauncher::new("https://github.com/sarodscommits/IridumShell-IridiumDots").launch(Some(&u7.win), None::<&gio::Cancellable>, |_| {})),
            )),
            "starred-symbolic",
        ),
        rice_card(
            "7 · Get ideas",
            "The Hyprland wiki explains every setting with examples. Search “hyprland rice” for screenshots and \
             dotfiles to borrow from.",
            Some((
                "Open the Hyprland wiki",
                Box::new(move || gtk::UriLauncher::new("https://wiki.hypr.land").launch(Some(&u4.win), None::<&gio::Cancellable>, |_| {})),
            )),
            "help-browser-symbolic",
        ),
        rice_card(
            "8 · Undo: restore the newest backup",
            "Didn't like where it went? Puts your last backup back.",
            Some(("Restore backup", Box::new(move || restore(&u5)))),
            "edit-undo-symbolic",
        ),
    ]
}

fn backups() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(home())
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rice-backup-"))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

const RICE_DIRS: [&str; 4] = ["hypr", "rofi", "waybar", "quickshell"];

fn backup(ui: &Rc<Ui>) {
    let name = glib::DateTime::now_local()
        .and_then(|d| d.format("rice-backup-%Y-%m-%d_%H%M%S"))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "rice-backup".into());
    let dest = home().join(&name);
    let mut ok = true;
    for part in RICE_DIRS {
        let src = home().join(".config").join(part);
        if src.is_dir() {
            ok &= copy_dir(&src, &dest.join(part)).is_ok();
        }
    }
    toast(ui, &if ok { format!("Saved to ~/{name}  ·  Now go wild, genius.") } else { "Couldn't save the whole backup (disk full?)".into() });
}

fn restore(ui: &Rc<Ui>) {
    let Some(last) = backups().pop() else {
        toast(ui, "No backup yet: use “Back up now” first.");
        return;
    };
    for part in RICE_DIRS {
        if last.join(part).is_dir() {
            let _ = copy_dir(&last.join(part), &home().join(".config").join(part));
        }
    }
    toast(ui, &format!("Restored ~/{}. Hyprland reloads by itself.", last.file_name().unwrap_or_default().to_string_lossy()));
}

fn pick_wallpaper(ui: &Rc<Ui>) {
    let filt = gtk::FileFilter::new();
    filt.set_name(Some("Pictures"));
    for m in ["image/png", "image/jpeg", "image/webp"] {
        filt.add_mime_type(m);
    }
    let store = gio::ListStore::new::<gtk::FileFilter>();
    store.append(&filt);
    let dlg = gtk::FileDialog::builder().title("Pick a wallpaper").filters(&store).build();
    let u = ui.clone();
    dlg.open(Some(&ui.win), None::<&gio::Cancellable>, move |res| {
        let Some(src) = res.ok().and_then(|f| f.path()) else { return }; // cancelled
        let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "jpg".into());
        let dest = hypr().join(format!("wallpaper.{ext}"));
        if std::fs::copy(&src, &dest).is_err() {
            toast(&u, "Couldn't copy that picture.");
            return;
        }
        let conf = hypr().join("hyprland.lua");
        if let Some(new) = std::fs::read_to_string(&conf).ok().and_then(|t| set_swaybg_path(&t, &dest.to_string_lossy())) {
            let _ = std::fs::write(&conf, new);
        }
        let _ = std::process::Command::new("pkill").args(["-x", "swaybg"]).status();
        spawn(&["swaybg", "-i", &dest.to_string_lossy(), "-m", "fill"]);
        toast(&u, "New wallpaper! It stays after a restart too.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entries_and_skips_comments() {
        let e = parse_entries("# c\n\n1@@Files@@ls@@List@@Fridge@@ls /usr\nbroken@@line\n");
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].cmd, "ls");
        assert_eq!(e[0].tryit, "ls /usr");
    }

    #[test]
    fn ranks_match_cli() {
        assert_eq!(rank_for(0), "Fresh Intern");
        assert_eq!(rank_for(3), "Lab Assistant");
        assert_eq!(rank_for(10), "Mad Scientist");
        assert_eq!(rank_for(25), "Certified Genius");
        assert_eq!(rank_for(99), "Galactic Genius");
    }

    #[test]
    fn swaps_wallpaper_path() {
        let c = "hl.exec_cmd(\"swaybg -i /usr/share/torii/branding/wallpaper.jpg -m fill\")";
        assert_eq!(set_swaybg_path(c, "/h/w.png").unwrap(), "hl.exec_cmd(\"swaybg -i /h/w.png -m fill\")");
        assert!(set_swaybg_path("no bg here", "/x").is_none());
    }

    #[test]
    fn reads_driver_status_json() {
        let j = r#"{"text":"⚡ Finish NVIDIA setup","tooltip":"One more step."}"#;
        assert_eq!(json_field(j, "tooltip").as_deref(), Some("One more step."));
        assert!(json_field(r#"{"text":""}"#, "text").is_none());
    }
}
