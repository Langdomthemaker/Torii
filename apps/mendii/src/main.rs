//! Mendii: Torii's fix-it app. Checks the usual suspects (internet, sound, disk, updates, services, Bluetooth),
//! says in plain words what's wrong, fixes it with one button, and always shows the commands it used,
//! so next time you know them.
use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;
use torii_kit::{background, dot, run, text};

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
    title: &'static str,
    how: &'static str, // the command(s) shown under "How Mendii checks"
    run: fn() -> Found,
}

const CHECKS: [Check; 6] = [
    Check { title: "Internet", how: "nmcli radio wifi\nnmcli -t -f CONNECTIVITY general", run: check_internet },
    Check { title: "Sound", how: "wpctl get-volume @DEFAULT_AUDIO_SINK@", run: check_sound },
    Check { title: "Disk space", how: "df -B1 --output=size,avail /", run: check_disk },
    Check { title: "Updates", how: "dpkg --audit", run: check_updates },
    Check { title: "Background services", how: "systemctl --failed --plain --no-legend", run: check_services },
    Check { title: "Bluetooth", how: "bluetoothctl show", run: check_bluetooth },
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

// ---------- UI ----------
struct Row {
    check: &'static Check,
    row: adw::ExpanderRow,
    dot: gtk::Box,
    button: gtk::Button,
    ran: gtk::Label,
    said: gtk::Label,
    fix: RefCell<Option<Fix>>,
}

fn check_row(check: &'static Check) -> Rc<Row> {
    let row = adw::ExpanderRow::builder().title(check.title).subtitle("Checking").build();
    let d = dot("");
    row.add_prefix(&d);
    let button = gtk::Button::builder().css_classes(["secondary"]).valign(gtk::Align::Center).visible(false).build();
    row.add_suffix(&button);
    let detail = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(12).margin_bottom(12).margin_start(16).margin_end(16).build();
    detail.append(&text("How Mendii checks", "fine"));
    detail.append(&text(check.how, "code"));
    let said = text("", "code");
    said.set_visible(false);
    said.set_selectable(true);
    detail.append(&said);
    let ran = text("", "code");
    ran.set_visible(false);
    detail.append(&ran);
    row.add_row(&detail);
    let r = Rc::new(Row { check, row, dot: d, button, ran, said, fix: RefCell::new(None) });
    let r2 = r.clone();
    r.button.connect_clicked(move |b| {
        let Some(fix) = r2.fix.borrow().clone() else { return };
        b.set_sensitive(false);
        r2.row.set_subtitle("Fixing");
        r2.ran.set_label(&format!("What the fix ran\n{}", shown(&fix)));
        r2.ran.set_visible(true);
        let r3 = r2.clone();
        background(move || apply(&fix), move |res| match res {
            Ok(()) => recheck(&r3),
            Err(e) => {
                r3.row.set_subtitle(&glib::markup_escape_text(&format!("The fix didn't work: {e}")));
                r3.button.set_sensitive(true);
            }
        });
    });
    r
}

fn recheck(r: &Rc<Row>) {
    r.row.set_subtitle("Checking");
    r.dot.set_css_classes(&["dot"]);
    r.button.set_visible(false);
    let r = r.clone();
    background(r.check.run, move |f| show(&r, f));
}

fn show(r: &Row, f: Found) {
    r.row.set_subtitle(&glib::markup_escape_text(&f.summary));
    r.dot.set_css_classes(&["dot"]);
    if !f.state.is_empty() {
        r.dot.add_css_class(f.state);
    }
    r.said.set_label(&format!("What it said\n{}", f.said.trim()));
    r.said.set_visible(!f.said.trim().is_empty());
    r.button.set_visible(f.fix.is_some());
    r.button.set_sensitive(true);
    if let Some(fix) = &f.fix {
        r.button.set_label(fix.label);
    }
    *r.fix.borrow_mut() = f.fix;
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("org.torii.Mendii").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { return w.present() }
        torii_kit::style("");
        let sh = torii_kit::Shell::new(app, "Mendii", "fix or undo", "mendii", 1080, 780);
        let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
        let rows: Vec<Rc<Row>> = CHECKS.iter().map(check_row).collect();
        for r in &rows {
            list.append(&r.row);
        }
        let again = torii_kit::pill_button("Check again", Some("view-refresh-symbolic"), "glass");
        let health = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        health.append(&torii_kit::page_head("Check this computer", "Finds common problems, fixes them, and shows you the commands", Some(again.upcast_ref())).0);
        health.append(&list);
        let back = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        back.append(&torii_kit::page_head("Go back in time", "Something broke after an install or update? Torii keeps a copy of the system from before each one. Your files are never touched", None).0);
        back.append(&timemachine::section(&sh.win));
        let page = |b: &gtk::Box| torii_kit::scroll_page(&adw::Clamp::builder().maximum_size(980).tightening_threshold(980).child(b).build());
        sh.section("Mendii");
        sh.nav("health", "security-high-symbolic", "Health check", Some(page(&health).upcast_ref()));
        sh.nav("back", "document-open-recent-symbolic", "Go back in time", Some(page(&back).upcast_ref()));

        let check_all = {
            let rows = rows.clone();
            move || rows.iter().for_each(recheck)
        };
        check_all();
        again.connect_clicked(move |_| check_all());
        sh.select("health");
        sh.win.present();
    });
    app.run()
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
    fn fixes_show_exactly_what_runs() {
        let f = found("warn", "x", "Do", &[&["a", "b"], &["c"]]);
        assert_eq!(shown(f.fix.as_ref().unwrap()), "a b\nc");
    }
}
