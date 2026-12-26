//! Apps: the .desktop files, which app opens what (mimeapps.list), opening, and running scripts and programs.
use super::base::*;
use super::misc::{prefs, prefs_file};
use super::{appimage, archive};
use crate::obj;
use crate::py::{self, json::J, path::*, run};
use crate::settings_io as hs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

const APP_KINDS: &str = "/usr/share/hearth/app-kinds";
/// A .desktop file's [Desktop Entry] lines.
#[derive(Clone, Default)]
pub struct Fields(Vec<(String, String)>);
impl Fields {
    pub fn get(&self, k: &str) -> Option<&str> { self.0.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) }
    pub fn s(&self, k: &str) -> &str { self.get(k).unwrap_or("") }
    fn yes(&self, k: &str) -> bool { self.s(k).to_lowercase() == "true" }
    fn list(&self, k: &str) -> Vec<&str> { self.s(k).split(';').filter(|x| !x.is_empty()).collect() }
}
pub struct App { pub file: String, pub f: Fields }

pub fn data_dirs() -> Vec<String> {
    let mut d = vec![data_home()];
    d.extend(py::env("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()).split(':').filter(|x| !x.is_empty()).map(String::from));
    // One app of each kind per desktop (docs/APP-KINDS.md): its menu entries win over the packages'.
    if isdir(&join(APP_KINDS, "applications")) && !d.iter().any(|x| x == APP_KINDS) { d.insert(1, APP_KINDS.into()); }
    for f in [joins(&home(), &[".local", "share", "flatpak", "exports", "share"]), "/var/lib/flatpak/exports/share".into()] { if !d.contains(&f) { d.push(f); } }
    d
}
pub fn parse(p: &str) -> Option<Fields> {
    let b = std::fs::read(py::p(p)).ok()?;
    let (mut out, mut on) = (Fields::default(), false);
    for l in py::lossy(&b).lines() {
        let l = l.trim();
        if l.starts_with('[') { on = l == "[Desktop Entry]"; continue; }
        if !on || l.starts_with('#') { continue; }
        if let Some((k, v)) = l.split_once('=') { if out.get(k.trim()).is_none() { out.0.push((k.trim().into(), v.trim().into())); } }
    }
    Some(out)
}
/// {desktop id: app}; earlier data folders win, as the spec says.
pub fn entries() -> std::collections::BTreeMap<String, App> {
    let mut found = std::collections::BTreeMap::new();
    for d in data_dirs() {
        let apps = join(&d, "applications");
        walk(&apps, &mut |_| {}, &mut |root, _, files| {
            for n in files.iter().filter(|n| n.ends_with(".desktop")) {
                let file = join(root, n);
                let id = relpath(&file, &apps).replace('/', "-");
                if found.contains_key(&id) { continue; }
                if let Some(f) = parse(&file) { found.insert(id, App { file, f }); }
            }
            true
        });
    }
    found
}
fn there(prog: &str) -> bool { run::has(prog) || exists(prog) }
pub fn usable(f: &Fields) -> bool {
    f.get("Type").unwrap_or("Application") == "Application" && !f.s("Exec").is_empty() && !f.yes("Hidden") && (f.s("TryExec").is_empty() || there(f.s("TryExec")))
}
fn current() -> Vec<String> { py::env("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(String::from).collect() }
/// NoDisplay, OnlyShowIn and NotShowIn, for this desktop.
pub fn shown_here(f: &Fields) -> bool {
    let (here, only, not) = (current(), f.list("OnlyShowIn"), f.list("NotShowIn"));
    !f.yes("NoDisplay") && (only.is_empty() || here.is_empty() || here.iter().any(|d| only.contains(&d.as_str()))) && !here.iter().any(|d| not.contains(&d.as_str()))
}
pub fn name_of<'a>(id: &'a str, f: &'a Fields) -> &'a str { if f.s("Name").is_empty() { id.strip_suffix(".desktop").unwrap_or(id) } else { f.s("Name") } }

/// (default ids in order, added, removed) for a type, from every mimeapps.list.
fn mimeapps(mime: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut dirs = vec![config_dir()];
    dirs.extend(py::env("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".into()).split(':').filter(|d| !d.is_empty()).map(String::from));
    dirs.extend(data_dirs().iter().map(|d| join(d, "applications")));
    let desks: Vec<String> = current().iter().map(|d| format!("{}-mimeapps.list", d.to_lowercase())).chain(["mimeapps.list".into()]).collect();
    let (mut def, mut add, mut rem) = (Vec::new(), Vec::new(), Vec::new());
    for f in dirs.iter().flat_map(|d| desks.iter().map(move |n| join(d, n))) {
        let Ok(b) = std::fs::read(py::p(&f)) else { continue };
        let mut sec = String::new();
        for l in py::lossy(&b).lines() {
            let l = l.trim();
            if l.starts_with('[') { sec = l.into(); continue; }
            let Some((k, v)) = l.split_once('=') else { continue };
            if k.trim() != mime { continue; }
            let ids = v.trim().split(';').filter(|x| !x.is_empty()).map(String::from);
            match sec.as_str() { "[Default Applications]" => def.extend(ids), "[Added Associations]" => add.extend(ids), "[Removed Associations]" => rem.extend(ids), _ => {} }
        }
    }
    (def, add, rem)
}
/// Apps that say they open this kind of file, the default first. everything: any app that opens files.
pub fn apps(path: &str, everything: bool) -> Res {
    let mime = sniff_mime(&full(path));
    let ents = entries();
    let (def, added, removed) = mimeapps(&mime);
    let default = def.iter().find(|d| ents.get(*d).is_some_and(|a| usable(&a.f)));
    let major = format!("{}/*", mime.split('/').next().unwrap_or(""));
    let mut ids: Vec<&str> = default.iter().map(|d| d.as_str()).chain(added.iter().map(String::as_str)).collect();
    let mut rest: Vec<(&String, &App)> = ents.iter().collect();
    rest.sort_by_key(|(id, a)| (if a.f.s("Name").is_empty() { id.as_str() } else { a.f.s("Name") }).to_lowercase());
    for (id, a) in rest {
        let types = a.f.list("MimeType");
        let hit = types.contains(&mime.as_str()) || types.contains(&major.as_str()) || (mime.starts_with("text/") && types.contains(&"text/plain"));
        let any = everything && ["%f", "%F", "%u", "%U"].iter().any(|c| a.f.s("Exec").contains(c));
        if (hit || any) && shown_here(&a.f) { ids.push(id); }
    }
    let (mut out, mut seen) = (Vec::new(), Vec::new());
    for id in ids {
        let Some(a) = ents.get(id).filter(|a| usable(&a.f)) else { continue };
        if seen.contains(&id) || removed.iter().any(|r| r == id) { continue; }
        seen.push(id);
        out.push(obj! {"id" => id, "name" => name_of(id, &a.f), "icon" => a.f.s("Icon"), "default" => default.is_some_and(|d| d == id)});
    }
    Ok(obj! {"mime" => &mime, "apps" => J::Arr(out), "default" => default.cloned()})
}
pub fn default_app(mime: &str) -> Option<J> {
    let ents = entries();
    let mut id = mimeapps(mime).0.into_iter().find(|d| ents.get(d).is_some_and(|a| usable(&a.f)));
    if id.is_none() && run::has("gio") {
        // No choice of yours: what GLib would pick (by its own rules, such as the type's parent).
        let said = run::run(&["gio", "mime", mime], 3.0).map(|r| r.out).unwrap_or_default();
        id = said.lines().find(|l| l.starts_with("Default application for ")).and_then(|l| l.split_whitespace().last()).filter(|d| ents.contains_key(*d)).map(String::from);
    }
    let id = id?;
    let f = &ents[&id].f;
    Some(obj! {"id" => &id, "name" => name_of(&id, f), "icon" => f.s("Icon")})
}
/// The app that opens this kind of file from now on (your mimeapps.list; its other lines stay as they are).
pub fn set_default(path: &str, app: &str) -> Res {
    let mime = sniff_mime(&full(path));
    if !entries().contains_key(app) { return fail("That app isn't installed any more"); }
    let f = join(&config_dir(), "mimeapps.list");
    let put = |lines: &mut Vec<String>, sec: &str, front: bool| {
        let i = lines.iter().position(|l| l == sec).unwrap_or_else(|| {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) { lines.push(String::new()); }
            lines.push(sec.into());
            lines.len() - 1
        });
        let mut j = i + 1;
        while j < lines.len() && !lines[j].starts_with('[') {
            let now = lines[j].split_once('=').filter(|x| x.0.trim() == mime).map(|x| x.1.trim().to_string());
            if let Some(v) = now {
                let old = v.split(';').filter(|x| front && !x.is_empty() && *x != app);
                lines[j] = format!("{mime}={};", std::iter::once(app).chain(old).collect::<Vec<_>>().join(";"));
                return;
            }
            j += 1;
        }
        while j > i + 1 && lines[j - 1].trim().is_empty() { j -= 1; }
        lines.insert(j, format!("{mime}={app};"));
    };
    // A list that's there but can't be read is an error here, not an empty list (it used to be written over).
    let old = match std::fs::read(py::p(&f)) { Ok(b) => py::from_bytes(&b), Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(e) => return Err(e).says(&f) };
    let mut lines: Vec<String> = old.lines().map(String::from).collect();
    put(&mut lines, "[Default Applications]", false);
    put(&mut lines, "[Added Associations]", true);
    hs::atomic(&f, &py::to_bytes(&(lines.join("\n") + "\n")), None).says(&f)?;
    Ok(obj! {"ok" => true, "mime" => &mime, "app" => app})
}

/// The command for a .desktop Exec line opening `path`. Read once, left to right: a file's own name is never read as a code.
pub fn expand(line: &str, path: &str, f: &Fields, file: &str) -> Vec<String> {
    let words = py::shlex(line).unwrap_or_else(|| line.split_whitespace().map(String::from).collect());
    let (mut argv, mut used) = (Vec::new(), false);
    for w in words {
        match w.as_str() {
            "%f" | "%F" => { argv.push(path.to_string()); used = true; }
            "%u" | "%U" => { argv.push(py::file_uri(path)); used = true; }
            "%i" => if !f.s("Icon").is_empty() { argv.extend(["--icon".into(), f.s("Icon").into()]); },
            "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            w => {
                let (mut o, mut it) = (String::new(), w.chars());
                while let Some(c) = it.next() {
                    if c != '%' { o.push(c); continue; }
                    match it.next() {
                        None | Some('%') => o.push('%'),
                        Some('f' | 'F') => { used = true; o.push_str(path); }
                        Some('u' | 'U') => { used = true; o.push_str(&py::file_uri(path)); }
                        Some('c') => o.push_str(f.s("Name")),
                        Some('k') => o.push_str(file),
                        _ => {}
                    }
                }
                argv.push(o);
            }
        }
    }
    if !used { argv.push(path.into()); }
    argv
}
pub fn open(path: &str, app: Option<&str>) -> Res {
    let p = full(path);
    if !lexists(&p) { return gone(&p); }
    let cwd = if isdir(&p) { p.clone() } else { dirname(&p).to_string() };
    if let Some(id) = app.filter(|a| !a.is_empty()) {
        let ents = entries();
        let Some(a) = ents.get(id).filter(|a| !a.f.s("Exec").is_empty()) else { return fail("That app isn't installed any more") };
        spawn(&expand(a.f.s("Exec"), &p, &a.f, &a.file), Some(&cwd))?;
        return Ok(obj! {"ok" => true, "app" => id});
    }
    // A runnable AppImage runs (Files asks first about one that isn't); a .deb opens the Install Package window.
    if isfile(&p) && appimage::kind(&p) != 0 {
        if access(&p, libc::X_OK) { return appimage::run(&p, false); }
        return fail("Open it in Files to run it: Hearth asks once before running a new app");
    }
    if isfile(&p) && p.to_lowercase().ends_with(".deb") && run::has("hearth-install-package") {
        spawn(&["hearth-install-package", &p], Some(&cwd))?;
        return Ok(obj! {"ok" => true, "app" => "hearth-install-package.desktop"});
    }
    if run::has("gio") {
        // gio starts the app, which stays after it; one that keeps gio waiting has started all the same.
        let mut ch = run::detached(run::command(&["gio", "open", &p]))?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            match ch.try_wait()? {
                Some(s) if s.success() => return Ok(obj! {"ok" => true}),
                Some(_) => return open_unknown(&p),
                None if std::time::Instant::now() > end => return Ok(obj! {"ok" => true}),
                None => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    }
    if run::has("xdg-open") { spawn(&["xdg-open", &p], Some(&cwd))?; return Ok(obj! {"ok" => true}); }
    open_unknown(&p)
}

pub fn head(p: &str, n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    let k = std::fs::File::open(py::p(p)).and_then(|mut f| super::ops::read_full(&mut f, &mut b)).unwrap_or(0);
    b.truncate(k);
    b
}
/// No NUL in the first 8 KB, or a UTF-16 mark: text. An empty file counts as text.
pub fn looks_text(h: &[u8]) -> bool { h.starts_with(b"\xff\xfe") || h.starts_with(b"\xfe\xff") || !h.contains(&0) }
fn elf(h: &[u8]) -> bool { h.starts_with(b"\x7fELF") }

pub fn open_text(path: &str, readonly: bool) -> Res {
    let p = full(path);
    if !isfile(&p) { return gone(&p); }
    let cwd = dirname(&p).to_string();
    if run::has("hearth-text") {
        let mut v = vec!["hearth-text"];
        if readonly { v.push("--readonly"); }
        v.extend(["--", &p]);
        spawn(&v, Some(&cwd))?;
        return Ok(obj! {"ok" => true, "app" => "hearth-text.desktop"});
    }
    let Some(d) = default_app("text/plain") else { return fail("No text editor is installed") };
    let (id, ents) = (d.get("id").s(), entries());
    let Some(a) = ents.get(id) else { return fail("No text editor is installed") };
    spawn(&expand(a.f.s("Exec"), &p, &a.f, &a.file), Some(&cwd))?;
    Ok(obj! {"ok" => true, "app" => id})
}
fn open_unknown(p: &str) -> Res {
    if isfile(p) && looks_text(&head(p, 8192)) && (run::has("hearth-text") || default_app("text/plain").is_some()) { return open_text(p, false); }
    fail("No app is set up to open this kind of file. Try “Open with…”")
}
fn desktop_info(p: &str) -> Res {
    let Some(f) = parse(p) else { return fail(format!("Couldn't read {}", quoted(p))) };
    let kind = f.get("Type").unwrap_or("Application");
    let (e, u) = (f.s("Exec"), f.s("URL"));
    Ok(obj! {"name" => if f.s("Name").is_empty() { basename(p) } else { f.s("Name") }, "comment" => f.s("Comment"), "type" => kind, "exec" => e, "url" => u,
        "terminal" => f.yes("Terminal"), "icon" => f.s("Icon"), "path" => f.s("Path"), "runnable" => (kind == "Application" && !e.is_empty()) || (kind == "Link" && !u.is_empty())})
}

const SCRIPTS: &[(&str, &str)] = &[(".sh", "bash"), (".bash", "bash"), (".zsh", "zsh"), (".ksh", "ksh"), (".command", "bash"), (".py", "python3"), (".pyw", "python3"), (".pl", "perl"), (".rb", "ruby"), (".lua", "lua"), (".run", ""), (".bats", "bats")];
const CHOICES: [&str; 3] = ["terminal", "run", "text"];
fn interpreter(p: &str) -> Option<&'static str> { let e = ext_of(p); SCRIPTS.iter().find(|s| s.0 == e).map(|s| s.1) }
/// What was chosen for this file before, if it hasn't changed since.
fn remembered(p: &str) -> Option<String> {
    let m = stat(p).ok()?;
    let all = prefs();
    let c = all.get("openChoices").get(&realpath(p)).arr();
    (c.len() == 3 && CHOICES.contains(&c[0].s()) && c[1].i() == Some(m.mtime()) && c[2].i() == Some(m.size() as i64)).then(|| c[0].s().to_string())
}
pub fn open_choice(path: &str, choice: Option<&str>) -> Res {
    let p = realpath(&full(path));
    let choice = choice.filter(|c| !c.is_empty());
    if choice.is_some_and(|c| !CHOICES.contains(&c)) { return fail("That isn't a choice"); }
    let new = match choice { Some(c) => { let m = stat(&p).at(&p)?; Some(J::Arr(vec![c.into(), m.mtime().into(), m.size().into()])) } None => None };
    // Changed under the lock: a choice another window made at the same moment stays.
    hs::update(&prefs_file(), None, |d| {
        let mut c = if d.get("openChoices").is_obj() { d.get("openChoices").clone() } else { obj! {} };
        c.pop(&p);
        if let Some(n) = new { c.set(&p, n); }
        if let J::Obj(m) = &mut c { let k = m.len().saturating_sub(300); m.drain(..k); }
        d.set("openChoices", c);
    })?;
    Ok(obj! {"ok" => true, "choice" => choice})
}
/// What opening it should do: script | program | desktop | archive | text | binary | default.
pub fn open_plan(path: &str) -> Res {
    let p = full(path);
    if !lexists(&p) { return gone(&p); }
    let exec = access(&p, libc::X_OK);
    let mut o = obj! {"path" => &p, "name" => basename(&p), "kind" => "default", "executable" => exec, "text" => false, "editor" => run::has("hearth-text"), "canChmod" => false, "remembered" => J::Null};
    if isdir(&p) { return Ok(o); }
    let h = head(&p, 8192);
    let text = looks_text(&h);
    o.set("text", text);
    o.set("canChmod", allowed(&p) && access(&p, libc::W_OK) && !exec);
    let ext = ext_of(&p);
    if ext == ".desktop" {
        o.set("kind", "desktop");
        o.set("desktop", desktop_info(&p)?);
        o.set("trusted", under(&norm(&p), &realpath("/usr/share/applications")) || under(&norm(&p), &realpath(&join(&home(), ".local/share/applications"))));
        return Ok(o);
    }
    if (elf(&h) && h.get(8..10) == Some(b"AI")) || [".appimage", ".deb", ".rpm", ".exe", ".msi", ".flatpakref", ".flatpakrepo"].contains(&ext.as_str()) { return Ok(o); }
    let bang = h.starts_with(b"#!");
    let program = elf(&h);
    if program { o.set("kind", "program"); } else if interpreter(&p).is_some() || (bang && text) {
        o.set("kind", "script");
        let first = if bang { py::lossy(h[2..].split(|b| *b == b'\n').next().unwrap_or(b"")) } else { String::new() };
        let w: Vec<&str> = first.split_whitespace().collect();
        o.set("shebang", first.trim());
        o.set("interpreter", match w[..] { [] => interpreter(&p).unwrap_or(""), [c, .., l] if basename(c) == "env" => l, [c, ..] => basename(c) });
    }
    if o.get("kind").s() != "default" { o.set("remembered", remembered(&p)); return Ok(o); }
    let mime = sniff_mime(&p);
    let app = default_app(&mime);
    o.set("mime", &mime);
    // An archive whose app is Hearth Files itself (Hearth's default), or none: Files offers to unpack it.
    if archive::is_archive(&p) && archive::TYPES.contains(&mime.as_str()) && app.as_ref().is_none_or(|a| a.get("id").s() == "hearth-files.desktop") { o.set("kind", "archive"); return Ok(o); }
    if app.is_none() { o.set("kind", if text { "text" } else { "binary" }); }
    Ok(o)
}
/// Marks it as a program for you and everyone who can read it. `noexec`, `cant`: the words for a drive that can't.
pub fn mark(p: &str, noexec: &str, cant: &str) -> Res<()> {
    if statvfs(p).is_some_and(|v| v.f_flag & libc::ST_NOEXEC != 0) { return fail(noexec); }
    let m = stat(p).at(p)?.mode() & 0o7777;
    let new = m | 0o100 | if m & 0o040 != 0 { 0o010 } else { 0 } | if m & 0o004 != 0 { 0o001 } else { 0 };
    std::fs::set_permissions(py::p(p), std::fs::Permissions::from_mode(new)).or_else(|e| fail(format!("Couldn't make it runnable: {}", friendly(code(&e), Some(p)))))?;
    if stat(p).at(p)?.mode() & 0o100 == 0 { return fail(cant); }
    Ok(())
}
pub fn make_runnable(path: &str) -> Res {
    let p = writable(path, true)?;
    if !isfile(&p) { return fail("Only files can be made runnable"); }
    let cant = "This drive can't mark files as runnable. Copy it to your home folder first.";
    mark(&p, "Programs can't run from this drive. Copy it to your home folder first.", cant)?;
    if !access(&p, libc::X_OK) { return fail(cant); }
    Ok(obj! {"ok" => true, "mode" => stat(&p)?.mode() & 0o7777})
}
const HOLD: &str = "name=$1; shift; \"$@\"; s=$?; printf \"\\n\\033[1m%s finished (exit code %s).\\033[0m Press Enter to close this window.\\n\" \"$name\" \"$s\"; read -r _";
/// The command that runs `argv` in a terminal window (which waits for Enter at the end when hold).
fn in_terminal(argv: Vec<String>, cwd: &str, hold: Option<&str>) -> Res<Vec<String>> {
    let gnome = format!("--working-directory={cwd}");
    let terms: [&[&str]; 9] = [&["hearth-terminal", "--cwd", cwd, "-e"], &["foot", "-D", cwd], &["konsole", "--workdir", cwd, "-e"], &["gnome-terminal", &gnome, "--"], &["xfce4-terminal", "--working-directory", cwd, "-x"],
        &["alacritty", "--working-directory", cwd, "-e"], &["kitty", "-d", cwd], &["wezterm", "start", "--cwd", cwd, "--"], &["xterm", "-e"]];
    let Some(t) = terms.iter().find(|t| run::has(t[0])) else { return fail("No terminal app is installed") };
    let inner = hold.map(|title| ["sh", "-c", HOLD, "hearth-run", title].map(String::from).to_vec()).unwrap_or_default();
    Ok(t.iter().map(|s| s.to_string()).chain(inner).chain(argv).collect())
}
pub fn run_file(path: &str, terminal: bool) -> Res {
    let p = full(path);
    if !isfile(&p) { return gone(&p); }
    if !access(&p, libc::X_OK) { return fail(format!("confirm: {} isn't marked as runnable yet", quoted(&p))); }
    let cwd = dirname(&p);
    let h = head(&p, 256);
    // By itself when it's a program or starts with #!, else through what its ending names.
    let argv: Vec<String> = match interpreter(&p) {
        _ if elf(&h) || h.starts_with(b"#!") => vec![p.clone()],
        Some(i) if run::has(i) => vec![i.into(), p.clone()],
        Some("bash") if run::has("sh") => vec!["sh".into(), p.clone()],
        _ => vec![p.clone()],
    };
    let argv = if terminal { in_terminal(argv, cwd, Some(basename(&p)))? } else { argv };
    spawn(&argv, Some(cwd))?;
    Ok(obj! {"ok" => true, "terminal" => terminal})
}
pub fn launch(path: &str) -> Res {
    let p = full(path);
    let d = desktop_info(&p)?;
    let (name, url) = (d.get("name").s(), d.get("url").s());
    if d.get("type").s() == "Link" && !url.is_empty() {
        if run::has("xdg-open") { spawn(&["xdg-open", url], None)?; } else { spawn(&["gio", "open", url], None)?; }
        return Ok(obj! {"ok" => true});
    }
    if d.get("type").s() != "Application" || d.get("exec").s().is_empty() { return fail(format!("“{name}” doesn't start anything")); }
    let f = parse(&p).unwrap_or_default();
    let te = f.s("TryExec");
    if !te.is_empty() && !there(te) { return fail(format!("What “{name}” starts ({te}) isn't installed")); }
    let Some(words) = py::shlex(d.get("exec").s()) else { return fail(format!("“{name}” has a broken Exec line")) };
    let mut argv: Vec<String> = Vec::new();
    for w in words {
        match w.as_str() {
            "%i" => if d.get("icon").truthy() { argv.extend(["--icon".into(), d.get("icon").s().into()]); },
            "%c" => argv.push(name.into()),
            "%k" => argv.push(p.clone()),
            "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            w => {
                let (mut o, mut it) = (String::new(), w.chars());
                while let Some(c) = it.next() { if c != '%' { o.push(c); } else if matches!(it.next(), None | Some('%')) { o.push('%'); } }
                argv.push(o);
            }
        }
    }
    if argv.is_empty() { return fail(format!("“{name}” has an empty Exec line")); }
    let cwd = Some(d.get("path").s()).filter(|c| !c.is_empty() && isdir(c)).map(String::from).unwrap_or_else(home);
    let argv = if d.get("terminal").truthy() { in_terminal(argv, &cwd, None)? } else { argv };
    spawn(&argv, Some(&cwd))?;
    Ok(obj! {"ok" => true, "name" => name})
}
pub fn terminal(path: &str) -> Res {
    let mut p = full(path);
    if !isdir(&p) { p = dirname(&p).into(); }
    let own = py::env("TERMINAL").unwrap_or_default();
    let g = format!("--working-directory={p}");
    let terms: [&[&str]; 10] = [&[&own], &["hearth-terminal", "--cwd", &p], &["foot", "-D", &p], &["alacritty", "--working-directory", &p], &["kitty", "-d", &p], &["wezterm", "start", "--cwd", &p],
        &["konsole", "--workdir", &p], &["gnome-terminal", &g], &["xfce4-terminal", &g], &["xterm"]];
    let Some(t) = terms.iter().find(|t| run::has(t[0])) else { return fail("No terminal app is installed") };
    spawn(*t, Some(&p))?;
    Ok(obj! {"ok" => true, "app" => t[0]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_lines_read_a_files_name_once() {
        let f = Fields(vec![("Icon".into(), "ic".into()), ("Name".into(), "My App".into())]);
        let e = |l: &str, p: &str| expand(l, p, &f, "/x.desktop");
        assert_eq!(e("app --file=%f %i %c 100%%", "/a %u%%"), ["app", "--file=/a %u%%", "--icon", "ic", "My App", "100%"]);
        assert_eq!(e("app", "/a b"), ["app", "/a b"]);
        assert_eq!(e("app %U", "/a b"), ["app", "file:///a%20b"]);
        assert_eq!(e("app \"unclosed", "/a"), ["app", "\"unclosed", "/a"]);
    }
}
