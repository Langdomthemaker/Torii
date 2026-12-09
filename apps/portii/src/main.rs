//! Portii: Torii's Switch game library, on top of Sinch (the Switch -> PC recompiler). Put a game you dumped from
//! your own console (NSP / XCI / NSZ, plus its update) in the games folder: Portii turns it into a PC program once,
//! then Play. Games live in ~/.local/share/portii/games/<id>, saves in .../saves/<id> (removing a game keeps saves).
//! Same library layout as the first (GTK) Portii, so games added there show up here. The window is web/ (Tauri).
mod stream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use torii_web::{json, run, Value};

fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| torii_web::home().join(".local/share")).join("portii")
}
/// Sinch's Python + runtime sources: the portii package puts them in /usr/lib/portii/sinch.
fn sinch_dir() -> PathBuf {
    std::env::var_os("PORTII_SINCH").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/lib/portii/sinch"))
}

// ---------- settings (~/.config/portii/settings.json) ----------
fn settings_file() -> PathBuf {
    torii_web::config_dir().join("portii/settings.json")
}

/// Crash reports (Sinch's sinch_report.py) are on unless this file exists; the script checks it too.
fn reports_off_file() -> PathBuf { torii_web::config_dir().join("portii/reports-off") }

/// After a failed build, or a game that ended with an error the user didn't cause: Sinch's crash report,
/// encrypted to the developer, in the background. Never game files, saves or keys (see sinch_report.py).
fn report(dir: &Path, step: &str, code: i32) {
    let script = sinch_dir().join("sinch_report.py");
    if !script.is_file() || reports_off_file().exists() { return }
    let mut c = Command::new("nice");
    c.args(["-n", "10", "python3"]).arg(script).arg(dir).arg(step).arg(code.to_string())
        .env("PYTHONDONTWRITEBYTECODE", "1").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // started now (it outlives a `portii --play` that exits right after), reaped on its own thread: no zombie
    if let Ok(mut child) = c.spawn() { std::thread::spawn(move || { let _ = child.wait(); }); }
}

fn settings() -> Value {
    let mut v = json!({ "folder": torii_web::home().join("Games/Switch").to_string_lossy(), "uncapNew": false, "docked": true });
    if let Some(Value::Object(m)) = std::fs::read_to_string(settings_file()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        for (k, x) in m {
            if v.get(&k).is_some() {
                v[&k] = x;
            }
        }
    }
    v["reports"] = json!(!reports_off_file().exists());
    v
}

fn set_settings(p: &Value) -> Result<Value, String> {
    let mut v = settings();
    if let Some(f) = p["folder"].as_str() {
        let f = f.trim();
        let path = if let Some(rest) = f.strip_prefix("~/") { torii_web::home().join(rest) } else { PathBuf::from(f) };
        if !path.is_absolute() {
            return Err("Give the whole path, like ~/Games/Switch".into());
        }
        std::fs::create_dir_all(&path).map_err(|e| format!("Couldn't use that folder: {e}"))?;
        v["folder"] = json!(path.to_string_lossy());
    }
    for k in ["uncapNew", "docked"] {
        if let Some(b) = p[k].as_bool() {
            v[k] = json!(b);
        }
    }
    std::fs::create_dir_all(settings_file().parent().unwrap()).map_err(|e| e.to_string())?;
    if let Some(on) = p["reports"].as_bool() {
        let f = reports_off_file();
        if on { let _ = std::fs::remove_file(&f); } else { std::fs::write(&f, b"").map_err(|e| e.to_string())?; }
    }
    v.as_object_mut().unwrap().remove("reports");   // lives in the reports-off file, not settings.json
    std::fs::write(settings_file(), v.to_string()).map_err(|e| e.to_string())?;
    Ok(settings())
}

fn folder() -> PathBuf {
    PathBuf::from(settings()["folder"].as_str().unwrap_or_default())
}

// ---------- the library ----------
#[derive(Debug, Clone, PartialEq)]
struct Game { dir: PathBuf, name: String, uncap: bool, built: bool }

impl Game {
    fn id(&self) -> String { self.dir.file_name().unwrap_or_default().to_string_lossy().into_owned() }
}

/// portii.txt: "name=..." and "uncap=1" lines.
fn read_game(dir: &Path) -> Option<Game> {
    let info = std::fs::read_to_string(dir.join("portii.txt")).ok()?;
    let get = |k: &str| info.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").to_string();
    let name = get("name");
    Some(Game { dir: dir.to_path_buf(), name: if name.is_empty() { dir.file_name()?.to_string_lossy().into_owned() } else { name },
                uncap: get("uncap") == "1", built: dir.join("game").is_file() && dir.join("image.bin").is_file() })
}

fn write_game(g: &Game) -> std::io::Result<()> {
    std::fs::write(g.dir.join("portii.txt"), format!("name={}\nuncap={}\n", g.name.replace('\n', " "), g.uncap as u8))
}

fn games(root: &Path) -> Vec<Game> {
    let mut out: Vec<Game> = std::fs::read_dir(root.join("games")).into_iter().flatten().flatten()
        .filter_map(|e| read_game(&e.path())).collect();
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

/// A game id from the page: one plain folder name in the library.
fn game(id: &str) -> Result<Game, String> {
    if id.is_empty() || id.contains('/') || id.starts_with('.') {
        return Err("Not a game in Portii".into());
    }
    read_game(&data_dir().join("games").join(id)).ok_or_else(|| "Not a game in Portii".into())
}

/// "Some Game [0100ABCD12340000][v0] (US).nsp" -> "Some Game"; falls back to the bare file name.
fn nice_name(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let (mut out, mut depth) = (String::new(), 0);
    for c in stem.chars() {
        match c { '[' | '(' => depth += 1, ']' | ')' => depth -= 1, _ if depth == 0 => out.push(if c == '_' { ' ' } else { c }), _ => {} }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() { stem } else { out }
}

/// The 16-digit title id in a file name, if there is one (lowercase).
fn title_id(file: &Path) -> Option<String> {
    let n = file.file_name()?.to_string_lossy().to_lowercase();
    let b = n.as_bytes();
    (0..b.len().saturating_sub(15)).filter(|i| n.is_char_boundary(*i) && n.is_char_boundary(i + 16)).map(|i| &n[i..i + 16])
        .find(|w| w.bytes().all(|c| c.is_ascii_hexdigit()) && w.starts_with("01"))
        .map(str::to_string)
}

fn is_update(p: &Path) -> bool {
    title_id(p).is_some_and(|id| id.ends_with("800"))
}

/// Picked files -> (the game, its update): an id ending in 800 is the update, else the biggest file is the game.
#[cfg(test)]
fn split_dumps(files: &[(PathBuf, u64)]) -> Option<(PathBuf, Option<PathBuf>)> {
    let base = files.iter().filter(|(p, _)| !is_update(p)).max_by_key(|(_, s)| *s)
        .or_else(|| files.iter().max_by_key(|(_, s)| *s))?.0.clone();
    let update = files.iter().map(|(p, _)| p).find(|p| **p != base && is_update(p)).cloned();
    Some((base, update))
}

/// The id a dump gets in the library (its title id, or its name made folder-safe).
fn id_for(base: &Path) -> String {
    title_id(base).unwrap_or_else(|| nice_name(base).to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-"))
}

const DUMP_KINDS: [&str; 5] = ["nsp", "nsz", "xci", "xcz", "nro"];

/// The dumps in the games folder, grouped: a game with its update is one entry.
fn dumps() -> Value {
    let dir = folder();
    let files: Vec<(PathBuf, u64)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| DUMP_KINDS.iter().any(|k| x.eq_ignore_ascii_case(k))))
        .map(|p| { let s = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0); (p, s) }).collect();
    let mut out = Vec::new();
    let mut used = std::collections::HashSet::new();
    let mut bases: Vec<&(PathBuf, u64)> = files.iter().filter(|(p, _)| !is_update(p)).collect();
    bases.sort_by_key(|(p, _)| nice_name(p).to_lowercase());
    for (b, size) in bases {
        // the update shares the title id's first 13 digits (…000 -> …800)
        let upd = title_id(b).and_then(|id| files.iter().find(|(p, _)| title_id(p).is_some_and(|u| u.ends_with("800") && u[..13] == id[..13])));
        if let Some((u, _)) = upd {
            used.insert(u.clone());
        }
        let id = id_for(b);
        let added = read_game(&data_dir().join("games").join(&id));
        out.push(json!({ "file": b.file_name().unwrap().to_string_lossy(), "update": upd.map(|(u, _)| u.file_name().unwrap().to_string_lossy().into_owned()),
            "name": nice_name(b), "size": gb(*size), "homebrew": b.extension().is_some_and(|e| e.eq_ignore_ascii_case("nro")),
            "added": added.as_ref().is_some_and(|g| g.built) }));
    }
    for (p, _) in files.iter().filter(|(p, _)| is_update(p) && !used.contains(p)) {
        out.push(json!({ "file": p.file_name().unwrap().to_string_lossy(), "name": nice_name(p), "size": "", "orphan": true }));
    }
    json!({ "folder": dir.to_string_lossy(), "exists": dir.is_dir(), "dumps": out })
}

fn gb(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", (b / 1_000_000).max(1)) }
}

fn du(p: &Path) -> u64 {
    run(&["timeout", "4", "du", "-sb", &p.to_string_lossy()]).ok().and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

// ---------- keys (from the user's own console) ----------
fn keys_dir() -> PathBuf { data_dir().join("keys") }

fn keys_state() -> Value {
    let found = [torii_web::home().join(".switch"), folder()].into_iter().find(|d| d.join("prod.keys").is_file()).map(|d| d.to_string_lossy().into_owned());
    json!({ "prod": keys_dir().join("prod.keys").is_file(), "title": keys_dir().join("title.keys").is_file(), "found": found })
}

/// Copy prod.keys (needed) and title.keys (if there) from `folder` into Portii's own, private, keys folder.
fn import_keys(folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    if !folder.join("prod.keys").is_file() { return Err(format!("No prod.keys in {}", folder.display())) }
    std::fs::create_dir_all(keys_dir()).map_err(|e| e.to_string())?;
    std::fs::set_permissions(keys_dir(), std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    for k in ["prod.keys", "title.keys"] {
        if folder.join(k).is_file() {
            std::fs::copy(folder.join(k), keys_dir().join(k)).map_err(|e| e.to_string())?;
            std::fs::set_permissions(keys_dir().join(k), std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ---------- what Sinch needs on the system ----------
const NEEDS: [&str; 9] = ["python3", "python3-cryptography", "clang", "lld", "llvm", "libvulkan-dev", "libavcodec-dev", "libsdl2-2.0-0", "libpulse0"];

fn missing() -> Vec<&'static str> {
    NEEDS.iter().copied().filter(|p| !run(&["dpkg-query", "-W", "-f=${Status}", p]).is_ok_and(|s| s.starts_with("install ok installed"))).collect()
}

// ---------- turning a dump into a program (one at a time, in the background) ----------
static BUILD: Mutex<Option<(String, String, Option<Result<(), String>>)>> = Mutex::new(None); // (id, name, result when done)

/// sinch.py extract + build into `dir`; all output goes to dir/build.log (the page shows its last line).
fn build_game(dir: &Path, base: &Path, update: Option<&Path>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(dir.join("build.log")).map_err(|e| e.to_string())?;
    let sinch = sinch_dir().join("sinch.py");
    if !sinch.is_file() {
        return Err("Sinch isn't installed (reinstall Portii from Storii)".into());
    }
    let step = |args: Vec<std::ffi::OsString>| -> Result<(), String> {
        let status = Command::new("nice").args(["-n", "10", "python3"]).arg(&sinch).args(&args).env("PYTHONDONTWRITEBYTECODE", "1")
            .stdin(Stdio::null()).stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log.try_clone().map_err(|e| e.to_string())?)
            .status().map_err(|e| format!("python3: {e}"))?;
        if status.success() { Ok(()) } else { Err(last_lines(&dir.join("build.log"), 6)) }
    };
    let mut ex: Vec<std::ffi::OsString> = vec!["extract".into(), base.into()];
    if keys_dir().join("prod.keys").is_file() { ex.extend(["--keys".into(), keys_dir().join("prod.keys").into()]) }
    if keys_dir().join("title.keys").is_file() { ex.extend(["--title-keys".into(), keys_dir().join("title.keys").into()]) }
    if let Some(u) = update { ex.extend(["--update".into(), u.into()]) }
    ex.extend(["-o".into(), dir.into()]);
    step(ex)?;
    step(vec!["build".into(), dir.into()])
}

fn last_lines(log: &Path, n: usize) -> String {
    let s = std::fs::read_to_string(log).unwrap_or_default();
    // Sinch redraws its progress line with \r: each redraw counts as its own line
    let lines: Vec<&str> = s.split(['\n', '\r']).map(str::trim_end).filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// A file name from the page: one plain name inside the games folder.
fn dump_path(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err("Not a file in the games folder".into());
    }
    let p = folder().join(name);
    if p.is_file() { Ok(p) } else { Err(format!("{name} isn't in the games folder any more")) }
}

fn add(file: &str, update: Option<&str>) -> Result<(), String> {
    let base = dump_path(file)?;
    let update = update.filter(|u| !u.is_empty()).map(dump_path).transpose()?;
    let homebrew = base.extension().is_some_and(|e| e.eq_ignore_ascii_case("nro"));
    if !homebrew && !keys_dir().join("prod.keys").is_file() {
        return Err("Portii needs your console's keys first: see the Keys page".into());
    }
    let m = missing();
    if !m.is_empty() {
        return Err(format!("Missing for Sinch: {}. Reinstall Portii from Storii", m.join(", ")));
    }
    let mut b = BUILD.lock().unwrap();
    if b.as_ref().is_some_and(|x| x.2.is_none()) {
        return Err("One game is being made ready already; this one can go next".into());
    }
    let g = Game { dir: data_dir().join("games").join(id_for(&base)), name: nice_name(&base), uncap: settings()["uncapNew"].as_bool().unwrap_or(false), built: false };
    std::fs::create_dir_all(&g.dir).and_then(|_| write_game(&g)).map_err(|_| "Couldn't make the game's folder")?;
    *b = Some((g.id(), g.name.clone(), None));
    std::thread::spawn(move || {
        let r = build_game(&g.dir, &base, update.as_deref());
        if r.is_err() { report(&g.dir, "build", 1); }
        if let Some(x) = BUILD.lock().unwrap().as_mut() {
            x.2 = Some(r);
        }
    });
    Ok(())
}

fn progress() -> Value {
    let b = BUILD.lock().unwrap();
    let Some((id, name, res)) = b.as_ref() else { return Value::Null };
    let line = last_lines(&data_dir().join("games").join(id).join("build.log"), 1).trim_start_matches("[sinch] ").to_string();
    json!({ "id": id, "name": name, "line": line, "done": res.is_some(), "error": res.as_ref().and_then(|r| r.as_ref().err()) })
}

// ---------- playing ----------
static PLAYING: Mutex<Option<(String, Child)>> = Mutex::new(None);
/// Stop was pressed (our SIGTERM): that exit isn't a crash
static STOPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game as a PC program: its own save folder, frame cap lifted if asked. Output in play.log.
/// `handheld`: draw the handheld look (streaming to the Switch's 720p screen) whatever the TV-mode setting says.
fn game_cmd(g: &Game, handheld: bool) -> Result<Command, String> {
    let saves = data_dir().join("saves").join(g.id());
    std::fs::create_dir_all(&saves).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(g.dir.join("play.log")).map_err(|e| e.to_string())?;
    // through GameMode when it's there, like Gamii does for Steam games
    let gm = Path::new("/usr/bin/gamemoderun").exists();
    let mut c = Command::new(if gm { PathBuf::from("gamemoderun") } else { g.dir.join("game") });
    if gm { c.arg(g.dir.join("game")); }
    // SINCH_THREADS=1 only matters when a game is stopped: play.log then says what each thread was doing
    c.arg(g.dir.join("image.bin")).env("SINCH_SAVE", &saves).env("SINCH_THREADS", "1")
        .stdin(Stdio::null()).stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log);
    if g.dir.join("romfs.bin").is_file() { c.env("SINCH_ROMFS", g.dir.join("romfs.bin")); }
    if g.uncap { c.env("SINCH_UNCAP", "1"); }
    if !handheld && settings()["docked"].as_bool() != Some(false) { c.env("SINCH_DOCKED", "1"); }   // TV mode: games pick their 1080p look
    Ok(c)
}

fn play(g: &Game) -> Result<(), String> {
    let mut p = PLAYING.lock().unwrap();
    if let Some((_, c)) = p.as_mut() {
        if c.try_wait().ok().flatten().is_none() {
            return Err("A game is already running: close it first".into());
        }
    }
    let child = game_cmd(g, false)?.spawn().map_err(|e| e.to_string())?;
    STOPPED.store(false, std::sync::atomic::Ordering::Relaxed);
    *p = Some((g.id(), child));
    Ok(())
}

/// Which game runs now, or how the last one ended.
fn playing() -> Value {
    let mut p = PLAYING.lock().unwrap();
    let Some((id, c)) = p.as_mut() else { return Value::Null };
    match c.try_wait() {
        Ok(None) => json!({ "id": id, "running": true }),
        Ok(Some(st)) => {
            if !st.success() && !STOPPED.load(std::sync::atomic::Ordering::Relaxed) {
                use std::os::unix::process::ExitStatusExt;
                report(&data_dir().join("games").join(&*id), "play", st.code().or(st.signal()).unwrap_or(-1));
            }
            let out = json!({ "id": id, "running": false, "ok": st.success(),
                "error": (!st.success()).then(|| last_lines(&data_dir().join("games").join(&*id).join("play.log"), 4)) });
            *p = None;
            out
        }
        Err(_) => { *p = None; Value::Null }
    }
}

fn stop() {
    if let Some((_, c)) = PLAYING.lock().unwrap().as_mut() {
        STOPPED.store(true, std::sync::atomic::Ordering::Relaxed);
        unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
    }
}

// ---------- saves ----------
fn saves() -> Value {
    let names: std::collections::HashMap<String, String> = games(&data_dir()).into_iter().map(|g| (g.id(), g.name)).collect();
    let mut out: Vec<Value> = std::fs::read_dir(data_dir().join("saves")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| {
        let id = e.file_name().to_string_lossy().into_owned();
        json!({ "id": id, "name": names.get(&id).cloned().unwrap_or_else(|| format!("{id} (game removed)")), "size": gb(du(&e.path())) })
    }).collect();
    out.sort_by_key(|v| v["name"].as_str().unwrap_or_default().to_lowercase());
    json!(out)
}

/// All saves into one dated .tar.gz in your home folder.
fn backup_saves() -> Result<String, String> {
    let name = run(&["date", "+portii-saves-%Y-%m-%d_%H%M.tar.gz"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "portii-saves.tar.gz".into());
    let dest = torii_web::home().join(&name);
    if !data_dir().join("saves").is_dir() {
        return Err("No saves yet".into());
    }
    run(&["tar", "-czf", &dest.to_string_lossy(), "-C", &data_dir().to_string_lossy(), "saves"])?;
    Ok(name)
}

fn state() -> Value {
    let playing_id = PLAYING.lock().unwrap().as_ref().map(|(id, _)| id.clone());
    let list: Vec<Value> = games(&data_dir()).iter().map(|g| json!({ "id": g.id(), "name": g.name, "built": g.built, "uncap": g.uncap,
        "size": gb(du(&g.dir)), "hasSave": data_dir().join("saves").join(g.id()).is_dir(), "playing": playing_id.as_deref() == Some(&g.id()) })).collect();
    json!({ "games": list, "keys": keys_state(), "missing": missing(), "sinch": sinch_dir().join("sinch.py").is_file() })
}

fn dispatch(ch: &str, a: &[Value]) -> Result<Value, String> {
    let arg = a.first().cloned().unwrap_or(Value::Null);
    let s = arg.as_str().unwrap_or_default();
    Ok(match ch {
        "state" => state(),
        "dumps" => dumps(),
        "add" => { add(arg["file"].as_str().unwrap_or_default(), arg["update"].as_str())?; Value::Null }
        "progress" => progress(),
        "play" => { play(&game(s)?)?; Value::Null }
        "playing" => playing(),
        "stop" => { stop(); Value::Null }
        "setUncap" => {
            let g = game(arg["id"].as_str().unwrap_or_default())?;
            write_game(&Game { uncap: arg["on"].as_bool().unwrap_or(false), ..g }).map_err(|e| e.to_string())?;
            Value::Null
        }
        "remove" => {
            let g = game(s)?;
            if PLAYING.lock().unwrap().as_ref().is_some_and(|(id, _)| *id == g.id()) {
                return Err("Close the game first".into());
            }
            std::fs::remove_dir_all(&g.dir).map_err(|e| e.to_string())?;
            Value::Null
        }
        "keys" => keys_state(),
        "importKeys" => {
            let from = keys_state()["found"].as_str().map(PathBuf::from).ok_or("No prod.keys in ~/.switch or the games folder yet")?;
            import_keys(&from)?;
            keys_state()
        }
        "settings" => settings(),
        "setSettings" => set_settings(&arg)?,
        "saves" => saves(),
        "backupSaves" => json!(backup_saves()?),
        c if c.starts_with("stream") => stream::dispatch(c, || games(&data_dir()).into_iter().filter(|g| g.built).map(|g| (g.id(), g.name)).collect())?,
        "openFolder" => {
            let p = match s { "games" => folder(), "saves" => data_dir().join("saves"), "keys" => torii_web::home().join(".switch"), _ => return Err("which folder?".into()) };
            let _ = std::fs::create_dir_all(&p);
            torii_web::spawn(&["xdg-open", &p.to_string_lossy()]);
            Value::Null
        }
        _ => return Err(format!("unknown call {ch}")),
    })
}

fn main() {
    // `portii --play ID [--handheld]`: run one game and wait for it (what Sunshine starts when the Switch picks it)
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--play") {
        let g = game(args.get(2).map(String::as_str).unwrap_or_default());
        let code = match g.as_ref().map_err(String::clone).and_then(|g| game_cmd(&g, args.iter().any(|a| a == "--handheld")))
            .and_then(|mut c| c.status().map_err(|e| e.to_string())) {
            Ok(st) => {
                use std::os::unix::process::ExitStatusExt;
                // a stream that ends with an error is a crash too (Sunshine ends sessions with SIGTERM: not one)
                if !st.success() && st.signal() != Some(libc::SIGTERM) {
                    if let Ok(g) = &g { report(&g.dir, "play", st.code().or(st.signal()).unwrap_or(-1)); }
                }
                st.code().unwrap_or(1)
            }
            Err(e) => { eprintln!("portii: {e}"); 1 }
        };
        std::process::exit(code);
    }
    torii_web::app("org.torii.Portii", tauri::generate_context!(), dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ids_from_file_names() {
        assert_eq!(nice_name(Path::new("/g/Some Game [0100ABCD12340000][v0] (US).nsp")), "Some Game");
        assert_eq!(nice_name(Path::new("/g/[0100ABCD12340000].nsz")), "[0100ABCD12340000]");
        assert_eq!(nice_name(Path::new("/g/cool_game.xci")), "cool game");
        assert_eq!(title_id(Path::new("/g/X [0100ABCD12340800].nsp")).as_deref(), Some("0100abcd12340800"));
        assert_eq!(title_id(Path::new("/g/plain.nsp")), None);
        assert_eq!(title_id(Path::new("/g/ünïcödé spiel 0100abcd12340000.nsp")).as_deref(), Some("0100abcd12340000"));
        assert_eq!(id_for(Path::new("/g/Cool Game!.nro")), "cool-game-");
    }

    #[test]
    fn picks_game_and_update() {
        let f = |n: &str, s: u64| (PathBuf::from(n), s);
        let (b, u) = split_dumps(&[f("01002DA013484800.nsz", 33), f("01002DA013484000.nsz", 4000)]).unwrap();
        assert_eq!(b, PathBuf::from("01002DA013484000.nsz"));
        assert_eq!(u, Some(PathBuf::from("01002DA013484800.nsz")));
        assert!(split_dumps(&[]).is_none());
    }

    #[test]
    fn progress_redraws_are_lines() {
        let f = std::env::temp_dir().join(format!("portii-log-{}", std::process::id()));
        std::fs::write(&f, "[sinch] extracting\n[sinch] compiling 428 files   0%\r[sinch] compiling 428 files  25%  ~18 min left\r").unwrap();
        let last = last_lines(&f, 1);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(last, "[sinch] compiling 428 files  25%  ~18 min left");
    }

    #[test]
    fn page_names_stay_inside() {
        assert!(game("../keys").is_err() && game("").is_err() && game(".hidden").is_err());
        assert!(dump_path("../../.ssh/id_ed25519").is_err() && dump_path("").is_err());
    }

    #[test]
    fn library_round_trip() {
        let root = std::env::temp_dir().join(format!("portii-test-{}", std::process::id()));
        let dir = root.join("games/0100abcd12340000");
        std::fs::create_dir_all(&dir).unwrap();
        write_game(&Game { dir: dir.clone(), name: "Zed".into(), uncap: true, built: false }).unwrap();
        std::fs::write(dir.join("game"), b"").unwrap();
        std::fs::write(dir.join("image.bin"), b"").unwrap();
        let gs = games(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(gs, vec![Game { dir, name: "Zed".into(), uncap: true, built: true }]);
    }
}
