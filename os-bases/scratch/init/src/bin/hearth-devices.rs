//! hearth-devices: everything about parts, from the start on. It runs udev (systemd's own, built alone: /dev/disk/by-*, who
//! may use what, what kind of input device each one is), loads the driver for anything plugged in after start (hearth-init
//! loads the ones for what's in the PC; modules.rs), and puts back the brightness and the radios you turned off
//! (hardware.rs). A service of hearth-init's (services/devices.service).
//!
//!   hearth-devices          runs until it's stopped
//!   hearth-devices wait     ends once the PC's parts are ready to use (20 seconds at most): the desktop starts after it
//!   hearth-devices once     loads what's missing now and ends (tests)
//!   modprobe NAME           (as /sbin/modprobe, a link to it) the kernel asking for a driver by name or alias

use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hearth_init::files::{mark, since_start_ms};
use hearth_init::hardware::State;
use hearth_init::modules::{self, Index, Report};

fn socket(groups: u32) -> Option<i32> {
    let fd = unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, libc::NETLINK_KOBJECT_UEVENT) };
    if fd < 0 {
        return None;
    }
    let mut sa: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    sa.nl_family = libc::AF_NETLINK as u16;
    sa.nl_groups = groups;
    let r = unsafe { libc::bind(fd, &sa as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_nl>() as u32) };
    if groups != 0 && r != 0 {
        unsafe { libc::close(fd) };
        return None;
    }
    // A bigger buffer, so a dock with many devices doesn't lose news.
    let size: libc::c_int = 4 << 20;
    unsafe { libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVBUFFORCE, &size as *const _ as *const libc::c_void, 4) };
    Some(fd)
}

fn tell(r: &Report) {
    if !r.loaded.is_empty() {
        println!("[hearth-devices] loaded {}", r.loaded.join(", "));
    }
    for p in &r.problems {
        println!("[hearth-devices] couldn't load {p}");
    }
}

/// Run as /sbin/modprobe (the kernel's own request for a driver by name or alias: request_module, which sound,
/// file systems and crypto use): loads it with what it needs first. `-q`, `--` and other flags are read and passed over.
fn modprobe(args: &[String]) -> i32 {
    let want: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let Some(name) = want.first() else { return 1 };
    let Some(ix) = Index::load() else { return 1 };
    // modprobe --check NAME: is there such a driver? (loads nothing)
    if args.iter().any(|a| a == "--check") {
        let there = modules::loaded(name) || ix.built_in(name) || !ix.load_order(name).is_empty();
        println!("{name} {}", if there { "is here" } else { "isn't in this kernel" });
        return i32::from(!there);
    }
    let mut names = vec![name.replace('-', "_")];
    if ix.load_order(&names[0]).is_empty() && !modules::loaded(&names[0]) {
        names = ix.drivers_for(name);
    }
    let mut ok = false;
    for n in names {
        if modules::loaded(&n) {
            ok = true;
            continue;
        }
        let (done, bad) = modules::load(&ix, &n);
        ok |= bad.is_empty() && (!done.is_empty() || modules::loaded(&n));
        for b in bad {
            eprintln!("[hearth-devices] modprobe {name}: {b}");
        }
    }
    if ok { 0 } else { 1 }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.first().is_some_and(|a| a.ends_with("modprobe")) {
        std::process::exit(modprobe(&argv[1..]));
    }
    if argv.get(1).map(String::as_str) == Some("modprobe") {
        std::process::exit(modprobe(&argv[2..]));
    }
    match argv.get(1).map(String::as_str) {
        Some("wait") => return wait(),
        Some("once") => {
            if let Some(ix) = Index::load() {
                tell(&modules::coldplug(&ix));
            }
            return;
        }
        _ => {}
    }
    run();
}

const READY: &str = "/run/hearth/devices-ready";
/// hearth-init's: the drivers for what's in the PC have been loaded.
const DRIVERS: &str = "/run/hearth/drivers-loaded";

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn there(p: &str) -> bool {
    std::path::Path::new(p).exists()
}

fn until(most: Duration, what: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while !what() {
        if t.elapsed() > most || STOP.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

fn wait() {
    if !until(Duration::from_secs(20), || there(READY)) {
        println!("[hearth-devices] the PC's parts weren't all ready after 20 seconds: going on without them");
    }
}

fn udevadm(args: &[&str]) -> bool {
    Command::new("/bin/udevadm").args(args).stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn start_udev() -> Option<Child> {
    let _ = std::fs::remove_file("/run/udev/control");
    match Command::new("/bin/udevd").stdin(Stdio::null()).spawn() {
        Ok(c) => Some(c),
        Err(e) => {
            println!("[hearth-devices] couldn't start udev: {e}");
            None
        }
    }
}

fn run() {
    let _ = std::fs::create_dir_all("/run/hearth");
    unsafe {
        // Without "start the call again", so listening ends when it's asked to stop.
        let mut a: libc::sigaction = std::mem::zeroed();
        a.sa_sigaction = stop as *const () as usize;
        libc::sigaction(libc::SIGTERM, &a, std::ptr::null_mut());
        libc::sigaction(libc::SIGINT, &a, std::ptr::null_mut());
    }
    let _ = std::fs::remove_file(READY);
    // Listening before anything else: nothing that shows up from here on is missed.
    let rx = socket(1);
    let state = Arc::new(State::system());
    let queue = Arc::new(modules::Queue::default());
    let ix = Index::load();
    if let Some(ix) = &ix {
        let n = modules::make_device_files(ix);
        println!("[hearth-devices] {n} device files for drivers that load when they're opened");
    }
    let mut udev = there("/bin/udevd").then(start_udev).flatten();
    if udev.is_some() {
        until(Duration::from_secs(5), || there("/run/udev/control"));
        // What was here before udev was: told to it again.
        udevadm(&["trigger", "--type=subsystems", "--action=add"]);
        udevadm(&["trigger", "--type=devices", "--action=add"]);
    }
    {
        let state = state.clone();
        let with_udev = udev.is_some();
        std::thread::spawn(move || {
            until(Duration::from_secs(15), || there(DRIVERS));
            if with_udev {
                udevadm(&["settle", "--timeout=10"]);
            }
            for l in state.put_back_lights("") {
                println!("[hearth-devices] as before: {l}");
            }
            let _ = std::fs::write(READY, format!("{}\n", since_start_ms()));
            mark("devices ready");
            println!("[hearth-devices] ready");
            for l in hearth_init::touch::start_again(std::path::Path::new("/"), true) {
                println!("[hearth-devices] touchscreen: {l}");
            }
            state.follow_radios();
        });
    }
    // What this PC is made of, in the log, once every driver has had its time (a big graphics driver takes seconds). This program started
    // again says it once more, which is no harm.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(15));
        for (amiss, l) in hearth_init::found::found(std::path::Path::new("/")) {
            hearth_log::say("hardware", if amiss { hearth_log::Level::Warn } else { hearth_log::Level::Info }, &l);
        }
    });
    if let Some(ix) = ix {
        let ix = Arc::new(ix);
        // Two at a time: a slow driver (a dock's) doesn't hold up a pad's.
        for _ in 0..2 {
            let (ix, queue) = (ix.clone(), queue.clone());
            std::thread::spawn(move || {
                while let Some(alias) = queue.next() {
                    let mut r = Report::default();
                    modules::for_device(&ix, &alias, &mut r);
                    tell(&r);
                }
            });
        }
    }
    listen(rx, &queue, &state, &mut udev);
    state.save_lights();
    if let Some(mut u) = udev {
        udevadm(&["control", "--exit"]);
        until_gone(&mut u);
    }
}

fn until_gone(u: &mut Child) {
    for _ in 0..50 {
        if let Ok(Some(_)) = u.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = u.kill();
    let _ = u.wait();
}

fn listen(rx: Option<i32>, queue: &modules::Queue, state: &State, udev: &mut Option<Child>) {
    let Some(rx) = rx else {
        println!("[hearth-devices] couldn't listen to the kernel");
        while !STOP.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(1));
        }
        return;
    };
    let mut buf = vec![0u8; 16384];
    let mut lights_changed: Option<Instant> = None;
    let mut udev_again = Instant::now();
    while !STOP.load(Ordering::Relaxed) {
        // Asleep until there's news; every 30 seconds it looks whether udev is still there. The brightness is saved once
        // it has stayed the same for 2 seconds, not at every step of a slider.
        let ms = if lights_changed.is_some() { 2_000 } else { 30_000 };
        let mut p = libc::pollfd { fd: rx, events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut p, 1, ms) };
        if lights_changed.is_some_and(|t| t.elapsed() >= Duration::from_secs(2)) {
            state.save_lights();
            lights_changed = None;
        }
        if let Some(u) = udev {
            if let Ok(Some(s)) = u.try_wait() {
                if udev_again.elapsed() > Duration::from_secs(2) {
                    println!("[hearth-devices] udev stopped ({s}): starting it again");
                    udev_again = Instant::now();
                    if let Some(n) = start_udev() {
                        *u = n;
                    }
                }
            }
        }
        if r <= 0 {
            continue;
        }
        let n = unsafe { libc::recv(rx, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
        if n <= 0 {
            continue;
        }
        let Some((_, env)) = modules::uevent(&buf[..n as usize]) else { continue };
        let get = |k: &str| env.get(k).map(String::as_str);
        match (get("ACTION"), get("SUBSYSTEM")) {
            (Some("change"), Some("backlight")) => lights_changed = Some(Instant::now()),
            (Some("add"), Some("backlight" | "leds")) => {
                let name = get("DEVPATH").and_then(|p| p.rsplit('/').next()).unwrap_or("");
                for l in state.put_back_lights(name) {
                    println!("[hearth-devices] as before: {l}");
                }
            }
            // (as one comes, the kernel says its name itself: "input: …")
            (Some("remove"), Some("input")) => {
                if let Some(name) = get("NAME").map(|n| n.trim_matches('"')).filter(|n| !n.is_empty()) {
                    println!("[hearth-devices] input: {name} is gone");
                }
            }
            _ => {}
        }
        if let (Some("add"), Some(alias)) = (get("ACTION"), get("MODALIAS")) {
            queue.push(alias.to_string());
        }
    }
}
