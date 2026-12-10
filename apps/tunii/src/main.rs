//! Tunii: Torii's settings. Look & feel (gaps, borders, blur, animations, presets), display, sound, Bluetooth,
//! mouse and keyboard, power, shortcuts, startup apps and default apps. The window is web/ (Tauri, torii-web).
//! Hyprland settings are kept in ~/.config/hypr/tunii.conf (key=value) and written out as tunii.lua, which
//! hyprland.lua loads last; then `hyprctl reload` applies them. Every page shows the command it just ran.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use torii_web::{json, run, Value};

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
    if let Some(v) = c.get("mouse_accel").filter(|v| *v == "true" || *v == "false") { input.push(format!("accel_profile = \"{}\"", if v == "true" { "adaptive" } else { "flat" })) }
    if let Some(v) = c.get("repeat_rate").and_then(|v| num(v)) { input.push(format!("repeat_rate = {}", v.clamp(10.0, 80.0).round() as i64)) }
    if let Some(v) = c.get("repeat_delay").and_then(|v| num(v)) { input.push(format!("repeat_delay = {}", v.clamp(150.0, 1000.0).round() as i64)) }
    if let Some(v) = c.get("follow_mouse").filter(|v| *v == "true" || *v == "false") { input.push(format!("follow_mouse = {}", if v == "true" { 1 } else { 0 })) }
    let mut out = String::from("-- Written by Tunii, Torii's settings app. Change things there, or edit tunii.conf and reopen Tunii.\n");
    if !input.is_empty() {
        out += &format!("hl.config({{ input = {{ {} }} }})\n", input.join(", "));
    }
    if let Some(t) = c.get("night_light").and_then(|v| v.parse::<u32>().ok()).filter(|t| (1000..=6500).contains(t)) {
        // only at login: tunii.lua is read again on every reload, and one hyprsunset is enough.
        // On a schedule hyprsunset reads ~/.config/hypr/hyprsunset.conf (night_apply writes it) and needs no -t.
        let cmd = if night_times(c).is_some() { "hyprsunset".to_string() } else { format!("hyprsunset -t {t}") };
        out += &format!("hl.on(\"hyprland.start\", function() hl.exec_cmd(\"{cmd}\") end)\n");
    }
    out += &look_lua(c);
    for (k, v) in c {
        let Some(output) = k.strip_prefix("monitor.") else { continue };
        let Some((mode, scale)) = v.split_once('|') else { continue };
        if safe(output) && safe(mode) && num(scale).is_some() {
            let pos = c.get(&format!("monpos.{output}")).filter(|p| safe(p)).map_or("auto", |p| p.as_str());   // set by "swap displays"
            out += &format!("hl.monitor({{ output = \"{output}\", mode = \"{mode}\", position = \"{pos}\", scale = {scale} }})\n");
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
struct Monitor { name: String, label: String, current: String, scale: f64, modes: Vec<String>, x: i64, y: i64, lw: i64 }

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
        Some(Monitor { name, label, current: format!("{w}x{h}@{r:.2}"), scale: m["scale"].as_f64().unwrap_or(1.0), modes,
            x: m["x"].as_i64().unwrap_or(0), y: m["y"].as_i64().unwrap_or(0),
            lw: (w as f64 / m["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0)).round() as i64 })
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

// ---------- look & feel ----------
/// (key, section path, kind, min, max): every look setting Tunii writes. Numbers are clamped, bools must be true/false.
const LOOK: [(&str, &str, &str, f64, f64); 14] = [
    ("gaps_in", "general.gaps_in", "int", 0.0, 40.0),
    ("gaps_out", "general.gaps_out", "int", 0.0, 80.0),
    ("border_size", "general.border_size", "int", 0.0, 8.0),
    ("rounding", "decoration.rounding", "int", 0.0, 32.0),
    ("active_opacity", "decoration.active_opacity", "num", 0.5, 1.0),
    ("inactive_opacity", "decoration.inactive_opacity", "num", 0.4, 1.0),
    ("dim_inactive", "decoration.dim_inactive", "bool", 0.0, 0.0),
    ("blur", "decoration.blur.enabled", "bool", 0.0, 0.0),
    ("blur_size", "decoration.blur.size", "int", 1.0, 20.0),
    ("blur_passes", "decoration.blur.passes", "int", 1.0, 6.0),
    ("shadow", "decoration.shadow.enabled", "bool", 0.0, 0.0),
    ("animations", "animations.enabled", "bool", 0.0, 0.0),
    ("vrr", "misc.vrr", "int", 0.0, 2.0),
    ("hide_cursor", "cursor.inactive_timeout", "int", 0.0, 30.0),
];

/// The look settings as one hl.config({...}) call (+ layout, cursor size, startup apps).
fn look_lua(c: &Conf) -> String {
    // nested tables built from "a.b.c" paths
    let mut tree: BTreeMap<String, BTreeMap<String, BTreeMap<String, String>>> = BTreeMap::new();
    let mut put = |path: &str, val: String| {
        let p: Vec<&str> = path.split('.').collect();
        let (top, mid, leaf) = match p.len() { 2 => (p[0], "", p[1]), _ => (p[0], p[1], p[2]) };
        tree.entry(top.into()).or_default().entry(mid.into()).or_default().insert(leaf.into(), val);
    };
    for (key, path, kind, lo, hi) in LOOK {
        let Some(v) = c.get(key) else { continue };
        match kind {
            "bool" if v == "true" || v == "false" => put(path, v.clone()),
            "int" => if let Some(n) = num(v) { put(path, format!("{}", n.clamp(lo, hi).round() as i64)) },
            "num" => if let Some(n) = num(v) { put(path, format!("{:.2}", n.clamp(lo, hi))) },
            _ => {}
        }
    }
    if let Some(l) = c.get("layout").filter(|l| ["dwindle", "master", "monocle", "scrolling"].contains(&l.as_str())) {
        put("general.layout", format!("\"{l}\""));
    }
    let mut out = String::new();
    if !tree.is_empty() {
        let sections: Vec<String> = tree.iter().map(|(top, mids)| {
            let mut fields: Vec<String> = Vec::new();
            for (mid, leaves) in mids {
                let inner: Vec<String> = leaves.iter().map(|(k, v)| format!("{k} = {v}")).collect();
                if mid.is_empty() { fields.extend(inner) } else { fields.push(format!("{mid} = {{ {} }}", inner.join(", "))) }
            }
            format!("{top} = {{ {} }}", fields.join(", "))
        }).collect();
        out += &format!("hl.config({{ {} }})\n", sections.join(", "));
    }
    if let Some(n) = c.get("cursor_size").and_then(|v| num(v)).map(|n| n.clamp(16.0, 96.0) as i64) {
        out += &format!("hl.env(\"XCURSOR_SIZE\", \"{n}\")\nhl.env(\"HYPRCURSOR_SIZE\", \"{n}\")\n");
    }
    for id in c.get("autostart").map(|v| v.split(',').filter(|i| safe(i)).collect::<Vec<_>>()).unwrap_or_default() {
        out += &format!("hl.on(\"hyprland.start\", function() hl.exec_cmd(\"tunii --launch {id}\") end)\n");
    }
    out
}

/// One-click looks. "performance" turns off everything that costs GPU time.
fn preset(name: &str) -> Option<Vec<(&'static str, &'static str)>> {
    Some(match name {
        "torii" => vec![("gaps_in", "5"), ("gaps_out", "20"), ("border_size", "2"), ("rounding", "10"), ("active_opacity", "1"), ("inactive_opacity", "1"),
            ("dim_inactive", "false"), ("blur", "true"), ("blur_size", "6"), ("blur_passes", "3"), ("shadow", "true"), ("animations", "true")],
        "minimal" => vec![("gaps_in", "0"), ("gaps_out", "0"), ("border_size", "1"), ("rounding", "0"), ("active_opacity", "1"), ("inactive_opacity", "1"),
            ("dim_inactive", "false"), ("blur", "false"), ("shadow", "false"), ("animations", "true")],
        "soft" => vec![("gaps_in", "10"), ("gaps_out", "32"), ("border_size", "3"), ("rounding", "22"), ("active_opacity", "0.96"), ("inactive_opacity", "0.88"),
            ("dim_inactive", "false"), ("blur", "true"), ("blur_size", "10"), ("blur_passes", "4"), ("shadow", "true"), ("animations", "true")],
        "performance" => vec![("gaps_in", "4"), ("gaps_out", "8"), ("border_size", "2"), ("rounding", "6"), ("active_opacity", "1"), ("inactive_opacity", "1"),
            ("dim_inactive", "false"), ("blur", "false"), ("shadow", "false"), ("animations", "false")],
        _ => return None,
    })
}

/// What Hyprland uses right now, for settings Tunii hasn't saved yet (so the sliders start where things are).
fn live_option(path: &str) -> Option<String> {
    let o: Value = serde_json::from_str(&run(&["hyprctl", "-j", "getoption", &path.replace('.', ":")]).ok()?).ok()?;
    o["int"].as_i64().map(|i| i.to_string()).or_else(|| o["float"].as_f64().map(|f| format!("{f:.2}"))).or_else(|| o["str"].as_str().map(String::from))
        .or_else(|| o["bool"].as_bool().map(|b| b.to_string()))
        .or_else(|| o["css"].as_str().or(o["custom"].as_str()).map(|s| s.split_whitespace().next().unwrap_or("").to_string()))
}

fn look_state() -> Value {
    let c = load_conf();
    let mut m = serde_json::Map::new();
    for (key, path, kind, lo, hi) in LOOK {
        let v = c.get(key).cloned().or_else(|| live_option(path)).unwrap_or_default();
        let v = if kind == "bool" { json!(v == "true" || v == "1") } else { json!(num(&v).unwrap_or(lo)) };
        m.insert(key.into(), json!({ "value": v, "kind": kind, "min": lo, "max": hi }));
    }
    m.insert("layout".into(), json!(c.get("layout").cloned().or_else(|| live_option("general.layout")).unwrap_or_else(|| "dwindle".into())));
    m.insert("cursor_size".into(), json!(c.get("cursor_size").and_then(|v| num(v)).unwrap_or(24.0)));
    Value::Object(m)
}

/// "HH:MM" with real hours and minutes.
fn time_ok(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 5 && b[2] == b':' && t[..2].parse::<u8>().is_ok_and(|h| h < 24) && t[3..].parse::<u8>().is_ok_and(|m| m < 60)
}

/// The night light schedule (from, to), if both are set and valid.
fn night_times(c: &Conf) -> Option<(&str, &str)> {
    let (f, t) = (c.get("night_from")?, c.get("night_to")?);
    (time_ok(f) && time_ok(t) && f != t).then_some((f.as_str(), t.as_str()))
}

/// (Re)start the night light from the saved settings: now, as a schedule or all the time. Errs if it doesn't stay running.
fn night_apply(c: &Conf) -> Result<(), String> {
    let _ = run(&["pkill", "-x", "hyprsunset"]);
    let conf = hypr_dir().join("hyprsunset.conf");
    let Some(t) = c.get("night_light").and_then(|v| v.parse::<u32>().ok()).filter(|t| (1000..=6500).contains(t)) else {
        let _ = std::fs::remove_file(&conf);
        return Ok(());
    };
    let mut cmd = vec!["setsid".to_string(), "-f".into(), "hyprsunset".into()];
    if let Some((from, to)) = night_times(c) {
        let text = format!("# Written by Tunii (Display > Night light)\nprofile {{\n    time = {to}\n    identity = true\n}}\nprofile {{\n    time = {from}\n    temperature = {t}\n}}\n");
        std::fs::write(&conf, text).map_err(|e| format!("couldn't save the schedule: {e}"))?;
    } else {
        let _ = std::fs::remove_file(&conf);
        cmd.extend(["-t".into(), t.to_string()]);
    }
    torii_web::spawn(&cmd.iter().map(String::as_str).collect::<Vec<_>>());
    std::thread::sleep(std::time::Duration::from_millis(500));
    run(&["pgrep", "-x", "hyprsunset"]).map(|_| ()).map_err(|_| "Night light didn't start: this screen or session may not support it".to_string())
}

/// Save some keys (validated) and reload Hyprland.
fn set_keys(pairs: &[(String, String)]) -> Result<(), String> {
    let mut c = load_conf();
    for (k, v) in pairs {
        let known = LOOK.iter().any(|l| l.0 == k) || ["layout", "cursor_size", "sensitivity", "natural_scroll", "kb_layout", "kb_variant", "night_light", "night_from", "night_to", "mouse_accel", "repeat_rate", "repeat_delay", "follow_mouse"].contains(&k.as_str());
        if !known || v.contains('\n') {
            return Err(format!("Tunii doesn't know {k}"));
        }
        if v.is_empty() { c.remove(k); } else { c.insert(k.clone(), v.clone()); }
    }
    save_conf(&c)
}

// ---------- lock and sleep: ~/.config/hypr/hypridle.conf, written whole by Tunii ----------
/// (dim, lock, screen off, sleep) in minutes, 0 = never; and lock before sleep.
fn idle_text(dim: u32, lock: u32, off: u32, sleep: u32, lock_on_sleep: bool) -> String {
    let mut t = String::from("# Written by Tunii (Power page). Edit by hand and Tunii leaves it alone until you change a setting there.\ngeneral {\n    lock_cmd = pidof hyprlock || hyprlock\n");
    if lock_on_sleep {
        t += "    before_sleep_cmd = loginctl lock-session\n";
    }
    t += "    after_sleep_cmd = hyprctl dispatch 'hl.dsp.dpms({action = \"on\"})'\n}\n";
    let l = |m: u32, on: &str, resume: &str| if m == 0 { String::new() } else {
        format!("\nlistener {{\n    timeout = {}\n    on-timeout = {on}\n{}}}\n", m * 60, if resume.is_empty() { String::new() } else { format!("    on-resume = {resume}\n") })
    };
    t += &l(dim, "brightnessctl -s set 10", "brightnessctl -r");
    t += &l(lock, "loginctl lock-session", "");
    t += &l(off, "hyprctl dispatch 'hl.dsp.dpms({action = \"off\"})'", "hyprctl dispatch 'hl.dsp.dpms({action = \"on\"})'");
    t += &l(sleep, "systemctl suspend", "");
    t
}

/// Read the timers back from any hypridle.conf (Torii's sample or Tunii's own).
fn idle_parse(t: &str) -> Value {
    let (mut dim, mut lock, mut off, mut sleep) = (0, 0, 0, 0);
    let mut timeout = 0u32;
    for line in t.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
        if let Some(v) = line.strip_prefix("timeout") { timeout = v.trim_start_matches([' ', '=']).trim().parse().unwrap_or(0) / 60; }
        if let Some(cmd) = line.strip_prefix("on-timeout") {
            if cmd.contains("kbd_backlight") { continue }
            if cmd.contains("brightnessctl") { dim = timeout } else if cmd.contains("lock-session") { lock = timeout }
            else if cmd.contains("dpms") { off = timeout } else if cmd.contains("suspend") { sleep = timeout }
        }
    }
    let lock_on_sleep = t.lines().any(|l| l.trim_start().starts_with("before_sleep_cmd") && l.contains("lock"));
    json!({ "dim": dim, "lock": lock, "off": off, "sleep": sleep, "lockOnSleep": lock_on_sleep })
}

fn set_idle(v: &Value) -> Result<Value, String> {
    let m = |k: &str| v[k].as_u64().unwrap_or(0).min(240) as u32;
    let f = hypr_dir().join("hypridle.conf");
    if let Ok(old) = std::fs::read_to_string(&f) {
        if !old.starts_with("# Written by Tunii") && !hypr_dir().join("hypridle.conf.before-tunii").exists() {
            let _ = std::fs::write(hypr_dir().join("hypridle.conf.before-tunii"), old);
        }
    }
    let t = idle_text(m("dim"), m("lock"), m("off"), m("sleep"), v["lockOnSleep"].as_bool().unwrap_or(true));
    std::fs::write(&f, &t).map_err(|e| e.to_string())?;
    // hypridle reads its file once: restart it (only if it was running, the live USB has none)
    if run(&["pidof", "hypridle"]).is_ok() {
        let _ = run(&["pkill", "-x", "hypridle"]);
        torii_web::spawn(&["hypridle"]);
    }
    Ok(idle_parse(&t))
}

// ---------- display: keep or go back ----------
static DISPLAY_GEN: AtomicU64 = AtomicU64::new(0);

/// Apply a mode/scale; if the page doesn't say "keep" within 15 s (screen unreadable?), the old one comes back.
fn set_display(output: &str, mode: &str, scale: f64) -> Result<(), String> {
    if !(safe(output) && safe(mode)) || !(0.5..=3.0).contains(&scale) {
        return Err("bad display setting".into());
    }
    let before = load_conf();
    let mut c = before.clone();
    c.insert(format!("monitor.{output}"), format!("{mode}|{scale}"));
    save_conf(&c)?;
    let gen = DISPLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(15));
        if DISPLAY_GEN.load(Ordering::SeqCst) == gen {
            let _ = save_conf(&before);
        }
    });
    Ok(())
}

/// Mirror the left-to-right order of the screens: [(name, x, y)] with each screen's new top-left corner.
fn mirrored(mons: &[Monitor]) -> Vec<(String, i64, i64)> {
    let mut by_x: Vec<&Monitor> = mons.iter().collect();
    by_x.sort_by_key(|m| m.x);
    let widths: Vec<i64> = by_x.iter().map(|m| m.lw).collect();
    let mut x = 0;
    let mut out = Vec::new();
    for (i, m) in by_x.iter().enumerate().rev() {   // the last one on the right now goes first
        out.push((m.name.clone(), x, m.y));
        x += widths[i];
    }
    out
}

/// Put the screens in the other order (left <-> right), keeping each one's current mode and size.
fn swap_displays() -> Result<(), String> {
    let mons = parse_monitors(&run(&["hyprctl", "-j", "monitors", "all"])?);
    if mons.len() < 2 { return Err("only one screen".into()) }
    let mut c = load_conf();
    for (name, x, y) in mirrored(&mons) {
        let m = mons.iter().find(|m| m.name == name).ok_or("screen vanished")?;
        if !safe(&name) { continue }
        c.insert(format!("monitor.{name}"), format!("{}|{}", m.current, m.scale));
        c.insert(format!("monpos.{name}"), format!("{x}x{y}"));
    }
    save_conf(&c)
}

// ---------- apps (startup, defaults, --launch) ----------
fn app_dirs() -> Vec<PathBuf> {
    let home = torii_web::home();
    vec![home.join(".local/share/applications"), "/usr/local/share/applications".into(), home.join(".local/share/flatpak/exports/share/applications"),
         "/var/lib/flatpak/exports/share/applications".into(), "/usr/share/applications".into()]
}

fn desktop_file(id: &str) -> Option<PathBuf> {
    safe(id).then(|| app_dirs().into_iter().map(|d| d.join(format!("{id}.desktop"))).find(|p| p.exists()))?
}

fn desktop_field(text: &str, k: &str) -> Option<String> {
    text.lines().take_while(|l| !l.starts_with("[Desktop Action")).find_map(|l| l.strip_prefix(&format!("{k}="))).map(|v| v.trim().to_string())
}

/// Apps you'd open from the launcher: [{id, name}], sorted. `mime` keeps only apps that open that type.
fn apps(mime: Option<&str>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for d in app_dirs() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".desktop")).map(String::from) else { continue };
            if !safe(&id) || !seen.insert(id.clone()) { continue }
            let t = std::fs::read_to_string(&p).unwrap_or_default();
            if desktop_field(&t, "NoDisplay").as_deref() == Some("true") || desktop_field(&t, "Type").as_deref() != Some("Application") { continue }
            if let Some(m) = mime {
                if !desktop_field(&t, "MimeType").unwrap_or_default().split(';').any(|x| x == m) { continue }
            }
            out.push(json!({ "id": id, "name": desktop_field(&t, "Name").unwrap_or_else(|| id.clone()) }));
        }
    }
    out.sort_by_key(|a| a["name"].as_str().unwrap_or_default().to_lowercase());
    out
}

/// `tunii --launch ID`: start an app from its .desktop file (startup apps use this; field codes dropped).
fn launch(id: &str) {
    let Some(p) = desktop_file(id) else { return };
    let t = std::fs::read_to_string(p).unwrap_or_default();
    let Some(exec) = desktop_field(&t, "Exec") else { return };
    let cmd: Vec<&str> = exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect();
    torii_web::spawn(&["hyprctl", "dispatch", "exec", &cmd.join(" ")]);
}

fn defaults() -> Value {
    let browser = run(&["xdg-settings", "get", "default-web-browser"]).unwrap_or_default().trim().trim_end_matches(".desktop").to_string();
    let files = run(&["xdg-mime", "query", "default", "inode/directory"]).unwrap_or_default().trim().trim_end_matches(".desktop").to_string();
    json!({ "browser": browser, "files": files, "browsers": apps(Some("x-scheme-handler/https")), "fileManagers": apps(Some("inode/directory")) })
}

// ---------- shortcuts ----------
fn shortcuts() -> Value {
    let binds: Value = run(&["hyprctl", "-j", "binds"]).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!([]));
    let mods = |m: i64| {
        let mut v = Vec::new();
        for (bit, name) in [(64, "Super"), (4, "Ctrl"), (8, "Alt"), (1, "Shift")] {
            if m & bit != 0 { v.push(name.to_string()) }
        }
        v
    };
    json!(binds.as_array().cloned().unwrap_or_default().iter().filter(|b| !b["submap"].as_str().is_some_and(|s| !s.is_empty()))
        // Lua function binds without a description are internal (lid switch, startup catch-all)
        .filter(|b| b["dispatcher"] != "__lua" || b["description"].as_str().is_some_and(|d| !d.is_empty())).map(|b| {
        let mut keys = mods(b["modmask"].as_i64().unwrap_or(0));
        let key = b["key"].as_str().unwrap_or_default().to_string();
        let key = match key.as_str() { "mouse:272" => "Left click".into(), "mouse:273" => "Right click".into(), "mouse_down" => "Scroll down".into(), "mouse_up" => "Scroll up".into(), "left" | "right" | "up" | "down" => format!("{}{}", key[..1].to_uppercase(), &key[1..]), k => k.replace("XF86", "") };
        if key.starts_with("Super_") { keys = vec!["Super (tap)".into()] } else { keys.push(key) }
        let what = b["description"].as_str().filter(|d| !d.is_empty()).map(String::from)
            .unwrap_or_else(|| format!("{} {}", b["dispatcher"].as_str().unwrap_or_default(), b["arg"].as_str().unwrap_or_default()).trim().to_string());
        json!({ "keys": keys, "what": what })
    }).collect::<Vec<_>>())
}

// ---------- devices ----------
fn bt_devices(kind: &str) -> Vec<(String, String)> {
    run(&["timeout", "4", "bluetoothctl", "devices", kind]).unwrap_or_default().lines()
        .filter_map(|l| { let r = l.strip_prefix("Device ")?; let (mac, name) = r.split_once(' ')?; Some((mac.to_string(), name.to_string())) }).collect()
}

fn mac_ok(m: &str) -> bool {
    m.len() == 17 && m.chars().all(|c| c.is_ascii_hexdigit() || c == ':')
}

fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    Ok(match ch {
        "look" => look_state(),
        "set" => {
            let pairs: Vec<(String, String)> = arg.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), match v { Value::String(s) => s.clone(), v => v.to_string() })).collect()).unwrap_or_default();
            set_keys(&pairs)?;
            Value::Null
        }
        "preset" => {
            let p = preset(arg.as_str().unwrap_or_default()).ok_or("no such look")?;
            set_keys(&p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())?;
            look_state()
        }
        "displays" => {
            let c = load_conf();
            json!(parse_monitors(&run(&["hyprctl", "-j", "monitors", "all"]).unwrap_or_default()).iter().map(|m| json!({
                "name": m.name, "label": m.label, "current": m.current, "scale": m.scale,
                "modes": m.modes.iter().map(|x| json!({ "id": x, "label": mode_label(x) })).collect::<Vec<_>>() })).collect::<Vec<_>>())
                .as_array().cloned().map(|d| json!({ "displays": d, "night": c.get("night_light"), "nightFrom": c.get("night_from"), "nightTo": c.get("night_to") })).unwrap_or(json!({}))
        }
        "swapDisplays" => {
            swap_displays()?;
            Value::Null
        }
        "setDisplay" => {
            set_display(&s("output"), &s("mode"), arg["scale"].as_f64().unwrap_or(1.0))?;
            Value::Null
        }
        "keepDisplay" => {
            DISPLAY_GEN.fetch_add(1, Ordering::SeqCst);
            Value::Null
        }
        "night" => {
            // arg: null = off, or { temp: warmth in K, from, to: "HH:MM" or "" for all night }; hyprsunset now, tunii.lua for next login
            let mut c = load_conf();
            match arg["temp"].as_u64().filter(|t| (1000..=6500).contains(t)) {
                Some(t) => {
                    c.insert("night_light".into(), t.to_string());
                    for (k, a) in [("night_from", "from"), ("night_to", "to")] {
                        match arg[a].as_str().filter(|v| time_ok(v)) { Some(v) => { c.insert(k.into(), v.into()); } None => { c.remove(k); } }
                    }
                }
                None => { for k in ["night_light", "night_from", "night_to"] { c.remove(k); } }
            }
            save_conf(&c)?;
            night_apply(&c)?;
            Value::Null
        }
        "sound" => {
            let sinks = parse_sinks(&run(&["wpctl", "status"]).unwrap_or_default());
            let vol = run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]).ok().and_then(|o| o.split_whitespace().nth(1)?.parse::<f64>().ok());
            json!({ "sinks": sinks.iter().map(|s| json!({ "id": s.id, "name": s.name, "default": s.default })).collect::<Vec<_>>(), "volume": vol.map(|v| (v * 100.0).round()) })
        }
        "setSink" => {
            let id = arg.as_str().unwrap_or_default();
            if !id.chars().all(|c| c.is_ascii_digit()) { return Err("bad device".into()) }
            run(&["wpctl", "set-default", id])?;
            Value::Null
        }
        "setVolume" => {
            let v = arg.as_f64().unwrap_or(50.0).clamp(0.0, 150.0);
            run(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", v / 100.0)])?;
            Value::Null
        }
        "bluetooth" => {
            let show = run(&["timeout", "4", "bluetoothctl", "show"]).unwrap_or_default();
            let connected: Vec<String> = bt_devices("Connected").into_iter().map(|d| d.0).collect();
            json!({ "present": show.contains("Controller"), "on": show.contains("Powered: yes"),
                    "devices": bt_devices("Paired").iter().map(|(m, n)| json!({ "mac": m, "name": n, "connected": connected.contains(m) })).collect::<Vec<_>>() })
        }
        "btPower" => {
            run(&["timeout", "4", "bluetoothctl", "power", if arg.as_bool().unwrap_or(false) { "on" } else { "off" }])?;
            Value::Null
        }
        "btConnect" => {
            let mac = s("mac");
            if !mac_ok(&mac) { return Err("bad device".into()) }
            run(&["timeout", "20", "bluetoothctl", if arg["on"].as_bool().unwrap_or(true) { "connect" } else { "disconnect" }, &mac])?;
            Value::Null
        }
        "btScan" => {
            let paired: Vec<String> = bt_devices("Paired").into_iter().map(|d| d.0).collect();
            let _ = run(&["timeout", "15", "bluetoothctl", "--timeout", "10", "scan", "on"]);
            json!(bt_devices("").into_iter().filter(|(m, n)| !paired.contains(m) && n.replace('-', ":") != *m).map(|(m, n)| json!({ "mac": m, "name": n })).collect::<Vec<_>>())
        }
        "btPair" => {
            let mac = arg.as_str().unwrap_or_default();
            if !mac_ok(mac) { return Err("bad device".into()) }
            run(&["timeout", "40", "sh", "-c", "bluetoothctl pair \"$1\" && bluetoothctl trust \"$1\" && bluetoothctl connect \"$1\"", "pair", mac])?;
            Value::Null
        }
        "input" => {
            let c = load_conf();
            json!({ "sensitivity": c.get("sensitivity").and_then(|v| num(v)).unwrap_or(0.0), "natural": c.get("natural_scroll").is_some_and(|v| v == "true"),
                    "accel": c.get("mouse_accel").is_none_or(|v| v == "true"), "follow": c.get("follow_mouse").is_none_or(|v| v == "true"),
                    "repeatRate": c.get("repeat_rate").and_then(|v| num(v)).unwrap_or(25.0), "repeatDelay": c.get("repeat_delay").and_then(|v| num(v)).unwrap_or(600.0),
                    "layout": c.get("kb_layout").cloned().unwrap_or_else(|| "us".into()),
                    "layouts": layouts().iter().map(|(k, n)| json!({ "id": k, "name": n })).collect::<Vec<_>>() })
        }
        "idle" => idle_parse(&std::fs::read_to_string(hypr_dir().join("hypridle.conf")).unwrap_or_default()),
        "setIdle" => set_idle(&arg)?,
        "power" => {
            let bright = run(&["brightnessctl", "-m", "-c", "backlight"]).ok().and_then(|o| o.split(',').nth(3).map(|p| p.trim_end_matches('%').parse::<f64>().ok())).flatten();
            // only the profiles this PC really has (a VM or many laptops offer just power-saver and balanced)
            let modes: Vec<String> = run(&["powerprofilesctl", "list"]).unwrap_or_default().lines()
                .filter_map(|l| l.trim().trim_start_matches('*').trim().strip_suffix(':').map(str::to_string))
                .filter(|m| ["performance", "balanced", "power-saver"].contains(&m.as_str())).collect();
            json!({ "mode": run(&["powerprofilesctl", "get"]).ok().map(|m| m.trim().to_string()), "modes": modes, "brightness": bright })
        }
        "setPower" => {
            let m = arg.as_str().unwrap_or_default();
            if !["performance", "balanced", "power-saver"].contains(&m) { return Err("bad mode".into()) }
            run(&["powerprofilesctl", "set", m])?;
            Value::Null
        }
        "setBrightness" => {
            run(&["brightnessctl", "-c", "backlight", "set", &format!("{}%", arg.as_f64().unwrap_or(50.0).clamp(5.0, 100.0).round())])?;
            Value::Null
        }
        "shortcuts" => shortcuts(),
        "startup" => {
            let c = load_conf();
            let on: Vec<String> = c.get("autostart").map(|v| v.split(',').filter(|i| safe(i)).map(String::from).collect()).unwrap_or_default();
            json!({ "on": on, "apps": apps(None) })
        }
        "setStartup" => {
            let ids: Vec<String> = arg.as_array().map(|v| v.iter().filter_map(|x| x.as_str()).filter(|i| desktop_file(i).is_some()).map(String::from).collect()).unwrap_or_default();
            let mut c = load_conf();
            if ids.is_empty() { c.remove("autostart"); } else { c.insert("autostart".into(), ids.join(",")); }
            save_conf(&c)?;
            Value::Null
        }
        "defaults" => defaults(),
        "setDefault" => {
            let id = s("id");
            if desktop_file(&id).is_none() { return Err("That app isn't installed".into()) }
            let f = format!("{id}.desktop");
            match s("kind").as_str() {
                "browser" => { run(&["xdg-settings", "set", "default-web-browser", &f])?; }
                "files" => { run(&["xdg-mime", "default", &f, "inode/directory"])?; }
                _ => return Err("bad kind".into()),
            }
            defaults()
        }
        "decorii" => { torii_web::spawn(&["decorii"]); Value::Null }
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--launch") {
        return launch(args.get(2).map(String::as_str).unwrap_or_default());
    }
    if args.get(1).map(String::as_str) == Some("--keys") {   // Super+? cheat sheet: plain lines for rofi
        for b in shortcuts().as_array().into_iter().flatten() {
            let keys: Vec<&str> = b["keys"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            println!("{:<26}{}", keys.join(" + "), b["what"].as_str().unwrap_or_default());
        }
        return;
    }
    torii_web::app("org.torii.Tunii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_settings_become_safe_lua() {
        let mut c = Conf::new();
        c.insert("gaps_in".into(), "99".into());
        c.insert("blur".into(), "false".into());
        c.insert("blur_size".into(), "8".into());
        c.insert("active_opacity".into(), "0.9".into());
        c.insert("shadow".into(), "maybe".into());
        c.insert("layout".into(), "master\") os.exit(".into());
        c.insert("cursor_size".into(), "32".into());
        c.insert("autostart".into(), "org.mozilla.firefox,bad\"id".into());
        let l = look_lua(&c);
        assert!(l.contains("gaps_in = 40"), "{l}");
        assert!(l.contains("blur = { enabled = false, size = 8 }"), "{l}");
        assert!(l.contains("active_opacity = 0.90"));
        assert!(!l.contains("shadow") && !l.contains("os.exit") && !l.contains("bad"));
        assert!(l.contains("XCURSOR_SIZE\", \"32") && l.contains("tunii --launch org.mozilla.firefox"));
        for p in ["torii", "minimal", "soft", "performance"] {
            assert!(preset(p).unwrap().iter().all(|(k, _)| LOOK.iter().any(|l| l.0 == *k)));
        }
        assert!(set_keys(&[("evil".into(), "1".into())]).is_err());
    }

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
        c.insert("night_from".into(), "20:30".into());
        c.insert("night_to".into(), "07:00".into());
        assert!(lua(&c).contains("hl.exec_cmd(\"hyprsunset\")"), "scheduled: no -t");
        c.insert("night_to".into(), "25:00".into());
        assert!(night_times(&c).is_none() && lua(&c).contains("hyprsunset -t 3500"), "bad time falls back to all night");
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
        let two = |a: i64, b: i64| vec![
            Monitor { name: "A".into(), label: "".into(), current: "".into(), scale: 1.0, modes: vec![], x: a, y: 0, lw: 1920 },
            Monitor { name: "B".into(), label: "".into(), current: "".into(), scale: 1.0, modes: vec![], x: b, y: 0, lw: 1280 }];
        assert_eq!(mirrored(&two(0, 1920)), vec![("B".to_string(), 0, 0), ("A".to_string(), 1280, 0)]);
        let mut c = Conf::new();
        c.insert("monitor.A".into(), "1920x1080@60|1".into());
        c.insert("monpos.A".into(), "1280x0".into());
        assert!(lua(&c).contains("position = \"1280x0\""));
    }

    #[test]
    fn idle_settings_round_trip_and_read_torii_sample() {
        let sample = include_str!("../../../overlay/etc/skel/.config/hypr/hypridle.conf");
        assert_eq!(idle_parse(sample), json!({ "dim": 2, "lock": 5, "off": 5, "sleep": 30, "lockOnSleep": true }));
        let t = idle_text(0, 10, 15, 0, false);
        assert_eq!(idle_parse(&t), json!({ "dim": 0, "lock": 10, "off": 15, "sleep": 0, "lockOnSleep": false }));
        assert!(!t.contains("suspend") && !t.contains("before_sleep"));
    }

    #[test]
    fn new_input_keys_are_clamped() {
        let mut c = Conf::new();
        c.insert("mouse_accel".into(), "false".into());
        c.insert("repeat_rate".into(), "999".into());
        c.insert("vrr".into(), "2".into());
        let l = lua(&c);
        assert!(l.contains("accel_profile = \"flat\"") && l.contains("repeat_rate = 80") && l.contains("vrr = 2"), "{l}");
    }
}
