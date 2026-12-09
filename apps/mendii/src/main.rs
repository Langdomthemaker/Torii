//! Mendii: Torii's fix-it app. Checks the usual suspects (internet, sound, disk, updates, services, Bluetooth),
//! says in plain words what's wrong, fixes it with one button, and always shows the commands it used,
//! so next time you know them. New: describe the problem in your own words, recent errors, and a watcher
//! (`mendii --watch`, a user timer) that fixes what needs no password while you're away.
use std::path::{Path, PathBuf};
use torii_web::{json, run, Value};

mod timemachine;

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    state: &'static str, // "ok", "warn", "bad"
    summary: String,
    fix: Option<Fix>,
    said: String, // the tool's own words, shown under the details (not as the headline)
}

#[derive(Clone, Debug, PartialEq)]
struct Fix {
    label: &'static str,
    steps: Vec<Vec<String>>, // each one program + args, run in order, no shell
}

fn ok(summary: impl Into<String>) -> Found { Found { state: "ok", summary: summary.into(), fix: None, said: String::new() } }
/// Nothing to check here (no Bluetooth chip, say): grey, not green.
fn none(summary: impl Into<String>) -> Found { Found { state: "", ..ok(summary) } }
fn found(state: &'static str, summary: impl Into<String>, label: &'static str, steps: &[&[&str]]) -> Found {
    let steps = steps.iter().map(|s| s.iter().map(|a| a.to_string()).collect()).collect();
    Found { state, summary: summary.into(), fix: Some(Fix { label, steps }), said: String::new() }
}

struct Check {
    id: &'static str,
    title: &'static str,
    how: &'static str, // the command(s) shown under "How Mendii checks"
    run: fn() -> Found,
}

const CHECKS: [Check; 12] = [
    Check { id: "internet", title: "Internet", how: "nmcli radio wifi\nnmcli -t -f CONNECTIVITY general", run: check_internet },
    Check { id: "sound", title: "Sound", how: "wpctl get-volume @DEFAULT_AUDIO_SINK@", run: check_sound },
    Check { id: "disk", title: "Disk space", how: "df -B1 --output=size,avail /", run: check_disk },
    Check { id: "updates", title: "Updates", how: "dpkg --audit", run: check_updates },
    Check { id: "services", title: "Background services", how: "systemctl --failed --plain --no-legend", run: check_services },
    Check { id: "bluetooth", title: "Bluetooth", how: "bluetoothctl show", run: check_bluetooth },
    Check { id: "names", title: "Website names (DNS)", how: "getent ahosts deb.debian.org", run: check_names },
    Check { id: "clock", title: "Clock", how: "timedatectl show -p NTP -p NTPSynchronized", run: check_clock },
    Check { id: "graphics", title: "Graphics driver", how: "torii-drivers --status", run: check_graphics },
    Check { id: "memory", title: "Memory", how: "grep -E 'MemTotal|MemAvailable' /proc/meminfo\ncat /proc/swaps", run: check_memory },
    Check { id: "battery", title: "Battery", how: "cat /sys/class/power_supply/BAT*/{capacity,energy_full,energy_full_design}", run: check_battery },
    Check { id: "printer", title: "Printers", how: "lpstat -p", run: check_printer },
];

// ---------- checks ----------
fn check_internet() -> Found {
    if run(&["nmcli", "radio", "wifi"]).is_ok_and(|s| s.trim() == "disabled") && !online() {
        return found("bad", "Wi-Fi is switched off", "Turn Wi-Fi on", &[&["nmcli", "radio", "wifi", "on"]]);
    }
    match run(&["nmcli", "-t", "-f", "CONNECTIVITY", "general"]).map(|s| s.trim().to_string()).as_deref() {
        Ok("full") => ok("Connected"),
        Ok("limited") | Ok("portal") => found("warn", "Connected, but the internet isn't reachable. Some Wi-Fi needs a sign-in page in the browser.",
            "Reconnect", &[&["nmcli", "networking", "off"], &["nmcli", "networking", "on"]]),
        Ok(_) => found("bad", "Not connected", "Reconnect", &[&["nmcli", "networking", "off"], &["nmcli", "networking", "on"]]),
        Err(e) => Found { said: e.clone(), ..found("bad", "The network service isn't answering", "Restart networking", &[&["pkexec", "systemctl", "restart", "NetworkManager"]]) },
    }
}

fn online() -> bool {
    run(&["nmcli", "-t", "-f", "CONNECTIVITY", "general"]).is_ok_and(|s| s.trim() == "full")
}

/// "Volume: 0.40 [MUTED]" -> (0.40, true)
fn parse_volume(s: &str) -> Option<(f32, bool)> {
    let v = s.split_whitespace().nth(1)?.parse().ok()?;
    Some((v, s.contains("[MUTED]")))
}

fn check_sound() -> Found {
    let restart: &[&[&str]] = &[&["systemctl", "--user", "restart", "pipewire", "pipewire-pulse", "wireplumber"]];
    match run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]).ok().as_deref().and_then(parse_volume) {
        None => found("bad", "The sound service isn't answering", "Restart sound", restart),
        Some((_, true)) => found("warn", "Sound is muted", "Unmute", &[&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "0"]]),
        Some((v, _)) if v < 0.05 => found("warn", "The volume is all the way down", "Turn it up",
            &[&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "0.5"]]),
        Some((v, _)) => ok(format!("Working, volume {}%", (v * 100.0).round() as u32)),
    }
}

/// df -B1 --output=size,avail / -> (size, avail) in bytes
fn parse_df(s: &str) -> Option<(u64, u64)> {
    let mut it = s.lines().nth(1)?.split_whitespace().map(|x| x.parse::<u64>());
    Some((it.next()?.ok()?, it.next()?.ok()?))
}

fn gb(b: u64) -> String {
    format!("{:.0} GB", b as f64 / 1e9)
}

fn check_disk() -> Found {
    let Some((size, avail)) = run(&["df", "-B1", "--output=size,avail", "/"]).ok().as_deref().and_then(parse_df) else {
        return none("Couldn't read the disk size");
    };
    let clean: &[&[&str]] = &[&["pkexec", "apt-get", "clean"], &["flatpak", "uninstall", "--unused", "-y", "--noninteractive"]];
    if avail < size / 20 || avail < 3_000_000_000 {
        found("bad", format!("Almost full: {} left of {}", gb(avail), gb(size)), "Free up space", clean)
    } else if avail < size / 10 {
        found("warn", format!("Getting full: {} left of {}", gb(avail), gb(size)), "Free up space", clean)
    } else {
        ok(format!("{} free of {}", gb(avail), gb(size)))
    }
}

fn check_updates() -> Found {
    match run(&["dpkg", "--audit"]) {
        Ok(s) if s.trim().is_empty() => ok("Nothing half-installed"),
        Ok(said) | Err(said) => Found { said, ..found("bad", "An update or install didn't finish", "Finish it",
            &[&["pkexec", "sh", "-c", "dpkg --configure -a && apt-get -f install -y"]]) },
    }
}

/// `systemctl --failed --plain --no-legend` -> unit names
fn failed_units(s: &str) -> Vec<String> {
    s.lines().filter_map(|l| l.split_whitespace().next()).filter(|u| u.contains('.')).map(String::from).collect()
}

fn check_services() -> Found {
    let units = failed_units(&run(&["systemctl", "--failed", "--plain", "--no-legend"]).unwrap_or_default());
    if units.is_empty() {
        return ok("All running");
    }
    let mut cmd = vec!["pkexec", "systemctl", "restart"];
    cmd.extend(units.iter().map(String::as_str));
    let names = units.iter().map(|u| u.trim_end_matches(".service")).collect::<Vec<_>>().join(", ");
    found("warn", format!("Stopped with an error: {names}"), "Restart them", &[&cmd])
}

fn check_bluetooth() -> Found {
    match run(&["timeout", "4", "bluetoothctl", "show"]) { // waits forever if bluetoothd is down
        Ok(s) if s.contains("Powered: yes") => ok("On"),
        Ok(s) if s.contains("Powered: no") => found("warn", "Switched off", "Turn on", &[&["timeout", "4", "bluetoothctl", "power", "on"]]),
        _ => none("This computer has no Bluetooth"),
    }
}

fn check_names() -> Found {
    if !online() {
        return none("Needs the internet first");
    }
    match run(&["timeout", "5", "getent", "ahosts", "deb.debian.org"]) {
        Ok(s) if !s.trim().is_empty() => ok("Websites are found by name"),
        _ => found("bad", "Connected, but website names don't resolve. On a hotel or train Wi-Fi, run torii-dns off in Termii until you've signed in.",
            "Restart name lookups", &[&["pkexec", "systemctl", "restart", "systemd-resolved"]]),
    }
}

/// `timedatectl show -p NTP -p NTPSynchronized` -> (sync on, synced)
fn parse_timedate(s: &str) -> (bool, bool) {
    (s.lines().any(|l| l == "NTP=yes"), s.lines().any(|l| l == "NTPSynchronized=yes"))
}

fn check_clock() -> Found {
    let Ok(out) = run(&["timedatectl", "show", "-p", "NTP", "-p", "NTPSynchronized"]) else { return none("Couldn't read the clock settings") };
    match parse_timedate(&out) {
        (_, true) => ok("Right on time"),
        (false, _) => found("warn", "The clock doesn't set itself. A wrong clock breaks websites, Steam and updates.", "Set it automatically",
            &[&["pkexec", "timedatectl", "set-ntp", "true"]]),
        (true, false) if online() => found("warn", "Not synced yet. A wrong clock breaks websites and updates.", "Sync now",
            &[&["pkexec", "systemctl", "restart", "systemd-timesyncd"]]),
        _ => ok("Will sync once you're online"),
    }
}

fn check_graphics() -> Found {
    let status = run(&["torii-drivers", "--status"]).unwrap_or_default();
    if status.contains("Finish NVIDIA") {
        found("warn", "One more step for the NVIDIA driver: approve its key on the blue screen at the next restart.", "Restart now", &[&["systemctl", "reboot"]])
    } else if status.contains("Set up NVIDIA") {
        // torii-drivers asks questions, so it opens in a terminal window where you can answer them
        found("bad", "Your NVIDIA graphics have no driver yet, so games run slowly.", "Set it up", &[&["foot", "torii-drivers"]])
    } else if Path::new("/dev/dri/renderD128").exists() {
        ok("Working")
    } else {
        none("No graphics card found for games")
    }
}

/// /proc/meminfo -> (total, available) in kB
fn parse_meminfo(s: &str) -> Option<(u64, u64)> {
    let get = |k: &str| s.lines().find(|l| l.starts_with(k))?.split_whitespace().nth(1)?.parse().ok();
    Some((get("MemTotal:")?, get("MemAvailable:")?))
}

fn check_memory() -> Found {
    let Some((total, avail)) = std::fs::read_to_string("/proc/meminfo").ok().as_deref().and_then(parse_meminfo) else { return none("Couldn't read memory") };
    let swap = std::fs::read_to_string("/proc/swaps").map(|s| s.lines().count() > 1).unwrap_or(false);
    let gbk = |k: u64| format!("{:.1} GB", k as f64 / 1_048_576.0);
    if !swap {
        found("warn", format!("{} free of {}, and no backup memory (zram) is on: a big game can freeze the computer.", gbk(avail), gbk(total)),
            "Turn zram on", &[&["pkexec", "systemctl", "restart", "systemd-zram-setup@zram0"]])
    } else if avail < total / 10 {
        Found { state: "warn", summary: format!("Almost full: {} free of {}. Gamii's Task manager shows what's using it and can close it.", gbk(avail), gbk(total)), fix: None, said: String::new() }
    } else {
        ok(format!("{} free of {}", gbk(avail), gbk(total)))
    }
}

fn check_battery() -> Found {
    let Some(bat) = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten()
        .map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("BAT"))) else {
        return none("No battery (a desktop)");
    };
    let num = |f: &str| std::fs::read_to_string(bat.join(f)).ok().and_then(|v| v.trim().parse::<f64>().ok());
    let cap = num("capacity").unwrap_or(0.0);
    let health = num("energy_full").zip(num("energy_full_design")).or(num("charge_full").zip(num("charge_full_design")))
        .filter(|(_, d)| *d > 0.0).map(|(f, d)| (f / d * 100.0).round());
    match health {
        Some(h) if h < 60.0 => Found { state: "warn", summary: format!("{cap:.0}% charged. Worn: it holds {h:.0}% of what it did new; a new battery will last much longer."), fix: None, said: String::new() },
        Some(h) => ok(format!("{cap:.0}% charged, health {h:.0}%")),
        None => ok(format!("{cap:.0}% charged")),
    }
}

fn check_printer() -> Found {
    let Ok(out) = run(&["lpstat", "-p"]) else { return none("No printers set up") };
    let stopped: Vec<&str> = out.lines().filter(|l| l.contains("disabled")).filter_map(|l| l.split_whitespace().nth(1)).collect();
    if stopped.is_empty() {
        return if out.trim().is_empty() { none("No printers set up") } else { ok("Ready") };
    }
    let mut cmd = vec!["pkexec", "cupsenable"];
    cmd.extend(&stopped);
    found("warn", format!("Stopped after an error: {}", stopped.join(", ")), "Start them again", &[&cmd])
}

/// Run a fix's steps in order; stop at the first that fails.
fn apply(fix: &Fix) -> Result<(), String> {
    for step in &fix.steps {
        let argv: Vec<&str> = step.iter().map(String::as_str).collect();
        run(&argv)?;
    }
    Ok(())
}

fn shown(fix: &Fix) -> String {
    fix.steps.iter().map(|s| s.join(" ")).collect::<Vec<_>>().join("\n")
}

fn found_json(c: &Check, f: &Found) -> Value {
    json!({ "id": c.id, "title": c.title, "how": c.how, "state": f.state, "summary": f.summary, "said": f.said,
            "fix": f.fix.as_ref().map(|x| json!({ "label": x.label, "commands": shown(x) })) })
}

fn check(id: &str) -> Option<&'static Check> {
    CHECKS.iter().find(|c| c.id == id)
}

/// Plain words -> which checks to run and what else to try. Offline keyword rules, no AI.
const PROBLEMS: [(&[&str], &[&str], &str); 9] = [
    (&["wifi", "wi-fi", "internet", "network", "connect", "offline", "ethernet", "website", "online"], &["internet"],
     "If one website fails but others work, it's the website. A sign-in page (hotel, school) opens when you visit any http site in the browser."),
    (&["sound", "audio", "speaker", "speakers", "headphone", "headphones", "hear", "volume", "mic", "microphone", "noise"], &["sound"],
     "Headphones or HDMI: pick where sound goes in Tunii > Sound. A microphone that isn't heard is usually muted in the app itself (Discord, OBS)."),
    (&["bluetooth", "earbuds", "airpods", "pair", "controller", "gamepad"], &["bluetooth"],
     "To pair: put the device in pairing mode first, then add it in Tunii > Bluetooth. Controllers pair the same way."),
    (&["slow", "slower", "lag", "lags", "laggy", "lagging", "stutter", "stutters", "stuttering", "fps", "freeze", "freezes", "freezing", "frozen", "hot", "overheating", "fan", "hang", "hangs"], &["disk", "services"],
     "Gamii shows what's using the computer right now and can close it. For one game, Gamii > Tweak a game sets the best options for it."),
    (&["space", "full", "storage", "disk", "gb left"], &["disk"],
     "Big folders are usually Downloads, old Steam games and Videos. Free up space also clears saved installer files."),
    (&["update", "updates", "updating", "install", "installing", "apt", "package", "dpkg", "broken", "storii"], &["updates", "disk"],
     "If an update broke something, Go back in time (below) restarts the computer as it was before that update."),
    (&["screen", "display", "monitor", "flicker", "resolution", "hdmi", "blurry", "black screen", "tearing"], &[],
     "Resolution, refresh rate and scale are in Tunii > Display. On NVIDIA, open Termii and run torii-drivers to check the graphics driver."),
    (&["crash", "crashes", "crashed", "crashing", "close", "closes", "closing", "won't open", "wont open", "doesn't open", "not opening", "error"], &["services"],
     "Recent errors (below) shows what crashed. Removing and reinstalling the app in Storii fixes most broken apps."),
    (&["boot", "start", "startup", "login", "after update", "broke", "worked yesterday"], &["updates"],
     "Go back in time (below) restarts the computer from a copy made before the change. Your files are never touched."),
];

fn diagnose(text: &str) -> Value {
    let (ids, tips) = matches(text);
    let results: Vec<Value> = ids.iter().filter_map(|id| check(id)).map(|c| found_json(c, &(c.run)())).collect();
    json!({ "matched": !tips.is_empty(), "results": results, "tips": tips })
}

/// Which checks and tips fit the words (pure, so it's tested).
fn matches(text: &str) -> (Vec<&'static str>, Vec<&'static str>) {
    let t = text.to_lowercase();
    let mut ids: Vec<&str> = Vec::new();
    let mut tips: Vec<&str> = Vec::new();
    // whole words ("hot" must not match "screenshot"); phrases with a space match as phrases
    let said: Vec<&str> = t.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'')).filter(|w| !w.is_empty()).collect();
    for (words, checks, tip) in PROBLEMS {
        if words.iter().any(|w| if w.contains(' ') { t.contains(w) } else { said.contains(w) }) {
            tips.push(tip);
            for c in checks {
                if !ids.contains(c) {
                    ids.push(c);
                }
            }
        }
    }
    (ids, tips)
}

/// This boot's errors, grouped by program, newest first: "pipewire: 3 errors, last: ...".
fn recent_errors() -> Value {
    let out = run(&["journalctl", "-b", "-p", "err", "-o", "json", "--no-pager", "-n", "300"]).unwrap_or_default();
    let mut groups: Vec<(String, u32, String)> = Vec::new();
    for l in out.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
        let who = v["SYSLOG_IDENTIFIER"].as_str().or(v["_COMM"].as_str()).unwrap_or("system").to_string();
        let msg = v["MESSAGE"].as_str().unwrap_or_default().chars().take(220).collect::<String>();
        match groups.iter_mut().find(|g| g.0 == who) {
            Some(g) => g.1 += 1,
            None => groups.push((who, 1, msg)),
        }
    }
    json!(groups.iter().take(15).map(|(w, n, m)| json!({ "who": w, "count": n, "last": m })).collect::<Vec<_>>())
}

// ---------- the watcher (mendii --watch, from a user timer) ----------
fn watch_file() -> PathBuf {
    torii_web::cache_dir("mendii").join("watch.json")
}

fn notify(title: &str, body: &str) {
    // the desktop's notification service, if one runs (Torii's shell brings it); nothing happens otherwise
    let _ = run(&["gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications",
        "--method", "org.freedesktop.Notifications.Notify", "Mendii", "0", "mendii", title, body, "[]", "{}", "8000"]);
}

/// Check everything; fix what needs no password (a stuck sound service); write what's left for the app; notify.
fn watch() {
    let st = settings();
    let mut left = Vec::new();
    let mut fixed = Vec::new();
    for c in &CHECKS {
        let f = (c.run)();
        if f.state != "bad" && f.state != "warn" {
            continue;
        }
        let quiet = f.fix.as_ref().is_some_and(|x| x.steps.iter().all(|s| s[0] != "pkexec") && c.id == "sound" && f.summary.contains("isn't answering"));
        if quiet && st["autofix"].as_bool() != Some(false) && f.fix.as_ref().is_some_and(|x| apply(x).is_ok()) {
            fixed.push(format!("{}: fixed by itself", c.title));
            continue;
        }
        if f.state == "bad" || c.id == "disk" || c.id == "services" {
            left.push(found_json(c, &f));
        }
    }
    let _ = std::fs::create_dir_all(watch_file().parent().unwrap_or(std::path::Path::new("/tmp")));
    let _ = std::fs::write(watch_file(), json!({ "at": now(), "left": left, "fixed": fixed }).to_string());
    if !left.is_empty() && st["notify"].as_bool() != Some(false) {
        let names: Vec<&str> = left.iter().filter_map(|v| v["title"].as_str()).collect();
        notify("Mendii found something", &format!("{}. Open Mendii to fix it.", names.join(", ")));
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn watcher_on() -> bool {
    run(&["systemctl", "--user", "is-enabled", "mendii-watch.timer"]).is_ok_and(|s| s.trim() == "enabled")
}

// ---------- settings (~/.config/mendii/settings.json) ----------
fn settings_file() -> PathBuf {
    torii_web::config_dir().join("mendii/settings.json")
}

fn settings() -> Value {
    let mut v = json!({ "notify": true, "autofix": true, "every": "6h" });
    if let Some(Value::Object(m)) = std::fs::read_to_string(settings_file()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        for (k, x) in m {
            if v.get(&k).is_some() {
                v[&k] = x;
            }
        }
    }
    v["every"] = json!(timer_every());
    v
}

const EVERY: [(&str, &str); 3] = [("6h", "6h"), ("day", "1d"), ("week", "7d")];

/// The watcher timer's interval, from the user's drop-in (6h when there's none).
fn timer_every() -> &'static str {
    let t = std::fs::read_to_string(timer_dropin()).unwrap_or_default();
    EVERY.iter().find(|(_, d)| t.contains(&format!("OnUnitActiveSec={d}"))).map(|e| e.0).unwrap_or("6h")
}

fn timer_dropin() -> PathBuf {
    torii_web::config_dir().join("systemd/user/mendii-watch.timer.d/every.conf")
}

fn set_settings(patch: &Value) -> Result<Value, String> {
    let mut v = settings();
    for k in ["notify", "autofix"] {
        if let Some(b) = patch[k].as_bool() {
            v[k] = json!(b);
        }
    }
    if let Some((_, d)) = patch["every"].as_str().and_then(|e| EVERY.iter().find(|x| x.0 == e)) {
        let f = timer_dropin();
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&f, format!("[Timer]\nOnUnitActiveSec=\nOnUnitActiveSec={d}\n")).map_err(|e| e.to_string())?;
        let _ = run(&["systemctl", "--user", "daemon-reload"]);
    }
    let _ = std::fs::create_dir_all(settings_file().parent().unwrap());
    std::fs::write(settings_file(), json!({ "notify": v["notify"], "autofix": v["autofix"] }).to_string()).map_err(|e| e.to_string())?;
    Ok(settings())
}

// ---------- clean up: system junk nobody needs ----------
fn du(p: &Path) -> u64 {
    run(&["timeout", "4", "du", "-sb", &p.to_string_lossy()]).ok().and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

fn mb(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", b / 1_000_000) }
}

/// "Archived and active journals take up 1.2G in the file system." -> bytes
fn parse_journal_usage(s: &str) -> u64 {
    let w = s.split_whitespace().find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit())).unwrap_or("0");
    let (n, unit) = w.split_at(w.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(w.len()));
    let mul = match unit.chars().next() { Some('K') => 1e3, Some('M') => 1e6, Some('G') => 1e9, Some('T') => 1e12, _ => 1.0 };
    (n.parse::<f64>().unwrap_or(0.0) * mul) as u64
}

fn junk() -> Value {
    let home = torii_web::home();
    let journal = parse_journal_usage(&run(&["journalctl", "--disk-usage"]).unwrap_or_default());
    let thumbs = du(&home.join(".cache/thumbnails"));
    let trash = du(&home.join(".local/share/Trash"));
    let crashes = std::fs::read_dir("/var/lib/systemd/coredump").into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>();
    let logs: u64 = std::fs::read_dir(&home).into_iter().flatten().flatten()
        .filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with("steam-") && n.ends_with(".log") })
        .filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
    json!([
        { "id": "journal", "title": "System logs", "size": mb(journal), "bytes": journal, "why": "Keeps the last 200 MB, enough to find any recent problem" },
        { "id": "thumbs", "title": "Picture previews", "size": mb(thumbs), "bytes": thumbs, "why": "Small copies of pictures the file manager made; it remakes them when needed" },
        { "id": "trash", "title": "Trash", "size": mb(trash), "bytes": trash, "why": "Files you deleted. Gone for good after this" },
        { "id": "crashes", "title": "Crash reports", "size": mb(crashes), "bytes": crashes, "why": "Memory dumps from programs that crashed" },
        { "id": "gamelogs", "title": "Game problem logs", "size": mb(logs), "bytes": logs, "why": "steam-*.log files from Gamii's Log problems option" },
    ])
}

fn clean(id: &str) -> Result<(), String> {
    let home = torii_web::home();
    match id {
        "journal" => run(&["pkexec", "journalctl", "--vacuum-size=200M"]).map(|_| ()),
        "thumbs" => std::fs::remove_dir_all(home.join(".cache/thumbnails")).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e.to_string()) }),
        "trash" => run(&["gio", "trash", "--empty"]).map(|_| ()),
        "crashes" => run(&["pkexec", "find", "/var/lib/systemd/coredump", "-mindepth", "1", "-type", "f", "-delete"]).map(|_| ()),
        "gamelogs" => {
            for e in std::fs::read_dir(&home).map_err(|e| e.to_string())?.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.starts_with("steam-") && n.ends_with(".log") && e.file_type().is_ok_and(|t| t.is_file()) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
            Ok(())
        }
        _ => Err("Nothing to clean by that name".into()),
    }
}

// ---------- startup: how long the computer takes to start, and what starts with you ----------
/// `systemd-analyze blame` -> the slowest few (seconds, unit)
fn parse_blame(s: &str, n: usize) -> Vec<(f64, String)> {
    let secs = |t: &str| -> f64 {
        t.split_whitespace().map(|p| {
            let i = p.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(p.len());
            let v: f64 = p[..i].parse().unwrap_or(0.0);
            match &p[i..] { "min" => v * 60.0, "ms" => v / 1000.0, "us" | "µs" => v / 1e6, _ => v }
        }).sum()
    };
    let mut out: Vec<(f64, String)> = s.lines().filter_map(|l| {
        let l = l.trim();
        let i = l.rfind(' ')?;
        Some((secs(&l[..i]), l[i + 1..].to_string()))
    }).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.truncate(n);
    out
}

/// Services that slow startup and are safe to skip on a desktop: (unit, what it does).
const SKIPPABLE: [(&str, &str); 2] = [
    ("NetworkManager-wait-online.service", "Waits for the network before finishing startup. Desktops don't need to wait."),
    ("systemd-networkd-wait-online.service", "Waits for the network before finishing startup. Desktops don't need to wait."),
];

fn autostart_dirs() -> [PathBuf; 2] {
    [PathBuf::from("/etc/xdg/autostart"), torii_web::config_dir().join("autostart")]
}

/// Desktop autostart entries: a user copy with Hidden=true switches one off (the system file stays).
fn autostart() -> Vec<Value> {
    let mut seen: std::collections::BTreeMap<String, (String, bool)> = Default::default();
    for d in autostart_dirs() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let f = e.file_name().to_string_lossy().into_owned();
            if !f.ends_with(".desktop") {
                continue;
            }
            let t = std::fs::read_to_string(e.path()).unwrap_or_default();
            let name = t.lines().find_map(|l| l.strip_prefix("Name=")).map(String::from).unwrap_or_else(|| f.trim_end_matches(".desktop").into());
            let off = t.lines().any(|l| l.trim() == "Hidden=true") || t.lines().any(|l| l.trim().starts_with("OnlyShowIn=") && !l.contains("Hyprland"));
            let entry = seen.entry(f).or_insert((name.clone(), off));
            *entry = (if entry.0.is_empty() { name } else { entry.0.clone() }, off);
        }
    }
    seen.into_iter().map(|(file, (name, off))| json!({ "file": file, "name": name, "on": !off })).collect()
}

fn set_autostart(file: &str, on: bool) -> Result<(), String> {
    if !file.ends_with(".desktop") || file.contains('/') || file.starts_with('.') {
        return Err("Not a startup entry".into());
    }
    let [sys, user] = autostart_dirs();
    let src = if user.join(file).exists() { user.join(file) } else { sys.join(file) };
    let t = std::fs::read_to_string(&src).map_err(|e| e.to_string())?;
    let body: Vec<&str> = t.lines().filter(|l| !l.trim().starts_with("Hidden=")).collect();
    let mut out = body.join("\n") + "\n";
    if !on {
        out.push_str("Hidden=true\n");
    }
    std::fs::create_dir_all(&user).map_err(|e| e.to_string())?;
    std::fs::write(user.join(file), out).map_err(|e| e.to_string())
}

fn startup() -> Value {
    let total = run(&["systemd-analyze"]).unwrap_or_default().lines().next().unwrap_or_default().to_string();
    let slow: Vec<Value> = parse_blame(&run(&["systemd-analyze", "blame", "--no-pager"]).unwrap_or_default(), 8).into_iter().map(|(t, u)| {
        let skip = SKIPPABLE.iter().find(|s| s.0 == u);
        json!({ "unit": u, "secs": (t * 10.0).round() / 10.0, "skip": skip.map(|s| s.1) })
    }).collect();
    json!({ "total": total, "slow": slow, "autostart": autostart() })
}

fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().and_then(Value::as_str).unwrap_or_default();
    Ok(match ch {
        "checks" => json!(CHECKS.iter().map(|c| json!({ "id": c.id, "title": c.title, "how": c.how })).collect::<Vec<_>>()),
        "check" => {
            let c = check(arg).ok_or("no such check")?;
            found_json(c, &(c.run)())
        }
        // the page names a check; the fix is the one Mendii finds now (the page never sends commands)
        "fix" => {
            let c = check(arg).ok_or("no such check")?;
            let f = (c.run)();
            if let Some(fix) = &f.fix {
                apply(fix)?;
            }
            found_json(c, &(c.run)())
        }
        "diagnose" => diagnose(arg),
        "errors" => recent_errors(),
        "watch" => json!({ "on": watcher_on(), "last": std::fs::read_to_string(watch_file()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) }),
        "setWatch" => {
            let on = a.first().and_then(Value::as_bool).unwrap_or(true);
            // it's switched on for everyone in /etc: a user switches it off by masking it, on by unmasking
            if on {
                run(&["systemctl", "--user", "unmask", "mendii-watch.timer"])?;
                run(&["systemctl", "--user", "start", "mendii-watch.timer"])?;
            } else {
                run(&["systemctl", "--user", "mask", "--now", "mendii-watch.timer"])?;
            }
            json!(watcher_on())
        }
        "settings" => settings(),
        "setSettings" => set_settings(a.first().unwrap_or(&Value::Null))?,
        "junk" => junk(),
        "clean" => {
            clean(arg)?;
            junk()
        }
        "startup" => startup(),
        "skipUnit" => {
            let u = SKIPPABLE.iter().find(|s| s.0 == arg).ok_or("Mendii only switches off the waits it knows are safe")?.0;
            run(&["pkexec", "systemctl", "disable", u])?;
            startup()
        }
        "setAutostart" => {
            let v = a.first().cloned().unwrap_or(Value::Null);
            set_autostart(v["file"].as_str().unwrap_or_default(), v["on"].as_bool().unwrap_or(true))?;
            startup()
        }
        "snapshots" => timemachine::copies(),
        "goBack" => {
            timemachine::go_back(a.first().and_then(Value::as_u64).ok_or("which copy?")? as u32)?;
            Value::Null
        }
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        return watch();
    }
    torii_web::app("org.torii.Mendii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_output() {
        assert_eq!(parse_volume("Volume: 0.40 [MUTED]\n"), Some((0.40, true)));
        assert_eq!(parse_volume("Volume: 1.00\n"), Some((1.0, false)));
        assert_eq!(parse_volume("garbage"), None);
        assert_eq!(parse_df("    Size    Avail\n1000 250\n"), Some((1000, 250)));
        assert_eq!(parse_df(""), None);
        assert_eq!(failed_units("bad.service loaded failed failed Bad thing\nx.mount loaded failed failed X\n"), vec!["bad.service", "x.mount"]);
        assert!(failed_units("").is_empty());
    }

    #[test]
    fn plain_words_find_the_right_checks() {
        assert_eq!(matches("my wifi keeps dropping").0, vec!["internet"]);
        assert_eq!(matches("no SOUND in headphones").0, vec!["sound"]);
        let (ids, tips) = matches("games stutter and the disk is full");
        assert!(ids.contains(&"disk") && ids.contains(&"services") && tips.len() == 2);
        assert!(matches("hello").1.is_empty());
        assert!(matches("took a screenshot").1.is_empty());
        assert_eq!(matches("Discord won't open").0, vec!["services"]);
        assert!(PROBLEMS.iter().all(|(_, c, _)| c.iter().all(|id| check(id).is_some())));
    }

    #[test]
    fn fixes_show_exactly_what_runs() {
        let f = found("warn", "x", "Do", &[&["a", "b"], &["c"]]);
        assert_eq!(shown(f.fix.as_ref().unwrap()), "a b\nc");
    }

    #[test]
    fn parses_new_tool_output() {
        assert_eq!(parse_timedate("NTP=yes\nNTPSynchronized=no\n"), (true, false));
        assert_eq!(parse_meminfo("MemTotal:       16000000 kB\nMemFree: 1 kB\nMemAvailable:    8000000 kB\n"), Some((16_000_000, 8_000_000)));
        assert_eq!(parse_journal_usage("Archived and active journals take up 1.2G in the file system."), 1_200_000_000);
        assert_eq!(parse_journal_usage("Archived and active journals take up 56.0M in the file system."), 56_000_000);
        let b = parse_blame("  5.912s NetworkManager-wait-online.service\n1min 2.5s plymouth-quit-wait.service\n   340ms udev.service\n", 2);
        assert_eq!(b, vec![(62.5, "plymouth-quit-wait.service".into()), (5.912, "NetworkManager-wait-online.service".into())]);
    }

    #[test]
    fn autostart_names_stay_in_their_folder() {
        assert!(set_autostart("../../.bashrc", false).is_err());
        assert!(set_autostart("x.sh", false).is_err());
        assert!(clean("rm -rf").is_err());
    }
}
