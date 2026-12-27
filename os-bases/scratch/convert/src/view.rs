//! What a converted app sees: its own places, on Hearth's or on its own little system, with the person's files, screen and sound passed
//! through. bubblewrap makes the view; it has no more rights than who starts it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{e2s, installed, root, screen};

type R<T> = Result<T, String>;

/// Some commands start their window and end (`code`): what they started goes on until it ends too.
const UNTIL_ALL_END: &str = r#""$0" "$@"; c=$?; while set -- /proc/[0-9]*; [ $# -gt 2 ]; do sleep 1; done; exit $c"#;

/// Whose session it's started in.
pub struct Who {
    pub uid: u32,
    pub home: PathBuf,
    pub run: PathBuf,
    pub env: Vec<(String, String)>,
}

fn read_app(id: &str) -> R<Value> {
    if id.contains('/') {
        return Err("that's no app's name".into());
    }
    // One that's installed (its file says how it's started), or one that was just made.
    if let Ok(t) = std::fs::read(installed::run_dir().join(format!("{id}.json"))) {
        let m: Value = serde_json::from_slice(&t).map_err(e2s)?;
        let mut a = m["run"].clone();
        a["installed"] = json!(id);
        return Ok(a);
    }
    let p = root().join("apps").join(id).join("app.json");
    serde_json::from_slice(&std::fs::read(&p).map_err(|_| format!("there's no app {id}"))?).map_err(e2s)
}

/// Where an app's parts lie: in folders while it's being made, in opened packages once it's installed.
struct Places {
    /// Light: its files.
    files: PathBuf,
    /// With its own little system: what that's made of, the lowest first.
    layers: Vec<PathBuf>,
    /// Nix's: where /nix/store/... is found.
    stores: Vec<PathBuf>,
}

fn places(app: &Value) -> Places {
    let kind = app["kind"].as_str().unwrap_or("");
    if let Some(id) = app["installed"].as_str() {
        let me = installed::at(id);
        return Places { files: me.clone(), layers: vec![installed::at(&format!("system.{kind}")), installed::at(&format!("system.{kind}-common")), me.clone()], stores: vec![me, installed::at("nix.driver")] };
    }
    let (dir, base) = (root().join("apps").join(app["id"].as_str().unwrap_or("-")), root().join("base"));
    Places { files: dir.join("files"), layers: vec![base.join(kind), base.join(format!("{kind}-common")), dir.join("own/layer")], stores: vec![base.join("nix-store"), base.join("nix")] }
}

/// Everything that's mounted on this PC.
fn mounts() -> Vec<String> {
    std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default().lines().filter_map(|l| l.split(' ').nth(4)).map(String::from).collect()
}

/// A folder of Hearth's with the app's files over it. One with something else mounted in it can't be laid under anything (the kernel's rule):
/// it's put together from what's in it.
fn lay(at: &str, own: &Path, mounts: &[String], deep: u32, add: &mut dyn FnMut(&[&str])) {
    let o = own.to_string_lossy();
    if at != "/etc" && !mounts.iter().any(|m| m.starts_with(&format!("{at}/"))) || deep > 6 {
        add(&["--overlay-src", at, "--overlay-src", &o, "--ro-overlay", at]);
        return;
    }
    let names = |d: &Path| -> std::collections::BTreeSet<String> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect() };
    let (theirs, mine) = (names(Path::new(at)), names(own));
    add(&["--dir", at]);
    for n in theirs.union(&mine) {
        let (h, m, to) = (Path::new(at).join(n), own.join(n), format!("{at}/{n}"));
        if h.is_dir() && m.is_dir() && !h.is_symlink() {
            lay(&to, &m, mounts, deep + 1, add);
            continue;
        }
        // (a setting's file of the PC's own stays the PC's)
        let from = if theirs.contains(n) && (at == "/etc" || !mine.contains(n)) { h } else { m };
        match std::fs::read_link(&from) {
            Ok(l) => add(&["--symlink", &l.to_string_lossy(), &to]),
            Err(_) => add(&["--ro-bind-try", &from.to_string_lossy(), &to]),
        }
    }
}

/// bubblewrap's words for it, without the command.
fn args(app: &Value, w: &Who) -> R<Vec<String>> {
    let mut a: Vec<String> = ["--unshare-user", "--unshare-pid", "--unshare-ipc", "--die-with-parent"].map(String::from).to_vec();
    let mut add = |l: &[&str]| a.extend(l.iter().map(|s| s.to_string()));
    let id = app["id"].as_str().unwrap_or("");
    let at_ = places(app);
    let mut libs = Vec::new();
    let how = app["how"].as_str().unwrap_or("");
    if how == "own" {
        for l in &at_.layers {
            add(&["--overlay-src", &l.to_string_lossy()]);
        }
        add(&["--tmp-overlay", "/"]);
        // (Hearth's fonts and looks, beside its own)
        for d in ["/usr/share/fonts", "/usr/share/icons"] {
            if Path::new(d).exists() {
                add(&["--ro-bind", d, &d.replace("/usr/share", "/usr/local/share")]);
            }
        }
    } else {
        // Hearth's own top folders, and the app's files in their places over them.
        let files = if how == "nix" { PathBuf::from("/nowhere") } else { at_.files.clone() };
        let under = mounts();
        for e in std::fs::read_dir("/").map_err(e2s)?.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let at = format!("/{n}");
            if ["proc", "dev", "sys", "run", "tmp", "home", "data", "nix", "boot", "init", "mnt", "media", "opt", "lost+found", "Users", "Games", "ProgramData"].contains(&n.as_str()) || n.starts_with('.') {
                continue;
            }
            match std::fs::read_link(&at) {
                Ok(to) => add(&["--symlink", &to.to_string_lossy(), &at]),
                _ if !e.path().is_dir() => {}
                // (what's kept between starts is mounted in /var, and can't be laid under something else: it's the app's own, empty but for its files)
                _ if n == "var" => {
                    if files.join(&n).is_dir() {
                        add(&["--overlay-src", &files.join(&n).to_string_lossy(), "--tmp-overlay", &at]);
                    } else {
                        add(&["--tmpfs", &at]);
                    }
                }
                _ if n == "etc" || files.join(&n).is_dir() => lay(&at, &files.join(&n), &under, 0, &mut add),
                _ => add(&["--ro-bind", &at, &at]),
            }
        }
        for e in std::fs::read_dir(&files).into_iter().flatten().flatten() {
            let at = format!("/{}", e.file_name().to_string_lossy());
            if at == "/opt" || !Path::new(&at).exists() {
                add(&["--ro-bind", &e.path().to_string_lossy(), &at]);
            }
        }
        for d in ["usr/lib/hearth-added", "usr/lib/x86_64-linux-gnu", "usr/lib64"] {
            if files.join(d).is_dir() {
                libs.push(format!("/{d}"));
            }
        }
        for p in app["paths"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let real = at_.stores.iter().map(|r| r.join(p.trim_start_matches('/'))).find(|x| x.symlink_metadata().is_ok()).ok_or(format!("a part of it is gone: {p}"))?;
            match std::fs::read_link(&real) {
                Ok(to) => add(&["--symlink", &to.to_string_lossy(), p]),
                Err(_) => add(&["--ro-bind", &real.to_string_lossy(), p]),
            }
        }
    }
    add(&["--proc", "/proc", "--dev", "/dev", "--ro-bind", "/sys", "/sys", "--tmpfs", "/tmp", "--tmpfs", "/var/tmp", "--tmpfs", "/run", "--dir", "/run/user", "--tmpfs", "/home"]);
    for d in ["/dev/dri", "/dev/input", "/dev/snd", "/dev/shm", "/dev/nvidia0", "/dev/nvidiactl", "/dev/nvidia-modeset", "/dev/nvidia-uvm"] {
        if Path::new(d).exists() {
            add(&["--dev-bind", d, d]);
        }
    }
    if Path::new("/tmp/.X11-unix").exists() {
        add(&["--ro-bind", "/tmp/.X11-unix", "/tmp/.X11-unix"]);
    }
    // The system's message bus, as every app has it: battery, network, "don't sleep now". What may be asked there is asked of the person.
    if Path::new("/run/dbus/system_bus_socket").exists() {
        add(&["--ro-bind", "/run/dbus/system_bus_socket", "/run/dbus/system_bus_socket"]);
    }
    if how == "nix" && !Path::new("/etc/zoneinfo").exists() {
        add(&["--symlink", "/usr/share/zoneinfo", "/etc/zoneinfo"]);
    }
    // Where Nix's programs look for the driver, as on NixOS.
    if let Some(gl) = app["gl"][0].as_str() {
        add(&["--symlink", gl, "/run/opengl-driver"]);
    }
    for f in ["/etc/resolv.conf", "/etc/hosts", "/etc/machine-id"] {
        if let (true, Ok(real)) = (how == "own", std::fs::canonicalize(f)) {
            add(&["--ro-bind", &real.to_string_lossy(), f]);
        }
    }
    if how != "own" {
        if let Ok(real) = std::fs::canonicalize("/etc/resolv.conf") {
            if real.starts_with("/run") {
                add(&["--ro-bind", &real.to_string_lossy(), &real.to_string_lossy()]);
            }
        }
    }
    let (run, home) = (w.run.to_string_lossy(), w.home.to_string_lossy());
    add(&["--bind", &run, &run, "--bind", &home, &home, "--chdir", &home]);
    if how == "own" {
        // The person is somebody in it too, beside its own accounts.
        let mut t = String::new();
        for l in &at_.layers {
            if let Ok(x) = std::fs::read_to_string(l.join("etc/passwd")) {
                t = x;
            }
        }
        t += &format!("person:x:{0}:{0}::{home}:/bin/sh\n", w.uid);
        let p = w.run.join(format!("hearth-convert-{id}.passwd"));
        std::fs::write(&p, t).map_err(e2s)?;
        let _ = std::os::unix::fs::chown(&p, Some(w.uid), Some(w.uid));
        add(&["--ro-bind", &p.to_string_lossy(), "/etc/passwd"]);
    }
    let user = if how == "own" { "person".to_string() } else { w.home.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or("person".into()) };
    add(&[
        "--clearenv",
        "--setenv",
        "HOME",
        &home,
        "--setenv",
        "XDG_RUNTIME_DIR",
        &run,
        "--setenv",
        "LANG",
        "C.UTF-8",
        "--setenv",
        "XDG_CURRENT_DESKTOP",
        "Hearth",
        "--setenv",
        "USER",
        &user,
        "--setenv",
        "LOGNAME",
        &user,
    ]);
    let mut path = "/usr/local/bin:/usr/bin:/bin:/usr/games:/usr/sbin:/sbin".to_string();
    let mut share = "/usr/local/share:/usr/share".to_string();
    for o in app["out"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        path = format!("{o}/bin:{path}");
        share = format!("{o}/share:{share}");
    }
    add(&["--setenv", "PATH", &path, "--setenv", "XDG_DATA_DIRS", &share]);
    if !libs.is_empty() {
        add(&["--setenv", "LD_LIBRARY_PATH", &libs.join(":")]);
    }
    for (k, v) in &w.env {
        add(&["--setenv", k, v]);
    }
    Ok(a)
}

/// Where one of its files really is.
/// Where a file of a system in folders really is: links in it lead to places in it (`/usr/lib/x` is in the app's view, not on this PC).
/// `roots`: what that system is made of, the one on top first.
pub fn resolve(roots: &[&Path], p: &str) -> Option<PathBuf> {
    let parts = |p: &Path| -> Vec<std::ffi::OsString> {
        p.components()
            .filter_map(|c| match c {
                std::path::Component::Normal(n) => Some(n.to_owned()),
                std::path::Component::ParentDir => Some("..".into()),
                _ => None,
            })
            .rev()
            .collect()
    };
    let (mut todo, mut at, mut hops) = (parts(Path::new(p)), PathBuf::new(), 0);
    while let Some(n) = todo.pop() {
        if n == ".." {
            at.pop();
            continue;
        }
        let next = at.join(&n);
        let (real, m) = roots.iter().find_map(|r| r.join(&next).symlink_metadata().ok().map(|m| (r.join(&next), m)))?;
        if m.is_symlink() {
            hops += 1;
            if hops > 40 {
                return None;
            }
            let to = std::fs::read_link(real).ok()?;
            if to.is_absolute() {
                at = PathBuf::new();
            }
            todo.extend(parts(&to));
        } else {
            at = next;
        }
    }
    roots.iter().map(|r| r.join(&at)).find(|x| x.exists())
}

fn file(app: &Value, p: &str) -> Option<PathBuf> {
    let at = places(app);
    match app["how"].as_str()? {
        "own" => resolve(&at.layers.iter().rev().map(|l| l.as_path()).collect::<Vec<_>>(), p),
        "nix" => {
            let roots: Vec<&Path> = at.stores.iter().map(|s| s.as_path()).collect();
            app["out"].as_array()?.iter().filter_map(Value::as_str).find_map(|o| resolve(&roots, &format!("{o}/{}", p.trim_start_matches("usr/"))))
        }
        _ => resolve(&[&at.files, Path::new("/")], p),
    }
}

/// A desktop entry's or a service's command, as words, without what's filled in later (%U).
pub fn command(line: &str) -> Vec<String> {
    let (mut out, mut w, mut q, mut any) = (vec![], String::new(), None, false);
    let mut i = line.trim().trim_start_matches(['-', '@', '+', '!', ':']).chars();
    while let Some(c) = i.next() {
        match (q, c) {
            (Some(x), c) if x == c => q = None,
            (Some('"') | None, '\\') => w.extend(i.next()),
            (Some(_), c) => w.push(c),
            (None, '"' | '\'') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !w.is_empty() {
                    out.push(std::mem::take(&mut w));
                }
                any = false;
            }
            (None, c) => w.push(c),
        }
    }
    if any || !w.is_empty() {
        out.push(w);
    }
    // (what's filled in from a service's settings is empty until somebody writes some)
    out.retain(|w| !(w.len() == 2 && w.starts_with('%') || w.starts_with('$')));
    out
}

/// "Exec=" of a desktop entry's own part, "ExecStart=" of a service.
fn exec_of(text: &str, part: &str, key: &str) -> Option<Vec<String>> {
    let mut on = false;
    let text = text.replace("\\\n", " ");
    text.lines()
        .find_map(|l| {
            if l.starts_with('[') {
                on = l.trim() == part;
            }
            l.strip_prefix(key).filter(|_| on).map(command)
        })
        .filter(|c| !c.is_empty())
}

/// Its menu entries that people see, as they are: (the file's name, its text).
pub fn entries(app: &Value) -> Vec<(String, String)> {
    let l = app["main"]["desktops"].as_array().into_iter().flatten().filter_map(Value::as_str);
    l.filter_map(|d| Some((d.to_string(), std::fs::read_to_string(file(app, &format!("usr/share/applications/{d}"))?).ok()?))).collect()
}

pub fn start(id: &str, cmd: &[&str]) -> R<()> {
    let app = read_app(id)?;
    let cmd = cmd.strip_prefix(&["--"]).unwrap_or(cmd);
    let get = |k: &str| std::env::var(k).ok();
    let uid = unsafe { libc::getuid() };
    let run: PathBuf = get("XDG_RUNTIME_DIR").unwrap_or(format!("/run/user/{uid}")).into();
    let env = ["WAYLAND_DISPLAY", "DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "LANG", "XCURSOR_THEME", "XCURSOR_SIZE", "GTK_THEME", "XAUTHORITY"].iter().filter_map(|k| Some((k.to_string(), get(k)?))).collect();
    let mut a = args(&app, &Who { uid, home: get("HOME").unwrap_or("/".into()).into(), run, env })?;
    a.push("--".into());
    if cmd.is_empty() {
        a.extend(["/bin/sh", "-c", UNTIL_ALL_END].map(String::from));
        a.extend(main_command(&app)?.1)
    } else {
        a.extend(["/bin/sh", "-c", UNTIL_ALL_END].map(String::from));
        a.extend(cmd.iter().map(|s| s.to_string()))
    }
    use std::os::unix::process::CommandExt;
    Err(Command::new("bwrap").args(a).exec().to_string())
}

/// ("window", "service" or "command"; what's started)
fn main_command(app: &Value) -> R<(&'static str, Vec<String>)> {
    let m = &app["main"];
    // (the entry people see: others only say what opens a kind of address)
    for d in m["desktops"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let Some(t) = file(app, &format!("usr/share/applications/{d}")).and_then(|p| std::fs::read_to_string(p).ok()) else { continue };
        let own: String = t.split("\n[Desktop Action").next().unwrap_or("").into();
        if own.lines().any(|l| l == "NoDisplay=true" || l == "Hidden=true") {
            continue;
        }
        if let Some(c) = exec_of(&own, "[Desktop Entry]", "Exec=") {
            return Ok((if own.lines().any(|l| l == "Terminal=true") { "command" } else { "window" }, c));
        }
    }
    if let Some(s) = m["service"].as_str() {
        let t = ["usr/lib/systemd/system", "lib/systemd/system", "etc/systemd/system"].iter().find_map(|d| file(app, &format!("{d}/{s}"))).and_then(|p| std::fs::read_to_string(p).ok());
        if let Some(c) = t.and_then(|t| exec_of(&t, "[Service]", "ExecStart=")) {
            return Ok(("service", c));
        }
    }
    let c = m["command"].as_str().ok_or("it has nothing that can be started: it's a part of other packages")?;
    Ok((if m["window"] == true { "window" } else { "command" }, vec![c.to_string()]))
}

/// Tried where nobody sees it, without anybody's files: does its window come and stay, does its command answer, does its service stay up?
pub fn try_it(id: &str) -> R<Value> {
    let app = read_app(id)?;
    let (what, cmd) = main_command(&app)?;
    let who: u32 = std::env::var("HEARTH_CONVERT_AS").ok().and_then(|w| w.parse().ok()).unwrap_or(1000);
    let s = screen::Screen::open(Path::new("/run/hearth-convert-try"), who)?;
    let w = Who {
        uid: who,
        home: s.dir.join("home"),
        run: s.dir.clone(),
        env: vec![("WAYLAND_DISPLAY".into(), s.wayland.clone()), ("DISPLAY".into(), s.x11.clone()), ("DBUS_SESSION_BUS_ADDRESS".into(), format!("unix:path={}/bus", s.dir.display()))],
    };
    let mut words = args(&app, &w)?;
    words.push("--".into());
    let go = |more: &[&str], log: &Path| -> R<std::process::Child> {
        let f = std::fs::File::create(log).map_err(e2s)?;
        let mut c = Command::new("bwrap");
        c.args(&words);
        if what == "window" {
            c.args(["/bin/sh", "-c", UNTIL_ALL_END]);
        }
        c.args(&cmd).args(more).stdin(Stdio::null()).stdout(f.try_clone().map_err(e2s)?).stderr(f);
        screen::as_who(&mut c, who).spawn().map_err(|e| format!("bubblewrap: {e}"))
    };
    let log = s.dir.join("said");
    let said = || {
        let mut t = Vec::new();
        let _ = std::fs::File::open(&log).and_then(|f| f.take(200_000).read_to_end(&mut t));
        crate::tail(&String::from_utf8_lossy(&t))
    };
    let begun = Instant::now();
    let before = listening();
    if what == "command" {
        let mut last = String::new();
        for a in ["--version", "--help", "-V", "version"] {
            let mut c = go(&[a], &log)?;
            let t = Instant::now();
            let code = loop {
                if let Some(s) = c.try_wait().map_err(e2s)? {
                    break s.code();
                }
                if t.elapsed() > Duration::from_secs(20) {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            screen::end(&mut c);
            last = said();
            if code == Some(0) && !last.is_empty() {
                return Ok(json!({"ok": true, "what": what, "ran": cmd.join(" ") + " " + a, "said": last}));
            }
        }
        return Ok(json!({"ok": false, "what": what, "ran": cmd.join(" "), "said": last}));
    }
    let mut c = go(&[], &log)?;
    let most = Duration::from_secs(if what == "window" { 60 } else { 8 });
    let mut seen = vec![];
    let mut ended = None;
    while begun.elapsed() < most {
        std::thread::sleep(Duration::from_millis(300));
        if let Some(s) = c.try_wait().map_err(e2s)? {
            ended = Some(s.to_string());
            break;
        }
        if what == "window" {
            seen = s.windows();
            if !seen.is_empty() {
                break;
            }
        }
    }
    let after = begun.elapsed().as_secs();
    if !seen.is_empty() {
        // (one that opens and falls over isn't one that works)
        std::thread::sleep(Duration::from_secs(6));
        if let Some(s) = c.try_wait().map_err(e2s)? {
            ended = Some(s.to_string());
        }
        seen = s.windows();
        let to = root().join("pictures");
        std::fs::create_dir_all(&to).map_err(e2s)?;
        s.picture(&to.join(format!("{id}-{}.png", app["how"].as_str().unwrap_or(""))));
    }
    // Used a little: does it answer a key or a click?
    let mut used = Value::Null;
    if ended.is_none() && !seen.is_empty() {
        used = s.use_it();
        if let Some(s) = c.try_wait().map_err(e2s)? {
            ended = Some(s.to_string());
        }
        s.picture(&root().join("pictures").join(format!("{id}-{}-used.png", app["how"].as_str().unwrap_or(""))));
    }
    let listens: Vec<u16> = if what == "service" { listening().into_iter().filter(|p| !before.contains(p)).collect() } else { vec![] };
    // Some have no window: their page is opened in the browser.
    if what == "window" && ended.is_none() && seen.is_empty() {
        if let Some(p) = listening().into_iter().filter(|p| !before.contains(p)).find(|p| page(*p)) {
            used = json!({"ok": true, "how": format!("it has no window: its page answers at http://127.0.0.1:{p}")});
        }
    }
    let ok = ended.is_none() && (what == "service" || used["ok"] == true);
    screen::end(&mut c);
    Ok(json!({"ok": ok, "what": what, "ran": cmd.join(" "), "windows": seen, "used": used, "listens_on": listens, "after_seconds": after, "ended": ended, "said": said()}))
}

/// Does a web page answer there?
fn page(port: u16) -> bool {
    use std::io::Write;
    let go = || -> std::io::Result<bool> {
        let mut c = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(2))?;
        c.set_read_timeout(Some(Duration::from_secs(3)))?;
        c.write_all(b"GET / HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n")?;
        let mut b = [0u8; 5];
        c.read_exact(&mut b)?;
        Ok(&b == b"HTTP/")
    };
    go().unwrap_or(false)
}

/// The ports something waits on.
fn listening() -> Vec<u16> {
    ["tcp", "tcp6", "udp", "udp6"]
        .iter()
        .filter_map(|f| std::fs::read_to_string(format!("/proc/net/{f}")).ok())
        .flat_map(|t| {
            t.lines()
                .skip(1)
                .filter_map(|l| {
                    let w: Vec<&str> = l.split_whitespace().collect();
                    (["0A", "07"].contains(w.get(3)?)).then(|| u16::from_str_radix(w[1].rsplit(':').next()?, 16).ok()).flatten()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_to_a_place_in_the_apps_system() {
        use std::os::unix::fs::symlink;
        let d = std::env::temp_dir().join(format!("hearth-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in ["low/usr/lib/office/share", "top/usr/share/applications"] {
            std::fs::create_dir_all(d.join(p)).unwrap();
        }
        std::fs::write(d.join("low/usr/lib/office/share/w.desktop"), "x").unwrap();
        symlink("/usr/lib/office/share/w.desktop", d.join("top/usr/share/applications/w.desktop")).unwrap();
        symlink("../lib/office", d.join("top/usr/share/o")).unwrap();
        symlink("/loop", d.join("top/loop")).unwrap();
        let (top, low) = (d.join("top"), d.join("low"));
        let real = Some(d.join("low/usr/lib/office/share/w.desktop"));
        assert_eq!(resolve(&[&top, &low], "usr/share/applications/w.desktop"), real);
        assert_eq!(resolve(&[&top, &low], "/usr/share/o/share/w.desktop"), real);
        assert_eq!(resolve(&[&top, &low], "loop"), None);
        assert_eq!(resolve(&[&top, &low], "usr/share/../../../../etc/passwd"), None, "never out of it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_menu_entrys_command() {
        assert_eq!(command("/usr/share/code/code --new-window %F"), ["/usr/share/code/code", "--new-window"]);
        assert_eq!(command(r#""/opt/My App/app" 'a b' x\ y %U"#), ["/opt/My App/app", "a b", "x y"]);
        assert_eq!(command("/usr/sbin/dockerd -H fd:// $DOCKER_OPTS"), ["/usr/sbin/dockerd", "-H", "fd://"]);
        assert_eq!(command("-/usr/sbin/thing -f"), ["/usr/sbin/thing", "-f"]);
        assert_eq!(exec_of("[Desktop Entry]\nExec=a %u\n[Desktop Action n]\nExec=b\n", "[Desktop Entry]", "Exec="), Some(vec!["a".into()]));
    }
}
