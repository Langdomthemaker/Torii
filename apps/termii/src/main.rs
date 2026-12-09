//! Termii: Torii's "I forgot the command" app, and the front door to the other Torii apps.
//! Browse commands by topic, search, copy, run the safe example right here, rank up.
//! "Make it yours" teaches ricing: backups, wallpaper, the config, dotfiles.
//! Shares data + progress with the terminal version (`termii-cli`). The window is web/ (Tauri, torii-web).
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use torii_web::{json, run, Value};

mod practice;

#[derive(Clone)]
struct Entry {
    level: String,
    cat: String,
    cmd: String,
    what: String,
    pic: String,
    tryit: String,
}

fn home() -> PathBuf {
    torii_web::home()
}
fn share() -> PathBuf {
    std::env::var_os("TORII_SHARE").map(PathBuf::from).unwrap_or_else(|| "/usr/share/torii".into())
}
fn state_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("torii")
}
fn tried_file() -> PathBuf {
    state_dir().join("termii-tried")
}
fn entries() -> Vec<Entry> {
    parse_entries(&std::fs::read_to_string(share().join("termii/commands.dat")).unwrap_or_default())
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

/// `torii-drivers --status` prints {"text":"...","tooltip":"..."}: pull one field out.
fn json_field(json: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\":\"");
    let start = json.find(&k)? + k.len();
    let end = json[start..].find('"')? + start;
    Some(json[start..end].to_string()).filter(|s| !s.is_empty())
}

fn backups() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(home())
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rice-backup-"))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn praise() -> String {
    let lines: Vec<String> = std::fs::read_to_string(share().join("termii/praise.txt"))
        .map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()).unwrap_or_default();
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
    lines.get(n % lines.len().max(1)).cloned().unwrap_or_else(|| "Genius move.".into())
}

/// Run an entry's safe example. Only the example from Torii's own data file runs: the page sends a command name, never shell text.
fn try_it(cmd: &str) -> Result<Value, String> {
    let e = entries().into_iter().find(|e| e.cmd == cmd).ok_or("Termii doesn't know that command")?;
    let o = std::process::Command::new("timeout").args(["10", "bash", "-c", &e.tryit]).output().map_err(|x| x.to_string())?;
    let mut text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    if text.len() > 4000 {
        let cut = (0..=4000).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
        text.truncate(cut);
        text.push_str("\n…");
    }
    let ok = o.status.success();
    let before = rank_for(tried_set().len());
    if ok && !tried_set().contains(&e.cmd) {
        let _ = std::fs::create_dir_all(state_dir());
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(tried_file()) {
            let _ = writeln!(f, "{}", e.cmd);
        }
    }
    let after = rank_for(tried_set().len());
    Ok(json!({ "ran": e.tryit, "out": text.trim_end(), "ok": ok,
               "note": if !ok { "That one failed here. The error above says why, and errors are how you learn".to_string() } else if after != before { format!("New rank: {after}") } else { praise() },
               "rank": rank() }))
}

fn rank() -> Value {
    let (n, total) = (tried_set().len(), entries().len());
    json!({ "name": rank_for(n), "tried": n, "total": total })
}

const RICE_DIRS: [&str; 4] = ["hypr", "rofi", "waybar", "quickshell"];

fn backup() -> Result<String, String> {
    let name = run(&["date", "+rice-backup-%Y-%m-%d_%H%M%S"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "rice-backup".into());
    let dest = home().join(&name);
    for part in RICE_DIRS {
        let src = home().join(".config").join(part);
        if src.is_dir() {
            copy_dir(&src, &dest.join(part)).map_err(|e| format!("Couldn't save the whole backup: {e}"))?;
        }
    }
    Ok(name)
}

fn restore() -> Result<String, String> {
    let last = backups().pop().ok_or("No backup yet: use Back up now first")?;
    for part in RICE_DIRS {
        if last.join(part).is_dir() {
            copy_dir(&last.join(part), &home().join(".config").join(part)).map_err(|e| e.to_string())?;
        }
    }
    Ok(last.file_name().unwrap_or_default().to_string_lossy().into())
}

const APPS: [(&str, &str); 5] = [
    ("tunii", "Settings: the look of windows, screens, night light, sound, Bluetooth, mouse, keyboard, startup apps"),
    ("storii", "Get apps and game launchers: Discord, Spotify, Steam, Heroic and more. Updates live here too"),
    ("decorii", "Wallpapers: pictures or live videos. The whole desktop takes its colors from it"),
    ("gamii", "Tweak a game to run its best, see what's using the computer, and fix game problems"),
    ("mendii", "Something not working? Say it in your own words and Mendii finds it. Broke something? Go back in time"),
];

fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    Ok(match ch {
        "commands" => {
            let tried = tried_set();
            json!(entries().iter().map(|e| json!({ "level": level_name(&e.level), "cat": e.cat, "cmd": e.cmd, "what": e.what, "pic": e.pic,
                "example": e.tryit, "tried": tried.contains(&e.cmd) })).collect::<Vec<_>>())
        }
        "rank" => rank(),
        "try" => try_it(arg.as_str().unwrap_or_default())?,
        "apps" => json!(APPS.iter().map(|(id, what)| json!({ "id": id, "name": format!("{}{}", id[..1].to_uppercase(), &id[1..]), "what": what,
            "icon": torii_web::asset(Path::new(&format!("/usr/share/icons/hicolor/scalable/apps/{id}.svg"))) })).collect::<Vec<_>>()),
        "launch" => {
            let id = arg.as_str().unwrap_or_default();
            if !APPS.iter().any(|a| a.0 == id) { return Err("not a Torii app".into()) }
            torii_web::spawn(&[id]);
            Value::Null
        }
        "drivers" => {
            // torii-drivers --status prints {"text":...,"tooltip":...} only when something needs doing
            let out = run(&["torii-drivers", "--status"]).unwrap_or_default();
            json_field(&out, "text").map(|t| json!({ "text": t.trim_start_matches(|c: char| !c.is_alphanumeric()).trim(), "more": json_field(&out, "tooltip") })).unwrap_or(Value::Null)
        }
        "setupDrivers" => { torii_web::spawn(&["foot", "-e", "torii-drivers"]); Value::Null }
        "backup" => json!(backup()?),
        "restore" => json!(restore()?),
        "backups" => json!(backups().len()),
        "editConfig" => {
            let p = home().join(".config/hypr/hyprland.lua");
            torii_web::spawn(&["foot", "-e", "nano", &p.to_string_lossy()]);
            Value::Null
        }
        "terminal" => { torii_web::spawn(&["foot"]); Value::Null }
        "lessons" => practice::list(),
        "lessonStart" => practice::start(arg.as_str().unwrap_or_default())?,
        "lessonRun" => practice::run_line(arg["id"].as_str().unwrap_or_default(), arg["step"].as_u64().unwrap_or(0) as usize, arg["line"].as_str().unwrap_or_default())?,
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    torii_web::app("org.torii.Termii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_commands_run() {
        assert!(try_it("rm -rf ~").is_err());
        assert!(try_it("").is_err());
    }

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
    fn reads_driver_status_json() {
        let j = r#"{"text":"⚡ Finish NVIDIA setup","tooltip":"One more step."}"#;
        assert_eq!(json_field(j, "tooltip").as_deref(), Some("One more step."));
        assert!(json_field(r#"{"text":""}"#, "text").is_none());
    }
}
