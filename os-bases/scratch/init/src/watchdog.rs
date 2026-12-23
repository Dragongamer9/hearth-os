//! The PC's own watchdog (a small clock in the chipset that restarts it when nobody winds it): hearth-init winds it for as
//! long as its own work goes round, so a PC that hangs restarts by itself after about a minute. Off while asleep, and with
//! `hearth.watchdog=0` on the start line. A PC without one goes without.

use std::io::Write;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// When hearth-init's own loop last went round (milliseconds since the start).
static BEAT: AtomicU64 = AtomicU64::new(0);
/// Not wound any more: turning off (the watchdog then ends a turning off that hangs).
static STOPPING: AtomicU64 = AtomicU64::new(0);
const SECONDS: libc::c_int = 60;
const PIPE: &str = "/run/hearth/watchdog";
const SETTIMEOUT: libc::c_ulong = 0xC004_5706;

pub fn beat() {
    BEAT.store(crate::files::since_start_ms(), Ordering::Relaxed);
}

pub fn stopping() {
    STOPPING.store(1, Ordering::Relaxed);
}

/// Before (true) and after (false) sleeping: asks hearth-init, and waits until it's done (2 seconds at most).
pub fn asleep(yes: bool) {
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(PIPE) else { return };
    let _ = f.write_all(if yes { b"s" } else { b"w" });
    for _ in 0..40 {
        if std::path::Path::new("/run/hearth/watchdog-off").exists() == yes {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn open() -> Option<std::fs::File> {
    let f = std::fs::OpenOptions::new().write(true).open("/dev/watchdog").ok()?;
    let mut t = SECONDS;
    unsafe { libc::ioctl(f.as_raw_fd(), SETTIMEOUT as _, &mut t) };
    Some(f)
}

/// Winds it, in a thread of its own. `say` tells what was found, once.
pub fn start(say: fn(&str)) {
    if std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "hearth.watchdog=0") {
        say("watchdog: off (hearth.watchdog=0)");
        return;
    }
    let _ = std::fs::create_dir_all("/run/hearth");
    let c = std::ffi::CString::new(PIPE).unwrap();
    unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
    // Read and write, so it never says "closed" when the one who wrote goes away.
    let Ok(pipe) = std::fs::OpenOptions::new().read(true).write(true).open(PIPE) else { return };
    beat();
    std::thread::spawn(move || {
        let mut dog: Option<std::fs::File> = None;
        let mut off = false;
        let mut looked = 0;
        loop {
            if dog.is_none() && !off && looked < 8 {
                looked += 1;
                dog = open();
                if dog.is_some() {
                    let who = std::fs::read_to_string("/sys/class/watchdog/watchdog0/identity").unwrap_or_default();
                    say(&format!("watchdog: the PC restarts by itself if it hangs for {SECONDS} seconds ({})", who.trim()));
                } else if looked == 8 {
                    say("watchdog: this PC has none (or its driver isn't here): a hang waits for the power button");
                }
            }
            let fresh = crate::files::since_start_ms().saturating_sub(BEAT.load(Ordering::Relaxed)) < 45_000;
            if let Some(d) = dog.as_mut() {
                if fresh && STOPPING.load(Ordering::Relaxed) == 0 {
                    let _ = d.write_all(b"1");
                }
            }
            // Asleep until it's time to wind it again, or someone asks.
            let mut p = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut p, 1, 10_000) } > 0 {
                let mut b = [0u8; 16];
                let n = unsafe { libc::read(pipe.as_raw_fd(), b.as_mut_ptr() as *mut libc::c_void, b.len()) };
                match (n > 0).then(|| b[n as usize - 1]) {
                    Some(b's') => {
                        // V: let go of properly, so it stops instead of running out while asleep.
                        if let Some(mut d) = dog.take() {
                            let _ = d.write_all(b"V");
                        }
                        off = true;
                        let _ = std::fs::write("/run/hearth/watchdog-off", "asleep\n");
                    }
                    Some(b'w') => {
                        off = false;
                        looked = 0;
                        beat();
                        let _ = std::fs::remove_file("/run/hearth/watchdog-off");
                    }
                    _ => {}
                }
            }
        }
    });
}
