//! Lessons: a guided tour of the terminal, one small step at a time, in a practice folder that can't hurt anything.
//! What you type is never handed to a shell. It's split into words here; only the programs in ALLOWED run, every path
//! has to stay inside the practice folder, and each program runs inside bubblewrap (Flatpak's sandbox), which can see
//! the practice folder and nothing else of yours. `cd`, `>`, `>>` and `|` are done here, the way a shell would.
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use torii_web::{json, Value};

const ALLOWED: [&str; 17] = ["ls", "pwd", "cat", "head", "tail", "mkdir", "touch", "cp", "mv", "rm", "rmdir", "echo", "grep", "find", "wc", "sort", "uniq"];

pub enum Check {
    Ran(&'static str),          // these words were typed (program first) and it worked
    Exists(&'static str),       // a file, or a folder when it ends in /
    Gone(&'static str),
    Cwd(&'static str),          // "" = the practice folder itself
    Has(&'static str, &'static str), // file contains text
}
use Check::*;

pub struct Step { pub say: &'static str, pub try_: &'static str, pub check: Check }
pub struct Lesson { pub id: &'static str, pub title: &'static str, pub about: &'static str, pub seed: &'static [(&'static str, &'static str)], pub steps: &'static [Step] }

pub const LESSONS: [Lesson; 5] = [
    Lesson { id: "look", title: "Look around", about: "Where am I, what's here, and how to move between folders.",
        seed: &[("photos/beach.jpg", "(pretend this is a photo)\n"), ("photos/cat.jpg", "(a very good cat)\n"), ("notes.txt", "Buy milk\nCall mom\n"), ("games/saves/slot1.sav", "level=4\n")],
        steps: &[
            Step { say: "The terminal always works inside one folder. <code>pwd</code> prints which one (print working directory).", try_: "pwd", check: Ran("pwd") },
            Step { say: "<code>ls</code> lists what's in this folder. Names ending in <code>/</code> on the right are folders.", try_: "ls", check: Ran("ls") },
            Step { say: "Add an option to change what a command does. <code>-l</code> means the long list: sizes and dates too.", try_: "ls -l", check: Ran("ls -l") },
            Step { say: "<code>cd</code> moves you into a folder. Go into photos.", try_: "cd photos", check: Cwd("photos") },
            Step { say: "Look around in here with <code>ls</code>.", try_: "ls", check: Ran("ls") },
            Step { say: "<code>..</code> means the folder above this one. Go back up.", try_: "cd ..", check: Cwd("") },
            Step { say: "You can look inside a folder without going in: give <code>ls</code> its name. Paths can go deeper with <code>/</code>.", try_: "ls games/saves", check: Ran("ls games") },
        ] },
    Lesson { id: "files", title: "Make and move files", about: "Folders, empty files, copies, renames and deleting.",
        seed: &[("inbox/report.txt", "Quarterly report: everything is fine.\n"), ("inbox/old.txt", "an old draft\n")],
        steps: &[
            Step { say: "<code>mkdir</code> makes a folder (make directory).", try_: "mkdir work", check: Exists("work/") },
            Step { say: "<code>touch</code> makes an empty file. Put one in the new folder.", try_: "touch work/plan.txt", check: Exists("work/plan.txt") },
            Step { say: "<code>cp</code> copies: first what, then where to. A folder as the target keeps the name.", try_: "cp inbox/report.txt work/", check: Exists("work/report.txt") },
            Step { say: "<code>mv</code> moves, and renaming is just moving to a new name.", try_: "mv inbox/old.txt old-draft.txt", check: Exists("old-draft.txt") },
            Step { say: "<code>rm</code> deletes. There's no trash in the terminal: it's gone for good. Here that's fine.", try_: "rm old-draft.txt", check: Gone("old-draft.txt") },
            Step { say: "A folder with things in it needs <code>-r</code> (everything inside, too). Double-check names before you press Enter with this one.", try_: "rm -r inbox", check: Gone("inbox/") },
        ] },
    Lesson { id: "read", title: "Read files", about: "Show a file, just the start or end, and count lines.",
        seed: &[("story.txt", "Once upon a time\nthere was a computer\nthat ran Torii.\nIt was fast.\nIt was pretty.\nIt played every game.\nThe end.\n"),
                ("log.txt", "09:00 started\n09:01 wifi connected\n09:05 steam opened\n11:42 game saved\n11:43 game closed\n")],
        steps: &[
            Step { say: "<code>cat</code> prints a whole file.", try_: "cat story.txt", check: Ran("cat") },
            Step { say: "<code>head</code> shows the first lines. <code>-n 3</code> says how many.", try_: "head -n 3 story.txt", check: Ran("head") },
            Step { say: "<code>tail</code> shows the last lines: handy for logs, where the newest is at the bottom.", try_: "tail -n 2 log.txt", check: Ran("tail") },
            Step { say: "<code>wc -l</code> counts lines (word count, lines only).", try_: "wc -l story.txt", check: Ran("wc -l") },
        ] },
    Lesson { id: "find", title: "Find things", about: "Search inside files and find files by name.",
        seed: &[("recipes.txt", "Pasta with tomato\nPancakes\nFried rice\npasta salad\n"), ("games/elden/save.sav", "x\n"), ("games/hollow/save.sav", "x\n"), ("games/readme.txt", "my games\n"), ("todo.txt", "clean room\n")],
        steps: &[
            Step { say: "<code>grep</code> prints the lines that contain a word.", try_: "grep pasta recipes.txt", check: Ran("grep") },
            Step { say: "It only found one: grep cares about capitals. <code>-i</code> ignores them.", try_: "grep -i pasta recipes.txt", check: Ran("grep -i") },
            Step { say: "<code>*</code> stands for anything. This lists every .txt file here.", try_: "ls *.txt", check: Ran("ls *.txt") },
            Step { say: "<code>find</code> searches every folder below for names. <code>.</code> means start here.", try_: "find . -name \"*.sav\"", check: Ran("find") },
        ] },
    Lesson { id: "pipes", title: "Save output and chain commands", about: "Write output into files and pass it from one command to the next.",
        seed: &[("names.txt", "Zoe\nAli\nMia\nAli\nZoe\nSam\n")],
        steps: &[
            Step { say: "<code>echo</code> prints what you give it. <code>&gt;</code> sends that into a file instead of the screen (and replaces what was there).", try_: "echo hello > hi.txt", check: Has("hi.txt", "hello") },
            Step { say: "<code>&gt;&gt;</code> adds to the end instead of replacing.", try_: "echo again >> hi.txt", check: Has("hi.txt", "again") },
            Step { say: "Check it with <code>cat</code>.", try_: "cat hi.txt", check: Ran("cat") },
            Step { say: "<code>sort</code> puts lines in order.", try_: "sort names.txt", check: Ran("sort") },
            Step { say: "<code>|</code> (a pipe) hands one command's output to the next. <code>uniq</code> drops repeated lines next to each other.", try_: "sort names.txt | uniq", check: Ran("uniq") },
            Step { say: "Put it all together: sort, drop doubles, save. This is the terminal's superpower.", try_: "sort names.txt | uniq > clean.txt", check: Has("clean.txt", "Sam") },
        ] },
];

static CWD: Mutex<String> = Mutex::new(String::new());

fn root() -> PathBuf {
    super::state_dir().join("practice")
}

fn done_file() -> PathBuf {
    super::state_dir().join("termii-lessons")
}

fn done() -> Vec<String> {
    std::fs::read_to_string(done_file()).map(|t| t.lines().map(String::from).collect()).unwrap_or_default()
}

pub fn list() -> Value {
    let d = done();
    json!(LESSONS.iter().map(|l| json!({ "id": l.id, "title": l.title, "about": l.about, "steps": l.steps.len(), "done": d.iter().any(|x| x == l.id) })).collect::<Vec<_>>())
}

fn lesson(id: &str) -> Result<&'static Lesson, String> {
    LESSONS.iter().find(|l| l.id == id).ok_or_else(|| "No lesson by that name".into())
}

/// Empty the practice folder and lay out the lesson's files.
pub fn start(id: &str) -> Result<Value, String> {
    let l = lesson(id)?;
    let r = root();
    let _ = std::fs::remove_dir_all(&r);
    for (p, text) in l.seed {
        let f = r.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(f, text).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&r).map_err(|e| e.to_string())?;
    *CWD.lock().unwrap() = String::new();
    Ok(json!({ "id": l.id, "title": l.title, "steps": l.steps.iter().map(|s| json!({ "say": s.say, "try": s.try_ })).collect::<Vec<_>>(), "files": files(&r), "cwd": "" }))
}

/// Every file and folder in the practice folder, folders ending in /.
fn files(r: &Path) -> Vec<String> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        let mut es: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        es.sort_by_key(|e| e.file_name());
        for e in es {
            let rel = e.path().strip_prefix(base).unwrap_or(&e.path()).to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                out.push(format!("{rel}/"));
                walk(base, &e.path(), out);
            } else {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(r, r, &mut out);
    out
}

/// Split a line into words like a shell does for quotes ("a b", 'a b'); nothing else is special.
pub fn words(line: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur, mut q, mut any) = (Vec::new(), String::new(), None::<char>, false);
    for c in line.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => { q = Some(c); any = true; }
            (None, c) if c.is_whitespace() => if any || !cur.is_empty() { out.push(std::mem::take(&mut cur)); any = false; },
            (None, c) => cur.push(c),
        }
    }
    if q.is_some() {
        return Err("A quote isn't closed: add the matching \" or '".into());
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

/// cwd + p, with . and .. worked out; None if it would leave the practice folder.
pub fn inside(cwd: &str, p: &str) -> Option<String> {
    if p.starts_with('/') || p.starts_with('~') {
        return None;
    }
    let mut parts: Vec<String> = cwd.split('/').filter(|s| !s.is_empty()).map(String::from).collect();
    for c in Path::new(p).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => { parts.pop()?; }
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// * and ? against the names in one folder (no slashes), like a shell; no match keeps the word as it is.
fn glob(dir: &Path, pat: &str) -> Vec<String> {
    fn m(p: &[char], s: &[char]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some('*'), _) => m(&p[1..], s) || (!s.is_empty() && m(p, &s[1..])),
            (Some('?'), Some(_)) => m(&p[1..], &s[1..]),
            (Some(a), Some(b)) if a == b => m(&p[1..], &s[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pat.chars().collect();
    let mut hits: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.') && m(&p, &n.chars().collect::<Vec<_>>())).collect();
    hits.sort();
    if hits.is_empty() { vec![pat.to_string()] } else { hits }
}

/// Check one command's words; expand globs. Err says in plain words why it can't run here.
fn vet(argv: &[String], cwd: &str, r: &Path) -> Result<Vec<String>, String> {
    let prog = argv.first().ok_or("Type a command first")?;
    if !ALLOWED.contains(&prog.as_str()) {
        return Err(format!("{prog} isn't part of the practice area, which is a safe sandbox for learning. To run real commands like sudo, apt or cargo, open the Terminal (Super+Q). Here you can use: cd, {}", ALLOWED.join(", ")));
    }
    if prog == "find" && argv.iter().any(|a| a.starts_with("-exec") || a.starts_with("-ok") || a == "-fprint" || a == "-fls") {
        return Err("find's -exec runs other programs, so it's off in the practice area".into());
    }
    // long options can name programs or files (sort --compress-program sh runs a shell): short ones are enough here
    if let Some(f) = argv.iter().skip(1).find(|a| a.starts_with("--")) {
        return Err(format!("{f}: long options aren't allowed in the practice area; use the short ones, like -l"));
    }
    if let Some(f) = argv.iter().skip(1).find(|a| a.starts_with('-') && (a.contains('=') || a.contains('/'))) {
        return Err(format!("{f}: options with = or / aren't allowed in the practice area; give paths as plain words"));
    }
    let mut out = vec![prog.clone()];
    for (i, a) in argv.iter().enumerate().skip(1) {
        let pattern_arg = matches!(prog.as_str(), "grep" | "echo") && !a.starts_with('-') && argv[1..i].iter().all(|x| x.starts_with('-'));
        if a.starts_with('-') || pattern_arg || (prog == "find" && argv.get(i - 1).is_some_and(|p| p == "-name" || p == "-iname")) {
            out.push(a.clone());
            continue;
        }
        if prog == "head" || prog == "tail" {
            if a.parse::<u64>().is_ok() { out.push(a.clone()); continue; }
        }
        inside(cwd, a).ok_or_else(|| format!("{a} is outside the practice folder. Here everything stays inside it"))?;
        if (a.contains('*') || a.contains('?')) && !a.contains('/') {
            out.extend(glob(&r.join(cwd), a));
        } else {
            out.push(a.clone());
        }
    }
    Ok(out)
}

fn bwrap_ok() -> bool {
    Path::new("/usr/bin/bwrap").exists()
}

/// Run one vetted command in the practice folder, always inside bubblewrap: the word checks alone
/// can't foresee every program option, so nothing runs without the sandbox.
fn exec(argv: &[String], r: &Path, cwd: &str, input: Option<&[u8]>) -> (bool, Vec<u8>, Vec<u8>) {
    if cfg!(test) { return exec_in(argv, r, cwd, input, false) }   // tests check the lessons; build containers can't sandbox
    if !bwrap_ok() { return (false, Vec::new(), b"The practice area needs bubblewrap (sudo apt install bubblewrap)".to_vec()) }
    exec_in(argv, r, cwd, input, true)
}

fn exec_in(argv: &[String], r: &Path, cwd: &str, input: Option<&[u8]>, bw: bool) -> (bool, Vec<u8>, Vec<u8>) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = r.join(cwd);
    let mut cmd = if bw {
        let mut c = Command::new("bwrap");
        c.args(["--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
                "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--unshare-all", "--die-with-parent", "--new-session"])
            .arg("--bind").arg(r).arg("/practice").arg("--chdir").arg(format!("/practice/{cwd}"))
            .args(["--setenv", "HOME", "/practice"]);
        c.arg("--").args(["timeout", "5"]).args(argv);
        c
    } else {
        let mut c = Command::new("timeout");
        c.arg("5").args(argv).current_dir(&dir);
        c
    };
    cmd.env_clear().env("PATH", "/usr/bin:/bin").env("LANG", "C.UTF-8").env("HOME", if bw { Path::new("/practice") } else { r })
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let Ok(mut child) = cmd.spawn() else { return (false, Vec::new(), b"Couldn't start it".to_vec()) };
    if let (Some(i), Some(mut s)) = (input, child.stdin.take()) {
        let _ = s.write_all(i);
    }
    match child.wait_with_output() {
        Ok(o) => (o.status.success(), o.stdout, o.stderr),
        Err(e) => (false, Vec::new(), e.to_string().into_bytes()),
    }
}

/// One line typed in a lesson: run it, then see whether it did what the step asked.
pub fn run_line(id: &str, step: usize, line: &str) -> Result<Value, String> {
    let l = lesson(id)?;
    let r = root();
    if !r.is_dir() {
        return Err("Start the lesson first".into());
    }
    let mut cwd = CWD.lock().unwrap().clone();
    let raw = words(line)?;
    let (mut ok, mut out) = (true, String::new());
    let mut typed: Vec<Vec<String>> = Vec::new();
    if raw.first().is_some_and(|w| w == "cd") {
        let to = raw.get(1).map(String::as_str).unwrap_or("");
        match inside(&cwd, to) {
            Some(p) if r.join(&p).is_dir() => cwd = p,
            Some(_) => { ok = false; out = format!("cd: {to}: there's no folder by that name here"); }
            None => { ok = false; out = format!("cd: {to} is outside the practice folder"); }
        }
        typed.push(raw.clone());
    } else {
        // the last > or >> sends the output to a file
        let (cmdline, target) = match raw.iter().rposition(|w| w == ">" || w == ">>") {
            Some(i) => {
                let f = raw.get(i + 1).filter(|_| raw.len() == i + 2).ok_or("Put one file name after > (like: echo hi > hi.txt)")?;
                let p = inside(&cwd, f).ok_or("That file would be outside the practice folder")?;
                (raw[..i].to_vec(), Some((p, raw[i] == ">>")))
            }
            None => (raw.clone(), None),
        };
        let segments: Vec<Vec<String>> = cmdline.split(|w| w == "|").map(<[String]>::to_vec).collect();
        let mut vetted = Vec::new();
        for s in &segments {
            vetted.push(vet(s, &cwd, &r)?);
        }
        let mut input: Option<Vec<u8>> = None;
        let mut errs = Vec::new();
        for argv in &vetted {
            let (good, so, se) = exec(argv, &r, &cwd, input.as_deref());
            ok &= good;
            errs.extend(se);
            input = Some(so);
        }
        let so = input.unwrap_or_default();
        match target {
            Some((p, append)) => {
                use std::io::Write;
                let f = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(r.join(&p));
                if let Err(e) = f.and_then(|mut f| f.write_all(&so)) { ok = false; out = e.to_string(); }
            }
            None => out = String::from_utf8_lossy(&so).into_owned(),
        }
        out += &String::from_utf8_lossy(&errs).replace("/practice/", "");
        typed = segments;
    }
    *CWD.lock().unwrap() = cwd.clone();
    let st = l.steps.get(step).ok_or("That lesson has no such step")?;
    let passed = ok && check(&st.check, &typed, &cwd, &r);
    let finished = passed && step + 1 == l.steps.len();
    if finished && !done().iter().any(|x| x == id) {
        let mut d = done();
        d.push(id.into());
        let _ = std::fs::create_dir_all(super::state_dir());
        let _ = std::fs::write(done_file(), d.join("\n") + "\n");
    }
    out.truncate((0..=out.len().min(4000)).rev().find(|i| out.is_char_boundary(*i)).unwrap_or(0));
    Ok(json!({ "out": out.trim_end(), "ok": ok, "passed": passed, "finished": finished, "cwd": cwd, "files": files(&r) }))
}

fn check(c: &Check, typed: &[Vec<String>], cwd: &str, r: &Path) -> bool {
    match c {
        Ran(words) => {
            let want: Vec<&str> = words.split(' ').collect();
            typed.iter().any(|argv| argv.first().is_some_and(|p| p == want[0])
                && want[1..].iter().all(|w| argv[1..].iter().any(|a| a == w || a.starts_with(&format!("{w}/")))))
        }
        Exists(p) => if let Some(d) = p.strip_suffix('/') { r.join(d).is_dir() } else { r.join(p).is_file() },
        Gone(p) => !r.join(p.trim_end_matches('/')).exists(),
        Cwd(p) => cwd == *p,
        Has(f, text) => std::fs::read_to_string(r.join(f)).is_ok_and(|t| t.contains(text)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_paths() {
        assert_eq!(words("find . -name \"*.sav\"").unwrap(), vec!["find", ".", "-name", "*.sav"]);
        assert_eq!(words("echo 'a  b' \"\"").unwrap(), vec!["echo", "a  b", ""]);
        assert!(words("echo \"oops").is_err());
        assert_eq!(inside("photos", "..").as_deref(), Some(""));
        assert_eq!(inside("", "a/./b/../c").as_deref(), Some("a/c"));
        assert!(inside("", "..").is_none() && inside("a", "../../etc").is_none() && inside("", "/etc").is_none() && inside("", "~/x").is_none());
    }

    #[test]
    fn only_safe_commands_get_through() {
        let r = std::env::temp_dir();
        assert!(vet(&words("bash -c id").unwrap(), "", &r).is_err());
        assert!(vet(&words("cat ../../etc/passwd").unwrap(), "", &r).is_err());
        assert!(vet(&words("cat /etc/passwd").unwrap(), "", &r).is_err());
        assert!(vet(&words("find . -exec sh {} ;").unwrap(), "", &r).is_err());
        assert!(vet(&words("cp a --target-directory=/home").unwrap(), "", &r).is_err());
        assert!(vet(&words("sort -o ../x names.txt").unwrap(), "", &r).is_err());
        assert!(vet(&words("sort -S 1k --compress-program sh big.txt").unwrap(), "", &r).is_err(), "sort can run a program");
        assert!(vet(&words("grep -i pasta recipes.txt").unwrap(), "", &r).is_ok());
        assert!(vet(&words("echo ../../anything").unwrap(), "", &r).is_ok(), "echo's words are text, not paths");
        assert!(vet(&words("head -n 3 story.txt").unwrap(), "", &r).is_ok());
    }

    #[test]
    fn every_lesson_step_can_pass_with_its_own_hint() {
        if !Path::new("/usr/bin/ls").exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("termii-lessons-{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        for l in &LESSONS {
            start(l.id).unwrap();
            for (i, s) in l.steps.iter().enumerate() {
                let r = run_line(l.id, i, s.try_).unwrap();
                assert!(r["passed"].as_bool().unwrap(), "{} step {i} ({}): {}", l.id, s.try_, r["out"]);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
