//! Discover: Steam Workshop (Wallpaper Engine), MotionBGs, MoeWalls and Wallpaper Waifu. Ported from Prism's lib/sources/*.js:
//! same pages and patterns, curl does the HTTP (Torii already ships it).
use regex::Regex;
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

pub const UA: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
pub const WE_APPID: &str = "431960";

/// GET a page: (body, final URL after redirects). Err("HTTP 404") style messages like Prism's.
pub fn get_text(url: &str, referer: Option<&str>) -> Result<(String, String), String> {
    let mut c = Command::new("curl");
    c.args(["-sSL", "--max-time", "20", "--proto", "=https", "-A", UA, "-H", "Accept-Language: en-US,en;q=0.8", "-w", "\n%{http_code} %{url_effective}"]);
    if let Some(r) = referer {
        c.args(["-e", r]);
    }
    let out = c.arg(url).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, tail) = text.rsplit_once('\n').unwrap_or(("", &text));
    let (code, eff) = tail.split_once(' ').unwrap_or((tail, url));
    match code {
        "200" => Ok((body.to_string(), eff.to_string())),
        "000" => Err(format!("No connection ({})", String::from_utf8_lossy(&out.stderr).trim())),
        c => Err(format!("HTTP {c} for {url}")),
    }
}

pub fn decode_entities(s: &str) -> String {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(x[0-9a-fA-F]+|\d+);").unwrap());
    let s = NUM.replace_all(s, |c: &regex::Captures| {
        let n = &c[1];
        let v = if let Some(h) = n.strip_prefix('x') { u32::from_str_radix(h, 16).ok() } else { n.parse().ok() };
        v.and_then(char::from_u32).map(String::from).unwrap_or_default()
    });
    s.replace("&quot;", "\"").replace("&#039;", "'").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn strip_live(t: &str) -> String {
    let t = decode_entities(t);
    t.strip_suffix(" live wallpaper").or_else(|| t.strip_suffix(" Live Wallpaper")).unwrap_or(&t).to_string()
}

// ---------- MoeWalls ----------
const MW: &str = "https://moewalls.com";

pub fn moewalls_parse(html: &str) -> Vec<Value> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"<article[^>]*class="([^"]*)"[\s\S]{0,400}?<a title="([^"]*)" class="g1-frame" href="([^"]+)"[\s\S]{0,300}?src="([^"]+)""#).unwrap()
    });
    static PREV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/uploads/(\d{4})/\d{2}/(.+?)-thumb(?:-\d+x\d+)?\.\w+$").unwrap());
    static POST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"post-(\d+)").unwrap());
    static RES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"resolutions-(\d+x\d+)").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\btag-([a-z0-9-]+)").unwrap());
    let mut out: Vec<Value> = Vec::new();
    for m in RE.captures_iter(html) {
        let cls = &m[1];
        let id = POST.captures(cls).map(|c| c[1].to_string()).unwrap_or_else(|| m[3].to_string());
        let res = RES.captures(cls).map(|c| c[1].to_string()).unwrap_or_default();
        let tags: Vec<String> = TAG.captures_iter(cls).map(|c| c[1].to_string()).take(8).collect();
        let raw = &m[4];
        let preview = PREV.captures(raw).map(|c| format!("{MW}/wp-content/uploads/preview/{}/{}-preview.webm", &c[1], &c[2])).unwrap_or_default();
        let uid = format!("mw:{id}");
        if out.iter().any(|i| i["uid"] == uid) {
            continue;
        }
        out.push(json!({
            "uid": uid, "source": "moewalls", "remoteId": id, "title": strip_live(&m[2]), "type": "video",
            "thumb": raw.replace("-364x205.", "-728x410."), "previewVideo": preview, "page": &m[3],
            "quality": if res == "3840x2160" { "4K".to_string() } else { res.replace('x', "×") }, "tags": tags,
        }));
    }
    out
}

fn moewalls_list(query: &str, page: u32) -> Result<(Vec<Value>, bool), String> {
    let p = if page > 1 { format!("/page/{page}/") } else { "/".into() };
    let url = if query.is_empty() { format!("{MW}{p}") } else { format!("{MW}{p}?s={}", enc(query)) };
    match get_text(&url, None) {
        Ok((html, _)) => {
            let items = moewalls_parse(&html);
            let more = items.len() >= 10;
            Ok((items, more))
        }
        Err(e) if e.starts_with("HTTP 404") => Ok((vec![], false)),
        Err(e) => Err(e),
    }
}

// ---------- Wallpaper Waifu (same WordPress setup as MoeWalls: cards, preview webms, a download token) ----------
const WW: &str = "https://wallpaperwaifu.com";

pub fn waifu_parse(html: &str) -> Vec<Value> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"<article data-id="post-(\d+)" class="([^"]*)">[\s\S]{0,300}?<a href="([^"]+)" title="([^"]*)"[\s\S]{0,300}?\ssrc="([^"]+)""#).unwrap()
    });
    static PREV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/uploads/(\d{4})/\d{2}/(.+?)-thumb(?:-\d+x\d+)?\.\w+$").unwrap());
    static RES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"resolutions-(\d+x\d+)").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\btag-([a-z0-9-]+)").unwrap());
    let mut out: Vec<Value> = Vec::new();
    for m in RE.captures_iter(html) {
        let uid = format!("ww:{}", &m[1]);
        if out.iter().any(|i| i["uid"] == uid) {
            continue;
        }
        let res = RES.captures(&m[2]).map(|c| c[1].to_string()).unwrap_or_default();
        let raw = &m[5];
        out.push(json!({
            "uid": uid, "source": "waifu", "remoteId": &m[1], "title": strip_live(&m[4]), "type": "video",
            "thumb": raw, "page": &m[3], "tags": TAG.captures_iter(&m[2]).map(|c| c[1].to_string()).take(8).collect::<Vec<_>>(),
            "previewVideo": PREV.captures(raw).map(|c| format!("{WW}/wp-content/uploads/preview/{}/{}-preview.webm", &c[1], &c[2])).unwrap_or_default(),
            "quality": if res == "3840x2160" { "4K".to_string() } else { res.replace('x', "×") },
        }));
    }
    out
}

fn waifu_list(query: &str, page: u32) -> Result<(Vec<Value>, bool), String> {
    let p = if page > 1 { format!("/page/{page}/") } else { "/".into() };
    let url = if query.is_empty() { format!("{WW}{p}") } else { format!("{WW}{p}?s={}", enc(query)) };
    match get_text(&url, None) {
        Ok((html, _)) => {
            let items = waifu_parse(&html);
            let more = items.len() >= 10;
            Ok((items, more))
        }
        Err(e) if e.starts_with("HTTP 404") => Ok((vec![], false)),
        Err(e) => Err(e),
    }
}

// ---------- MotionBGs ----------
const MB: &str = "https://motionbgs.com";

pub fn motionbgs_parse(html: &str) -> Vec<Value> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<a title="([^"]*)" href=(/[^ >]+)>([\s\S]{0,900}?)</a>"#).unwrap());
    static IMG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"src=(/i/c/364x205/media/(\d+)/([^ >]+))").unwrap());
    static FRM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<span class=frm>\s*([^<]+)").unwrap());
    static SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(\d+x\d+\.)?jpg$").unwrap());
    let mut out: Vec<Value> = Vec::new();
    for m in RE.captures_iter(html) {
        let body = &m[3];
        let Some(img) = IMG.captures(body) else { continue };
        let id = img[2].to_string();
        let slug = SLUG.replace(&img[3], "").to_string();
        let uid = format!("mb:{id}");
        if out.iter().any(|i| i["uid"] == uid) {
            continue;
        }
        out.push(json!({
            "uid": uid, "source": "motionbgs", "remoteId": id, "title": strip_live(&m[1]), "type": "video",
            "thumb": format!("{MB}{}", img[1].replace("/364x205/", "/546x308/")),
            "previewVideo": format!("{MB}/media/{id}/{slug}.960x540.mp4"), "page": format!("{MB}{}", &m[2]),
            "quality": FRM.captures(body).map(|c| c[1].trim().to_string()).unwrap_or_default(), "tags": [],
        }));
    }
    out
}

fn motionbgs_list(query: &str, page: u32) -> Result<(Vec<Value>, bool), String> {
    let pg = |p: u32| if p > 1 { format!("{p}/") } else { String::new() };
    let url = if query.is_empty() {
        format!("{MB}/{}", pg(page))
    } else if page == 1 {
        format!("{MB}/search?q={}", enc(query))
    } else {
        format!("{MB}/tag:{}/{page}/", enc(&query.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")))
    };
    match get_text(&url, None) {
        Ok((html, eff)) => {
            let items = motionbgs_parse(&html);
            // a search that redirected to a tag page can paginate; plain search results cannot
            let more = (query.is_empty() || eff.contains("/tag:")) && items.len() >= 12;
            Ok((items, more))
        }
        Err(e) if e.starts_with("HTTP 404") => Ok((vec![], false)),
        Err(e) => Err(e),
    }
}

// ---------- Steam Workshop (Wallpaper Engine) ----------
pub fn type_from_tags(tags: &[String]) -> &'static str {
    let t: Vec<String> = tags.iter().map(|x| x.to_lowercase()).collect();
    for k in ["video", "scene", "web", "application"] {
        if t.iter().any(|x| x == k) {
            return k;
        }
    }
    "scene"
}

/// Details for workshop ids from Steam's public API (no key needed).
pub fn workshop_details(ids: &[String]) -> Result<Vec<Value>, String> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let mut c = Command::new("curl");
    c.args(["-sS", "--max-time", "20", "--proto", "=https", "-d", &format!("itemcount={}", ids.len())]);
    for (i, id) in ids.iter().enumerate() {
        c.args(["-d", &format!("publishedfileids[{i}]={id}")]);
    }
    let out = c.arg("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let j: Value = serde_json::from_slice(&out.stdout).map_err(|_| "Steam didn't answer".to_string())?;
    Ok(j["response"]["publishedfiledetails"].as_array().cloned().unwrap_or_default())
}

pub fn workshop_item(d: &Value) -> Value {
    let id = d["publishedfileid"].as_str().unwrap_or_default().to_string();
    let tags: Vec<String> = d["tags"].as_array().map(|a| a.iter().filter_map(|t| t["tag"].as_str().map(String::from)).collect()).unwrap_or_default();
    static RES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\s*x\s*\d+$").unwrap());
    let res = tags.iter().find(|t| RES.is_match(t)).cloned().unwrap_or_default();
    let shown: Vec<&String> = tags.iter().filter(|t| !RES.is_match(t) && !["wallpaper", "everyone", "video", "scene", "web", "application"].contains(&t.to_lowercase().as_str())).collect();
    json!({
        "uid": format!("ws:{id}"), "source": "workshop", "remoteId": id,
        "title": d["title"].as_str().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| format!("Workshop {id}")),
        "type": type_from_tags(&tags), "thumb": d["preview_url"].as_str().unwrap_or_default(), "previewVideo": "",
        "page": format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"),
        "quality": res.replace(' ', "").replace("3840x2160", "4K"), "tags": shown,
        "size": d["file_size"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0),
        "subs": d["lifetime_subscriptions"].as_u64().or(d["subscriptions"].as_u64()).unwrap_or(0),
    })
}

fn workshop_list(query: &str, page: u32, sort: &str, kind: &str) -> Result<(Vec<Value>, bool), String> {
    let mut q = format!("appid={WE_APPID}&section=readytouseitems&p={page}");
    q.push_str(match sort {
        "popular" => "&browsesort=trend&days=-1",
        "recent" => "&browsesort=mostrecent",
        "top" => "&browsesort=toprated",
        "subscribed" => "&browsesort=totaluniquesubscribers",
        _ => "&browsesort=trend&days=7",
    });
    if !query.is_empty() {
        q = q.replace("browsesort=trend", "browsesort=textsearch").replace("browsesort=mostrecent", "browsesort=textsearch");
        q.push_str(&format!("&searchtext={}", enc(query)));
    }
    if !kind.is_empty() {
        let mut k = kind.to_string();
        k[..1].make_ascii_uppercase();
        q.push_str(&format!("&requiredtags%5B%5D={}", enc(&k)));
    }
    let (html, _) = get_text(&format!("https://steamcommunity.com/workshop/browse/?{q}"), None)?;
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"filedetails/\?id=(\d+)").unwrap());
    let mut ids: Vec<String> = Vec::new();
    for c in ID.captures_iter(&html) {
        if !ids.contains(&c[1].to_string()) {
            ids.push(c[1].to_string());
        }
    }
    let more = ids.len() >= 20;
    let items = workshop_details(&ids)?
        .iter()
        .filter(|d| d["result"].as_i64() == Some(1))
        .map(workshop_item)
        .filter(|i| i["type"] != "application")
        .collect();
    Ok((items, more))
}

/// One page of a source: (items, has_more).
pub fn browse(source: &str, query: &str, page: u32, sort: &str, kind: &str) -> Result<(Vec<Value>, bool), String> {
    match source {
        "moewalls" => moewalls_list(query, page.max(1)),
        "motionbgs" => motionbgs_list(query, page.max(1)),
        "waifu" => waifu_list(query, page.max(1)),
        "workshop" => workshop_list(query, page.max(1), sort, kind),
        _ => Err("Unknown source".into()),
    }
}

/// Where to download a MoeWalls/MotionBGs item: (url, referer).
pub fn resolve_download(item: &Value, quality: &str) -> Result<(String, String), String> {
    let page = item["page"].as_str().unwrap_or_default().to_string();
    match item["source"].as_str() {
        Some("moewalls") => {
            let (html, _) = get_text(&page, None)?;
            static TOK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"id="moe-download"[^>]*data-url="([^"]+)""#).unwrap());
            let tok = TOK.captures(&html).map(|c| c[1].to_string()).ok_or("MoeWalls: download link not found (the site may have changed)")?;
            Ok((format!("https://go.moewalls.com/download.php?video={tok}"), page))
        }
        Some("waifu") => {
            let (html, _) = get_text(&page, None)?;
            static TOK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"id="wf-download"[^>]*data-url="([^"]+)""#).unwrap());
            let tok = TOK.captures(&html).map(|c| c[1].to_string()).ok_or("Wallpaper Waifu: download link not found (the site may have changed)")?;
            Ok((format!("https://go.wallpaperwaifu.com/download.php?video={tok}"), page))
        }
        Some("motionbgs") => {
            let id = item["remoteId"].as_str().unwrap_or_default();
            let order = if quality == "4k" { ["4k", "hd"] } else { ["hd", "4k"] };
            for q in order {
                let url = format!("{MB}/dl/{q}/{id}/");
                let ct = Command::new("curl").args(["-sSIL", "--max-time", "15", "--proto", "=https", "-A", UA, "-e", &page, "-o", "/dev/null", "-w", "%{content_type}", &url])
                    .output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                if ct.contains("video") {
                    return Ok((url, page));
                }
            }
            Err("MotionBGs: no downloadable file found".into())
        }
        _ => Err("This source can't be downloaded directly".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_moewalls_cards() {
        let html = r#"<article class="post-123 resolutions-3840x2160 tag-anime tag-girl"> x <a title="Cozy Room &amp; Rain Live Wallpaper" class="g1-frame" href="https://moewalls.com/anime/cozy/"> y <img src="https://moewalls.com/wp-content/uploads/2026/11/cozy-room-thumb-364x205.jpg"></a></article>"#;
        let v = moewalls_parse(html);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["uid"], "mw:123");
        assert_eq!(v[0]["title"], "Cozy Room & Rain");
        assert_eq!(v[0]["quality"], "4K");
        assert_eq!(v[0]["previewVideo"], "https://moewalls.com/wp-content/uploads/preview/2026/cozy-room-preview.webm");
        assert!(v[0]["thumb"].as_str().unwrap().ends_with("-728x410.jpg"));
    }

    #[test]
    fn parses_motionbgs_cards() {
        let html = r#"<a title="Neon City live wallpaper" href=/neon-city><img src=/i/c/364x205/media/4567/neon-city.jpg><span class=frm> 4K</span></a>"#;
        let v = motionbgs_parse(html);
        assert_eq!(v[0]["uid"], "mb:4567");
        assert_eq!(v[0]["title"], "Neon City");
        assert_eq!(v[0]["previewVideo"], "https://motionbgs.com/media/4567/neon-city.960x540.mp4");
        assert_eq!(v[0]["quality"], "4K");
    }

    #[test]
    fn workshop_types_and_items() {
        assert_eq!(type_from_tags(&["Video".into(), "Anime".into()]), "video");
        assert_eq!(type_from_tags(&[]), "scene");
        let it = workshop_item(&json!({"publishedfileid": "42", "title": "Rain", "tags": [{"tag": "Video"}, {"tag": "3840 x 2160"}, {"tag": "Everyone"}], "file_size": "1000"}));
        assert_eq!((it["type"].as_str(), it["quality"].as_str(), it["size"].as_u64()), (Some("video"), Some("4K"), Some(1000)));
        assert_eq!(it["tags"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn parses_waifu_cards() {
        let html = r#"<article data-id="post-9645" class="wall-grid-item post-9645 tag-car tag-night resolutions-3840x2160">
        	<a href="https://wallpaperwaifu.com/vehicles/neon-bmw-live-wallpaper-2914/" title="Neon BMW Live Wallpaper" target="_blank">
            <img class="img-responsive" data-src="x" src="https://wallpaperwaifu.com/wp-content/uploads/2026/12/neon-bmw-thumb-350x233.jpg" alt=""></a></article>"#;
        let v = waifu_parse(html);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0]["uid"].as_str(), v[0]["title"].as_str(), v[0]["quality"].as_str()), (Some("ww:9645"), Some("Neon BMW"), Some("4K")));
        assert_eq!(v[0]["previewVideo"], "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/neon-bmw-preview.webm");
        assert_eq!(v[0]["tags"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn entities() {
        assert_eq!(decode_entities("Tom&#039;s &amp; &#x41;"), "Tom's & A");
    }
}
