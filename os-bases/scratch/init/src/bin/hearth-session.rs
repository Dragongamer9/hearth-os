//! hearth-session: what's around your desktop while you're signed in, run as you by the login screen (greetd):
//!
//!   hearth-session COMMAND...
//!
//! It starts your own services first (the message bus, sound: /etc/hearth/user-services, and what apps of yours turned
//! on in ~/.config/systemd/user), then COMMAND (nimbus-session: Desktop Mode and Game Mode), and looks after them until
//! COMMAND ends, which is signing out: then everything it started is stopped. A second sign-in of the same person uses
//! the services the first one started.
//!
//! `hearth-session --serve` (root) and `--servers` (a person): their servers while nobody is signed in (serve.rs).

use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::{Duration, Instant};

use hearth_init::control::{self, Server, Waiter};
use hearth_init::serve;
use hearth_init::services::{self, Manager, Scope, State};
use hearth_log::{Event, Level};

fn say(text: &str) {
    tell(Level::Warn, text);
}

/// On the console it was started from, and in the one log.
fn tell(level: Level, text: &str) {
    hearth_log::say("session", level, text);
    eprintln!("[hearth-session] {text}");
}

/// NAME=value lines the login screen's service leaves for sessions (how to draw on this graphics card).
fn read_env(file: &str, only_unset: bool) {
    for l in std::fs::read_to_string(file).unwrap_or_default().lines() {
        if let Some((k, v)) = l.trim().split_once('=').filter(|(k, _)| !k.starts_with('#') && !k.is_empty()) {
            if !only_unset || std::env::var_os(k).is_none() {
                std::env::set_var(k, v.trim_matches('"'));
            }
        }
    }
}

extern "C" fn asked_to_stop(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::Relaxed);
}
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        say("usage: hearth-session COMMAND...");
        exit(2);
    }
    let uid = unsafe { libc::getuid() };
    if uid == 0 && argv[0] == "--serve" {
        return serve();
    }
    if uid == 0 {
        say("a desktop is never run as root");
        exit(1);
    }
    let me = hearth_init::accounts::lookup(&uid.to_string());
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty()).or(me.as_ref().map(|m| m.home.clone())).unwrap_or_else(|| "/".into());
    let name = std::env::var("USER").ok().filter(|h| !h.is_empty()).or(me.map(|m| m.name)).unwrap_or_default();
    let runtime = match std::env::var("XDG_RUNTIME_DIR") {
        Ok(r) if Path::new(&r).is_dir() => r,
        _ => {
            // logind makes it when you sign in. Without it nothing in a desktop can talk to anything.
            let r = format!("/run/user/{uid}");
            if !Path::new(&r).is_dir() {
                say(&format!("there's no {r} (logind didn't make it): this session can't start"));
                exit(1);
            }
            r
        }
    };
    std::env::set_var("HOME", &home);
    std::env::set_var("USER", &name);
    std::env::set_var("LOGNAME", &name);
    std::env::set_var("XDG_RUNTIME_DIR", &runtime);
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={runtime}/bus"));
    if std::env::var("PATH").map_or(true, |p| !p.contains("/usr/bin")) {
        std::env::set_var("PATH", "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin");
    }
    if std::env::var_os("SHELL").is_none() {
        std::env::set_var("SHELL", "/bin/bash");
    }
    read_env("/etc/locale.conf", true);
    read_env("/etc/environment", true);
    read_env("/run/hearth/graphics.env", true);
    // Nobody picked a language yet: the one Settings shows then (hearth-sys: locale.rs). Without one, programs fell back to
    // C: weeks from Monday, °C and plain ASCII on an American PC.
    if std::env::var("LANG").map_or(true, |l| l.is_empty()) {
        std::env::set_var("LANG", "en_US.UTF-8");
    }
    let _ = std::env::set_current_dir(&home);

    let sock = control::user_socket(&runtime);
    if argv[0] == "--servers" {
        return servers(&home, &name, uid, &runtime, &sock);
    }
    if serve::hand_over(&runtime, &sock, Duration::from_secs(3)) {
        say("your servers ran while you were away: they start again here in a minute");
    }
    if control::ask(&sock, &serde_json::json!({"do": "state"})).is_ok() {
        tell(Level::Info, "signed in again: the services of the first sign-in are running already, and are used");
        use std::os::unix::process::CommandExt;
        let e = Command::new(&argv[0]).args(&argv[1..]).exec();
        say(&format!("couldn't start {}: {e}", argv[0]));
        exit(127);
    }
    // Programs your services leave behind come to us, not to PID 1, so signing out ends them.
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
    listen_for_the_end();
    let since = Instant::now();
    hearth_log::say("session", Level::Info, &format!("signed in: {} starts", argv[0].rsplit('/').next().unwrap_or("")));
    let words = hearth_log::follow::person(Path::new(&home), Path::new(&runtime), uid);
    let waiter = Waiter::new();
    let scope = Scope::user(&home, &name, uid, &runtime);
    let (list, problems) = services::load(&scope.own);
    for p in problems {
        say(&p);
    }
    let logs = scope.logs.clone();
    let _ = std::fs::create_dir_all(&logs);
    let mut m = Manager::with(scope, list);
    for k in ["HOME", "USER", "LOGNAME", "SHELL", "PATH", "LANG", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "XDG_SESSION_ID", "XDG_SEAT", "XDG_VTNR", "XDG_SESSION_TYPE", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS"] {
        if let Ok(v) = std::env::var(k) {
            m.env.insert(k.into(), v);
        }
    }
    let server = Server::new(&sock, false).map_err(|e| say(&format!("nobody can ask for services ({}: {e})", sock.display()))).ok();
    let mut log = Log::new(logs.join("session.log"));
    m.start_all();
    // The desktop needs the message bus; everything else can follow.
    let begun = Instant::now();
    while !matches!(m.state("dbus"), State::On | State::Off | State::Failed) && begun.elapsed() < Duration::from_secs(10) {
        m.tick();
        std::thread::sleep(Duration::from_millis(20));
    }
    log.all(&mut m);
    let mut desktop = match Command::new(&argv[0]).args(&argv[1..]).spawn() {
        Ok(c) => c,
        Err(e) => {
            tell(Level::Error, &format!("couldn't start {}: {e}", argv[0]));
            m.stop_all(Duration::from_secs(5));
            words.last();
            exit(127);
        }
    };
    let mut told = false;
    let code = loop {
        if let Some(s) = &server {
            s.answer(&mut m);
        }
        m.tick();
        log.all(&mut m);
        match desktop.try_wait() {
            Ok(Some(st)) => {
                let good = told || st.success();
                hearth_log::event(Event::new("session", if good { Level::Info } else { Level::Error }, "signing out: the desktop has ended").ended(&st.to_string()).took(since.elapsed().as_millis() as u64));
                break st.code().unwrap_or(1);
            }
            Ok(None) => {}
            Err(_) => break 1,
        }
        if STOP.load(std::sync::atomic::Ordering::Relaxed) && !told {
            told = true;
            unsafe { libc::kill(desktop.id() as i32, libc::SIGTERM) };
        }
        reap(&m, desktop.id());
        waiter.wait(server.as_ref(), if told { Duration::from_millis(200) } else { control::nap(&m) });
    };
    m.stop_all(Duration::from_secs(8));
    log.all(&mut m);
    let _ = std::fs::remove_file(&sock);
    end_children();
    serve::tidy(Path::new(&runtime));
    words.last();
    hearth_log::say("session", Level::Info, "signed out");
    exit(code);
}

/// What's left of what you had open.
fn end_children() {
    for sig in [libc::SIGTERM, libc::SIGKILL] {
        let left = children();
        if left.is_empty() {
            break;
        }
        for p in left {
            unsafe { libc::kill(p, sig) };
        }
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(2) {
            if unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } < 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

fn listen_for_the_end() {
    unsafe {
        let mut a: libc::sigaction = std::mem::zeroed();
        a.sa_sigaction = asked_to_stop as *const () as usize;
        libc::sigaction(libc::SIGTERM, &a, std::ptr::null_mut());
        libc::sigaction(libc::SIGHUP, &a, std::ptr::null_mut());
    }
}

fn stopping() -> bool {
    STOP.load(std::sync::atomic::Ordering::Relaxed)
}

/// A person's servers and nothing else, until they sign in or the PC stops (serve.rs).
fn servers(home: &str, name: &str, uid: u32, runtime: &str, sock: &Path) {
    if control::ask(sock, &serde_json::json!({"do": "state"})).is_ok() {
        return;
    }
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
    listen_for_the_end();
    let waiter = Waiter::new();
    let scope = Scope::user(home, name, uid, runtime);
    let logs = scope.logs.clone();
    let _ = std::fs::create_dir_all(&logs);
    let _ = std::fs::create_dir_all(&scope.run);
    let mut m = Manager::with(scope, Vec::new());
    for k in ["HOME", "USER", "LOGNAME", "SHELL", "PATH", "LANG", "XDG_RUNTIME_DIR"] {
        if let Ok(v) = std::env::var(k) {
            m.env.insert(k.into(), v);
        }
    }
    let server = match Server::new(sock, false) {
        Ok(s) => s,
        Err(e) => return say(&format!("{name}'s servers: {}: {e}", sock.display())),
    };
    let mark = serve::mark(runtime);
    let _ = mark.parent().map(std::fs::create_dir_all);
    if std::fs::write(&mark, format!("{}\n", std::process::id())).is_err() {
        // Without it, signing in couldn't find us and would use this small manager for a whole desktop.
        let _ = std::fs::remove_file(sock);
        return say(&format!("{name}'s servers: {} can't be written", mark.display()));
    }
    let words = hearth_log::follow::person(Path::new(home), Path::new(runtime), uid);
    let mut log = Log::new(logs.join("servers.log"));
    let on: Vec<String> = m.wanted_by("timers.target").into_iter().filter(|t| serve::is_server(t)).collect();
    m.log.push(format!("nobody is signed in: {} of {name}'s servers start in a minute", on.len()));
    for t in on {
        if let Err(e) = m.start_unit(&t) {
            m.log.push(format!("{t}: {e}"));
        }
    }
    while !stopping() {
        server.answer(&mut m);
        m.tick();
        log.all(&mut m);
        reap(&m, 0);
        waiter.wait(Some(&server), control::nap(&m));
    }
    // The place is free at once: somebody is signing in.
    let _ = std::fs::remove_file(sock);
    let _ = std::fs::remove_file(&mark);
    drop(server);
    m.stop_all(Duration::from_secs(40));
    log.all(&mut m);
    end_children();
    words.last();
}

/// As root: while a person on the list isn't signed in, their servers run (serve.rs).
fn serve() {
    use std::os::unix::process::CommandExt;
    listen_for_the_end();
    let mut running: Vec<(u32, std::process::Child)> = Vec::new();
    let mut last: std::collections::BTreeMap<u32, Instant> = Default::default();
    while !stopping() {
        running.retain_mut(|(_, c)| matches!(c.try_wait(), Ok(None)));
        // (never before the screen is up: nothing of this can hold a start up, or be why one failed)
        let ready = Path::new("/run/hearth/started-ok").exists();
        let list = std::fs::read_to_string(serve::LIST).unwrap_or_default();
        let people: Vec<_> = serve::names(&list).iter().filter_map(|n| hearth_init::accounts::lookup(n)).filter(|p| p.uid >= 1000 && p.uid < 65000).collect();
        for (u, c) in &running {
            if !people.iter().any(|p| p.uid == *u) {
                unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
            }
        }
        for p in people.iter().filter(|_| ready) {
            let runtime = format!("/run/user/{}", p.uid);
            if running.iter().any(|(u, _)| *u == p.uid) || !Path::new(&runtime).is_dir() || last.get(&p.uid).is_some_and(|t| t.elapsed() < Duration::from_secs(30))
                || control::ask(&control::user_socket(&runtime), &serde_json::json!({"do": "state"})).is_ok()
            {
                continue;
            }
            last.insert(p.uid, Instant::now());
            let (uid, gid, groups) = (p.uid, p.gid, p.groups.clone());
            let mut c = Command::new("/bin/hearth-session");
            c.arg("--servers").env_clear().envs([("HOME", p.home.as_str()), ("USER", &p.name), ("LOGNAME", &p.name), ("SHELL", "/bin/bash"), ("XDG_RUNTIME_DIR", &runtime), ("PATH", "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin")]);
            unsafe {
                c.pre_exec(move || {
                    libc::setsid();
                    if libc::setgroups(groups.len() as _, groups.as_ptr()) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            match c.spawn() {
                Ok(c) => running.push((p.uid, c)),
                Err(e) => say(&format!("{}'s servers couldn't be started: {e}", p.name)),
            }
        }
        for _ in 0..20 {
            if stopping() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    for (_, c) in &running {
        unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
    }
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(25) && !running.is_empty() {
        running.retain_mut(|(_, c)| matches!(c.try_wait(), Ok(None)));
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Our children now.
fn children() -> Vec<i32> {
    let me = std::process::id().to_string();
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().parse::<i32>().ok())
        .filter(|p| {
            let s = std::fs::read_to_string(format!("/proc/{p}/stat")).unwrap_or_default();
            // pid (name) state ppid
            s.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1).map(|x| x == me)).unwrap_or(false)
        })
        .collect()
}

/// Collects finished programs that came to us from a parent that ended (the manager collects its own).
fn reap(m: &Manager, desktop: u32) {
    loop {
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let r = unsafe { libc::waitid(libc::P_ALL, 0, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) };
        let pid = unsafe { info.si_pid() };
        if r != 0 || pid == 0 || pid as u32 == desktop || m.pids().contains(&(pid as u32)) {
            return;
        }
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
    }
}

struct Log(PathBuf);
impl Log {
    fn new(p: PathBuf) -> Log {
        Log(p)
    }
    fn all(&mut self, m: &mut Manager) {
        use std::io::Write;
        if m.log.is_empty() {
            return;
        }
        for l in &m.log {
            hearth_log::say("services", services::how_serious(l), l);
        }
        let f = std::fs::OpenOptions::new().create(true).append(true).open(&self.0);
        if let Ok(mut f) = f {
            for l in m.log.drain(..) {
                let _ = writeln!(f, "{l}");
            }
        } else {
            m.log.clear();
        }
    }
}
