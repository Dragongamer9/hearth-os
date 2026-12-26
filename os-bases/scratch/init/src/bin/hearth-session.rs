//! hearth-session: what's around your desktop while you're signed in, run as you by the login screen (greetd):
//!
//!   hearth-session COMMAND...
//!
//! It starts your own services first (the message bus, sound: /etc/hearth/user-services, and what apps of yours turned
//! on in ~/.config/systemd/user), then COMMAND (nimbus-session: Desktop Mode and Game Mode), and looks after them until
//! COMMAND ends, which is signing out: then everything it started is stopped. A second sign-in of the same person uses
//! the services the first one started.

use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::{Duration, Instant};

use hearth_init::control::{self, Server, Waiter};
use hearth_init::services::{self, Manager, Scope, State};

fn say(text: &str) {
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
    if control::ask(&sock, &serde_json::json!({"do": "state"})).is_ok() {
        say("your services are running already (another sign-in of yours): using those");
        use std::os::unix::process::CommandExt;
        let e = Command::new(&argv[0]).args(&argv[1..]).exec();
        say(&format!("couldn't start {}: {e}", argv[0]));
        exit(127);
    }
    // Programs your services leave behind come to us, not to PID 1, so signing out ends them.
    unsafe {
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1);
        let mut a: libc::sigaction = std::mem::zeroed();
        a.sa_sigaction = asked_to_stop as *const () as usize;
        libc::sigaction(libc::SIGTERM, &a, std::ptr::null_mut());
        libc::sigaction(libc::SIGHUP, &a, std::ptr::null_mut());
    }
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
            say(&format!("couldn't start {}: {e}", argv[0]));
            m.stop_all(Duration::from_secs(5));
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
            Ok(Some(st)) => break st.code().unwrap_or(1),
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
    // What's left of what you had open.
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
    exit(code);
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
