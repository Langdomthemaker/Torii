//! Play on your Switch: the PC runs the game at full speed and streams it to the Switch.
//! PC side: Sunshine (Flathub). Switch side: the Moonlight-Switch homebrew app. Portii writes one
//! Sunshine entry per game, so each shows up by name in Moonlight's list on the Switch.
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const FLATPAK: &str = "dev.lizardbyte.app.Sunshine";
const MARK: &str = "portii --play ";
/// ufw rule marker; /etc/ufw/user.rules isn't readable without root on Debian
const PORTS_MARK: &str = "/var/lib/torii/sunshine-ports";
/// Sunshine's ports, opened to home networks only (private address ranges), never the internet.
const OPEN_PORTS: &str = "for n in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16; do \
ufw allow from $n to any port 47984:48010 proto tcp comment 'Portii streaming' && \
ufw allow from $n to any port 47998:48010 proto udp comment 'Portii streaming' || exit 1; done; \
mkdir -p /var/lib/torii && touch /var/lib/torii/sunshine-ports";

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Kind { Flatpak, Native }

pub fn sunshine() -> Option<Kind> {
    if Command::new("flatpak").args(["info", FLATPAK]).output().is_ok_and(|o| o.status.success()) { return Some(Kind::Flatpak) }
    if torii_web::sh(&["sh", "-c", "command -v sunshine"]).0 { return Some(Kind::Native) }
    None
}

fn apps_file(k: Kind) -> PathBuf {
    match k {
        Kind::Flatpak => torii_web::home().join(".var/app").join(FLATPAK).join("config/sunshine/apps.json"),
        Kind::Native => torii_web::config_dir().join("sunshine/apps.json"),
    }
}

fn running() -> bool {
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 47990)), Duration::from_millis(300)).is_ok()
}

/// This PC's home-network addresses: what to type into Moonlight if it doesn't find the PC itself.
fn addresses() -> Vec<String> {
    let (_, out) = torii_web::sh(&["ip", "-4", "-o", "addr", "show", "scope", "global"]);
    out.lines().filter_map(|l| l.split_whitespace().skip_while(|w| *w != "inet").nth(1))
        .map(|a| a.split('/').next().unwrap_or(a).to_string()).collect()
}

/// apps.json with Portii's entries replaced by `games` (id, name); everything the user added is kept.
pub fn merged(old: Option<Value>, games: &[(String, String)], k: Kind) -> Value {
    let mut doc = old.filter(|v| v["apps"].is_array())
        .unwrap_or_else(|| json!({ "env": {}, "apps": [{ "name": "Desktop", "image-path": "desktop.png" }] }));
    let host = if k == Kind::Flatpak { "flatpak-spawn --host " } else { "" };
    let apps = doc["apps"].as_array_mut().unwrap();
    apps.retain(|a| !a["cmd"].as_str().is_some_and(|c| c.contains(MARK)));
    for (id, name) in games {
        // --handheld: the Switch screen is 720p, so the game draws its handheld look (more FPS, sharper on that screen)
        apps.push(json!({ "name": name, "cmd": format!("{host}portii --play {id} --handheld"),
            "auto-detach": "false", "wait-all": "true", "exit-timeout": "5" }));
    }
    doc
}

pub fn sync(games: &[(String, String)]) -> Result<usize, String> {
    let k = sunshine().ok_or("Get Sunshine first")?;
    let f = apps_file(k);
    let old = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok());
    let doc = merged(old, games, k);
    std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = f.with_extension("json.portii");
    std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &f).map_err(|e| e.to_string())?;
    Ok(games.len())
}

pub fn state() -> Value {
    let k = sunshine();
    json!({ "installed": k.is_some(), "running": running(), "addresses": addresses(),
        "ports": std::path::Path::new(PORTS_MARK).exists(), "ufw": std::path::Path::new("/usr/sbin/ufw").exists() })
}

pub fn dispatch(ch: &str, games: impl Fn() -> Vec<(String, String)>) -> Result<Value, String> {
    Ok(match ch {
        "streamState" => state(),
        // same command Storii runs for a Flathub app
        "streamInstall" => { torii_web::run(&["flatpak", "install", "-y", "--noninteractive", "flathub", FLATPAK])?; state() }
        "streamPorts" => { torii_web::run(&["pkexec", "sh", "-c", OPEN_PORTS])?; state() }
        "streamStart" => {
            let n = sync(&games())?;
            if !running() {
                match sunshine() {
                    Some(Kind::Flatpak) => torii_web::spawn(&["flatpak", "run", FLATPAK]),
                    _ => torii_web::spawn(&["sh", "-c", "systemctl --user start sunshine 2>/dev/null || exec sunshine"]),
                }
            }
            json!({ "games": n })
        }
        "streamSync" => json!({ "games": sync(&games())? }),
        // Sunshine's own page: type the PIN Moonlight shows on the Switch (first time only)
        "streamPair" => { torii_web::spawn(&["xdg-open", "https://localhost:47990/pin"]); Value::Null }
        _ => return Err(format!("unknown call {ch}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_user_entries_and_replaces_ours() {
        let old = json!({ "env": { "X": "1" }, "apps": [
            { "name": "Steam Big Picture", "cmd": "steam -gamepadui" },
            { "name": "Old Game", "cmd": "portii --play old --handheld" } ] });
        let g = vec![("0100abcd12340000".to_string(), "Zed".to_string())];
        let d = merged(Some(old), &g, Kind::Flatpak);
        let names: Vec<&str> = d["apps"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Steam Big Picture", "Zed"]);
        assert_eq!(d["env"]["X"], "1");
        assert_eq!(d["apps"][1]["cmd"], "flatpak-spawn --host portii --play 0100abcd12340000 --handheld");
        assert_eq!(merged(None, &g, Kind::Native)["apps"][1]["cmd"], "portii --play 0100abcd12340000 --handheld");
        assert_eq!(merged(Some(json!("junk")), &[], Kind::Native)["apps"].as_array().unwrap().len(), 1);
    }
}
