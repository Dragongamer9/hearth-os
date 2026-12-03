//! hearth-devices: loads the driver for anything plugged in after start (a pad, a USB stick, a dock), and passes
//! the kernel's news on to libudev-zero (netlink group 4), so libinput sees pads and mice that come later. A
//! service of hearth-init's (services/devices.service); hearth-init loads the drivers for what's in the PC at start
//! (modules.rs). Rust in place of udev.
//!
//!   hearth-devices          keeps listening
//!   hearth-devices once     loads what's missing now and ends (tests)
//!   modprobe NAME           (as /sbin/modprobe, a link to it) the kernel asking for a driver by name or alias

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

fn send_group4(fd: i32, body: &[u8]) {
    let mut sa: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    sa.nl_family = libc::AF_NETLINK as u16;
    sa.nl_groups = 4;
    unsafe {
        libc::sendto(fd, body.as_ptr() as *const libc::c_void, body.len(), 0, &sa as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_nl>() as u32);
    }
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
    let once = std::env::args().nth(1).as_deref() == Some("once");
    let Some(ix) = Index::load() else {
        println!("[hearth-devices] this kernel has no drivers to load");
        if once {
            return;
        }
        // Nothing to load, but libinput still wants the news.
        return listen(None);
    };
    // Anything that turned up between hearth-init's pass and now.
    tell(&modules::coldplug(&ix));
    if once {
        return;
    }
    listen(Some(ix));
}

fn listen(ix: Option<Index>) {
    let Some(rx) = socket(1) else {
        println!("[hearth-devices] couldn't listen to the kernel");
        return;
    };
    let tx = socket(0);
    let mut buf = vec![0u8; 16384];
    loop {
        let n = unsafe { libc::recv(rx, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
        if n <= 0 {
            continue;
        }
        let msg = &buf[..n as usize];
        let Some((_, env)) = modules::uevent(msg) else { continue };
        if let (Some(ix), Some("add"), Some(alias)) = (&ix, env.get("ACTION").map(String::as_str), env.get("MODALIAS")) {
            let mut r = Report::default();
            modules::for_device(ix, alias, &mut r);
            tell(&r);
        }
        if let Some(tx) = tx {
            send_group4(tx, &modules::rebroadcast_body(msg));
        }
    }
}
