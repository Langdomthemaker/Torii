//! Mendii: Torii's fix-it app. Checks the usual suspects (internet, sound, disk, updates, services, Bluetooth),
//! says in plain words what's wrong, fixes it with one button, and always shows the commands it used,
//! so next time you know them. New: describe the problem in your own words, recent errors, and a watcher
//! (`mendii --watch`, a user timer) that fixes what needs no password while you're away.
use std::path::PathBuf;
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

const CHECKS: [Check; 6] = [
    Check { id: "internet", title: "Internet", how: "nmcli radio wifi\nnmcli -t -f CONNECTIVITY general", run: check_internet },
    Check { id: "sound", title: "Sound", how: "wpctl get-volume @DEFAULT_AUDIO_SINK@", run: check_sound },
    Check { id: "disk", title: "Disk space", how: "df -B1 --output=size,avail /", run: check_disk },
    Check { id: "updates", title: "Updates", how: "dpkg --audit", run: check_updates },
    Check { id: "services", title: "Background services", how: "systemctl --failed --plain --no-legend", run: check_services },
    Check { id: "bluetooth", title: "Bluetooth", how: "bluetoothctl show", run: check_bluetooth },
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
    let mut left = Vec::new();
    let mut fixed = Vec::new();
    for c in &CHECKS {
        let f = (c.run)();
        if f.state != "bad" && f.state != "warn" {
            continue;
        }
        let quiet = f.fix.as_ref().is_some_and(|x| x.steps.iter().all(|s| s[0] != "pkexec") && c.id == "sound" && f.summary.contains("isn't answering"));
        if quiet && f.fix.as_ref().is_some_and(|x| apply(x).is_ok()) {
            fixed.push(format!("{}: fixed by itself", c.title));
            continue;
        }
        if f.state == "bad" || c.id == "disk" || c.id == "services" {
            left.push(found_json(c, &f));
        }
    }
    let _ = std::fs::create_dir_all(watch_file().parent().unwrap_or(std::path::Path::new("/tmp")));
    let _ = std::fs::write(watch_file(), json!({ "at": now(), "left": left, "fixed": fixed }).to_string());
    if !left.is_empty() {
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
}
