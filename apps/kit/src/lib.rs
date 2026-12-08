//! Torii's shared look (an unslop pass: github.com/heydamir/unslop, CC BY 4.0 by Damir Sokolovsky) and the
//! few helpers every Torii app repeats. Frosted glass (Prism-style shell), colors from the wallpaper (Decorii), dark first.
use adw::prelude::*;
use gtk::{gdk, glib};
use std::process::{Command, Stdio};

const CSS: &str = r#"
@define-color accent_bg_color #4c6f99;
@define-color accent_color #3f5f86;
@define-color accent_fg_color #ffffff;
@define-color window_bg_color #f5f7fa;
@define-color window_fg_color #111827;
@define-color view_bg_color #ffffff;
@define-color card_bg_color #ffffff;
@define-color headerbar_bg_color #f5f7fa;
@define-color sidebar_bg_color #eef1f5;
@define-color success_color #16a34a;
@define-color error_color #dc2626;

/* ---- frosted glass shell: the window is see-through, Hyprland blurs what's behind it ---- */
window.torii, window.torii.background { background: transparent; }
.torii-bg {
  background-color: alpha(@window_bg_color, 0.66);
  background-image:
    radial-gradient(circle at 12% 0%, alpha(@accent_bg_color, 0.22), transparent 46%),
    radial-gradient(circle at 92% 108%, alpha(@accent_bg_color, 0.16), transparent 52%);
}
.side {
  margin: 10px 0 10px 10px; padding: 14px 10px 10px 10px; border-radius: 18px;
  background: alpha(@window_fg_color, 0.045); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.07);
}
.brand { margin: 2px 8px 14px 8px; }
.brand-name { font-size: 19px; font-weight: 700; color: @accent_color; }
.brand-tag { font-size: 10px; font-weight: 600; letter-spacing: 1.6px; color: alpha(@window_fg_color, 0.50); }
.nav-label { font-size: 10.5px; font-weight: 700; letter-spacing: 1.4px; color: alpha(@window_fg_color, 0.42);
             margin: 14px 12px 6px 12px; }
list.nav, list.nav > row { background: transparent; }
list.nav > row { border-radius: 10px; padding: 8px 12px; margin: 1px 0; min-height: 0; }
list.nav > row:hover { background: alpha(@window_fg_color, 0.06); }
list.nav > row:selected { background: alpha(@accent_bg_color, 0.20); box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.32); }
list.nav > row:selected image { color: @accent_color; }
list.nav > row label.nav-text { font-size: 14px; }
list.nav > row:selected label.nav-text { font-weight: 600; }
.count { font-size: 11px; color: alpha(@window_fg_color, 0.50); }
.side-foot { margin: 8px 4px 2px 4px; padding-top: 12px; border-top: 1px solid alpha(@window_fg_color, 0.08); }
.topbar { padding: 10px 14px 6px 18px; }
.topbar windowcontrols button { min-width: 26px; min-height: 26px; }
entry.pill, .pill-search { border-radius: 999px; min-height: 38px; padding: 0 14px; background: alpha(@window_fg_color, 0.06);
  box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.09); }
entry.pill:focus-within { box-shadow: inset 0 0 0 2px alpha(@accent_bg_color, 0.70); }
button.chip { border-radius: 999px; padding: 4px 14px; min-height: 30px; font-weight: 500; font-size: 13px;
  background: transparent; color: alpha(@window_fg_color, 0.70); }
button.chip:hover { background: alpha(@window_fg_color, 0.06); }
button.chip:checked { background: alpha(@window_fg_color, 0.12); color: @window_fg_color;
  box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.14); }
button.glass-btn { border-radius: 999px; padding: 0 16px; min-height: 36px; font-weight: 500;
  background: alpha(@window_fg_color, 0.06); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.12); }
button.glass-btn:hover { background: alpha(@window_fg_color, 0.11); }
button.accent-btn { border-radius: 999px; padding: 0 22px; min-height: 38px; font-weight: 600;
  background-image: linear-gradient(135deg, shade(@accent_bg_color, 1.10), shade(@accent_bg_color, 0.86));
  color: @accent_fg_color; box-shadow: 0 6px 18px alpha(@accent_bg_color, 0.35); }
button.accent-btn:hover { background-image: linear-gradient(135deg, shade(@accent_bg_color, 1.20), @accent_bg_color); }
button.accent-btn:disabled { opacity: 0.6; }
.page-head { margin: 8px 0 18px 0; }
.page-head-title { font-size: 30px; font-weight: 700; }
.page-head-sub { font-size: 14px; color: alpha(@window_fg_color, 0.58); }
.glass { border-radius: 16px; background: alpha(@window_fg_color, 0.05); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.08); }
.tile { border-radius: 16px; padding: 14px; background: alpha(@window_fg_color, 0.05);
  box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.07); transition: background 150ms, box-shadow 150ms; }
button.tile:hover, .tile.hover:hover { background: alpha(@window_fg_color, 0.09); box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.45); }
.badge-live { font-size: 11px; font-weight: 600; padding: 2px 9px; border-radius: 999px; color: #b7f7c9;
  background: alpha(black, 0.45); }
.badge-soft { font-size: 11px; font-weight: 600; padding: 2px 9px; border-radius: 999px;
  background: alpha(@accent_bg_color, 0.18); color: @accent_color; }

/* ---- settings cards (Tunii, Mendii, Gamii): rounded glass groups, quiet rows ---- */
preferencespage > scrolledwindow > viewport > clamp > box { margin-top: 6px; }
preferencesgroup > box > label.title, preferencesgroup .heading { font-size: 12px; font-weight: 700; letter-spacing: 1.2px; }
list.boxed-list, preferencesgroup list.boxed-list {
  border-radius: 16px; background: alpha(@window_fg_color, 0.045); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.08); }
list.boxed-list > row { background: transparent; min-height: 58px; }
list.boxed-list > row:not(:last-child) { border-bottom: 1px solid alpha(@window_fg_color, 0.06); }
list.boxed-list > row.activatable:hover { background: alpha(@window_fg_color, 0.04); }
switch { border-radius: 999px; }
switch:checked { background: @accent_bg_color; }
scale trough { min-height: 6px; border-radius: 999px; background: alpha(@window_fg_color, 0.10); }
scale highlight { border-radius: 999px; background: @accent_bg_color; }
scale slider { min-width: 18px; min-height: 18px; background: @window_fg_color; box-shadow: 0 2px 6px alpha(black, 0.35); }
toast { border-radius: 999px; }

/* GTK bolds every label inside a button: keep descriptions regular */
button label.fine, button label.body, button label.count, button label.lead { font-weight: 400; }
button label.section-title, button label.heading { font-weight: 600; }

/* ---- shared text ---- */
.page-title { font-size: 32px; font-weight: 600; }
.heading { font-weight: 600; }
statuspage > scrolledwindow > viewport > box > clamp > box > label.title,
statuspage > scrolledwindow > viewport > box > clamp > box > .title,
statuspage .title-1 { font-weight: 600; }
.section-title { font-size: 18px; font-weight: 600; }
.lead { font-size: 17px; color: alpha(@window_fg_color, 0.68); }
.body { font-size: 15px; color: alpha(@window_fg_color, 0.80); }
.fine { font-size: 13px; color: alpha(@window_fg_color, 0.58); }
.mono { font-family: monospace; font-size: 12px; }
.primary { min-height: 44px; min-width: 176px; padding: 0 20px; border-radius: 999px; font-weight: 600; font-size: 15px; }
.secondary { min-height: 36px; padding: 0 16px; border-radius: 999px; font-weight: 500;
             background: alpha(@window_fg_color, 0.06); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.10); }
.secondary:hover { background: alpha(@window_fg_color, 0.10); }
.secondary.big { min-height: 44px; padding: 0 20px; font-size: 15px; }
.text-btn { font-size: 14px; font-weight: 500; color: @accent_color; padding: 4px 8px; min-height: 0; }
.keycap { font-family: monospace; font-size: 12px; padding: 2px 8px; border-radius: 6px; background: alpha(@window_fg_color, 0.08);
          box-shadow: inset 0 -1px 0 alpha(@window_fg_color, 0.16), 0 0 0 1px alpha(@window_fg_color, 0.08); }
.code { font-family: monospace; font-size: 12px; padding: 8px 12px; border-radius: 10px;
        background: alpha(black, 0.22); color: alpha(@window_fg_color, 0.85); }
.dot { min-width: 8px; min-height: 8px; border-radius: 4px; background: alpha(@window_fg_color, 0.24); }
.dot.ok { background: @success_color; }
.dot.warn { background: #d97706; }
.dot.bad { background: @error_color; }
.error { color: @error_color; font-size: 13px; }
"#;

/// Dark: the same roles from the dark "ink" ramp.
const CSS_DARK: &str = r#"
@define-color accent_color #9db8db;
@define-color window_bg_color #0e1118;
@define-color window_fg_color #eef0f5;
@define-color view_bg_color #11141c;
@define-color card_bg_color #151923;
@define-color headerbar_bg_color #0e1118;
@define-color sidebar_bg_color #0a0c12;
@define-color success_color #4cc38a;
@define-color error_color #e5484d;
.torii-bg { background-color: alpha(@window_bg_color, 0.52); }
.mark { filter: invert(1); }
"#;

/// Load the Torii look (plus an app's own CSS), following light/dark as it changes.
pub fn style(extra: &str) {
    let display = gdk::Display::default().expect("display");
    let light = gtk::CssProvider::new();
    light.load_from_string(&format!("{CSS}\n{extra}"));
    gtk::style_context_add_provider_for_display(&display, &light, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let dark = gtk::CssProvider::new();
    dark.load_from_string(CSS_DARK);
    // Colors from the wallpaper (Decorii writes them); reloaded live when the wallpaper changes.
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("torii");
    let (wall, wall_dark) = (gtk::CssProvider::new(), gtk::CssProvider::new());
    let load = {
        let (dir, wall, wall_dark) = (dir.clone(), wall.clone(), wall_dark.clone());
        move || {
            wall.load_from_string(&std::fs::read_to_string(dir.join("colors.css")).unwrap_or_default());
            wall_dark.load_from_string(&std::fs::read_to_string(dir.join("colors-dark.css")).unwrap_or_default());
        }
    };
    load();
    gtk::style_context_add_provider_for_display(&display, &wall, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mon) = gtk::gio::File::for_path(&dir).monitor_directory(gtk::gio::FileMonitorFlags::WATCH_MOVES, gtk::gio::Cancellable::NONE) {
        mon.connect_changed(move |_, _, _, _| load());
        std::mem::forget(mon); // lives as long as the app
    }
    let apply = move |sm: &adw::StyleManager| {
        if sm.is_dark() {
            gtk::style_context_add_provider_for_display(&display, &dark, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
            gtk::style_context_add_provider_for_display(&display, &wall_dark, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3);
        } else {
            gtk::style_context_remove_provider_for_display(&display, &dark);
            gtk::style_context_remove_provider_for_display(&display, &wall_dark);
        }
    };
    let sm = adw::StyleManager::default();
    apply(&sm);
    sm.connect_dark_notify(apply);
}

/// The Torii app frame: frosted window, glass sidebar (brand, sections, pages), a top bar and the pages.
///   let sh = Shell::new(app, "Decorii", "live wallpapers", "decorii", 1180, 760);
///   sh.section("Library"); let n = sh.nav("all", "view-grid-symbolic", "All wallpapers", &page);
pub struct Shell {
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub stack: gtk::Stack,
    /// Top bar of the main column: append search, chips, buttons (the close button stays last).
    pub top: gtk::Box,
    /// Bottom of the sidebar (e.g. "Now playing"); hidden until something is added.
    pub foot: gtk::Box,
    nav: gtk::ListBox,
    ids: std::cell::RefCell<Vec<Option<String>>>,
    on_nav: std::cell::RefCell<Vec<Box<dyn Fn(&str)>>>,
}

impl Shell {
    pub fn new(app: &adw::Application, name: &str, tagline: &str, icon: &str, width: i32, height: i32) -> std::rc::Rc<Shell> {
        let brand = gtk::Box::builder().spacing(10).css_classes(["brand"]).build();
        brand.append(&gtk::Image::builder().icon_name(icon).pixel_size(34).build());
        let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
        names.append(&text(name, "brand-name"));
        let tag = text(&tagline.to_uppercase(), "brand-tag");
        tag.set_wrap(false);
        names.append(&tag);
        brand.append(&names);
        let nav = gtk::ListBox::builder().css_classes(["nav"]).build();
        let foot = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["side-foot"]).visible(false).build();
        let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).width_request(236).css_classes(["side"]).build();
        side.append(&gtk::WindowHandle::builder().child(&brand).build());
        side.append(&gtk::ScrolledWindow::builder().child(&nav).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
        side.append(&foot);

        let top = gtk::Box::builder().spacing(8).css_classes(["topbar"]).build();
        let close = gtk::WindowControls::new(gtk::PackType::End);
        let top_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top_row.append(&top);
        top.set_hexpand(true);
        top_row.append(&close);
        close.set_margin_end(12);
        let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(140).vexpand(true).build();
        let main = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
        main.append(&gtk::WindowHandle::builder().child(&top_row).build());
        main.append(&stack);

        let body = gtk::Box::builder().css_classes(["torii-bg"]).build();
        body.append(&side);
        body.append(&main);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&body));
        let win = adw::ApplicationWindow::builder().application(app).title(name).default_width(width).default_height(height)
            .content(&toasts).css_classes(["torii"]).build();
        let sh = std::rc::Rc::new(Shell { win, toasts, stack, top, foot, nav, ids: Default::default(), on_nav: Default::default() });
        let me = std::rc::Rc::downgrade(&sh);
        sh.nav.connect_row_selected(move |_, row| {
            let (Some(me), Some(row)) = (me.upgrade(), row) else { return };
            let Some(id) = me.ids.borrow().get(row.index() as usize).cloned().flatten() else { return };
            if me.stack.child_by_name(&id).is_some() {
                me.stack.set_visible_child_name(&id);
            }
            for f in me.on_nav.borrow().iter() {
                f(&id);
            }
        });
        sh
    }

    /// A small uppercase heading between groups of pages.
    pub fn section(&self, title: &str) {
        let row = gtk::ListBoxRow::builder().selectable(false).activatable(false).child(&text(&title.to_uppercase(), "nav-label")).build();
        self.nav.append(&row);
        self.ids.borrow_mut().push(None);
    }

    /// A sidebar entry; `page` goes in the stack (pass None to fill it later with `set_page`). Returns its count label.
    pub fn nav(&self, id: &str, icon: &str, title: &str, page: Option<&gtk::Widget>) -> gtk::Label {
        let b = gtk::Box::builder().spacing(12).build();
        b.append(&gtk::Image::builder().icon_name(icon).pixel_size(16).build());
        let t = text(title, "nav-text");
        t.set_hexpand(true);
        b.append(&t);
        let count = text("", "count");
        b.append(&count);
        self.nav.append(&gtk::ListBoxRow::builder().child(&b).build());
        self.ids.borrow_mut().push(Some(id.to_string()));
        if let Some(p) = page {
            self.stack.add_named(p, Some(id));
        }
        count
    }

    /// Replace (or add) a page and show it.
    pub fn set_page(&self, id: &str, page: &impl IsA<gtk::Widget>) {
        if let Some(old) = self.stack.child_by_name(id) {
            self.stack.remove(&old);
        }
        self.stack.add_named(page, Some(id));
        self.stack.set_visible_child_name(id);
    }

    /// Called with the page id whenever a sidebar entry is picked.
    pub fn connect_nav(&self, f: impl Fn(&str) + 'static) {
        self.on_nav.borrow_mut().push(Box::new(f));
    }

    pub fn select(&self, id: &str) {
        let i = self.ids.borrow().iter().position(|x| x.as_deref() == Some(id));
        if let Some(row) = i.and_then(|i| self.nav.row_at_index(i as i32)) {
            self.nav.select_row(Some(&row));
        }
    }

    pub fn toast(&self, msg: &str) {
        self.toasts.add_toast(adw::Toast::new(msg));
    }
}

/// A frosted Torii window without a sidebar: returns the window, its toasts and the top bar (close button last).
pub fn glass_window(app: &adw::Application, name: &str, width: i32, height: i32, content: &impl IsA<gtk::Widget>) -> (adw::ApplicationWindow, adw::ToastOverlay, gtk::Box) {
    let top = gtk::Box::builder().spacing(10).hexpand(true).css_classes(["topbar"]).build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&top);
    let close = gtk::WindowControls::new(gtk::PackType::End);
    close.set_margin_end(12);
    row.append(&close);
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["torii-bg"]).build();
    body.append(&gtk::WindowHandle::builder().child(&row).build());
    content.set_vexpand(true);
    body.append(content);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&body));
    let win = adw::ApplicationWindow::builder().application(app).title(name).default_width(width).default_height(height)
        .content(&toasts).css_classes(["torii"]).build();
    (win, toasts, top)
}

/// The app's icon and name, for the left of a top bar.
pub fn brand(name: &str, icon: &str) -> gtk::Box {
    let b = gtk::Box::builder().spacing(10).valign(gtk::Align::Center).build();
    b.append(&gtk::Image::builder().icon_name(icon).pixel_size(28).build());
    b.append(&text(name, "brand-name"));
    b
}

/// Big page heading: title, a quiet line under it, and an optional action on the right.
pub fn page_head(title: &str, sub: &str, action: Option<&gtk::Widget>) -> (gtk::Box, gtk::Label) {
    let row = gtk::Box::builder().spacing(12).css_classes(["page-head"]).build();
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build();
    col.append(&text(title, "page-head-title"));
    let s = text(sub, "page-head-sub");
    s.set_visible(!sub.is_empty());
    col.append(&s);
    row.append(&col);
    if let Some(a) = action {
        a.set_valign(gtk::Align::Center);
        row.append(a);
    }
    (row, s)
}

/// A scrolling page body with the shell's margins.
pub fn scroll_page(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    child.set_margin_start(18);
    child.set_margin_end(22);
    child.set_margin_bottom(22);
    child.set_margin_top(6);
    gtk::ScrolledWindow::builder().child(child).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build()
}

/// A row of filter chips; exactly one is on. Calls `on` with the picked index.
pub fn chips(names: &[&str], on: impl Fn(usize) + 'static) -> gtk::Box {
    let b = gtk::Box::builder().spacing(2).valign(gtk::Align::Center).build();
    let on = std::rc::Rc::new(on);
    let mut first: Option<gtk::ToggleButton> = None;
    for (i, n) in names.iter().enumerate() {
        let t = gtk::ToggleButton::builder().label(*n).css_classes(["chip"]).active(i == 0).build();
        if let Some(f) = &first {
            t.set_group(Some(f));
        } else {
            first = Some(t.clone());
        }
        let on = on.clone();
        t.connect_toggled(move |t| {
            if t.is_active() {
                on(i)
            }
        });
        b.append(&t);
    }
    b
}

pub fn search_pill(placeholder: &str) -> gtk::SearchEntry {
    gtk::SearchEntry::builder().placeholder_text(placeholder).css_classes(["pill"]).width_request(320).valign(gtk::Align::Center).build()
}

/// A pill button: "accent" (main action) or "glass".
pub fn pill_button(label: &str, icon: Option<&str>, kind: &str) -> gtk::Button {
    let b = gtk::Button::builder().css_classes([if kind == "accent" { "accent-btn" } else { "glass-btn" }]).valign(gtk::Align::Center).build();
    match icon {
        Some(i) => b.set_child(Some(&adw::ButtonContent::builder().icon_name(i).label(label).build())),
        None => b.set_label(label),
    }
    b
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).wrap(true).justify(gtk::Justification::Center).build();
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}

/// A left-aligned label (for lists and detail text).
pub fn text(text: &str, class: &str) -> gtk::Label {
    let l = label(text, class);
    l.set_xalign(0.0);
    l.set_justify(gtk::Justification::Left);
    l
}

/// A centered page: title, one line under it, then the content. Same rhythm in every Torii app.
pub fn page(title: &str, lead: &gtk::Label, content: &impl IsA<gtk::Widget>, width: i32) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Center).margin_top(32).margin_bottom(32).build();
    b.append(&label(title, "page-title"));
    lead.set_max_width_chars(48);
    b.append(lead);
    content.set_margin_top(32);
    b.append(content);
    let clamp = adw::Clamp::builder().maximum_size(width).child(&b).margin_start(24).margin_end(24).build();
    gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build().upcast()
}

pub fn keycaps(keys: &[&str]) -> gtk::Box {
    let b = gtk::Box::builder().spacing(4).halign(gtk::Align::End).build();
    for k in keys {
        b.append(&label(k, "keycap"));
    }
    b
}

/// A small colored status dot: "ok", "warn", "bad" or "" (unknown).
pub fn dot(state: &str) -> gtk::Box {
    let d = gtk::Box::builder().css_classes(["dot"]).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    if !state.is_empty() {
        d.add_css_class(state);
    }
    d
}

/// Run a program, no shell: Ok(stdout) or Err(stderr, else the exit status).
pub fn run(argv: &[&str]) -> Result<String, String> {
    let out = Command::new(argv[0]).args(&argv[1..]).stdin(Stdio::null()).output().map_err(|e| format!("{}: {e}", argv[0]))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("{} failed ({})", argv[0], out.status) } else { err })
    }
}

/// Run blocking work off the UI thread, then hand the result to `done` on it.
pub fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        if let Ok(v) = gtk::gio::spawn_blocking(work).await {
            done(v);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_reports_output_and_errors() {
        assert_eq!(run(&["echo", "hi"]).unwrap(), "hi\n");
        assert!(run(&["false"]).unwrap_err().contains("false failed"));
        assert!(run(&["no-such-program-torii"]).is_err());
    }
}
