//! The Decorii window: Prism's UI (web/) talking to this backend through one Tauri command, `call(ch, args)`,
//! with the same channel names as Prism's preload (init, library, browse, apply, download, ...).
//! Events sent to the page: state, progress, library-changed, steam-ready, focus.
use crate::{engine, sources};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static CANCEL: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static JOBS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn emit(ch: &str, v: Value) {
    if let Some(a) = APP.get() {
        let _ = a.emit(ch, v);
    }
}

// ---------- paths ----------
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| engine::home().join(fallback))
}
fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("decorii")
}
fn library_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("decorii/library")
}
fn state_file() -> PathBuf {
    config_dir().join("state.json")
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A local file as a URL the page can load (Tauri's asset protocol, same as convertFileSrc).
pub fn asset(p: &Path) -> String {
    let s = p.to_string_lossy();
    let enc: String = s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("asset://localhost/{enc}")
}

fn mtime_ms(p: &Path) -> u64 {
    p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---------- state.json (Prism's shape) ----------
fn default_state() -> Value {
    json!({ "outputs": {}, "settings": { "muted": true, "volume": 40, "pauseOnFullscreen": true, "scaling": "fill", "quality": "hd", "autoTheme": true,
                          "screens": "same", "soundOutput": "", "pauseAnyFullscreen": false, "pauseOnBattery": true, "muteForGames": true,
                          "muteForFullscreen": false, "rotateMinutes": 0 },
            "favorites": [], "history": [], "props": {} })
}

fn load_state() -> Value {
    let mut s = default_state();
    if let Some(saved) = std::fs::read_to_string(state_file()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        for k in ["outputs", "favorites", "history", "props"] {
            if !saved[k].is_null() {
                s[k] = saved[k].clone();
            }
        }
        if let Some(o) = saved["settings"].as_object() {
            for (k, v) in o {
                s["settings"][k] = v.clone();
            }
        }
    }
    s
}

fn save_state(s: &Value) {
    let _ = std::fs::create_dir_all(config_dir());
    let tmp = state_file().with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_string_pretty(s).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, state_file());
    }
    emit("state", public_state(s));
}

fn public_state(s: &Value) -> Value {
    let mut outputs = s["outputs"].clone();
    if let Some(o) = outputs.as_object_mut() {
        for v in o.values_mut() {
            v["running"] = json!(true);
        }
    }
    json!({ "outputs": outputs, "settings": s["settings"], "favorites": s["favorites"], "history": s["history"],
            "accent": accent(), "we": we_status(), "bins": { "engine": true, "mpv": which("mpvpaper"), "swaybg": which("swaybg"), "ffmpeg": which("ffmpeg") } })
}

/// The wallpaper's accent that theme.rs wrote for Torii apps: {"bg": "#..", "fg": "#.."} (nothing before the first theme).
fn accent() -> Value {
    let css = std::fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("torii/colors-dark.css")).unwrap_or_default();
    let get = |name: &str| css.lines().find_map(|l| l.strip_prefix(&format!("@define-color {name} "))).map(|v| v.trim_end_matches(';').to_string());
    json!({ "bg": get("accent_bg_color"), "fg": get("accent_fg_color") })
}

fn which(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

// ---------- screens ----------
fn monitors() -> Value {
    let list = Command::new("hyprctl").args(["-j", "monitors"]).output().ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).unwrap_or(json!([]));
    let out: Vec<Value> = list
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| {
                    json!({ "name": m["name"], "width": m["width"], "height": m["height"], "refresh": m["refreshRate"].as_f64().unwrap_or(60.0).round(),
                            "scale": m["scale"], "x": m["x"], "y": m["y"], "desc": m["description"], "focused": m["focused"] })
                })
                .collect()
        })
        .unwrap_or_default();
    if out.is_empty() {
        json!([{ "name": "Display 1", "width": 1920, "height": 1080, "refresh": 60, "scale": 1, "x": 0, "y": 0, "desc": "", "focused": true }])
    } else {
        Value::Array(out)
    }
}

// ---------- library: Decorii downloads + ~/Wallpapers + Workshop subscriptions ----------
fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(std::fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok()
}

pub fn steam_roots() -> Vec<PathBuf> {
    let home = engine::home();
    let mut roots: Vec<PathBuf> = Vec::new();
    for c in [home.join(".local/share/Steam"), home.join(".steam/steam"), home.join(".var/app/com.valvesoftware.Steam/data/Steam")] {
        if !c.join("steamapps").exists() {
            continue;
        }
        let c = c.canonicalize().unwrap_or(c);
        if let Ok(vdf) = std::fs::read_to_string(c.join("steamapps/libraryfolders.vdf")) {
            for line in vdf.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("\"path\"") {
                    let p = PathBuf::from(rest.trim().trim_matches('"'));
                    if p.join("steamapps").exists() {
                        let p = p.canonicalize().unwrap_or(p);
                        if !roots.contains(&p) {
                            roots.push(p);
                        }
                    }
                }
            }
        }
        if !roots.contains(&c) {
            roots.push(c);
        }
    }
    roots
}

fn workshop_dirs() -> Vec<PathBuf> {
    steam_roots().into_iter().map(|r| r.join("steamapps/workshop/content").join(sources::WE_APPID)).filter(|d| d.exists()).collect()
}

fn scan_workshop() -> Vec<Value> {
    let mut out = Vec::new();
    for dir in workshop_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let d = e.path();
            let Some(pj) = read_json(&d.join("project.json")) else { continue };
            let id = e.file_name().to_string_lossy().into_owned();
            let file = pj["file"].as_str().unwrap_or_default();
            let mut ty = pj["type"].as_str().unwrap_or_default().to_lowercase();
            if ty.is_empty() {
                ty = if engine::kind(Path::new(file)) == Some(engine::Kind::Video) { "video".into() } else { "scene".into() };
            }
            if ty == "application" || ty == "preset" {
                continue;
            }
            let preview = pj["preview"].as_str().map(|p| d.join(p)).filter(|p| p.exists());
            out.push(json!({
                "uid": format!("ws:{id}"), "source": "workshop", "remoteId": id,
                "title": pj["title"].as_str().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| format!("Workshop {id}")),
                "type": ty, "installed": true, "dir": d,
                "file": if ty == "video" && !file.is_empty() { d.join(file).to_string_lossy().into_owned() } else { String::new() },
                "thumb": preview.as_deref().map(asset).unwrap_or_default(), "previewVideo": "",
                "page": format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"),
                "tags": pj["tags"].as_array().cloned().unwrap_or_default(), "rating": pj["contentrating"],
                "hasProps": false, "added": mtime_ms(&d),
            }));
        }
    }
    out
}

fn scan_local() -> Vec<Value> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(library_dir()) else { return out };
    for e in rd.flatten() {
        let d = e.path();
        let Some(mut meta) = read_json(&d.join("meta.json")) else { continue };
        let Some(file) = meta["file"].as_str().map(PathBuf::from).filter(|f| f.exists()) else { continue };
        let thumb = d.join("thumb.jpg");
        meta["installed"] = json!(true);
        meta["dir"] = json!(d);
        meta["thumb"] = json!(if thumb.exists() { format!("{}?v={}", asset(&thumb), meta["added"]) } else { meta["remoteThumb"].as_str().unwrap_or_default().to_string() });
        meta["previewVideo"] = json!(asset(&file));
        out.push(meta);
    }
    out
}

/// Files in ~/Wallpapers that Decorii didn't download. Video thumbnails are made in the background.
fn scan_folder(known: &HashSet<String>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for p in engine::library() {
        let f = p.to_string_lossy().into_owned();
        if known.contains(&f) {
            continue;
        }
        let video = engine::kind(&p) == Some(engine::Kind::Video);
        let thumb = if video { engine::cached_frame(&p, 480) } else { Some(p.clone()) };
        if thumb.is_none() {
            missing.push(p.clone());
        }
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        out.push(json!({
            "uid": format!("dir:{name}"), "source": "folder", "title": p.file_stem().unwrap_or_default().to_string_lossy().replace(['-', '_'], " "),
            "type": if video { "video" } else { "image" }, "file": f, "installed": true,
            "size": p.metadata().map(|m| m.len()).unwrap_or(0), "added": mtime_ms(&p), "tags": [],
            "thumb": thumb.as_deref().map(asset).unwrap_or_default(), "previewVideo": if video { asset(&p) } else { String::new() },
        }));
    }
    if !missing.is_empty() {
        std::thread::spawn(move || {
            for p in missing {
                let _ = engine::frame(&p, 480);
            }
            emit("library-changed", Value::Null);
        });
    }
    out
}

fn scan() -> Vec<Value> {
    let local = scan_local();
    let known: HashSet<String> = local.iter().filter_map(|i| i["file"].as_str().map(String::from)).collect();
    let mut items: Vec<Value> = local.into_iter().chain(scan_folder(&known)).chain(scan_workshop()).collect();
    items.sort_by_key(|i| std::cmp::Reverse(i["added"].as_u64().unwrap_or(0)));
    items
}

// ---------- showing a wallpaper ----------
/// What the Linux engine shows for an item: its file, or a scene's preview (scenes need Wallpaper Engine's renderer).
fn target(item: &Value) -> Option<PathBuf> {
    let file = item["file"].as_str().filter(|f| !f.is_empty()).map(PathBuf::from);
    let ty = item["type"].as_str().unwrap_or_default();
    if ty != "scene" && ty != "web" {
        return file;
    }
    let dir = PathBuf::from(item["dir"].as_str()?);
    read_json(&dir.join("project.json")).and_then(|pj| pj["preview"].as_str().map(|p| dir.join(p))).filter(|p| p.exists())
}

/// The engine settings for this state: which file goes on which screen, and every playback rule.
fn engine_settings(s: &Value) -> Result<engine::Settings, String> {
    let st = &s["settings"];
    let mut outputs = Vec::new();
    for (name, it) in s["outputs"].as_object().into_iter().flatten() {
        outputs.push((name.clone(), target(it).ok_or("Nothing Torii can show for this wallpaper yet")?));
    }
    let b = |k: &str, d: bool| st[k].as_bool().unwrap_or(d);
    Ok(engine::Settings {
        current: outputs.first().map(|(_, f)| f.clone()),
        outputs,
        screens: st["screens"].as_str().unwrap_or("same").into(),
        fit: st["scaling"].as_str().unwrap_or("fill").into(),
        sound: !b("muted", true),
        volume: st["volume"].as_u64().unwrap_or(40).min(100) as u32,
        sound_on: st["soundOutput"].as_str().unwrap_or_default().into(),
        game_mode: b("pauseOnFullscreen", true),
        pause_fullscreen: b("pauseAnyFullscreen", false),
        pause_battery: b("pauseOnBattery", true),
        mute_game: b("muteForGames", true),
        mute_fullscreen: b("muteForFullscreen", false),
        rotate_min: st["rotateMinutes"].as_u64().unwrap_or(0) as u32,
        auto_theme: b("autoTheme", true),
    })
}

fn sync(s: &Value) -> Result<(), String> {
    let es = engine_settings(s)?;
    es.save();
    let theme = es.auto_theme;
    std::thread::spawn(move || {
        engine::apply(&es);
        if theme {
            engine::retheme(&es);
            emit("state", public_state(&load_state())); // new accent for the page
        }
    });
    Ok(())
}

/// Wallpaper Engine on this Steam account: Workshop wallpapers only download when it's installed.
fn we_status() -> &'static str {
    let roots = steam_roots();
    if roots.is_empty() {
        "nosteam"
    } else if roots.iter().any(|r| r.join("steamapps").join(format!("appmanifest_{}.acf", sources::WE_APPID)).exists()) {
        "installed"
    } else {
        "missing"
    }
}

fn snapshot(item: &Value) -> Value {
    let mut o = serde_json::Map::new();
    for k in ["uid", "source", "remoteId", "title", "type", "dir", "file", "thumb", "previewVideo", "page", "tags"] {
        if !item[k].is_null() {
            o.insert(k.into(), item[k].clone());
        }
    }
    Value::Object(o)
}

fn apply(args: &Value) -> Result<Value, String> {
    let mut item = args["item"].clone();
    if item["file"].as_str().unwrap_or_default().is_empty() && item["dir"].is_null() {
        item = scan().into_iter().find(|i| i["uid"] == item["uid"]).ok_or("Download it first")?;
    }
    let mut s = load_state();
    let mut snap = snapshot(&item);
    snap["kind"] = json!(match item["type"].as_str() {
        Some("image") => "image",
        Some("scene") | Some("web") => "preview",
        _ => "video",
    });
    snap["since"] = json!(now_ms());
    let all: Vec<String> = monitors().as_array().cloned().unwrap_or_default().iter().filter_map(|m| m["name"].as_str().map(String::from)).collect();
    let picked: Vec<String> = args["outputs"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).filter(|n| all.contains(n)).collect()).unwrap_or_default();
    let screens = s["settings"]["screens"].as_str().unwrap_or("same").to_string();
    let span = args["span"].as_bool().unwrap_or(false) || (picked.is_empty() && (screens == "span" || screens == "stretch"));
    let some = !picked.is_empty() && picked.len() < all.len() && !span;
    s["settings"]["screens"] = json!(if span { if screens == "stretch" { "stretch" } else { "span" } } else if some { "per" } else { "same" });
    let mut outs = if some { s["outputs"].as_object().cloned().unwrap_or_default() } else { serde_json::Map::new() };
    if some {
        // per screen: the others keep what they show (or the old everywhere-wallpaper)
        let keep = outs.values().next().cloned();
        for n in &all {
            if !outs.contains_key(n) {
                if let Some(k) = &keep {
                    outs.insert(n.clone(), k.clone());
                }
            }
        }
    }
    for n in if some { &picked } else { &all } {
        outs.insert(n.clone(), snap.clone());
    }
    s["outputs"] = Value::Object(outs);
    sync(&s)?;
    let uid = item["uid"].clone();
    let mut hist: Vec<Value> = vec![uid.clone()];
    hist.extend(s["history"].as_array().cloned().unwrap_or_default().into_iter().filter(|u| *u != uid).take(49));
    s["history"] = Value::Array(hist);
    save_state(&s);
    Ok(public_state(&s))
}

fn stop() -> Value {
    let mut s = load_state();
    s["outputs"] = json!({});
    let _ = sync(&s);
    save_state(&s);
    public_state(&s)
}

// ---------- downloads ----------
fn job(uid: &str, title: &str, thumb: &str, state: &str, received: u64, total: u64, extra: Value) {
    let mut j = json!({ "uid": uid, "title": title, "thumb": thumb, "state": state, "received": received, "total": total });
    if let (Some(o), Some(e)) = (j.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    emit("progress", j);
}

fn cancelled(uid: &str) -> bool {
    CANCEL.lock().unwrap().as_ref().is_some_and(|c| c.contains(uid))
}

fn safe_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { ' ' }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() { "wallpaper".into() } else { n.chars().take(80).collect() }
}

/// curl into a hidden .part file while reporting progress; Err("cancelled") if the user stopped it.
fn fetch_to(url: &str, referer: &str, out: &Path, report: impl Fn(u64, u64)) -> Result<(), String> {
    let total = Command::new("curl").args(["-sSIL", "--max-time", "20", "--proto", "=https", "-A", sources::UA, "-e", referer, url]).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<u64>().unwrap_or(0))).last().unwrap_or(0))
        .unwrap_or(0);
    let part = out.with_file_name(format!(".{}.part", out.file_name().unwrap_or_default().to_string_lossy()));
    let mut child = Command::new("curl").args(["-sSL", "--fail", "--proto", "=https", "-A", sources::UA, "-e", referer, "-o"]).arg(&part).arg(url)
        .stdin(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            if !st.success() {
                let _ = std::fs::remove_file(&part);
                return Err("Download failed (offline, or the site changed)".into());
            }
            break;
        }
        if cancelled(out.to_string_lossy().as_ref()) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            return Err("cancelled".into());
        }
        report(part.metadata().map(|m| m.len()).unwrap_or(0), total);
        std::thread::sleep(Duration::from_millis(150));
    }
    std::fs::rename(&part, out).map_err(|e| e.to_string())
}

fn download_site(item: Value, quality: String) {
    let uid = item["uid"].as_str().unwrap_or_default().to_string();
    let title = item["title"].as_str().unwrap_or("Wallpaper").to_string();
    let thumb = item["thumb"].as_str().unwrap_or_default().to_string();
    job(&uid, &title, &thumb, "resolving", 0, 0, json!({}));
    let res = (|| -> Result<Value, String> {
        let (url, referer) = sources::resolve_download(&item, &quality)?;
        let dir = engine::wallpapers();
        let _ = std::fs::create_dir_all(&dir);
        let mut file = dir.join(format!("{}.mp4", safe_name(&title)));
        let mut n = 2;
        while file.exists() {
            file = dir.join(format!("{} {n}.mp4", safe_name(&title)));
            n += 1;
        }
        // the cancel set holds uids; the fetch checks the file key, so map one to the other
        let key = file.to_string_lossy().into_owned();
        {
            let c = CANCEL.lock().unwrap();
            if c.as_ref().is_some_and(|c| c.contains(&uid)) {
                return Err("cancelled".into());
            }
        }
        let watch_uid = uid.clone();
        let watch_key = key.clone();
        let watcher = std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(200));
            let mut c = CANCEL.lock().unwrap();
            let set = c.get_or_insert_with(HashSet::new);
            if set.contains(&watch_uid) {
                set.insert(watch_key.clone());
                return;
            }
            if set.contains(&format!("done:{watch_uid}")) {
                set.remove(&format!("done:{watch_uid}"));
                return;
            }
        });
        let r = fetch_to(&url, &referer, &file, |rec, tot| job(&uid, &title, &thumb, "downloading", rec, tot, json!({})));
        CANCEL.lock().unwrap().get_or_insert_with(HashSet::new).insert(format!("done:{uid}"));
        let _ = watcher.join();
        r?;
        if file.metadata().map(|m| m.len()).unwrap_or(0) < 50 * 1024 {
            let _ = std::fs::remove_file(&file);
            return Err("That wasn't a video (the site may have changed)".into());
        }
        job(&uid, &title, &thumb, "finishing", 0, 0, json!({}));
        let meta_dir = library_dir().join(safe_name(&uid.replace(':', "-")));
        let _ = std::fs::create_dir_all(&meta_dir);
        let th = meta_dir.join("thumb.jpg");
        let got = Command::new("curl").args(["-sSL", "--fail", "--max-time", "20", "--proto", "=https", "-A", sources::UA, "-e", &referer, "-o"]).arg(&th).arg(&thumb)
            .status().is_ok_and(|s| s.success());
        if !got {
            if let Some(f) = engine::frame(&file, 480) {
                let _ = std::fs::copy(f, &th);
            }
        }
        let meta = json!({ "uid": uid, "source": item["source"], "remoteId": item["remoteId"], "title": title, "type": "video", "file": file,
            "owned": true, "page": item["page"], "tags": item["tags"], "quality": item["quality"], "added": now_ms(),
            "size": file.metadata().map(|m| m.len()).unwrap_or(0), "remoteThumb": thumb });
        let _ = std::fs::write(meta_dir.join("meta.json"), serde_json::to_string_pretty(&meta).unwrap_or_default());
        Ok(meta)
    })();
    JOBS.lock().unwrap().get_or_insert_with(HashSet::new).remove(&uid);
    CANCEL.lock().unwrap().get_or_insert_with(HashSet::new).remove(&uid);
    match res {
        Ok(_) => {
            job(&uid, &title, &thumb, "done", 1, 1, json!({}));
            emit("library-changed", Value::Null);
        }
        Err(e) if e == "cancelled" => job(&uid, &title, &thumb, "cancelled", 0, 0, json!({})),
        Err(e) => job(&uid, &title, &thumb, "error", 0, 0, json!({ "error": e })),
    }
}

/// Workshop: Steam downloads it (you subscribe on its page); Decorii waits for the folder to appear.
fn download_workshop(item: Value) {
    let uid = item["uid"].as_str().unwrap_or_default().to_string();
    let id = item["remoteId"].as_str().unwrap_or_default().to_string();
    let title = item["title"].as_str().unwrap_or_default().to_string();
    let thumb = item["thumb"].as_str().unwrap_or_default().to_string();
    open(&format!("steam://url/CommunityFilePage/{id}"));
    job(&uid, &title, &thumb, "steam", 0, 0, json!({}));
    for _ in 0..600 {
        if cancelled(&uid) {
            job(&uid, &title, &thumb, "cancelled", 0, 0, json!({}));
            break;
        }
        if workshop_dirs().iter().any(|d| d.join(&id).join("project.json").exists()) {
            std::thread::sleep(Duration::from_secs(2)); // let Steam finish writing
            job(&uid, &title, &thumb, "done", 1, 1, json!({}));
            emit("library-changed", Value::Null);
            emit("steam-ready", json!(uid));
            break;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    JOBS.lock().unwrap().get_or_insert_with(HashSet::new).remove(&uid);
    CANCEL.lock().unwrap().get_or_insert_with(HashSet::new).remove(&uid);
}

fn open(target: &str) {
    // folders only for local paths: xdg-open on a file could run it (a .desktop file, a script)
    if target.starts_with("https://") || target.starts_with("steam://") || (target.starts_with('/') && Path::new(target).is_dir()) {
        let _ = Command::new("xdg-open").arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

fn remove(items: &Value) -> Value {
    let list: Vec<Value> = items.as_array().cloned().unwrap_or_else(|| vec![items.clone()]);
    let uids: HashSet<String> = list.iter().filter_map(|i| i["uid"].as_str().map(String::from)).collect();
    let s = load_state();
    if s["outputs"].as_object().is_some_and(|o| o.values().any(|v| v["uid"].as_str().is_some_and(|u| uids.contains(u)))) {
        stop();
    }
    let mut errors = Vec::new();
    let mut workshop = false;
    // only what the library lists right now can be deleted: the page can't name any other path
    let listed: HashSet<String> = scan().iter()
        .flat_map(|w| [w["file"].as_str(), w["dir"].as_str()]).flatten().map(String::from).collect();
    for it in &list {
        let file = it["file"].as_str().unwrap_or_default();
        let bad = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && !listed.contains(p));
        if bad(Some(file)) || bad(it["dir"].as_str()) {
            errors.push(format!("{}: not in your library", it["title"].as_str().unwrap_or("?")));
            continue;
        }
        let r = match it["source"].as_str() {
            Some("workshop") => {
                workshop = true;
                it["dir"].as_str().map(|d| std::fs::remove_dir_all(d)).unwrap_or(Ok(()))
            }
            Some("folder") => std::fs::remove_file(file),
            _ => {
                let a = if file.is_empty() { Ok(()) } else { std::fs::remove_file(file) };
                if let Some(d) = it["dir"].as_str().filter(|d| Path::new(d).starts_with(library_dir())) {
                    let _ = std::fs::remove_dir_all(d);
                }
                a
            }
        };
        if let Err(e) = r {
            errors.push(format!("{}: {e}", it["title"].as_str().unwrap_or("?")));
        }
    }
    // shortcut: Workshop items are deleted, not unsubscribed (that needs the Steam client API); Steam may fetch them again
    json!({ "library": scan(), "errors": errors, "unsubscribed": !workshop })
}

fn import_files() -> Value {
    let picked = rfd_pick();
    let dir = engine::wallpapers();
    let _ = std::fs::create_dir_all(&dir);
    for src in picked {
        if engine::kind(&src).is_some() && src.parent() != Some(dir.as_path()) {
            if let Some(n) = src.file_name() {
                let _ = std::fs::copy(&src, dir.join(n));
            }
        }
    }
    json!(scan())
}

fn rfd_pick() -> Vec<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let Some(a) = APP.get() else { return vec![] };
    a.dialog().file().set_title("Import wallpapers").add_filter("Wallpapers", &["mp4", "webm", "mkv", "mov", "jpg", "jpeg", "png", "webp"])
        .blocking_pick_files().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect()
}

/// Every channel of Prism's preload, by name. Runs off the UI thread (Tauri async command + blocking pool).
fn dispatch(ch: &str, a: Vec<Value>) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    Ok(match ch {
        "init" => {
            let mut s = load_state();
            let library = scan();
            // picked before this UI existed (old Decorii, or only the settings file): show it as playing
            if s["outputs"].as_object().is_some_and(|o| o.is_empty()) {
                if let Some(cur) = engine::Settings::load().current {
                    let cur = cur.to_string_lossy().into_owned();
                    if let Some(it) = library.iter().find(|i| i["file"] == cur.as_str()) {
                        let mut snap = snapshot(it);
                        snap["kind"] = json!(if it["type"] == "image" { "image" } else { "video" });
                        for m in monitors().as_array().cloned().unwrap_or_default() {
                            s["outputs"][m["name"].as_str().unwrap_or("Display 1")] = snap.clone();
                        }
                    }
                }
            }
            json!({ "state": public_state(&s), "monitors": monitors(), "library": library,
                    "sources": [{"id": "motionbgs", "name": "MotionBGs"}, {"id": "moewalls", "name": "MoeWalls"}, {"id": "waifu", "name": "Wallpaper Waifu"}, {"id": "workshop", "name": "Steam Workshop"}] })
        }
        "library" => json!(scan()),
        // the real site icons for the Discover list, cached once (missing offline: the page keeps its own icon)
        "favicons" => {
            let dir = engine::cache().join("favicons");
            let _ = std::fs::create_dir_all(&dir);
            let mut out = serde_json::Map::new();
            for (id, url) in [("workshop", "https://steamcommunity.com/favicon.ico"), ("motionbgs", "https://motionbgs.com/static/fav/favicon-32x32.png"), ("moewalls", "https://moewalls.com/favicon.ico"), ("waifu", "https://wallpaperwaifu.com/favicon.ico")] {
                let f = dir.join(format!("{id}.ico"));
                if !f.exists() {
                    let tmp = f.with_extension("part");
                    let ok = Command::new("curl").args(["-sSLf", "--max-time", "6", "--proto", "=https", "-A", sources::UA, "-o"]).arg(&tmp).arg(url).status().is_ok_and(|s| s.success());
                    if ok && tmp.metadata().map(|m| m.len() > 64).unwrap_or(false) {
                        let _ = std::fs::rename(&tmp, &f);
                    } else {
                        let _ = std::fs::remove_file(&tmp);
                    }
                }
                if f.exists() {
                    out.insert(id.into(), json!(asset(&f)));
                }
            }
            Value::Object(out)
        }
        "monitors" => monitors(),
        "browse" => {
            let src = arg["source"].as_str().unwrap_or_default();
            let (mut items, more) = sources::browse(src, arg["query"].as_str().unwrap_or_default(), arg["page"].as_u64().unwrap_or(1) as u32,
                arg["sort"].as_str().unwrap_or("trending"), arg["kind"].as_str().unwrap_or_default())?;
            let have: HashSet<String> = scan().into_iter().filter_map(|i| i["uid"].as_str().map(String::from)).collect();
            for i in &mut items {
                let installed = i["uid"].as_str().is_some_and(|u| have.contains(u));
                i["installed"] = json!(installed);
            }
            json!({ "items": items, "hasMore": more })
        }
        "apply" => apply(&arg)?,
        "stop" => stop(),
        // colors bugged or stale: build the theme again from what's on screen
        "retheme" => {
            let es = engine_settings(&load_state())?;
            engine::retheme(&es);
            public_state(&load_state())
        }
        "restore" => {
            let s = load_state();
            if s["outputs"].as_object().is_some_and(|o| !o.is_empty()) {
                let _ = sync(&s);
            }
            json!([])
        }
        "settings" => {
            let mut s = load_state();
            let before = s["settings"].clone();
            if let Some(p) = arg.as_object() {
                for (k, v) in p {
                    s["settings"][k] = v.clone();
                }
            }
            save_state(&s);
            let changed = ["muted", "volume", "soundOutput", "pauseOnFullscreen", "pauseAnyFullscreen", "pauseOnBattery", "muteForGames", "muteForFullscreen",
                "rotateMinutes", "scaling", "screens", "autoTheme"].iter().any(|k| before[*k] != s["settings"][*k]);
            if changed && s["outputs"].as_object().is_some_and(|o| !o.is_empty()) {
                let _ = sync(&s);
            }
            public_state(&s)
        }
        "favorite" => {
            let mut s = load_state();
            let mut favs: Vec<Value> = s["favorites"].as_array().cloned().unwrap_or_default();
            if favs.contains(&arg) {
                favs.retain(|u| *u != arg);
            } else {
                favs.insert(0, arg);
            }
            s["favorites"] = Value::Array(favs);
            save_state(&s);
            public_state(&s)
        }
        "download" => {
            let uid = arg["uid"].as_str().unwrap_or_default().to_string();
            if !JOBS.lock().unwrap().get_or_insert_with(HashSet::new).insert(uid) {
                return Ok(json!({ "queued": true }));
            }
            let quality = load_state()["settings"]["quality"].as_str().unwrap_or("hd").to_string();
            std::thread::spawn(move || if arg["source"] == "workshop" { download_workshop(arg) } else { download_site(arg, quality) });
            json!({ "started": true })
        }
        "cancel" => {
            CANCEL.lock().unwrap().get_or_insert_with(HashSet::new).insert(arg.as_str().unwrap_or_default().to_string());
            Value::Null
        }
        "remove" => remove(&arg),
        "importFiles" => import_files(),
        "openExternal" => {
            open(arg.as_str().unwrap_or_default());
            Value::Null
        }
        "openSteam" => {
            open(&format!("steam://url/CommunityFilePage/{}", arg.as_str().map(String::from).unwrap_or_else(|| arg.to_string())));
            Value::Null
        }
        "showFolder" => {
            let f = arg["file"].as_str().filter(|f| !f.is_empty()).and_then(|f| Path::new(f).parent().map(Path::to_path_buf));
            let d = arg["dir"].as_str().map(PathBuf::from);
            open(&f.or(d).unwrap_or_else(engine::wallpapers).to_string_lossy());
            Value::Null
        }
        // scene properties need Wallpaper Engine's renderer, which Torii doesn't ship
        "properties" => json!({ "schema": {}, "values": {}, "description": "" }),
        "setProperties" => public_state(&load_state()),
        "log" => json!(""),
        "win" => {
            if let Some(w) = APP.get().and_then(|a| a.get_webview_window("main")) {
                match arg.as_str() {
                    Some("min") => {
                        let _ = w.minimize();
                    }
                    Some("max") => {
                        let _ = if w.is_maximized().unwrap_or(false) { w.unmaximize() } else { w.maximize() };
                    }
                    Some("close") => {
                        let _ = w.close();
                    }
                    _ => {}
                }
            }
            Value::Null
        }
        _ => return Err(format!("unknown call {ch}")),
    })
}

#[tauri::command]
async fn call(ch: String, args: Vec<Value>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || dispatch(&ch, args)).await.map_err(|e| e.to_string())?
}

pub fn run() {
    // WebKit's modern renderer with plain shared-memory buffers: no GPU needed (NVIDIA-safe), redraws correctly.
    // (The old non-dmabuf path saves ~120 MB but leaves a see-through window blank around a blinking caret.)
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() && std::env::var_os("WEBKIT_DMABUF_RENDERER_FORCE_SHM").is_none() {
        std::env::set_var("WEBKIT_DMABUF_RENDERER_FORCE_SHM", "1");
    }
    // Wayland app_id = GLib's program name: Torii's window rules and the .desktop file use org.torii.Decorii
    extern "C" {
        fn g_set_prgname(name: *const std::ffi::c_char);
    }
    unsafe { g_set_prgname(c"org.torii.Decorii".as_ptr()) };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![call])
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            // files added to ~/Wallpapers by hand show up (poll the folder's mtime: no extra watcher crate)
            std::thread::spawn(|| {
                let mut last = HashMap::new();
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let m = mtime_ms(&engine::wallpapers());
                    if last.insert(0, m).is_some_and(|old| old != m) {
                        emit("library-changed", Value::Null);
                    }
                }
            });
            if let Some(w) = app.get_webview_window("main") {
                w.on_window_event(|e| {
                    if let tauri::WindowEvent::Focused(f) = e {
                        emit("focus", json!(f));
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Decorii window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_urls_and_names() {
        assert_eq!(asset(Path::new("/home/a/My wall.mp4")), "asset://localhost/%2Fhome%2Fa%2FMy%20wall.mp4");
        assert_eq!(safe_name("Cozy/Room: rain?"), "Cozy Room rain");
        assert_eq!(safe_name("***"), "wallpaper");
    }

    #[test]
    fn state_merges_defaults() {
        let s = default_state();
        assert_eq!(s["settings"]["scaling"], "fill");
        let es = engine_settings(&s).unwrap();
        assert!(es.current.is_none() && es.screens == "same" && es.pause_battery && !es.sound);
        assert!(public_state(&s)["outputs"].as_object().unwrap().is_empty());
    }

    #[test]
    fn scene_targets_use_the_preview() {
        let d = std::env::temp_dir().join(format!("decorii-t-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("project.json"), r#"{"preview":"preview.jpg","type":"scene"}"#).unwrap();
        std::fs::write(d.join("preview.jpg"), b"x").unwrap();
        assert_eq!(target(&json!({"type": "scene", "dir": d})), Some(d.join("preview.jpg")));
        assert_eq!(target(&json!({"type": "video", "file": "/x.mp4"})), Some(PathBuf::from("/x.mp4")));
        let _ = std::fs::remove_dir_all(d);
    }
}
