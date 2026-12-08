//! Tunii: Torii's settings. Display, sound, Bluetooth, mouse and touchpad, keyboard, power, light/dark.
//! Hyprland settings are kept in ~/.config/hypr/tunii.conf (key=value) and written out as tunii.lua, which
//! hyprland.lua loads last; then `hyprctl reload` applies them. Every page shows the command it just ran.
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use torii_kit::{background, run, text};

// ---------- Hyprland settings file ----------
type Conf = BTreeMap<String, String>;

fn hypr_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join("hypr")
}

fn parse_conf(s: &str) -> Conf {
    s.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

fn conf_text(c: &Conf) -> String {
    c.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}

/// Only plain names reach the Lua file (layouts, outputs, modes): no quotes, no escapes needed.
fn safe(v: &str) -> bool {
    !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@x,:()".contains(c))
}

fn num(v: &str) -> Option<f64> {
    v.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// tunii.conf -> tunii.lua. Unknown or unsafe values are left out.
fn lua(c: &Conf) -> String {
    let mut input = Vec::new();
    if let Some(v) = c.get("sensitivity").and_then(|v| num(v)) { input.push(format!("sensitivity = {:.2}", v.clamp(-1.0, 1.0))) }
    if let Some(v) = c.get("kb_layout").filter(|v| safe(v)) { input.push(format!("kb_layout = \"{v}\"")) }
    if let Some(v) = c.get("kb_variant") { if v.is_empty() || safe(v) { input.push(format!("kb_variant = \"{v}\"")) } }
    if let Some(v) = c.get("natural_scroll").filter(|v| *v == "true" || *v == "false") { input.push(format!("touchpad = {{ natural_scroll = {v} }}")) }
    let mut out = String::from("-- Written by Tunii, Torii's settings app. Change things there, or edit tunii.conf and reopen Tunii.\n");
    if !input.is_empty() {
        out += &format!("hl.config({{ input = {{ {} }} }})\n", input.join(", "));
    }
    if let Some(t) = c.get("night_light").and_then(|v| v.parse::<u32>().ok()).filter(|t| (1000..=6500).contains(t)) {
        // only at login: tunii.lua is read again on every reload, and one hyprsunset is enough
        out += &format!("hl.on(\"hyprland.start\", function() hl.exec_cmd(\"hyprsunset -t {t}\") end)\n");
    }
    for (k, v) in c {
        let Some(output) = k.strip_prefix("monitor.") else { continue };
        let Some((mode, scale)) = v.split_once('|') else { continue };
        if safe(output) && safe(mode) && num(scale).is_some() {
            out += &format!("hl.monitor({{ output = \"{output}\", mode = \"{mode}\", position = \"auto\", scale = {scale} }})\n");
        }
    }
    out
}

fn load_conf() -> Conf {
    parse_conf(&std::fs::read_to_string(hypr_dir().join("tunii.conf")).unwrap_or_default())
}

fn save_conf(c: &Conf) -> Result<(), String> {
    let d = hypr_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("tunii.conf"), conf_text(c)).map_err(|e| e.to_string())?;
    std::fs::write(d.join("tunii.lua"), lua(c)).map_err(|e| e.to_string())?;
    run(&["hyprctl", "reload"]).map(|_| ())
}

// ---------- tool output ----------
#[derive(Debug, Clone, PartialEq)]
struct Sink { id: String, name: String, default: bool }

/// The "Sinks:" block of `wpctl status`: " │  *   46. Built-in Audio Analog Stereo [vol: 0.40]"
fn parse_sinks(s: &str) -> Vec<Sink> {
    let mut out = Vec::new();
    let mut inside = false;
    for l in s.lines() {
        let t = l.trim_start_matches(|c: char| c.is_whitespace() || "│├└─".contains(c));
        if t.starts_with("Sinks:") { inside = true; continue }
        if !inside { continue }
        if t.is_empty() || t.ends_with(':') { break }
        let default = t.starts_with('*');
        let t = t.trim_start_matches('*').trim_start();
        let Some((id, rest)) = t.split_once(". ") else { continue };
        if !id.chars().all(|c| c.is_ascii_digit()) { continue }
        let name = rest.split(" [").next().unwrap_or(rest).trim().to_string();
        out.push(Sink { id: id.to_string(), name, default });
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
struct Monitor { name: String, label: String, current: String, scale: f64, modes: Vec<String> }

/// "1920x1080@143.98Hz" -> "1920x1080@143.98"
fn mode_of(m: &str) -> String {
    m.trim_end_matches("Hz").to_string()
}

fn parse_monitors(json: &str) -> Vec<Monitor> {
    let Ok(serde_json::Value::Array(a)) = serde_json::from_str(json) else { return vec![] };
    a.iter().filter_map(|m| {
        let name = m["name"].as_str()?.to_string();
        let (w, h, r) = (m["width"].as_i64()?, m["height"].as_i64()?, m["refreshRate"].as_f64()?);
        let mut modes: Vec<String> = m["availableModes"].as_array()?.iter().filter_map(|v| v.as_str().map(mode_of)).collect();
        modes.dedup();
        let label = m["description"].as_str().filter(|d| !d.is_empty()).unwrap_or(&name).to_string();
        Some(Monitor { name, label, current: format!("{w}x{h}@{r:.2}"), scale: m["scale"].as_f64().unwrap_or(1.0), modes })
    }).collect()
}

/// "1920x1080@143.98" -> "1920 × 1080, 144 Hz"
fn mode_label(m: &str) -> String {
    let (res, hz) = m.split_once('@').unwrap_or((m, ""));
    let hz = hz.parse::<f64>().map(|h| format!(", {} Hz", h.round() as i64)).unwrap_or_default();
    format!("{}{hz}", res.replace('x', " × "))
}

/// Keyboard layouts from xkb's list: ("tr", "Turkish"), sorted by name.
fn layouts() -> Vec<(String, String)> {
    let s = std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default();
    let mut out: Vec<(String, String)> = s.split("\n! ").find(|b| b.starts_with("layout")).unwrap_or("").lines().skip(1)
        .filter_map(|l| { let l = l.trim(); let (k, v) = l.split_once(char::is_whitespace)?; Some((k.to_string(), v.trim().to_string())) })
        .collect();
    if out.is_empty() {
        out = [("us", "English (US)"), ("gb", "English (UK)"), ("de", "German"), ("fr", "French"), ("es", "Spanish"), ("tr", "Turkish")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

// ---------- UI helpers ----------
/// A settings page: groups on top, and a line at the bottom that shows the last command it ran.
struct Page { page: adw::PreferencesPage, said: gtk::Label, said_group: adw::PreferencesGroup }

impl Page {
    fn new() -> Rc<Page> {
        let said = text("", "code");
        said.set_selectable(true);
        said.set_visible(false);
        let said_group = adw::PreferencesGroup::new();
        said_group.add(&said);
        Rc::new(Page { page: adw::PreferencesPage::new(), said, said_group })
    }

    fn group(&self, title: &str, desc: &str) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::builder().title(glib::markup_escape_text(title).as_str()).build(); // screen names come from the monitor
        if !desc.is_empty() { g.set_description(Some(desc)) }
        self.page.add(&g);
        g
    }

    /// Call once the page's groups are in: the command line goes last.
    fn finish(self: Rc<Self>) -> Rc<Self> {
        self.page.add(&self.said_group);
        self
    }

    /// Run a command off the UI thread and show it (so you learn it); errors replace it.
    fn run(self: &Rc<Self>, argv: Vec<String>, then: impl FnOnce(bool) + 'static) {
        let shown = argv.join(" ");
        let me = self.clone();
        background(move || { let a: Vec<&str> = argv.iter().map(String::as_str).collect(); run(&a) }, move |r| {
            me.said.set_visible(true);
            match r {
                Ok(_) => { me.said.set_label(&format!("Ran: {shown}")); then(true) }
                Err(e) => { me.said.set_label(&format!("{shown}\nfailed: {e}")); then(false) }
            }
        });
    }

    fn note(&self, msg: &str) {
        self.said.set_visible(true);
        self.said.set_label(msg);
    }
}

fn argv(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }

fn string_list(items: &[String]) -> gtk::StringList {
    let l = gtk::StringList::new(&[]);
    for i in items { l.append(i) }
    l
}

// ---------- pages ----------
fn display_page(win: &adw::ApplicationWindow, conf: &Rc<RefCell<Conf>>) -> Rc<Page> {
    let p = Page::new();
    night_light(&p, conf);
    let mons = parse_monitors(&run(&["hyprctl", "-j", "monitors"]).unwrap_or_default());
    if mons.is_empty() {
        p.group("Displays", "Couldn't ask Hyprland about your screens");
    }
    for m in mons {
        let g = p.group(&m.label, "");
        let modes: Vec<String> = m.modes.clone();
        let mode_row = adw::ComboRow::builder().title("Resolution and refresh rate").model(&string_list(&modes.iter().map(|x| mode_label(x)).collect::<Vec<_>>())).build();
        let cur = modes.iter().position(|x| x.split('@').next() == m.current.split('@').next()
            && (x.split('@').nth(1).and_then(|h| h.parse::<f64>().ok()).unwrap_or(0.0) - m.current.split('@').nth(1).and_then(|h| h.parse::<f64>().ok()).unwrap_or(0.0)).abs() < 0.5);
        if let Some(i) = cur { mode_row.set_selected(i as u32) }
        let scales = [1.0, 1.25, 1.5, 1.75, 2.0];
        let scale_row = adw::ComboRow::builder().title("Size of everything").subtitle("Bigger is easier to read")
            .model(&gtk::StringList::new(&["100%", "125%", "150%", "175%", "200%"])).build();
        scale_row.set_selected(scales.iter().position(|s| (s - m.scale).abs() < 0.01).unwrap_or(0) as u32);
        g.add(&mode_row);
        g.add(&scale_row);
        let apply = gtk::Button::builder().label("Apply").css_classes(["secondary"]).halign(gtk::Align::End).margin_top(12).build();
        g.add(&apply);
        let (p2, conf, win, name) = (p.clone(), conf.clone(), win.clone(), m.name.clone());
        apply.connect_clicked(move |_| {
            let Some(mode) = modes.get(mode_row.selected() as usize).cloned() else { return };
            let scale = scales[(scale_row.selected() as usize).min(scales.len() - 1)];
            let before = conf.borrow().clone();
            conf.borrow_mut().insert(format!("monitor.{name}"), format!("{mode}|{scale}"));
            if let Err(e) = save_conf(&conf.borrow()) { p2.note(&format!("Couldn't save: {e}")); return }
            p2.note(&format!("Saved in ~/.config/hypr/tunii.lua, then ran: hyprctl reload"));
            keep_or_revert(&win, &conf, before, &p2);
        });
    }
    p
}

/// Warmer colors for the evening (hyprsunset). On = running now and at every login; off = not running at all.
fn night_light(p: &Rc<Page>, conf: &Rc<RefCell<Conf>>) {
    if !std::path::Path::new("/usr/bin/hyprsunset").exists() { return }
    let g = p.group("Night light", "Warmer colors are easier on the eyes in the evening");
    let saved = conf.borrow().get("night_light").and_then(|v| v.parse::<f64>().ok());
    let on = adw::SwitchRow::builder().title("Night light").active(saved.is_some()).build();
    let warmth = gtk::Scale::with_range(gtk::Orientation::Horizontal, 2500.0, 5500.0, 250.0);
    warmth.set_inverted(true); // right = warmer (lower Kelvin)
    warmth.set_value(saved.unwrap_or(4000.0));
    warmth.set_hexpand(true);
    warmth.set_width_request(240);
    let row = adw::ActionRow::builder().title("Warmth").sensitive(saved.is_some()).build();
    row.add_suffix(&warmth);
    g.add(&on);
    g.add(&row);
    let apply = {
        let (p, conf, on, warmth, row) = (p.clone(), conf.clone(), on.clone(), warmth.clone(), row.clone());
        move || {
            let t = (warmth.value() / 50.0).round() as u32 * 50;
            row.set_sensitive(on.is_active());
            if on.is_active() { conf.borrow_mut().insert("night_light".into(), t.to_string()); } else { conf.borrow_mut().remove("night_light"); }
            let c = conf.borrow().clone();
            let p2 = p.clone();
            let active = on.is_active();
            background(move || {
                let d = hypr_dir();
                std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
                std::fs::write(d.join("tunii.conf"), conf_text(&c)).map_err(|e| e.to_string())?;
                std::fs::write(d.join("tunii.lua"), lua(&c)).map_err(|e| e.to_string())?;
                let _ = run(&["pkill", "-x", "hyprsunset"]);
                if active {
                    // its own process group (setsid), so it outlives Tunii
                    std::process::Command::new("setsid").args(["-f", "hyprsunset", "-t", &t.to_string()])
                        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                        .status().map_err(|e| e.to_string())?;
                }
                Ok::<_, String>(if active { format!("Ran: hyprsunset -t {t}  (and at every login, from tunii.lua)") } else { "Ran: pkill -x hyprsunset".into() })
            }, move |r: Result<String, String>| match r { Ok(m) => p2.note(&m), Err(e) => p2.note(&format!("Couldn't change it: {e}")) });
        }
    };
    let a = apply.clone();
    on.connect_active_notify(move |_| a());
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    warmth.connect_change_value(move |_, _, _| {
        if let Some(id) = pending.borrow_mut().take() { id.remove() }
        let (a, pend) = (apply.clone(), pending.clone());
        *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || { pend.borrow_mut().take(); a(); }));
        glib::Propagation::Proceed
    });
}

/// Every OS does this for screens: if you can't see the dialog, it goes back by itself.
fn keep_or_revert(win: &adw::ApplicationWindow, conf: &Rc<RefCell<Conf>>, before: Conf, p: &Rc<Page>) {
    let d = adw::AlertDialog::new(Some("Keep these display settings?"), Some("Going back in 15 seconds"));
    d.add_responses(&[("revert", "Go back"), ("keep", "Keep")]);
    d.set_response_appearance("keep", adw::ResponseAppearance::Suggested);
    d.set_close_response("revert");
    let left = Rc::new(std::cell::Cell::new(15));
    let (d2, left2) = (d.clone(), left.clone());
    let timer = glib::timeout_add_seconds_local(1, move || {
        left2.set(left2.get() - 1);
        if left2.get() == 0 { d2.close(); return glib::ControlFlow::Break }
        d2.set_body(&format!("Going back in {} seconds", left2.get()));
        glib::ControlFlow::Continue
    });
    let timer = Rc::new(RefCell::new(Some(timer)));
    let (conf, p) = (conf.clone(), p.clone());
    d.connect_response(None, move |_, r| {
        if left.get() > 0 { if let Some(t) = timer.borrow_mut().take() { t.remove() } }
        if r == "keep" { return }
        *conf.borrow_mut() = before.clone();
        match save_conf(&conf.borrow()) {
            Ok(()) => p.note("Went back to the previous display settings"),
            Err(e) => p.note(&format!("Couldn't go back: {e}")),
        }
    });
    d.present(Some(win));
}

fn sound_page() -> Rc<Page> {
    let p = Page::new();
    let g = p.group("Output", "Where sound plays");
    let sinks = parse_sinks(&run(&["wpctl", "status"]).unwrap_or_default());
    if sinks.is_empty() {
        p.note("The sound service isn't answering. Mendii can restart it.");
        return p;
    }
    let dev = adw::ComboRow::builder().title("Play sound through").model(&string_list(&sinks.iter().map(|s| s.name.clone()).collect::<Vec<_>>())).build();
    dev.set_selected(sinks.iter().position(|s| s.default).unwrap_or(0) as u32);
    let p2 = p.clone();
    dev.connect_selected_notify(move |r| {
        if let Some(s) = sinks.get(r.selected() as usize) { p2.run(argv(&["wpctl", "set-default", &s.id]), |_| {}) }
    });
    g.add(&dev);
    let vol = run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]).ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<f64>().ok()).unwrap_or(0.5);
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 5.0);
    scale.set_value((vol * 100.0).round());
    scale.set_hexpand(true);
    scale.set_width_request(240);
    let row = adw::ActionRow::builder().title("Volume").build();
    row.add_suffix(&scale);
    g.add(&row);
    let p2 = p.clone();
    // only the last value matters while dragging: send it once the slider rests for a moment
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    scale.connect_value_changed(move |s| {
        if let Some(id) = pending.borrow_mut().take() { id.remove() }
        let (v, p3, pend) = (s.value(), p2.clone(), pending.clone());
        *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
            pend.borrow_mut().take();
            p3.run(argv(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", v / 100.0)]), |_| {});
        }));
    });
    p
}

fn bluetooth_page() -> Rc<Page> {
    let p = Page::new();
    let show = run(&["timeout", "4", "bluetoothctl", "show"]).unwrap_or_default();
    if !show.contains("Powered:") {
        p.group("Bluetooth", "This computer has no Bluetooth");
        return p;
    }
    let g = p.group("Bluetooth", "");
    let power = adw::SwitchRow::builder().title("Bluetooth").active(show.contains("Powered: yes")).build();
    g.add(&power);
    let p2 = p.clone();
    power.connect_active_notify(move |r| p2.run(argv(&["timeout", "4", "bluetoothctl", "power", if r.is_active() { "on" } else { "off" }]), |_| {}));

    let devices = p.group("Devices", "");
    let connected = run(&["timeout", "4", "bluetoothctl", "devices", "Connected"]).unwrap_or_default();
    for l in run(&["timeout", "4", "bluetoothctl", "devices", "Paired"]).unwrap_or_default().lines() {
        let mut it = l.splitn(3, ' ');
        let (Some("Device"), Some(mac), Some(name)) = (it.next(), it.next(), it.next()) else { continue };
        let on = connected.contains(mac);
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(name).as_str()).subtitle(if on { "Connected" } else { "Not connected" }).build();
        let b = gtk::Button::builder().label(if on { "Disconnect" } else { "Connect" }).css_classes(["secondary"]).valign(gtk::Align::Center).build();
        let (p2, mac, row2) = (p.clone(), mac.to_string(), row.clone());
        b.connect_clicked(move |b| {
            let connect = b.label().as_deref() == Some("Connect");
            b.set_sensitive(false);
            let (b, row) = (b.clone(), row2.clone());
            p2.run(argv(&["timeout", "20", "bluetoothctl", if connect { "connect" } else { "disconnect" }, &mac]), move |ok| {
                b.set_sensitive(true);
                if ok {
                    row.set_subtitle(if connect { "Connected" } else { "Not connected" });
                    b.set_label(if connect { "Disconnect" } else { "Connect" });
                }
            });
        });
        row.add_suffix(&b);
        devices.add(&row);
    }
    let add = gtk::Button::builder().label("Add a device").css_classes(["secondary"]).halign(gtk::Align::Start).margin_top(12).build();
    devices.add(&add);
    let found = adw::PreferencesGroup::new();
    devices.add(&found);
    let p2 = p.clone();
    add.connect_clicked(move |b| {
        b.set_sensitive(false);
        b.set_label("Looking for 10 seconds. Put the device in pairing mode");
        let (b, p3, found) = (b.clone(), p2.clone(), found.clone());
        background(|| {
            let paired = run(&["timeout", "4", "bluetoothctl", "devices", "Paired"]).unwrap_or_default();
            let _ = run(&["timeout", "15", "bluetoothctl", "--timeout", "10", "scan", "on"]);
            run(&["timeout", "4", "bluetoothctl", "devices"]).unwrap_or_default().lines()
                .filter_map(|l| { let mut it = l.splitn(3, ' '); it.next(); Some((it.next()?.to_string(), it.next()?.to_string())) })
                .filter(|(mac, name)| !paired.contains(mac.as_str()) && name.replace('-', ":") != *mac)
                .collect::<Vec<_>>()
        }, move |news| {
            b.set_sensitive(true);
            b.set_label("Look again");
            p3.note(if news.is_empty() { "Nothing new found. Is it in pairing mode?" } else { "Ran: bluetoothctl --timeout 10 scan on" });
            for (mac, name) in news {
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&name).as_str()).build();
                let pair = gtk::Button::builder().label("Pair").css_classes(["secondary"]).valign(gtk::Align::Center).build();
                let p4 = p3.clone();
                pair.connect_clicked(move |b| {
                    b.set_sensitive(false);
                    let b = b.clone();
                    let mac2 = mac.clone();
                    p4.run(argv(&["timeout", "40", "sh", "-c", "bluetoothctl pair \"$1\" && bluetoothctl trust \"$1\" && bluetoothctl connect \"$1\"", "pair", &mac2]), move |ok| {
                        b.set_label(if ok { "Paired" } else { "Try again" });
                        b.set_sensitive(!ok);
                    });
                });
                row.add_suffix(&pair);
                found.add(&row);
            }
        });
    });
    p
}

fn input_page(conf: &Rc<RefCell<Conf>>) -> Rc<Page> {
    let p = Page::new();
    let g = p.group("Mouse and touchpad", "");
    let speed = gtk::Scale::with_range(gtk::Orientation::Horizontal, -1.0, 1.0, 0.1);
    speed.set_value(conf.borrow().get("sensitivity").and_then(|v| num(v)).unwrap_or(0.0));
    speed.set_hexpand(true);
    speed.set_width_request(240);
    speed.add_mark(0.0, gtk::PositionType::Bottom, None);
    let row = adw::ActionRow::builder().title("Pointer speed").build();
    row.add_suffix(&speed);
    g.add(&row);
    let natural = adw::SwitchRow::builder().title("Natural scrolling").subtitle("Content follows your fingers, like a phone")
        .active(conf.borrow().get("natural_scroll").is_some_and(|v| v == "true")).build();
    g.add(&natural);
    let save = {
        let (p, conf) = (p.clone(), conf.clone());
        move |k: &str, v: String| {
            conf.borrow_mut().insert(k.into(), v);
            match save_conf(&conf.borrow()) {
                Ok(()) => p.note("Saved in ~/.config/hypr/tunii.lua, then ran: hyprctl reload"),
                Err(e) => p.note(&format!("Couldn't save: {e}")),
            }
        }
    };
    // save once the slider rests: every save reloads Hyprland
    let (s, pending): (_, Rc<RefCell<Option<glib::SourceId>>>) = (save.clone(), Rc::default());
    speed.connect_change_value(move |_, _, v| {
        if let Some(id) = pending.borrow_mut().take() { id.remove() }
        let (s, pend) = (s.clone(), pending.clone());
        *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
            pend.borrow_mut().take();
            s("sensitivity", format!("{:.2}", v.clamp(-1.0, 1.0)));
        }));
        glib::Propagation::Proceed
    });
    natural.connect_active_notify(move |r| save("natural_scroll", r.is_active().to_string()));

    let kg = p.group("Keyboard", "");
    let all = layouts();
    let current = conf.borrow().get("kb_layout").cloned().unwrap_or_else(|| {
        std::fs::read_to_string("/etc/default/keyboard").unwrap_or_default().lines()
            .find_map(|l| l.strip_prefix("XKBLAYOUT=").map(|v| v.trim_matches('"').to_string())).unwrap_or_else(|| "us".into())
    });
    let names: Vec<String> = all.iter().map(|(_, n)| n.clone()).collect();
    let combo = adw::ComboRow::builder().title("Layout").model(&string_list(&names)).enable_search(true).build();
    combo.set_selected(all.iter().position(|(k, _)| *k == current).unwrap_or(0) as u32);
    let (p2, conf2) = (p.clone(), conf.clone());
    combo.connect_selected_notify(move |r| {
        let Some((k, _)) = all.get(r.selected() as usize) else { return };
        conf2.borrow_mut().insert("kb_layout".into(), k.clone());
        conf2.borrow_mut().insert("kb_variant".into(), String::new());
        match save_conf(&conf2.borrow()) {
            Ok(()) => p2.note("Saved in ~/.config/hypr/tunii.lua, then ran: hyprctl reload"),
            Err(e) => p2.note(&format!("Couldn't save: {e}")),
        }
    });
    kg.add(&combo);
    p
}

fn power_page() -> Rc<Page> {
    let p = Page::new();
    let g = p.group("Power", "");
    if let Ok(now) = run(&["powerprofilesctl", "get"]) {
        let ids = ["power-saver", "balanced", "performance"];
        let mode = adw::ComboRow::builder().title("Power mode").subtitle("Performance is best for games, Power saver for battery")
            .model(&gtk::StringList::new(&["Power saver", "Balanced", "Performance"])).build();
        mode.set_selected(ids.iter().position(|i| *i == now.trim()).unwrap_or(1) as u32);
        let p2 = p.clone();
        mode.connect_selected_notify(move |r| p2.run(argv(&["powerprofilesctl", "set", ids[(r.selected() as usize).min(2)]]), |_| {}));
        g.add(&mode);
    }
    // brightnessctl -m -c backlight: "intel_backlight,backlight,400,40%,1000"
    if let Some(pct) = run(&["brightnessctl", "-m", "-c", "backlight"]).ok()
        .and_then(|s| s.lines().next()?.split(',').nth(3)?.trim_end_matches('%').parse::<f64>().ok())
    {
        let b = gtk::Scale::with_range(gtk::Orientation::Horizontal, 5.0, 100.0, 5.0);
        b.set_value(pct);
        b.set_hexpand(true);
        b.set_width_request(240);
        let row = adw::ActionRow::builder().title("Screen brightness").build();
        row.add_suffix(&b);
        g.add(&row);
        let p2 = p.clone();
        b.connect_change_value(move |_, _, v| {
            p2.run(argv(&["brightnessctl", "-c", "backlight", "set", &format!("{}%", v.clamp(5.0, 100.0).round())]), |_| {});
            glib::Propagation::Proceed
        });
    }
    p
}

fn look_page() -> Rc<Page> {
    let p = Page::new();
    let g = p.group("Appearance", "Apps follow this");
    let dark = adw::SwitchRow::builder().title("Dark mode").active(adw::StyleManager::default().is_dark()).build();
    g.add(&dark);
    let p2 = p.clone();
    dark.connect_active_notify(move |r| {
        let scheme = if r.is_active() { "prefer-dark" } else { "default" };
        let ok = gio::SettingsSchemaSource::default().and_then(|s| s.lookup("org.gnome.desktop.interface", true)).is_some()
            && gio::Settings::new("org.gnome.desktop.interface").set_string("color-scheme", scheme).is_ok();
        p2.note(&if ok { format!("Same as: gsettings set org.gnome.desktop.interface color-scheme {scheme}") } else { "Couldn't change it".into() });
    });
    let colors = adw::ActionRow::builder().title("Wallpaper and colors").subtitle("Apps, borders, lock screen and terminal take their colors from your wallpaper. Pick one in Decorii").activatable(true).build();
    colors.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    colors.connect_activated(|_| { let _ = std::process::Command::new("decorii").spawn(); });
    g.add(&colors);
    p
}

/// Noctalia-style settings: solid accent pill for the open section, a big icon badge on each page.
const CSS: &str = r#"
list.nav > row:selected { background: @accent_bg_color; box-shadow: none; }
list.nav > row:selected image, list.nav > row:selected label { color: @accent_fg_color; }
list.nav > row:selected .count { color: alpha(@accent_fg_color, 0.7); }
.sec-badge { min-width: 52px; min-height: 52px; border-radius: 16px; background: alpha(@accent_bg_color, 0.20); color: @accent_color; }
.tunii-head { margin: 4px 26px 0 22px; }
preferencespage > scrolledwindow > viewport > clamp { margin-top: 0; }
"#;

/// PreferencesPage centers a 600px column; Torii's settings fill the width, aligned with the page title.
fn widen(w: &gtk::Widget) -> bool {
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(cl) = x.downcast_ref::<adw::Clamp>() {
            cl.set_maximum_size(1400);
            cl.set_tightening_threshold(1400);
            cl.set_margin_start(10);
            cl.set_margin_end(14);
            return true;
        }
        if widen(&x) { return true }
        c = x.next_sibling();
    }
    false
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Tunii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { return w.present() }
        torii_kit::style(CSS);
        let sh = torii_kit::Shell::new(app, "Tunii", "settings", "tunii", 1180, 780);
        let conf = Rc::new(RefCell::new(load_conf()));
        type Make = Box<dyn Fn() -> Rc<Page>>;
        let sections: Vec<(&str, &str, &str, &str, Make)> = vec![
            ("display", "Display", "video-display-symbolic", "Screens, resolution, size and night light", { let (w, c) = (sh.win.clone(), conf.clone()); Box::new(move || display_page(&w, &c)) }),
            ("sound", "Sound", "audio-volume-high-symbolic", "Where sound plays, and how loud", Box::new(sound_page)),
            ("bluetooth", "Bluetooth", "bluetooth-symbolic", "Headphones, controllers and speakers", Box::new(bluetooth_page)),
            ("input", "Mouse and keyboard", "input-mouse-symbolic", "Pointer speed, scrolling and keyboard layout", { let c = conf.clone(); Box::new(move || input_page(&c)) }),
            ("power", "Power", "battery-symbolic", "Performance or battery, and screen brightness", Box::new(power_page)),
            ("look", "Appearance", "applications-graphics-symbolic", "Light or dark, and colors from your wallpaper", Box::new(look_page)),
        ];
        sh.section("Device");
        for (i, (id, name, icon, _, _)) in sections.iter().enumerate() {
            if i == 4 { sh.section("Personal") }
            sh.nav(id, icon, name, None);
        }
        let sections = Rc::new(sections);
        let sh2 = Rc::downgrade(&sh);
        // pages are built when opened, so Tunii starts fast and each page shows fresh values
        sh.connect_nav(move |id| {
            let (Some(sh), Some((_, name, icon, desc, make))) = (sh2.upgrade(), sections.iter().find(|s| s.0 == id)) else { return };
            let head = gtk::Box::builder().spacing(16).css_classes(["tunii-head"]).build();
            let badge = gtk::Box::builder().css_classes(["sec-badge"]).valign(gtk::Align::Center).build();
            badge.append(&gtk::Image::builder().icon_name(*icon).pixel_size(24).halign(gtk::Align::Center).valign(gtk::Align::Center).hexpand(true).build());
            badge.set_hexpand(false);
            head.append(&badge);
            head.append(&torii_kit::page_head(name, desc, None).0);
            let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
            col.append(&head);
            let page = make().finish();
            page.page.set_vexpand(true);
            widen(page.page.upcast_ref());
            col.append(&page.page);
            sh.set_page(id, &col);
        });
        let first = std::env::var("TUNII_PAGE").ok().and_then(|p| p.parse::<usize>().ok()).unwrap_or(0);
        sh.select(["display", "sound", "bluetooth", "input", "power", "look"].get(first).copied().unwrap_or("display"));
        sh.win.present();
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_safe_lua() {
        let mut c = Conf::new();
        c.insert("sensitivity".into(), "3".into());
        c.insert("kb_layout".into(), "tr".into());
        c.insert("natural_scroll".into(), "true".into());
        c.insert("monitor.eDP-1".into(), "1920x1080@143.98|1.25".into());
        c.insert("monitor.HDMI-A-1".into(), "1920x1080@60\"); os.execute(\"x|1".into());
        let l = lua(&c);
        assert!(l.contains("sensitivity = 1.00"), "{l}");
        assert!(l.contains("kb_layout = \"tr\""));
        assert!(l.contains("touchpad = { natural_scroll = true }"));
        assert!(l.contains("hl.monitor({ output = \"eDP-1\", mode = \"1920x1080@143.98\", position = \"auto\", scale = 1.25 })"));
        assert!(!l.contains("os.execute"));
        assert!(!l.contains("hyprsunset"));
        c.insert("night_light".into(), "3500".into());
        assert!(lua(&c).contains("hl.exec_cmd(\"hyprsunset -t 3500\")"));
        c.insert("night_light".into(), "3500; rm".into());
        assert!(!lua(&c).contains("hyprsunset"));
        assert_eq!(parse_conf(&conf_text(&c)), c);
    }

    #[test]
    fn reads_tools() {
        let w = "Audio\n ├─ Devices:\n │      42. Built-in Audio [alsa]\n │\n ├─ Sinks:\n │  *   46. Built-in Audio Analog Stereo [vol: 0.40]\n │      51. HDMI Output [vol: 1.00]\n │\n ├─ Sources:\n │  *   47. Mic\n";
        assert_eq!(parse_sinks(w), vec![
            Sink { id: "46".into(), name: "Built-in Audio Analog Stereo".into(), default: true },
            Sink { id: "51".into(), name: "HDMI Output".into(), default: false }]);
        let j = r#"[{"name":"eDP-1","description":"BOE 0x0BCA","width":1920,"height":1080,"refreshRate":143.98,"scale":1.25,"availableModes":["1920x1080@143.98Hz","1920x1080@60.00Hz"]}]"#;
        let m = parse_monitors(j);
        assert_eq!(m[0].current, "1920x1080@143.98");
        assert_eq!(m[0].modes, vec!["1920x1080@143.98", "1920x1080@60.00"]);
        assert_eq!(mode_label(&m[0].modes[0]), "1920 × 1080, 144 Hz");
        assert!(parse_monitors("nope").is_empty());
    }
}
