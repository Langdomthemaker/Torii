//! Gamii: Torii's game helper. Checks the gaming setup, lists Steam games with their Proton, tweaks a game's launch
//! options for this computer (written into Steam only while Steam is closed, with a backup), suggests system tweaks,
//! and has a task manager. The window is web/ (Tauri, torii-web).
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use torii_web::{json, run, Value};

// ---------- Steam's VDF files ----------
#[derive(Debug, Clone, PartialEq)]
enum Vdf { Str(String), Map(BTreeMap<String, Vdf>) }

impl Vdf {
    fn get(&self, k: &str) -> Option<&Vdf> {
        match self { Vdf::Map(m) => m.iter().find(|(key, _)| key.eq_ignore_ascii_case(k)).map(|(_, v)| v), _ => None }
    }
    fn str(&self) -> Option<&str> { if let Vdf::Str(s) = self { Some(s) } else { None } }
    fn path(&self, keys: &[&str]) -> Option<&Vdf> { keys.iter().try_fold(self, |v, k| v.get(k)) }
}

/// Valve's KeyValues text: "key" "value" or "key" { ... }. Lenient: stops quietly on junk.
fn parse_vdf(s: &str) -> Vdf {
    fn tokens(s: &str) -> Vec<String> {
        let (mut out, mut it) = (Vec::new(), s.chars().peekable());
        while let Some(c) = it.next() {
            match c {
                '"' => {
                    let mut t = String::new();
                    while let Some(c) = it.next() {
                        match c { '\\' => { if let Some(n) = it.next() { t.push(n) } } '"' => break, _ => t.push(c) }
                    }
                    out.push(t);
                }
                '{' | '}' => out.push(c.to_string()),
                '/' if it.peek() == Some(&'/') => { while it.next().is_some_and(|c| c != '\n') {} }
                _ => {}
            }
        }
        out
    }
    fn map(t: &[String], i: &mut usize) -> BTreeMap<String, Vdf> {
        let mut m = BTreeMap::new();
        while *i < t.len() && t[*i] != "}" {
            let k = t[*i].clone();
            *i += 1;
            if *i >= t.len() { break }
            if t[*i] == "{" {
                *i += 1;
                m.insert(k, Vdf::Map(map(t, i)));
                *i += 1; // the closing }
            } else {
                m.insert(k, Vdf::Str(t[*i].clone()));
                *i += 1;
            }
        }
        m
    }
    let t = tokens(s);
    Vdf::Map(map(&t, &mut 0))
}

// ---------- games ----------
#[derive(Debug, Clone, PartialEq)]
struct Game { appid: String, name: String, bytes: u64, library: PathBuf }

fn steam_root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/data/Steam"].iter()
        .map(|p| home.join(p)).find(|p| p.join("steamapps").is_dir())
}

/// Steam's own tools that show up as "apps": not games.
fn is_tool(name: &str) -> bool {
    ["Proton", "Steam Linux Runtime", "Steamworks Common", "Steam Audio"].iter().any(|t| name.starts_with(t))
}

fn games(root: &Path) -> Vec<Game> {
    let lf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).map(|s| parse_vdf(&s)).ok();
    let mut libs: Vec<PathBuf> = vec![root.to_path_buf()];
    if let Some(Vdf::Map(m)) = lf.as_ref().and_then(|v| v.get("libraryfolders")) {
        libs.extend(m.values().filter_map(|l| l.get("path")?.str().map(PathBuf::from)));
    }
    libs.sort();
    libs.dedup();
    let mut out = Vec::new();
    for lib in libs {
        for e in std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) { continue }
            let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
            let v = parse_vdf(&text);
            let s = |k: &str| v.path(&["AppState", k]).and_then(Vdf::str).unwrap_or("").to_string();
            let name = s("name");
            if name.is_empty() || is_tool(&name) { continue }
            out.push(Game { appid: s("appid"), name, bytes: s("SizeOnDisk").parse().unwrap_or(0), library: lib.clone() });
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out.dedup_by(|a, b| a.appid == b.appid);
    out
}

/// appid -> the Proton picked for it in Steam (Properties > Compatibility), if any.
fn proton_choices(root: &Path) -> BTreeMap<String, String> {
    let Ok(text) = std::fs::read_to_string(root.join("config/config.vdf")) else { return BTreeMap::new() };
    let v = parse_vdf(&text);
    let Some(Vdf::Map(m)) = v.path(&["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping"]) else { return BTreeMap::new() };
    m.iter().filter_map(|(id, t)| Some((id.clone(), t.get("name")?.str()?.to_string()))).filter(|(_, n)| !n.is_empty()).collect()
}

/// "proton_9" -> "Proton 9", "proton_experimental" -> "Proton Experimental", "GE-Proton9-20" stays.
fn proton_name(tool: &str) -> String {
    match tool.strip_prefix("proton_") {
        Some(v) => format!("Proton {}", v.split('_').map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        }).collect::<Vec<_>>().join(" ")),
        None => tool.to_string(),
    }
}

/// Error lines from a Proton log (PROTON_LOG=1 writes ~/steam-APPID.log), last few, de-duplicated.
fn log_errors(text: &str, max: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let errs: Vec<String> = text.lines()
        .filter(|l| l.contains("err:") || l.contains("Unhandled exception") || l.contains("wine: "))
        .map(|l| l.split_once(':').filter(|(pid, _)| pid.chars().all(|c| c.is_ascii_hexdigit() || c == '.')).map_or(l, |(_, rest)| rest).trim().to_string())
        .filter(|l| seen.insert(l.clone()))
        .collect();
    errs[errs.len().saturating_sub(max)..].to_vec()
}

// ---------- setup checks ----------
struct Check { title: &'static str, state: &'static str, summary: String }

fn pci_vendors() -> Vec<String> {
    std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().filter(|d| {
        std::fs::read_to_string(d.path().join("class")).is_ok_and(|c| c.starts_with("0x03"))
    }).filter_map(|d| std::fs::read_to_string(d.path().join("vendor")).ok()).map(|v| v.trim().to_string()).collect()
}

fn setup_checks() -> Vec<Check> {
    let mut out = Vec::new();
    let gpus = pci_vendors();
    let nvidia = gpus.iter().any(|v| v == "0x10de");
    let icds: Vec<String> = std::fs::read_dir("/usr/share/vulkan/icd.d").into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    out.push(if nvidia && !Path::new("/sys/module/nvidia").exists() {
        Check { title: "Graphics driver", state: "bad", summary: "The NVIDIA driver isn't running. With Secure Boot on, it has to be approved once: restart, pick \"Enroll MOK\" on the blue screen and type the password you set.".into() }
    } else if icds.is_empty() {
        Check { title: "Graphics driver", state: "bad", summary: "No Vulkan driver found, so games can't use the graphics card".into() }
    } else {
        let kind = if nvidia { "NVIDIA" } else if gpus.iter().any(|v| v == "0x1002") { "AMD" } else if gpus.iter().any(|v| v == "0x8086") { "Intel" } else { "Vulkan" };
        Check { title: "Graphics driver", state: "ok", summary: format!("{kind} driver running") }
    });
    let lib32 = ["/usr/lib/i386-linux-gnu/libvulkan.so.1"].iter().any(|p| Path::new(p).exists());
    out.push(Check { title: "32-bit games", state: if lib32 { "ok" } else { "bad" },
        summary: if lib32 { "Ready (older and Windows games need this)".into() } else { "32-bit Vulkan is missing, so many Windows games won't start".into() } });
    let has = |p: &str| Path::new(p).exists();
    let gamemode = has("/usr/bin/gamemoderun") || has("/usr/games/gamemoderun");   // Debian keeps game programs in /usr/games
    out.push(Check { title: "GameMode", state: if gamemode { "ok" } else { "warn" },
        summary: if gamemode { "Installed: add it to a game's launch options below".into() } else { "Not installed".into() } });
    out.push(Check { title: "FPS overlay", state: if has("/usr/bin/mangohud") { "ok" } else { "" },
        summary: if has("/usr/bin/mangohud") { "MangoHud is installed".into() } else { "MangoHud isn't installed. Storii has it.".into() } });
    out
}


const RECIPES: [(&str, &str); 4] = [
    ("Run with GameMode", "gamemoderun %command%"),
    ("Show FPS", "mangohud %command%"),
    ("Both", "gamemoderun mangohud %command%"),
    ("Log problems (if it won't start)", "PROTON_LOG=1 %command%"),
];

fn gb(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", b / 1_000_000) }
}

/// Steam's cached header art for a game (new and old cache layouts), if Steam has shown it once.
fn header_art(root: &Path, appid: &str) -> Option<PathBuf> {
    let c = root.join("appcache/librarycache");
    [c.join(appid).join("header.jpg"), c.join(format!("{appid}_header.jpg"))].into_iter().find(|p| p.exists())
}

// ---------- tweak a game: launch options ----------
/// The options Gamii offers for this computer: (id, label, why, env-or-wrapper, on by default).
fn tweak_options() -> Vec<(&'static str, &'static str, &'static str, &'static str, bool)> {
    let nvidia = pci_vendors().iter().any(|v| v == "0x10de");
    let has = |p: &str| Path::new(p).exists();
    let mut v = Vec::new();
    if has("/usr/bin/gamemoderun") || has("/usr/games/gamemoderun") {
        v.push(("gamemode", "GameMode", "Puts the CPU in its fastest mode while the game runs", "gamemoderun", true));
    }
    if nvidia {
        v.push(("nvapi", "NVIDIA DLSS and Reflex", "Lets games use DLSS and Reflex through Proton", "PROTON_ENABLE_NVAPI=1", true));
    }
    if has("/dev/ntsync") {
        v.push(("ntsync", "Faster Windows sync (NTSYNC)", "Smoother frame times in many Windows games (Proton 10 or newer)", "PROTON_USE_NTSYNC=1", true));
    }
    if has("/usr/bin/mangohud") {
        v.push(("fps", "FPS overlay", "Shows FPS, CPU and GPU load in the corner (MangoHud)", "mangohud", false));
    }
    if nvidia {
        v.push(("shadercache", "Keep the whole shader cache", "NVIDIA deletes shaders past 1 GB; keeping them stops stutter after a game updates", "__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1", true));
    }
    v.push(("wayland", "Native Wayland window", "Crisper and lower latency on Torii's desktop (Proton 10 or newer; a few games refuse it)", "PROTON_ENABLE_WAYLAND=1", false));
    v.push(("fsr", "FSR upscaling for any game", "Pick a lower resolution in the game and it's sharpened up to full screen (needs GE-Proton, see the Proton page)", "WINE_FULLSCREEN_FSR=1", false));
    v.push(("lowlatency", "Lower input lag", "Fewer frames queued ahead (DXVK): snappier aim, a few FPS lower", "DXVK_FRAME_LATENCY=1", false));
    v.push(("log", "Log problems", "Writes ~/steam-APPID.log when a game won't start; Gamii reads it for you", "PROTON_LOG=1", false));
    v
}

/// The launch line: KEY=VAL ones first, then wrappers, then whatever else the user had, then %command%.
fn compose(picked: &[&str], extra: &str) -> String {
    let opts = tweak_options();
    let chosen: Vec<&str> = opts.iter().filter(|o| picked.contains(&o.0)).map(|o| o.3).collect();
    let mut parts: Vec<&str> = chosen.iter().filter(|c| c.contains('=')).copied().collect();
    parts.extend(chosen.iter().filter(|c| !c.contains('=')));
    let extra = extra.replace("%command%", "");
    let extra = extra.trim();
    if !extra.is_empty() {
        parts.push(extra);
    }
    parts.push("%command%");
    parts.join(" ")
}

/// Split someone's current launch line into Gamii's known options and the rest (kept as "extra").
fn split_current(line: &str) -> (Vec<&'static str>, String) {
    let opts = tweak_options();
    let mut picked = Vec::new();
    let mut rest = Vec::new();
    for w in line.split_whitespace() {
        match opts.iter().find(|o| o.3 == w) {
            Some(o) => picked.push(o.0),
            None if w == "%command%" => {}
            None => rest.push(w),
        }
    }
    (picked, rest.join(" "))
}

/// The Steam user's localconfig.vdf (most recently used account).
fn localconfig(root: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(root.join("userdata")).ok()?.flatten() {
        let p = e.path().join("config/localconfig.vdf");
        if let Ok(t) = p.metadata().and_then(|m| m.modified()) {
            if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                best = Some((t, p));
            }
        }
    }
    best.map(|b| b.1)
}

fn current_options(root: &Path, appid: &str) -> String {
    localconfig(root).and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse_vdf(&t))
        .and_then(|v| v.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", appid, "LaunchOptions"]).and_then(Vdf::str).map(String::from))
        .unwrap_or_default()
}

/// Set apps/<appid>/LaunchOptions in localconfig.vdf text, keeping everything else byte for byte.
/// None if the file has no apps block yet (Steam writes it after the first launch).
fn set_launch_options(text: &str, appid: &str, value: &str) -> Option<String> {
    let esc = value.replace('\\', "\\\\").replace('"', "\\\"");
    // tokens with byte spans: quoted strings and braces
    let b = text.as_bytes();
    let mut toks: Vec<(usize, usize, String)> = Vec::new(); // (start, end, text) ; braces as "{" "}"
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let start = i;
                let mut s = String::new();
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' && i + 1 < b.len() {
                        i += 1;
                    }
                    s.push(b[i] as char);
                    i += 1;
                }
                toks.push((start, i + 1, s));
            }
            b'{' | b'}' => toks.push((i, i + 1, (b[i] as char).to_string())),
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let want = ["userlocalconfigstore", "software", "valve", "steam", "apps"];
    let mut stack: Vec<String> = Vec::new();
    let mut apps_open: Option<usize> = None; // byte after "apps" {
    let mut app_open: Option<(usize, usize)> = None; // (byte after appid {, depth)
    let mut k = 0;
    while k < toks.len() {
        let t = &toks[k].2;
        if t == "}" && toks[k].1 - toks[k].0 == 1 {
            stack.pop();
            k += 1;
            continue;
        }
        let key = t.to_lowercase();
        let next = toks.get(k + 1);
        if next.is_some_and(|n| n.2 == "{" && n.1 - n.0 == 1) {
            stack.push(key);
            let path: Vec<&str> = stack.iter().map(String::as_str).collect();
            if path == want {
                apps_open = Some(toks[k + 1].1);
            }
            if path.len() == 6 && path[..5] == want && path[5] == appid {
                app_open = Some((toks[k + 1].1, stack.len()));
            }
            k += 2;
            continue;
        }
        // key "value"
        if let (Some((_, depth)), Some(v)) = (app_open, next) {
            if stack.len() == depth && key == "launchoptions" {
                return Some(format!("{}\"{esc}\"{}", &text[..v.0], &text[v.1..]));
            }
        }
        k += 2;
    }
    if let Some((pos, depth)) = app_open {
        let tabs = "\t".repeat(depth);
        return Some(format!("{}\n{tabs}\"LaunchOptions\"\t\t\"{esc}\"{}", &text[..pos], &text[pos..]));
    }
    let pos = apps_open?;
    let t5 = "\t".repeat(5);
    Some(format!("{}\n{t5}\"{appid}\"\n{t5}{{\n{t5}\t\"LaunchOptions\"\t\t\"{esc}\"\n{t5}}}{}", &text[..pos], &text[pos..]))
}

fn steam_running() -> bool {
    run(&["pgrep", "-x", "steam"]).is_ok() || run(&["pgrep", "-x", "steamwebhelper"]).is_ok()
}

/// Write the line into Steam (closed), with a backup, and read it back; the backup comes back on any doubt.
fn apply_launch(root: &Path, appid: &str, line: &str) -> Result<(), String> {
    if !appid.chars().all(|c| c.is_ascii_digit()) || appid.is_empty() {
        return Err("bad game id".into());
    }
    if steam_running() {
        return Err("Close Steam first (Steam > Exit): it rewrites this file when it quits.".into());
    }
    let file = localconfig(root).ok_or("Start Steam and log in once first")?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let new = set_launch_options(&text, appid, line).ok_or("Start the game from Steam once, then try again")?;
    let backup = file.with_extension("vdf.gamii-backup");
    std::fs::write(&backup, &text).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("vdf.gamii-tmp");
    std::fs::write(&tmp, &new).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| e.to_string())?;
    if current_options(root, appid) != line {
        let _ = std::fs::copy(&backup, &file);
        return Err("Steam's file didn't take the change; it's back as it was".into());
    }
    Ok(())
}

// ---------- task manager ----------
static PREV: Mutex<Option<(u64, HashMap<i32, u64>)>> = Mutex::new(None); // (total jiffies, pid -> jiffies)

/// Never offered an End button: ending these breaks the desktop session.
const KEEP: [&str; 16] = ["Hyprland", "Xwayland", "systemd", "dbus-daemon", "dbus-broker", "pipewire", "wireplumber", "pipewire-pulse",
    "xdg-desktop-por", "gamii", "quickshell", "hyprlock", "hypridle", "(sd-pam)", "lxpolkit", "torii-dev-agent"];

fn total_jiffies() -> u64 {
    std::fs::read_to_string("/proc/stat").ok().and_then(|s| s.lines().next().map(|l| l.split_whitespace().skip(1).filter_map(|x| x.parse::<u64>().ok()).sum())).unwrap_or(0)
}

fn idle_jiffies() -> u64 {
    std::fs::read_to_string("/proc/stat").ok().and_then(|s| s.lines().next().map(|l| l.split_whitespace().skip(4).take(2).filter_map(|x| x.parse::<u64>().ok()).sum())).unwrap_or(0)
}

static PREV_CPU: Mutex<(u64, u64)> = Mutex::new((0, 0));

fn meminfo() -> HashMap<String, u64> {
    std::fs::read_to_string("/proc/meminfo").unwrap_or_default().lines()
        .filter_map(|l| { let (k, v) = l.split_once(':')?; Some((k.to_string(), v.split_whitespace().next()?.parse::<u64>().ok()? * 1024)) }).collect()
}

fn gpu() -> Value {
    // AMD/Intel: sysfs; NVIDIA: nvidia-smi (only while this page is open)
    for e in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
        let d = e.path().join("device");
        if let Ok(b) = std::fs::read_to_string(d.join("gpu_busy_percent")) {
            let used = std::fs::read_to_string(d.join("mem_info_vram_used")).ok().and_then(|v| v.trim().parse::<u64>().ok());
            let total = std::fs::read_to_string(d.join("mem_info_vram_total")).ok().and_then(|v| v.trim().parse::<u64>().ok());
            return json!({ "busy": b.trim().parse::<u64>().unwrap_or(0), "vramUsed": used, "vramTotal": total });
        }
    }
    if Path::new("/usr/bin/nvidia-smi").exists() {
        if let Ok(o) = run(&["nvidia-smi", "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu", "--format=csv,noheader,nounits"]) {
            let v: Vec<u64> = o.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() == 4 {
                return json!({ "busy": v[0], "vramUsed": v[1] * 1_048_576, "vramTotal": v[2] * 1_048_576, "temp": v[3] });
            }
        }
    }
    Value::Null
}

fn cpu_temp() -> Option<f64> {
    for e in std::fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
        if ["coretemp", "k10temp", "zenpower", "cpu_thermal"].contains(&name.trim()) {
            return std::fs::read_to_string(e.path().join("temp1_input")).ok()?.trim().parse::<f64>().ok().map(|t| t / 1000.0);
        }
    }
    None
}

/// Apps of this user grouped by name: CPU % since the last call, memory, and their pids.
fn processes() -> Value {
    let uid = std::fs::read_to_string("/proc/self/status").unwrap_or_default().lines().find_map(|l| l.strip_prefix("Uid:")).and_then(|v| v.split_whitespace().next().map(String::from)).unwrap_or_default();
    let total = total_jiffies();
    let mut now: HashMap<i32, u64> = HashMap::new();
    let mut groups: BTreeMap<String, (f64, u64, Vec<i32>)> = BTreeMap::new();
    let mut names: HashMap<i32, (String, i32)> = HashMap::new();
    let prev = PREV.lock().unwrap().take();
    let ncpu = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        if status.lines().find_map(|l| l.strip_prefix("Uid:")).and_then(|v| v.split_whitespace().next()) != Some(uid.as_str()) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let Some(close) = stat.rfind(')') else { continue };
        let name = stat[stat.find('(').map_or(0, |i| i + 1)..close].to_string();
        let f: Vec<&str> = stat[close + 2..].split_whitespace().collect();
        let jif = f.get(11).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) + f.get(12).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        // private memory: what ending it gives back (RSS would count shared libraries again for every process)
        let kb = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
        let rss = (kb("RssAnon:") + kb("RssShmem:")) * 1024;
        let ppid = f.get(1).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
        now.insert(pid, jif);
        let cpu = match &prev {
            Some((pt, pm)) if total > *pt => pm.get(&pid).map_or(0.0, |pj| (jif.saturating_sub(*pj)) as f64 / (total - pt) as f64 * 100.0 * ncpu),
            _ => 0.0,
        };
        names.insert(pid, (name.clone(), ppid));
        // WebKit, Steam and browser helpers count under the app that started them
        let key = match name.as_str() {
            n if n.starts_with("WebKit") => format!("\u{0}{ppid}"), // resolved to the parent's name below
            n if n.starts_with("steamwebhelper") || n == "steam" => "Steam".to_string(),
            n if n.starts_with("Isolated Web Co") || n.starts_with("Web Content") || n == "firefox-esr" || n == "firefox" || n == "librewolf" => "Web browser".to_string(),
            n => n.to_string(),
        };
        let g = groups.entry(key).or_default();
        g.0 += cpu;
        g.1 += rss;
        g.2.push(pid);
    }
    // WebKit helpers: fold into their parent app's row (Decorii, Storii...) so ending it ends the whole app
    let keys: Vec<String> = groups.keys().filter(|k| k.starts_with('\u{0}')).cloned().collect();
    for k in keys {
        let ppid: i32 = k[1..].parse().unwrap_or(0);
        let parent = names.get(&ppid).map(|n| n.0.clone()).unwrap_or_else(|| "WebKit".into());
        if let Some(g) = groups.remove(&k) {
            let e = groups.entry(parent).or_default();
            e.0 += g.0;
            e.1 += g.1;
            e.2.extend(g.2);
        }
    }
    *PREV.lock().unwrap() = Some((total, now));
    let mut list: Vec<Value> = groups.into_iter().filter(|(_, g)| g.1 > 0).map(|(n, g)| {
        let keep = KEEP.iter().any(|k| n.starts_with(k));
        json!({ "name": n, "cpu": (g.0 * 10.0).round() / 10.0 / ncpu, "mem": g.1, "pids": g.2, "keep": keep })
    }).collect();
    list.sort_by(|a, b| b["mem"].as_u64().cmp(&a["mem"].as_u64()));
    let (pt, pi) = *PREV_CPU.lock().unwrap();
    let (t, idle) = (total, idle_jiffies());
    *PREV_CPU.lock().unwrap() = (t, idle);
    let busy = if t > pt && pt > 0 { 100.0 * (1.0 - (idle - pi) as f64 / (t - pt) as f64) } else { 0.0 };
    let m = meminfo();
    json!({ "apps": list.into_iter().take(40).collect::<Vec<_>>(), "cpu": busy.round(), "cpuTemp": cpu_temp(),
            "memTotal": m.get("MemTotal"), "memUsed": m.get("MemTotal").zip(m.get("MemAvailable")).map(|(t, a)| t - a),
            "swapUsed": m.get("SwapTotal").zip(m.get("SwapFree")).map(|(t, f)| t - f), "gpu": gpu() })
}

/// End a group: SIGTERM to each pid of ours, never the desktop's own pieces.
fn end(name: &str, pids: &[i32]) -> Result<(), String> {
    if KEEP.iter().any(|k| name.starts_with(k)) {
        return Err(format!("{name} keeps the desktop running"));
    }
    let me = std::process::id() as i32;
    for &pid in pids {
        // each pid is checked again here: the page's list is never trusted on its own
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        if KEEP.iter().any(|k| comm.trim().starts_with(k)) {
            continue;
        }
        if pid > 1 && pid != me {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
    Ok(())
}

// ---------- suggested tweaks ----------
fn tweaks() -> Value {
    let mut out = Vec::new();
    let mapc = std::fs::read_to_string("/proc/sys/vm/max_map_count").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
    out.push(json!({ "id": "mapcount", "title": "Memory map limit", "ok": mapc >= 1_048_576,
        "summary": if mapc >= 1_048_576 { "High enough for big games".to_string() } else { format!("{mapc}: some games (CS2, Hogwarts Legacy) crash below 1048576") },
        "fix": (mapc < 1_048_576).then_some("Raise it") }));
    // only offered on a PC that really has a Performance profile (a VM or many laptops have just power-saver and balanced)
    let has_perf = run(&["powerprofilesctl", "list"]).is_ok_and(|l| l.lines().any(|x| x.trim().trim_start_matches('*').trim() == "performance:"));
    if let (true, Ok(p)) = (has_perf, run(&["powerprofilesctl", "get"])) {
        let p = p.trim().to_string();
        out.push(json!({ "id": "power", "title": "Power mode", "ok": p == "performance",
            "summary": if p == "performance" { "Performance".to_string() } else { format!("{}: Performance gives games the full CPU (uses more battery)", p.replace('-', " ")) },
            "fix": (p != "performance").then_some("Use Performance") }));
    }
    let deco = std::fs::read_to_string(torii_web::config_dir().join("decorii/settings")).unwrap_or_default();
    let live = deco.lines().any(|l| l.starts_with("current=") && l.len() > 8);
    let paused = !deco.lines().any(|l| l.trim() == "game_mode=false");
    if live {
        out.push(json!({ "id": "wallpaper", "title": "Live wallpaper pauses for games", "ok": paused,
            "summary": if paused { "On: it stops while a game is on screen" } else { "Off: the wallpaper keeps using the GPU during games" },
            "fix": (!paused).then_some("Turn on") }));
    }
    if let Ok(v) = std::fs::read_to_string("/proc/sys/kernel/split_lock_mitigate") {
        let on = v.trim() != "0";
        out.push(json!({ "id": "splitlock", "title": "Split-lock slowdown", "ok": !on,
            "summary": if on { "On: the kernel slows down some games on purpose when they use an old CPU trick (Elden Ring, older Unity games)" } else { "Off: games that use split locks run at full speed" },
            "fix": on.then_some("Turn it off") }));
    }
    let steam_rules = ["/usr/lib/udev/rules.d/60-steam-input.rules", "/lib/udev/rules.d/60-steam-input.rules"].iter().any(|p| Path::new(p).exists());
    out.push(json!({ "id": "controllers", "title": "Controllers in Steam", "ok": steam_rules,
        "summary": if steam_rules { "PlayStation, Xbox, Switch and Steam controllers work in Steam Input" } else { "Some controllers (DualSense, Switch Pro) need Steam's device rules to work wired and over Bluetooth" },
        "fix": (!steam_rules).then_some("Add the rules") }));
    let hypr = std::fs::read_to_string(torii_web::config_dir().join("hypr/hyprland.lua")).unwrap_or_default();
    let tearing = hypr.contains("allow_tearing = true");
    out.push(json!({ "id": "tearing", "title": "Fullscreen games skip the compositor", "ok": tearing,
        "summary": if tearing { "On: fullscreen games draw straight to the screen, lowest input lag" } else { "Off: every frame waits for the desktop, a little more input lag" },
        "fix": (!tearing && hypr.contains("allow_tearing = false")).then_some("Turn it on") }));
    // ufw's own rules file is root-only on Debian: the fix leaves a marker anyone can read
    if Path::new("/usr/sbin/ufw").exists() {
        let open = Path::new("/var/lib/torii/steam-remoteplay").exists();
        out.push(json!({ "id": "remoteplay", "title": "Steam Remote Play and LAN downloads", "ok": open,
            "summary": if open { "Allowed through the firewall: stream games to other devices and copy games between your PCs" }
                       else { "The firewall blocks them. Allow only Steam's ports to stream games to a TV or laptop, or copy games between PCs at home" },
            "fix": (!open).then_some("Allow Steam's ports") }));
    }
    out.push(json!({ "id": "ntsync", "title": "NTSYNC", "ok": Path::new("/dev/ntsync").exists(),
        "summary": if Path::new("/dev/ntsync").exists() { "This kernel has it: tweaked games use it" } else { "Needs a newer kernel (6.14+); Torii's backports kernel has it" }, "fix": Value::Null }));
    json!(out)
}

fn apply_tweak(id: &str) -> Result<(), String> {
    match id {
        "mapcount" => run(&["pkexec", "sh", "-c", "echo 'vm.max_map_count = 1048576' > /etc/sysctl.d/80-gamii.conf && sysctl -q -p /etc/sysctl.d/80-gamii.conf"]).map(|_| ()),
        "power" => run(&["powerprofilesctl", "set", "performance"]).map(|_| ()),
        "splitlock" => run(&["pkexec", "sh", "-c", "echo 'kernel.split_lock_mitigate = 0' > /etc/sysctl.d/80-gamii-splitlock.conf && sysctl -q -p /etc/sysctl.d/80-gamii-splitlock.conf"]).map(|_| ()),
        "remoteplay" => run(&["pkexec", "sh", "-c", "ufw allow 27031:27036/udp comment 'Steam Remote Play' && ufw allow 27036:27037/tcp comment 'Steam Remote Play' && mkdir -p /var/lib/torii && touch /var/lib/torii/steam-remoteplay"]).map(|_| ()),
        "controllers" => run(&["pkexec", "apt-get", "install", "-y", "--no-install-recommends", "steam-devices"]).map(|_| ()),
        "tearing" => {
            let f = torii_web::config_dir().join("hypr/hyprland.lua");
            let t = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
            std::fs::write(&f, t.replacen("allow_tearing = false", "allow_tearing = true", 1)).map_err(|e| e.to_string())?;
            let _ = run(&["hyprctl", "reload"]);
            Ok(())
        }
        "wallpaper" => {
            let f = torii_web::config_dir().join("decorii/settings");
            let t = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
            let t: String = t.lines().map(|l| if l.starts_with("game_mode=") { "game_mode=true" } else { l }).collect::<Vec<_>>().join("\n") + "\n";
            std::fs::write(&f, t).map_err(|e| e.to_string())?;
            torii_web::spawn(&["decorii", "--restore"]);
            Ok(())
        }
        _ => Err("Gamii can't change that".into()),
    }
}

// ---------- FPS overlay: MangoHud's config (~/.config/MangoHud/MangoHud.conf) ----------
/// The settings the page shows: (key, kind). Flags are written as key=1/0 so MangoHud's own defaults don't creep in.
const HUD: [(&str, &str); 14] = [("position", "str"), ("fps", "flag"), ("frametime", "flag"), ("cpu_stats", "flag"), ("cpu_temp", "flag"),
    ("gpu_stats", "flag"), ("gpu_temp", "flag"), ("ram", "flag"), ("vram", "flag"), ("fps_limit", "num"), ("font_size", "num"),
    ("horizontal", "flag"), ("background_alpha", "str"), ("toggle_hud", "str")];

fn hud_file() -> PathBuf {
    torii_web::config_dir().join("MangoHud/MangoHud.conf")
}

fn hud_defaults() -> Value {
    json!({ "position": "top-left", "fps": true, "frametime": true, "cpu_stats": true, "cpu_temp": false, "gpu_stats": true, "gpu_temp": false,
            "ram": false, "vram": false, "fps_limit": 0, "font_size": 20, "horizontal": false, "background_alpha": "0.4", "toggle_hud": "Shift_R+F12" })
}

/// Read the managed keys from a MangoHud config (a bare `key` means on).
fn hud_parse(text: &str) -> Value {
    let mut v = hud_defaults();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (k, val) = line.split_once('=').map(|(a, b)| (a.trim(), Some(b.trim()))).unwrap_or((line, None));
        let Some((_, kind)) = HUD.iter().find(|(key, _)| *key == k) else { continue };
        v[k] = match (*kind, val) {
            ("flag", None) => json!(true),
            ("flag", Some(x)) => json!(x != "0"),
            ("num", Some(x)) => json!(x.split(',').next().unwrap_or("0").parse::<u64>().unwrap_or(0)),
            (_, Some(x)) => json!(x),
            _ => continue,
        };
    }
    v
}

/// Write the managed keys back, keeping every other line someone wrote by hand.
fn hud_write(text: &str, v: &Value) -> String {
    let mut out: Vec<String> = text.lines().filter(|l| {
        let k = l.trim().split('=').next().unwrap_or("").trim();
        !HUD.iter().any(|(key, _)| *key == k) && !l.starts_with("# Gamii")
    }).map(String::from).collect();
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.push("# Gamii: the lines below are set from Gamii > FPS overlay".into());
    for (k, kind) in HUD {
        let val = &v[k];
        let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c));
        match kind {
            "flag" => out.push(format!("{k}={}", if val.as_bool().unwrap_or(false) { 1 } else { 0 })),
            "num" => out.push(format!("{k}={}", val.as_u64().unwrap_or(0).min(1000))),
            _ => if let Some(s) = val.as_str().filter(|s| ok(s)) { out.push(format!("{k}={s}")) },
        }
    }
    out.join("\n") + "\n"
}

// ---------- Proton versions: Steam's own + custom ones (GE-Proton) in compatibilitytools.d ----------
fn compat_dir(root: &Path) -> PathBuf {
    root.join("compatibilitytools.d")
}

fn protons(root: &Path) -> Value {
    let used = proton_choices(root);
    let mut out = Vec::new();
    for e in std::fs::read_dir(root.join("steamapps/common")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("Proton") {
            out.push(json!({ "name": n, "custom": false }));
        }
    }
    for e in std::fs::read_dir(compat_dir(root)).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if e.path().join("compatibilitytool.vdf").exists() || e.path().join("proton").exists() {
            let games = used.values().filter(|t| t.eq_ignore_ascii_case(&n)).count();
            out.push(json!({ "name": n, "custom": true, "games": games }));
        }
    }
    json!(out)
}

/// The newest GE-Proton from GitHub: (version, tarball url, sha512 url).
fn ge_latest() -> Result<(String, String, String), String> {
    let body = run(&["curl", "-sSL", "--max-time", "20", "--proto", "=https", "-H", "Accept: application/vnd.github+json",
        "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest"])?;
    let v: Value = serde_json::from_str(&body).map_err(|_| "GitHub didn't answer (try again in a minute)")?;
    let tag = v["tag_name"].as_str().ok_or("No GE-Proton release found")?.to_string();
    // releases carry x86_64 and aarch64 builds: never the ARM one
    let asset = |suffix: &str| v["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(suffix) && !n.contains("aarch64") && !n.contains("arm64")))
        .and_then(|a| a["browser_download_url"].as_str()).map(String::from);
    Ok((tag, asset(".tar.gz").ok_or("The release has no download")?, asset(".sha512sum").ok_or("The release has no checksum")?))
}

/// Download, check its SHA-512 against the release's, unpack into compatibilitytools.d.
fn ge_install(root: &Path) -> Result<String, String> {
    let (tag, url, sum) = ge_latest()?;
    if !tag.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err("Odd release name, not installing it".into());
    }
    let dir = compat_dir(root);
    // the tarball unpacks to its own name (GE-Proton11-17-x86_64), not the tag
    let folder = url.rsplit('/').next().unwrap_or(&tag).trim_end_matches(".tar.gz").to_string();
    if dir.join(&folder).exists() || dir.join(&tag).exists() {
        return Ok(folder);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = torii_web::cache_dir("gamii").join(format!("{tag}.tar.gz"));
    let _ = std::fs::create_dir_all(tmp.parent().unwrap());
    run(&["curl", "-sSLf", "--proto", "=https", "-o", &tmp.to_string_lossy(), &url]).map_err(|e| format!("Download failed: {e}"))?;
    let want = run(&["curl", "-sSLf", "--proto", "=https", &sum])?.split_whitespace().next().unwrap_or_default().to_lowercase();
    let got = run(&["sha512sum", &tmp.to_string_lossy()])?.split_whitespace().next().unwrap_or_default().to_lowercase();
    if want.len() != 128 || want != got {
        let _ = std::fs::remove_file(&tmp);
        return Err("The download didn't match its checksum, so it wasn't installed".into());
    }
    let r = run(&["tar", "-xzf", &tmp.to_string_lossy(), "-C", &dir.to_string_lossy(), "--no-same-owner"]);
    let _ = std::fs::remove_file(&tmp);
    r?;
    Ok(folder)
}

fn proton_remove(root: &Path, name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err("Not a Proton folder".into());
    }
    let p = compat_dir(root).join(name);
    if !p.is_dir() {
        return Err("Gamii only removes Protons you added (Steam removes its own)".into());
    }
    std::fs::remove_dir_all(p).map_err(|e| e.to_string())
}

// ---------- the page ----------
fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    let root = steam_root();
    Ok(match ch {
        "setup" => json!(setup_checks().iter().map(|c| json!({ "title": c.title, "state": c.state, "summary": c.summary })).collect::<Vec<_>>()),
        "games" => {
            let Some(root) = root else { return Ok(json!({ "steam": false, "games": [] })) };
            let proton = proton_choices(&root);
            let list: Vec<Value> = games(&root).iter().map(|g| json!({
                "appid": g.appid, "name": g.name, "size": gb(g.bytes),
                "proton": proton.get(&g.appid).map(|p| proton_name(p)).unwrap_or_else(|| "Steam's default Proton".into()),
                "art": header_art(&root, &g.appid).map(|p| torii_web::asset(&p)),
                "log": std::fs::read_to_string(torii_web::home().join(format!("steam-{}.log", g.appid))).ok().map(|t| log_errors(&t, 8)),
            })).collect();
            json!({ "steam": true, "games": list, "recipes": RECIPES.iter().map(|(t, c)| json!({ "title": t, "cmd": c })).collect::<Vec<_>>() })
        }
        "tweakInfo" => {
            let appid = arg.as_str().unwrap_or_default();
            let cur = root.as_deref().map(|r| current_options(r, appid)).unwrap_or_default();
            let (picked, extra) = split_current(&cur);
            let fresh = cur.trim().is_empty();
            let opts: Vec<Value> = tweak_options().iter().map(|o| json!({ "id": o.0, "label": o.1, "why": o.2, "on": if fresh { o.4 } else { picked.contains(&o.0) } })).collect();
            json!({ "current": cur, "extra": extra, "options": opts, "steamRunning": steam_running() })
        }
        "compose" => {
            let picked: Vec<String> = arg["picked"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let p: Vec<&str> = picked.iter().map(String::as_str).collect();
            json!(compose(&p, arg["extra"].as_str().unwrap_or_default()))
        }
        "applyTweak" => {
            let root = root.ok_or("Steam isn't installed")?;
            apply_launch(&root, arg["appid"].as_str().unwrap_or_default(), arg["line"].as_str().unwrap_or_default())?;
            Value::Null
        }
        "tasks" => processes(),
        "end" => {
            let pids: Vec<i32> = arg["pids"].as_array().map(|v| v.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect()).unwrap_or_default();
            end(arg["name"].as_str().unwrap_or_default(), &pids)?;
            Value::Null
        }
        "tweaks" => tweaks(),
        "applySystemTweak" => {
            apply_tweak(arg.as_str().unwrap_or_default())?;
            tweaks()
        }
        "hud" => json!({ "settings": hud_parse(&std::fs::read_to_string(hud_file()).unwrap_or_default()), "installed": Path::new("/usr/bin/mangohud").exists() }),
        "setHud" => {
            let f = hud_file();
            let old = std::fs::read_to_string(&f).unwrap_or_default();
            let mut v = hud_parse(&old);
            for (k, val) in arg.as_object().into_iter().flatten() {
                if HUD.iter().any(|(key, _)| key == k) {
                    v[k] = val.clone();
                }
            }
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            std::fs::write(&f, hud_write(&old, &v)).map_err(|e| e.to_string())?;
            json!({ "settings": hud_parse(&std::fs::read_to_string(&f).unwrap_or_default()), "installed": Path::new("/usr/bin/mangohud").exists() })
        }
        "protons" => root.map(|r| protons(&r)).unwrap_or(json!([])),
        "geLatest" => json!(ge_latest()?.0),
        "geInstall" => {
            let r = root.ok_or("Steam isn't installed")?;
            json!({ "installed": ge_install(&r)?, "list": protons(&r) })
        }
        "protonRemove" => {
            let r = root.ok_or("Steam isn't installed")?;
            proton_remove(&r, arg.as_str().unwrap_or_default())?;
            protons(&r)
        }
        "steam" => {
            torii_web::spawn(&["steam", &format!("steam://rungameid/{}", arg.as_str().unwrap_or_default())]);
            Value::Null
        }
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    torii_web::app("org.torii.Gamii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_launch_options_and_keeps_the_rest() {
        let base = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"570\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"friends\" { \"x\" \"y\" }\n}\n";
        let get = |t: &str, id: &str| parse_vdf(t).path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", id, "LaunchOptions"]).and_then(Vdf::str).map(String::from);
        // new key in an existing game block
        let a = set_launch_options(base, "570", "gamemoderun %command%").unwrap();
        assert_eq!(get(&a, "570").as_deref(), Some("gamemoderun %command%"));
        assert!(a.contains("\"LastPlayed\"") && a.contains("\"friends\""));
        // replace it, with quotes escaped
        let b = set_launch_options(&a, "570", "FOO=\"x y\" %command%").unwrap();
        assert_eq!(get(&b, "570").as_deref(), Some("FOO=\"x y\" %command%"));
        assert_eq!(b.matches("LaunchOptions").count(), 1);
        // a game Steam hasn't written yet
        let c = set_launch_options(base, "730", "mangohud %command%").unwrap();
        assert_eq!(get(&c, "730").as_deref(), Some("mangohud %command%"));
        assert_eq!(get(&c, "570"), None);
        // no apps block at all
        assert!(set_launch_options("\"UserLocalConfigStore\" { }", "1", "x").is_none());
    }

    #[test]
    fn launch_lines() {
        assert!(compose(&[], "").ends_with("%command%"));
        assert_eq!(compose(&["log"], "-novid %command%"), "PROTON_LOG=1 -novid %command%");
        let (picked, extra) = split_current("PROTON_LOG=1 %command% -novid");
        assert_eq!((picked, extra.as_str()), (vec!["log"], "-novid"));
    }

    #[test]
    fn the_desktop_is_never_ended() {
        assert!(end("Hyprland", &[1234]).is_err());
        assert!(end("pipewire-pulse", &[1234]).is_err());
        assert!(processes()["apps"].as_array().is_some());
    }

    #[test]
    fn reads_steam_files() {
        let v = parse_vdf(r#""AppState" { "appid" "570" "name" "Dota \"2\"" // comment
            "SizeOnDisk" "123" "UserConfig" { "language" "english" } }"#);
        assert_eq!(v.path(&["AppState", "appid"]).and_then(Vdf::str), Some("570"));
        assert_eq!(v.path(&["appstate", "NAME"]).and_then(Vdf::str), Some("Dota \"2\""));
        assert_eq!(v.path(&["AppState", "UserConfig", "language"]).and_then(Vdf::str), Some("english"));
        assert_eq!(parse_vdf("\"a\" {"), Vdf::Map([("a".to_string(), Vdf::Map(BTreeMap::new()))].into()));
        assert_eq!(parse_vdf(""), Vdf::Map(BTreeMap::new()));
    }

    #[test]
    fn finds_games_and_proton() {
        let root = std::env::temp_dir().join(format!("gamii-test-{}", std::process::id()));
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        let acf = |id: &str, name: &str| format!("\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"SizeOnDisk\" \"2500000000\" }}");
        std::fs::write(root.join("steamapps/appmanifest_1.acf"), acf("1", "Zed Game")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_2.acf"), acf("2", "Proton 9.0")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_3.acf"), acf("3", "alpha")).unwrap();
        std::fs::write(root.join("config/config.vdf"), r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "1" { "name" "proton_experimental" } "3" { "name" "" } } } } } }"#).unwrap();
        let g = games(&root);
        let p = proton_choices(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["alpha", "Zed Game"]);
        assert_eq!(p.get("1").map(|s| proton_name(s)).as_deref(), Some("Proton Experimental"));
        assert!(!p.contains_key("3"));
        assert_eq!(proton_name("GE-Proton9-20"), "GE-Proton9-20");
        assert_eq!(gb(2_500_000_000), "2.5 GB");
    }

    #[test]
    fn picks_errors_out_of_a_proton_log() {
        let log = "0024:err:module:import_dll Library d3dx9_43.dll not found\n0024:fixme:x\n0030:err:module:import_dll Library d3dx9_43.dll not found\nwine: Unhandled page fault\n";
        assert_eq!(log_errors(log, 8), vec!["err:module:import_dll Library d3dx9_43.dll not found", "wine: Unhandled page fault"]);
        assert_eq!(log_errors(log, 1), vec!["wine: Unhandled page fault"]);
    }

    #[test]
    fn mangohud_config_round_trip_keeps_hand_written_lines() {
        let old = "# mine\nlegacy_layout=0\nfps\ngpu_stats=0\nposition=bottom-right\nfps_limit=144,60\n";
        let v = hud_parse(old);
        assert_eq!((v["fps"].as_bool(), v["gpu_stats"].as_bool(), v["position"].as_str(), v["fps_limit"].as_u64()), (Some(true), Some(false), Some("bottom-right"), Some(144)));
        let mut v2 = v.clone();
        v2["position"] = json!("top-right; rm -rf /");
        let out = hud_write(old, &v2);
        assert!(out.contains("# mine") && out.contains("legacy_layout=0") && out.contains("gpu_stats=0") && out.contains("fps=1"));
        assert!(!out.contains("rm -rf") && !out.contains("position="), "bad values are dropped, not written");
        assert_eq!(hud_write(&out, &v), hud_write(&hud_write(&out, &v), &v), "writing twice changes nothing");
    }

    #[test]
    fn proton_remove_stays_in_its_folder() {
        let root = std::env::temp_dir().join(format!("gamii-p-{}", std::process::id()));
        assert!(proton_remove(&root, "../steamapps").is_err());
        assert!(proton_remove(&root, "").is_err());
        assert!(proton_remove(&root, "GE-Proton10-1").is_err(), "missing folder");
        std::fs::create_dir_all(root.join("compatibilitytools.d/GE-Proton10-1")).unwrap();
        assert!(proton_remove(&root, "GE-Proton10-1").is_ok());
        let _ = std::fs::remove_dir_all(root);
    }
}
