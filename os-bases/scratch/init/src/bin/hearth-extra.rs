//! hearth-extra: programs for the whole PC that don't come with Hearth (Tailscale, Podman, Syncthing...), beside the read-only
//! system. How it works: src/extras.rs. The Hearth Store asks for it through hearth-admin, with the administrator's password.
//!
//!   hearth-extra list                      what there is (JSON)
//!   hearth-extra status                    what's on this PC (JSON, anyone may ask)
//!   hearth-extra install ID [--file FILE]  gets it, or its newer version (FILE: downloaded already; checked just the same).
//!                                          What the Store sends on stdin may bring a newer list: {"catalog": text, "sig": hex}
//!   hearth-extra back ID                   the version before this one
//!   hearth-extra remove ID [--data]        off this PC (--data: what it kept for itself too)
//!   hearth-extra retry ID                  one that was left off is tried again
//!   hearth-extra start                     hearth-init's: everything installed, once the screen is up

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hearth_init::extras::{self, Extra, Extras, LIST, PROVEN_AFTER};
use hearth_init::update;

static ASKED: AtomicBool = AtomicBool::new(false);

extern "C" fn asked(_: libc::c_int) {
    ASKED.store(true, Ordering::SeqCst);
}

fn os() -> String {
    std::fs::read_to_string(update::OS).unwrap_or_default().trim().to_string()
}

/// The Store hands its list over on stdin; a terminal or nothing there is no list.
fn from_store() -> Option<(String, String)> {
    if unsafe { libc::isatty(0) } == 1 {
        return None;
    }
    let mut t = String::new();
    std::io::stdin().take(8 << 20).read_to_string(&mut t).ok()?;
    let v: serde_json::Value = serde_json::from_str(&t).ok()?;
    Some((v["catalog"].as_str()?.into(), v["sig"].as_str()?.into()))
}

fn offers(store: Option<(String, String)>) -> Result<Vec<Extra>, String> {
    let own = std::fs::read(LIST).map_err(|_| "this Hearth has no list of them")?;
    let key = std::fs::read_to_string(update::KEY).ok().and_then(|t| update::read_key(&t));
    extras::offers(&own, store.as_ref().map(|(t, s)| (t.as_bytes(), s.as_str())), key.as_ref(), &os())
}

fn lock(e: &Extras) -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(&e.run).map_err(|x| x.to_string())?;
    let f = std::fs::File::create(e.run.join("lock")).map_err(|x| x.to_string())?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("something else is being installed: wait for it to finish".into());
    }
    Ok(f)
}

fn install(e: &Extras, id: &str, file: Option<&Path>) -> Result<(), String> {
    let _lock = lock(e)?;
    let all = offers(from_store())?;
    let x = all.iter().find(|x| x.id == id).ok_or_else(|| format!("the Hearth Store has no \"{id}\" for this Hearth"))?;
    let tmp = e.base.join(format!(".get-{id}"));
    let got = match file {
        Some(f) => f.to_path_buf(),
        None => {
            if !x.url.starts_with("https://") {
                return Err("only https downloads".into());
            }
            std::fs::create_dir_all(&e.base).map_err(|x| x.to_string())?;
            // twice its size: packed and unpacked, and a bit
            if let Some(free) = hearth_init::layout::free_bytes(&e.base.to_string_lossy()).filter(|f| *f < x.size * 5 + (64 << 20)) {
                return Err(format!("there isn't room for {} ({} MB needed, {} MB free)", x.name, (x.size * 5 >> 20) + 64, free >> 20));
            }
            update::stage("download", 5.0, &format!("Getting {} {}", x.name, x.version));
            let ok = std::process::Command::new("curl")
                .args(["-fsSL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "--max-filesize", &(x.size + 1).to_string(), "-o"])
                .arg(&tmp)
                .arg(&x.url)
                .status()
                .is_ok_and(|s| s.success());
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("{} couldn't be downloaded: check the internet connection and try again", x.name));
            }
            tmp.clone()
        }
    };
    update::stage("install", 70.0, &format!("Checking {}", x.name));
    let r = e.unpack(x, &got).and_then(|_| e.switch(id, &x.version));
    let _ = std::fs::remove_file(&tmp);
    r?;
    update::stage("done", 100.0, &format!("{} {} is on this PC", x.name, x.version));
    Ok(())
}

/// A minute from now, if the PC is still going, what was just taken into use counts as harmless: `start` below sees to that.
fn watch() {
    let _ = std::process::Command::new("systemctl").args(["restart", "extras.service"]).status();
}

fn start(e: &Extras) -> Result<(), String> {
    for s in [libc::SIGTERM, libc::SIGINT] {
        unsafe { libc::signal(s, asked as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    let up = PathBuf::from("/run/hearth/started-ok");
    let used = e.run.join("used");
    while !up.exists() {
        if ASKED.load(Ordering::SeqCst) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // (asked again after an install: what's used already stays as it is)
    if !used.exists() {
        let _lock = loop {
            match lock(e) {
                Ok(l) => break l,
                Err(_) if !ASKED.load(Ordering::SeqCst) => std::thread::sleep(Duration::from_millis(500)),
                Err(_) => return Ok(()),
            }
        };
        for l in e.use_all()? {
            println!("[hearth-extra] {l}");
        }
        std::fs::write(&used, "").map_err(|x| x.to_string())?;
    }
    let begun = Instant::now();
    while begun.elapsed() < PROVEN_AFTER {
        if ASKED.load(Ordering::SeqCst) {
            // turned off in the ordinary way: no harm done, nothing shown yet
            return if Path::new("/run/hearth/stopping").exists() { e.proven(false) } else { Ok(()) };
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    e.proven(true)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let e = Extras::here();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["list"] => std::fs::read_to_string(LIST).map(|t| println!("{}", t.trim())).map_err(|x| x.to_string()),
        ["status"] => e.status().map(|v| println!("{v}")),
        _ if unsafe { libc::geteuid() } != 0 => Err("only an administrator can change what's installed for the whole PC".into()),
        ["install", id] => install(&e, id, None).map(|_| watch()),
        ["install", id, "--file", f] => install(&e, id, Some(Path::new(f))).map(|_| watch()),
        ["back", id] => lock(&e).and_then(|_l| e.back(id)).map(|v| {
            println!("{v}");
            watch();
        }),
        ["remove", id] => lock(&e).and_then(|_l| e.remove(id, false)),
        ["remove", id, "--data"] => lock(&e).and_then(|_l| e.remove(id, true)),
        ["retry", id] => lock(&e).and_then(|_l| e.retry(id)).map(|_| watch()),
        ["start"] => start(&e),
        _ => Err("hearth-extra list | status | install ID [--file FILE] | back ID | remove ID [--data] | retry ID".into()),
    };
    if let Err(x) = r {
        println!("error: {x}");
        eprintln!("[hearth-extra] {x}");
        std::process::exit(1);
    }
}
