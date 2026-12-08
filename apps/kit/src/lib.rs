//! Torii's shared look (an unslop pass: github.com/heydamir/unslop, CC BY 4.0 by Damir Sokolovsky) and the
//! few helpers every Torii app repeats. Ink neutral ramp, slate accent, 4px grid, weights 400-500, 10px controls.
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
.page-title { font-size: 32px; font-weight: 500; }
.heading { font-weight: 600; }
/* libadwaita draws empty-state titles at 800; one weight scale everywhere */
statuspage > scrolledwindow > viewport > box > clamp > box > label.title,
statuspage > scrolledwindow > viewport > box > clamp > box > .title,
statuspage .title-1 { font-weight: 500; }
.section-title { font-size: 20px; font-weight: 500; }
.lead { font-size: 17px; color: alpha(@window_fg_color, 0.68); }
.body { font-size: 15px; color: alpha(@window_fg_color, 0.80); }
.fine { font-size: 13px; color: alpha(@window_fg_color, 0.58); }
.mono { font-family: monospace; font-size: 12px; }
.primary { min-height: 44px; min-width: 176px; padding: 0 20px; border-radius: 10px; font-weight: 500; font-size: 15px; }
.secondary { min-height: 36px; padding: 0 16px; border-radius: 10px; font-weight: 500;
             background: alpha(@window_fg_color, 0.04); box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.08); }
.secondary:hover { background: alpha(@window_fg_color, 0.08); }
.secondary.big { min-height: 44px; padding: 0 20px; font-size: 15px; }
.text-btn { font-size: 14px; font-weight: 500; color: @accent_color; padding: 4px 8px; min-height: 0; }
.keycap { font-family: monospace; font-size: 12px; padding: 2px 8px; border-radius: 6px; background: @card_bg_color;
          box-shadow: inset 0 -1px 0 alpha(@window_fg_color, 0.14), 0 0 0 1px alpha(@window_fg_color, 0.08); }
.code { font-family: monospace; font-size: 12px; padding: 8px 12px; border-radius: 8px;
        background: alpha(@window_fg_color, 0.05); color: alpha(@window_fg_color, 0.80); }
.dot { min-width: 8px; min-height: 8px; border-radius: 4px; background: alpha(@window_fg_color, 0.24); }
.dot.ok { background: @success_color; }
.dot.warn { background: #d97706; }
.dot.bad { background: @error_color; }
.error { color: @error_color; font-size: 13px; }
"#;

/// Dark: the same roles from the dark "ink" ramp.
const CSS_DARK: &str = r#"
@define-color accent_color #9db8db;
@define-color window_bg_color #0b0d14;
@define-color window_fg_color #eef0f5;
@define-color view_bg_color #11141c;
@define-color card_bg_color #11141c;
@define-color headerbar_bg_color #0b0d14;
@define-color sidebar_bg_color #07080d;
@define-color success_color #4cc38a;
@define-color error_color #e5484d;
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
