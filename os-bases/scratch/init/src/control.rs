//! Asking a service manager for things (hearth-ctl, which is `systemctl` here): a socket, one line of JSON each way.
//!   the PC's (hearth-init): /run/hearth/control      yours (hearth-session): $XDG_RUNTIME_DIR/hearth/control
//! Anyone may look at the PC's services; only root may change them (Hearth's helpers go through pkexec, as they do
//! with systemd). A person's own manager answers only to them (their runtime folder is theirs alone) and root.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::services::{Exec, Info, Kind, Manager, Restart, Service, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Off,
    Restart,
    Halt,
}

pub fn system_socket() -> PathBuf {
    "/run/hearth/control".into()
}

pub fn user_socket(runtime: &str) -> PathBuf {
    Path::new(runtime).join("hearth/control")
}

pub struct Server {
    listener: UnixListener,
    system: bool,
}

fn caller(s: &UnixStream) -> (u32, i32) {
    let mut c: libc::ucred = unsafe { std::mem::zeroed() };
    let mut n = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut libc::c_void, &mut n) };
    if r == 0 { (c.uid, c.pid) } else { (u32::MAX, 0) }
}

impl Server {
    pub fn new(path: &Path, system: bool) -> std::io::Result<Server> {
        use std::os::unix::fs::PermissionsExt;
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let _ = std::fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(if system { 0o666 } else { 0o600 }))?;
        Ok(Server { listener, system })
    }

    pub fn fd(&self) -> i32 {
        self.listener.as_raw_fd()
    }

    /// Answers whoever is asking. Returns what was asked of the PC itself (turn off, restart).
    pub fn answer(&self, m: &mut Manager) -> Option<Power> {
        let mut power = None;
        while let Ok((mut s, _)) = self.listener.accept() {
            let _ = s.set_nonblocking(false);
            // One that connects and says nothing can't hold the manager up.
            let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = s.set_write_timeout(Some(Duration::from_millis(500)));
            let (uid, pid) = caller(&s);
            let mut line = String::new();
            if BufReader::new((&s).take(1 << 20)).read_line(&mut line).is_err() {
                continue;
            }
            let ask: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            let mine = uid == 0 || (!self.system && uid == unsafe { libc::geteuid() }) || (self.system && theirs(uid, &ask, Path::new("/etc"), Path::new("/run/systemd/seats")));
            let mut ask = ask;
            if ask["do"] == "cores" {
                ask["by"] = json!(crate::cgroup::service_of(pid));
            }
            let (said, p) = act(m, &ask, mine);
            power = power.or(p);
            let _ = s.write_all(format!("{said}\n").as_bytes());
        }
        power
    }
}

/// The one thing of the PC's own that a person may start and stop without a password: Decky Loader for themselves
/// (hearth-decky@NAME), from the session that's in front at the PC. Steam's Game Mode has nowhere to ask for one. The same
/// rule as 49-hearth-decky.rules on the Debian edition; who's in front is logind's word (its files, only root writes them).
fn theirs(uid: u32, ask: &Value, etc: &Path, seats: &Path) -> bool {
    if uid < 1000 || !matches!(ask["do"].as_str(), Some("start" | "stop" | "restart")) {
        return false;
    }
    let Some(me) = crate::accounts::all(etc).into_iter().find(|p| p.uid == uid) else { return false };
    let own = format!("hearth-decky@{}", me.name);
    let units = ask["units"].as_array().map(Vec::as_slice).unwrap_or_default();
    if units.is_empty() || !units.iter().all(|u| u.as_str().is_some_and(|u| u == own || u.strip_suffix(".service") == Some(own.as_str()))) {
        return false;
    }
    let front = format!("ACTIVE_UID={uid}");
    std::fs::read_dir(seats).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).unwrap_or_default().lines().any(|l| l == front))
}

fn info(i: &Info) -> Value {
    let (active, sub) = i.state.systemd();
    json!({
        "id": i.name, "description": i.description, "load": i.load, "active": active, "sub": sub, "pid": i.pid, "enabled": i.enabled,
        "result": i.result, "code": i.code, "since": i.since, "path": i.path, "restarts": i.restarts, "user": i.user, "why": i.why,
        "type": match i.kind { Kind::Oneshot => "oneshot", Kind::Forking => "forking", Kind::Simple => "simple" },
        "moving": i.state.moving() && i.state != State::Again,
    })
}

/// Whether a verb only looks.
fn looks(verb: &str) -> bool {
    matches!(verb, "info" | "units" | "files" | "timers" | "env" | "cat" | "state")
}

fn act(m: &mut Manager, ask: &Value, allowed: bool) -> (Value, Option<Power>) {
    let verb = ask["do"].as_str().unwrap_or("");
    let units: Vec<String> = ask["units"].as_array().map(|a| a.iter().filter_map(|u| u.as_str().map(str::to_string)).collect()).unwrap_or_default();
    if !looks(verb) && !allowed {
        return (json!({"error": "Only an administrator can do that (Interactive authentication required)."}), None);
    }
    let mut errors = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    match verb {
        "info" => return (json!({"units": units.iter().map(|u| info(&m.info(u))).collect::<Vec<_>>()}), None),
        "units" => {
            let v: Vec<Value> = m.loaded().iter().map(|u| info(&m.info(u))).collect();
            return (json!({"units": v}), None);
        }
        "files" => {
            let v: Vec<Value> = m.files().iter().map(|f| json!([f, m.enabled(f)])).collect();
            return (json!({"files": v}), None);
        }
        "timers" => {
            let names: Vec<String> = m.loaded().into_iter().filter(|n| n.ends_with(".timer")).collect();
            let v: Vec<Value> = names.iter().filter_map(|n| m.timer(n).map(|t| json!({"unit": n, "activates": t.unit, "next": t.next, "last": t.last}))).collect();
            return (json!({"timers": v}), None);
        }
        "env" => return (json!({"env": m.env}), None),
        "state" => return (json!({"state": if m.busy() { "starting" } else if m.loaded().iter().any(|u| m.info(u).state == State::Failed) { "degraded" } else { "running" }}), None),
        "start" | "stop" | "restart" | "try-restart" | "reload" | "reload-or-restart" => {
            for u in &units {
                let r = match verb {
                    "start" => m.start_unit(u),
                    "stop" => m.stop_unit(u),
                    "restart" => m.restart_unit(u, false),
                    "try-restart" => m.restart_unit(u, true),
                    "reload" => m.reload_unit(u),
                    _ => m.reload_unit(u).or_else(|_| m.restart_unit(u, false)),
                };
                if let Err(e) = r {
                    errors.push(e);
                }
            }
        }
        "enable" | "disable" => {
            for u in &units {
                match m.enable(u, verb == "enable") {
                    Ok(l) => lines.extend(l),
                    Err(e) => errors.push(e),
                }
            }
        }
        "mask" | "unmask" => {
            for u in &units {
                if let Err(e) = m.mask(u, verb == "mask") {
                    errors.push(e);
                }
            }
        }
        "reset-failed" => {
            if units.is_empty() {
                m.reset_failed(None);
            }
            for u in &units {
                m.reset_failed(Some(u));
            }
        }
        "kill" => {
            let sig = ask["signal"].as_i64().unwrap_or(libc::SIGTERM as i64) as i32;
            for u in &units {
                match m.pid(&Manager::short(u)) {
                    Some(p) => {
                        unsafe { libc::kill(p as i32, sig) };
                    }
                    None => errors.push(format!("{u} isn't running")),
                }
            }
        }
        "reload-files" => m.reload_files(),
        "set-env" => {
            for (k, v) in ask["env"].as_object().into_iter().flatten() {
                match v.as_str() {
                    Some(v) => m.env.insert(k.clone(), v.to_string()),
                    None => m.env.remove(k),
                };
            }
        }
        "run" => {
            let argv: Vec<String> = ask["argv"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let name = Manager::short(ask["name"].as_str().unwrap_or("run-once"));
            let mut s = Service::new(&name);
            s.description = ask["description"].as_str().map(str::to_string).unwrap_or_else(|| argv.join(" "));
            s.run = vec![Exec { argv, ignore: false, full: false }];
            s.autostart = false;
            s.dir = ask["dir"].as_str().unwrap_or("").into();
            s.user = ask["user"].as_str().unwrap_or("").into();
            s.nice = ask["nice"].as_i64().unwrap_or(0) as i32;
            s.restart = match ask["restart"].as_str() {
                Some("always") => Restart::Always,
                Some("on-failure") => Restart::OnFailure,
                _ => Restart::Never,
            };
            if ask["oneshot"] == json!(true) {
                s.kind = Kind::Oneshot;
            }
            s.env = ask["env"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            let r = match ask["after_ms"].as_u64() {
                Some(ms) => m.run_later(s, Duration::from_millis(ms)),
                None => m.run_now(s),
            };
            if let Err(e) = r {
                errors.push(e);
            }
            lines.push(format!("Running as unit: {name}.service"));
        }
        "cores" => {
            if let Err(e) = m.keep_on_cores(ask["list"].as_str().unwrap_or(""), ask["by"].as_str().unwrap_or("")) {
                errors.push(e);
            }
        }
        "power" => {
            let p = match ask["how"].as_str() {
                Some("restart") => Power::Restart,
                Some("halt") => Power::Halt,
                _ => Power::Off,
            };
            return (json!({"lines": []}), Some(p));
        }
        _ => errors.push(format!("\"{verb}\" isn't something Hearth's service manager does")),
    }
    if errors.is_empty() { (json!({"lines": lines}), None) } else { (json!({"error": errors.join("\n"), "lines": lines}), None) }
}

/// Asks, and waits for the answer.
pub fn ask(path: &Path, what: &Value) -> Result<Value, String> {
    let begun = Instant::now();
    let mut s = loop {
        match UnixStream::connect(path) {
            Ok(s) => break s,
            // busy for a moment (its line of callers is full)
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && begun.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("Hearth's service manager doesn't answer ({}: {e})", path.display())),
        }
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    s.write_all(format!("{what}\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut t = String::new();
    BufReader::new(s).read_line(&mut t).map_err(|e| format!("Hearth's service manager didn't answer: {e}"))?;
    serde_json::from_str(&t).map_err(|e| format!("its answer can't be read: {e}"))
}

/// Something of ours ended: wakes `wait` up (a pipe the signal's handler writes to).
static WAKE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

extern "C" fn child_ended(_: libc::c_int) {
    let fd = WAKE.load(std::sync::atomic::Ordering::Relaxed);
    if fd >= 0 {
        unsafe { libc::write(fd, b"x".as_ptr() as *const libc::c_void, 1) };
    }
}

/// Waits until someone asks or a program ends, at most `most`, so the manager uses no processor while nothing happens.
pub struct Waiter {
    read: i32,
}

impl Waiter {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Waiter {
        let mut p = [-1i32; 2];
        unsafe {
            if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) == 0 {
                WAKE.store(p[1], std::sync::atomic::Ordering::Relaxed);
                let mut a: libc::sigaction = std::mem::zeroed();
                a.sa_sigaction = child_ended as *const () as usize;
                a.sa_flags = libc::SA_RESTART | libc::SA_NOCLDSTOP;
                libc::sigaction(libc::SIGCHLD, &a, std::ptr::null_mut());
            }
        }
        Waiter { read: p[0] }
    }
    pub fn wait(&self, server: Option<&Server>, most: Duration) {
        let mut fds = [libc::pollfd { fd: self.read, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: server.map_or(-1, |s| s.fd()), events: libc::POLLIN, revents: 0 }];
        unsafe { libc::poll(fds.as_mut_ptr(), 2, most.as_millis() as i32) };
        let mut buf = [0u8; 64];
        while unsafe { libc::read(self.read, buf.as_mut_ptr() as *mut libc::c_void, 64) } > 0 {}
    }
}

/// How long the manager can sleep: briefly while something is starting or stopping, else until something happens (a
/// timer's time is looked at every few seconds).
pub fn nap(m: &Manager) -> Duration {
    if m.busy() { Duration::from_millis(60) } else { m.soonest().map_or(Duration::from_secs(5), |d| d.clamp(Duration::from_millis(20), Duration::from_secs(5))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::Scope;

    #[test]
    fn a_person_may_start_their_own_decky_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("hearth-control-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("seats")).unwrap();
        std::fs::write(d.join("passwd"), "root:x:0:0::/root:/bin/sh\nchris:x:1000:1000::/home/chris:/bin/sh\nsam:x:1001:1001::/home/sam:/bin/sh\n").unwrap();
        std::fs::write(d.join("group"), "").unwrap();
        std::fs::write(d.join("seats/seat0"), "IS_VTCONSOLE=1\nACTIVE=2\nACTIVE_UID=1000\n").unwrap();
        let may = |uid: u32, verb: &str, units: Value| theirs(uid, &json!({"do": verb, "units": units}), &d, &d.join("seats"));
        assert!(may(1000, "start", json!(["hearth-decky@chris.service"])) && may(1000, "stop", json!(["hearth-decky@chris"])));
        assert!(!may(1000, "start", json!(["hearth-decky@sam.service"])), "somebody else's");
        assert!(!may(1001, "start", json!(["hearth-decky@sam.service"])), "not the one in front");
        assert!(!may(1000, "start", json!(["hearth-decky@chris.service", "login"])), "and something else with it");
        assert!(!may(1000, "start", json!([])) && !may(1000, "enable", json!(["hearth-decky@chris"])) && !may(1000, "run", json!(["hearth-decky@chris"])));
        std::fs::write(d.join("seats/seat0"), "ACTIVE_UID=10001\n").unwrap();
        assert!(!may(1000, "start", json!(["hearth-decky@chris"])));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn it_answers_and_keeps_others_from_changing_things() {
        let d = std::env::temp_dir().join(format!("hearth-control-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut scope = Scope::user(&d.display().to_string(), "me", 1000, &d.display().to_string());
        scope.own = d.join("own");
        let mut m = Manager::with(scope, vec![]);
        m.env.insert("PATH".into(), "/usr/bin:/bin".into());
        let sock = d.join("c/control");
        let s = Server::new(&sock, false).unwrap();
        let mut go = |what: Value| {
            let p = sock.clone();
            let t = std::thread::spawn(move || ask(&p, &what));
            let mut power = None;
            while !t.is_finished() {
                power = power.or(s.answer(&mut m));
                m.tick();
                std::thread::sleep(Duration::from_millis(5));
            }
            (t.join().unwrap().unwrap(), power)
        };
        assert!(go(json!({"do": "run", "name": "run-x", "argv": ["/bin/sleep", "30"]})).0["error"].is_null());
        let i = go(json!({"do": "info", "units": ["run-x", "nope"]})).0;
        assert_eq!((i["units"][0]["active"].as_str(), i["units"][1]["load"].as_str()), (Some("active"), Some("not-found")));
        go(json!({"do": "set-env", "env": {"WAYLAND_DISPLAY": "wayland-0", "PATH": null}}));
        assert_eq!(go(json!({"do": "env"})).0["env"], json!({"WAYLAND_DISPLAY": "wayland-0"}));
        go(json!({"do": "stop", "units": ["run-x"]}));
        assert!(go(json!({"do": "dance"})).0["error"].is_string());
        assert_eq!(go(json!({"do": "power", "how": "restart"})).1, Some(Power::Restart));
        // someone else: looking is fine, changing isn't
        assert!(act(&mut m, &json!({"do": "cores", "list": "0"}), false).0["error"].as_str().unwrap().contains("administrator"));
        assert!(act(&mut m, &json!({"do": "stop", "units": ["x"]}), false).0["error"].as_str().unwrap().contains("administrator"));
        assert_eq!(act(&mut m, &json!({"do": "power"}), false).1, None);
        assert!(act(&mut m, &json!({"do": "units"}), false).0["error"].is_null());
        m.stop_all(Duration::from_secs(3));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
