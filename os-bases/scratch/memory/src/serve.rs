//! "The PC may borrow from the card": the card's spare memory as a quick place for what doesn't fit in the PC's. The kernel sees a drive
//! (/dev/ublkbN) it may swap to, after packed memory (100) and before a swap file (10). io.rs answers for it; this looks after its life:
//! when it starts, when the card gets its memory back, when it ends.
//!
//! What can go wrong, and what then:
//!  - **a game starts, or the card runs low**: the card gets its memory back at once. Nothing has to be moved first: it's all on the drive.
//!  - **the driver starts over, hangs, or answers wrong**: the same, and it's off from then on until somebody turns it on again; it says why.
//!  - **the PC goes to sleep**: programs are stopped before the kernel is done with memory, and this is a program. So it's turned off before
//!    every sleep and back on after. When what's on it doesn't fit anywhere else, the PC doesn't go to sleep and says so.
//!  - **memory runs out**: this program's own is locked, it asks for none while it answers, and it's the last one the kernel would end.
//!  - **this program ends anyhow**: what's asked waits, it's started again, takes the drive over, and goes on from the drive's copy.
//!  - **turning off**: what's on it goes back; what doesn't fit is told "no", so nothing waits for ever.

use crate::card::{Card, Eye, KEEPS};
use crate::graphics::{Gpu, GB};
use crate::io::{Link, Server, Shared};
use crate::ublk::Control;
use crate::{kept, R};
use serde_json::{json, Value};
use std::fs::File;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CONF: &str = "/data/system/memory-card.json";
const RUN: &str = "/run/brackhorn/memory/card.json";
const ASLEEP: &str = "/run/brackhorn/memory/asleep";
const OFF: &str = "/run/brackhorn/memory/off";
const DIR: &str = "/var/lib/swap";
const COPY: &str = "/var/lib/swap/brackhorn-card";
const PRIORITY: &str = "50";
const ROOM_LEFT: u64 = 20 * GB;

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn on_term(_: libc::c_int) {
    STOP.store(true, SeqCst);
}

/// How it behaves; smaller and quicker in the build machines' tests.
struct Ways {
    size: u64,
    keeps: u64,
    quiet: Duration,
    any: bool,
}

fn ways(conf: &Value) -> Ways {
    let t = kept::test().unwrap_or_default();
    let n = |k: &str| t[k].as_u64();
    for (k, v) in t["env"].as_object().into_iter().flatten() {
        std::env::set_var(k, v.as_str().unwrap_or(""));
    }
    Ways { size: n("mb").map_or(conf["gb"].as_u64().unwrap_or(4).clamp(2, 8) * GB, |m| m << 20), keeps: n("keepsMb").map_or(KEEPS, |m| m << 20), quiet: Duration::from_secs(n("quiet").unwrap_or(120)), any: t["any"] == true }
}

fn swap_used(dev: &str) -> Option<u64> {
    let t = std::fs::read_to_string("/proc/swaps").unwrap_or_default();
    t.lines().find(|l| !dev.is_empty() && l.split_whitespace().next() == Some(dev)).and_then(|l| l.split_whitespace().nth(3)?.parse::<u64>().ok()).map(|k| k * 1024)
}
fn state() -> Value {
    kept::read(Path::new(RUN)).unwrap_or_default()
}
fn tell(v: &Value) {
    let f = Path::new(RUN);
    let t = f.with_extension("new");
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let _ = std::fs::write(&t, v.to_string()).and_then(|()| std::fs::rename(&t, f));
}
fn alive(v: &Value) -> bool {
    v["pid"].as_u64().is_some_and(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.starts_with("brackhorn-memor")))
}

// ------------------------------------------------------------------ what people ask

/// Can this PC's card lend its memory? Why not, in words.
fn can(g: &[Gpu]) -> Result<(), String> {
    if kept::test().is_some_and(|t| t["any"] == true) {
        return Ok(());
    }
    if g.iter().all(|x| x.built_in) {
        return Err("This PC's graphics share its memory already: there's nothing to lend.".into());
    }
    if g.iter().any(|x| x.maker == "nvidia") && crate::graphics::nvidia_driver().is_empty() {
        return Err("This card uses the open driver now, which doesn't say how much of its memory is free. Nvidia's own driver does.".into());
    }
    Ok(())
}

fn ctl(what: &str) {
    let _ = Command::new("/bin/systemctl").args([what, "memory-card"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

pub fn on(gb: &str) -> R {
    let n = gb.parse::<u64>().ok().filter(|n| (2..=8).contains(n)).ok_or("How many GB? 2 to 8.")?;
    can(&crate::graphics::all())?;
    if Path::new("/run/hearth/from-stick").exists() {
        return Err("Brackhorn runs from the USB stick: this is for a PC it's installed on.".into());
    }
    let old = kept::read(Path::new(CONF))?;
    if alive(&state()) && old["gb"] != n {
        give_all_back()?;
    }
    kept::write(Path::new(CONF), &json!({"on": true, "gb": n, "paused": ""}))?;
    ctl("start");
    Ok(json!({"ok": true}))
}

/// Everything on it back in the PC's memory or on the drive, and the service ended.
fn give_all_back() -> Result<(), String> {
    let s = state();
    let dev = s["dev"].as_str().unwrap_or("").to_string();
    if alive(&s) && swap_used(&dev).is_some() {
        kept::whole(Path::new(OFF), "")?;
        let begun = Instant::now();
        while swap_used(&dev).is_some() {
            if begun.elapsed().as_secs() > 900 || state()["full"] == true {
                let _ = std::fs::remove_file(OFF);
                return Err("There's no room for what's on it now. Close something big, then try again.".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    ctl("stop");
    let _ = std::fs::remove_file(OFF);
    Ok(())
}

pub fn off() -> R {
    let old = kept::read(Path::new(CONF))?;
    give_all_back()?;
    kept::write(Path::new(CONF), &json!({"on": false, "gb": old["gb"].as_u64().unwrap_or(4), "paused": ""}))?;
    let _ = std::fs::remove_file(COPY);
    Ok(json!({"ok": true}))
}

pub fn resume() -> R {
    let mut v = kept::read(Path::new(CONF))?;
    v["paused"] = json!("");
    kept::write(Path::new(CONF), &v)?;
    ctl("start");
    Ok(json!({"ok": true}))
}

pub fn status(g: &[Gpu]) -> Value {
    let (c, s) = (kept::read(Path::new(CONF)).unwrap_or_default(), state());
    let run = alive(&s);
    let used = s["dev"].as_str().and_then(swap_used);
    let why = can(g).err().unwrap_or_default();
    json!({"supported": why.is_empty(), "why": why, "backend": "vulkan", "on": c["on"] == true, "gb": c["gb"].as_u64().unwrap_or(4), "paused": c["paused"].as_str().unwrap_or(""),
        "running": run && used.is_some(), "onCard": s["onCard"] == true, "size": s["size"].as_u64().unwrap_or(0), "used": used.unwrap_or(0), "waiting": if run { s["waiting"].as_str().unwrap_or("") } else { "" },
        "givingBack": run && s["givingBack"] == true, "card": s["card"], "cardUs": s["cardUs"], "driveUs": s["driveUs"], "fromCard": s["fromCard"], "fromDrive": s["fromDrive"]})
}

// ------------------------------------------------------------------ sleeping

/// Before the PC sleeps. An error: it mustn't (somebody's memory would be where nobody answers).
pub fn sleep() -> R {
    let s = state();
    if !alive(&s) {
        return Ok(json!({"ok": true}));
    }
    let _ = kept::whole(Path::new(ASLEEP), "");
    let dev = s["dev"].as_str().unwrap_or("").to_string();
    let begun = Instant::now();
    while swap_used(&dev).is_some() || state()["dev"].is_string() {
        if begun.elapsed().as_secs() > 60 {
            let _ = std::fs::remove_file(ASLEEP);
            kept::happened("The PC didn't go to sleep", "What's open needs more memory than there is without the card's. Close something big and try again.", "warn");
            return Err("there's no room for what's on the card".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(json!({"ok": true, "ms": begun.elapsed().as_millis() as u64}))
}
pub fn awake() -> R {
    let _ = std::fs::remove_file(ASLEEP);
    Ok(json!({"ok": true}))
}

// ------------------------------------------------------------------ the service

/// Turned off by itself: what you chose stays, this says why, and one tap turns it on again.
fn pause(why: &str) {
    if let Ok(mut v) = kept::read(Path::new(CONF)) {
        v["paused"] = json!(why);
        let _ = kept::write(Path::new(CONF), &v);
    }
    kept::happened("The PC stopped borrowing from the card", &format!("{why}. Nothing was lost: it was all on the drive too. Turn it on again in Memory when you like."), "warn");
}

/// The file with everything, whole and written once before it's used: answering for it never has to find room on the drive.
fn copy_file(size: u64, test: bool) -> Result<File, String> {
    let e = |x: std::io::Error| format!("the drive: {x}");
    std::fs::create_dir_all(DIR).map_err(e)?;
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    let d = std::ffi::CString::new(DIR).unwrap();
    if unsafe { libc::statfs(d.as_ptr(), &mut s) } != 0 || s.f_type as u64 != 0xEF53 {
        return Err("the PC's drive isn't the kind this was tried with (ext4)".into());
    }
    let open = |p: &str, new: bool| std::fs::OpenOptions::new().read(true).write(true).create(new).truncate(new).mode(0o600).custom_flags(libc::O_DIRECT).open(p);
    if let Ok(f) = open(COPY, false) {
        if f.metadata().is_ok_and(|m| m.len() == size) {
            return Ok(f);
        }
    }
    let _ = std::fs::remove_file(COPY);
    if !test && (s.f_bavail * s.f_frsize as u64) < size + ROOM_LEFT {
        return Err(format!("the drive needs {} GB free for it", (size + ROOM_LEFT) / GB));
    }
    let half = format!("{COPY}.new");
    let f = open(&half, true).map_err(e)?;
    f.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(e)?;
    let n = 4usize << 20;
    let b = unsafe {
        let p = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0);
        if p == libc::MAP_FAILED {
            return Err("no memory".into());
        }
        std::slice::from_raw_parts_mut(p as *mut u8, n)
    };
    let r = (0..size).step_by(n).try_for_each(|at| f.write_all_at(&b[..n.min((size - at) as usize)], at)).and_then(|()| f.sync_all());
    unsafe { libc::munmap(b.as_mut_ptr() as *mut _, n) };
    r.and_then(|()| std::fs::rename(&half, COPY)).map_err(|x| {
        let _ = std::fs::remove_file(&half);
        e(x)
    })?;
    Ok(f)
}

/// One 4 KB read from the drive, in microseconds (the middle one of many).
fn drive_quick(f: &File, size: u64) -> f64 {
    #[repr(align(4096))]
    struct Page([u8; 4096]);
    let mut p = Page([0; 4096]);
    let mut t: Vec<f64> = (0..200u64)
        .filter_map(|k| {
            let b = Instant::now();
            f.read_exact_at(&mut p.0, (k * 104_729 * 4096) % (size - 4096) & !4095).ok()?;
            Some(b.elapsed().as_secs_f64() * 1e6)
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t.get(t.len() / 2).copied().unwrap_or(f64::MAX)
}

/// Runs what may hang on a thread of its own.
fn aside<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = sync_channel(1);
    let _ = std::thread::Builder::new().name("aside".into()).spawn(move || tx.send(f()));
    rx
}

/// What the threads that look see: how much the card has free and when that was, and whether a game runs.
#[derive(Default)]
struct Seen {
    free: AtomicU64,
    at: AtomicU64,
    game: AtomicBool,
    done: AtomicBool,
}

fn a_game() -> bool {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| {
        let c = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
        let t = String::from_utf8_lossy(&c);
        t.contains("SteamLaunch") && t.contains("reaper")
    }) || std::fs::read_dir("/run/user").into_iter().flatten().flatten().any(|e| e.path().join("hearth-playing").exists())
}

fn look(eye: Eye, begun: Instant) -> Arc<Seen> {
    let s = Arc::new(Seen::default());
    let (a, b) = (s.clone(), s.clone());
    s.at.store(begun.elapsed().as_millis() as u64, SeqCst);
    s.free.store(eye.free(), SeqCst);
    s.game.store(a_game(), SeqCst);
    let _ = std::thread::Builder::new().name("eye".into()).spawn(move || {
        while !a.done.load(SeqCst) {
            a.free.store(eye.free(), SeqCst);
            a.at.store(begun.elapsed().as_millis() as u64, SeqCst);
            std::thread::sleep(Duration::from_millis(250));
        }
    });
    // (apart: a program's own words are in its memory, and reading those may wait for the very drive this answers for)
    let _ = std::thread::Builder::new().name("games".into()).spawn(move || {
        while !b.done.load(SeqCst) {
            b.game.store(a_game(), SeqCst);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    s
}

/// swapoff as a program of its own: the kernel ends whoever runs it first when memory runs out, and that mustn't be this one.
fn swapoff(dev: &str) -> Option<Child> {
    let mut c = Command::new("/bin/swapoff");
    c.arg(dev).stdout(Stdio::null()).stderr(Stdio::null());
    unsafe {
        c.pre_exec(|| {
            libc::prctl(57, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong);
            let f = libc::open(c"/proc/self/oom_score_adj".as_ptr(), libc::O_WRONLY);
            libc::write(f, b"500".as_ptr() as *const _, 3);
            libc::close(f);
            Ok(())
        });
    }
    c.spawn().ok()
}

fn harden() {
    crate::flusher();
    unsafe {
        libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE | 4 /* MCL_ONFAULT: what's used, as it's used */);
        libc::signal(libc::SIGTERM, on_term as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_term as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    let _ = std::fs::write("/proc/self/oom_score_adj", "-1000");
}

enum End {
    Stop,
    Sleep,
    Problem,
    Wait(String),
}

pub fn serve() -> i32 {
    if Path::new("/run/hearth/from-stick").exists() {
        return 0;
    }
    harden();
    // Nobody's layers in here: only the driver itself.
    std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~");
    let old = state();
    let mut mine = old["id"].as_u64().map(|i| i as u32).filter(|i| Path::new(&format!("/dev/ublkc{i}")).exists());
    if let Some(i) = mine {
        if swap_used(&format!("/dev/ublkb{i}")).is_none() {
            if let Ok(mut c) = Control::open() {
                c.stop(i);
                c.del(i);
            }
            mine = None;
        }
    }
    let conf = match kept::read(Path::new(CONF)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("memory: {e}");
            json!({})
        }
    };
    if mine.is_none() && (conf["on"] != true || conf["paused"].as_str().is_some_and(|p| !p.is_empty())) {
        tell(&json!({"pid": 0}));
        return 0;
    }
    let w = ways(&conf);
    loop {
        if STOP.load(SeqCst) {
            break;
        }
        if mine.is_none() && (Path::new(ASLEEP).exists() || Path::new(OFF).exists()) {
            tell(&json!({"pid": std::process::id(), "waiting": "the PC is going to sleep"}));
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let again = mine.take().map(|i| (i, old["size"].as_u64().unwrap_or(0)));
        match round(&w, again) {
            Ok(End::Stop) => break,
            Ok(End::Sleep) => {}
            Ok(End::Problem) => return 0,
            Ok(End::Wait(why)) => {
                tell(&json!({"pid": std::process::id(), "waiting": why}));
                for _ in 0..w.quiet.as_secs().min(15) * 5 {
                    if STOP.load(SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            Err(why) => {
                pause(&why);
                tell(&json!({"pid": 0}));
                return 0;
            }
        }
    }
    tell(&json!({"pid": 0}));
    0
}

fn take(w: &Ways) -> Receiver<Result<(Card, f64), String>> {
    let (size, any, keeps) = (w.size, w.any, w.keeps);
    aside(move || {
        Card::take(size, any, keeps).map(|mut c| {
            let q = if c.size > 0 { c.quick() } else { 0.0 };
            (c, q)
        })
    })
}

const SLOW: &str = "the graphics driver took too long to answer";

/// From turning it on to having given everything back. `again`: the one a program before this left behind: (its number, its size).
fn round(w: &Ways, again: Option<(u32, u64)>) -> Result<End, String> {
    let begun = Instant::now();
    let file = copy_file(w.size, w.any)?;
    let (mut card, mut seen, mut us, mut name) = (None, None, (0.0, 0.0), String::new());
    if again.is_none() {
        let any = w.any;
        let eye = aside(move || Eye::open(any)).recv_timeout(Duration::from_secs(30)).map_err(|_| SLOW)??;
        let s = look(eye, begun);
        if s.game.load(SeqCst) {
            s.done.store(true, SeqCst);
            return Ok(End::Wait("a game is running: the card has all its memory".into()));
        }
        let (c, q) = take(w).recv_timeout(Duration::from_secs(60)).map_err(|_| SLOW)??;
        if c.size < w.size / 4 {
            s.done.store(true, SeqCst);
            return Ok(End::Wait("the card has too little memory free right now".into()));
        }
        us = (q, drive_quick(&file, w.size));
        if !w.any && us.0 > us.1 * 0.8 {
            s.done.store(true, SeqCst);
            return Err(format!("This PC's drive is as quick as the card for this ({:.0} and {:.0} millionths of a second), so there's nothing to win", us.1, us.0));
        }
        name = c.name.clone();
        (card, seen) = (Some(c), Some(s));
    }
    let size = again.map_or_else(|| card.as_ref().map_or(0, |c| c.size), |a| a.1);
    let shared = Arc::new(Shared::default());
    let wake = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC) };
    let mut ctl = Control::open()?;
    let id = match again {
        Some((i, _)) => ctl.take_over(i).map(|_| i)?,
        None => ctl.add(size)?,
    };
    let dev = format!("/dev/ublkb{id}");
    // Known before it's used: a program that comes after this one has to find it.
    let base = json!({"pid": std::process::id(), "id": id, "dev": dev, "size": size, "card": name, "cardUs": us.0, "driveUs": us.1});
    tell(&base);
    let undo = |ctl: &mut Control, why: String| {
        ctl.stop(id);
        ctl.del(id);
        why
    };
    let server = Server::new(id, file, size, wake, shared.clone()).map_err(|e| undo(&mut ctl, e))?;
    let (tx, rx) = sync_channel(1);
    struct Mine(Server);
    unsafe impl Send for Mine {}
    let m = Mine(server);
    let io = std::thread::Builder::new()
        .name("answers".into())
        .spawn(move || {
            let m = m;
            m.0.run(tx)
        })
        .map_err(|e| e.to_string())?;
    let _ = rx.recv_timeout(Duration::from_secs(10));
    if again.is_some() { ctl.taken(id) } else { ctl.start(id) }.map_err(|e| undo(&mut ctl, e))?;
    let mut problem = None;
    if again.is_some() {
        // What ended the one before isn't known: everything works on from the drive, and the card is left alone.
        problem = Some("the program that lends the card's memory ended by itself".to_string());
    } else {
        *shared.next.lock().unwrap() = card.take().map(|c| Link::to(c, wake));
        crate::ring(wake);
        let ok = |p: &str, a: &[&str]| Command::new(p).args(a).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok("/bin/mkswap", &["-L", "brackhorn-card", &dev]) || !ok("/bin/swapon", &["-p", PRIORITY, &dev]) {
            shared.drop_card.store(true, SeqCst);
            crate::ring(wake);
            let e = undo(&mut ctl, "the kernel didn't take it as room for memory".into());
            let _ = io.join();
            return Err(e);
        }
        eprintln!("memory: the PC may borrow {} MB from the {name} (a read takes {:.0} us there, {:.0} us on the drive)", size >> 20, us.0, us.1);
    }
    let r = watch(w, &dev, size, &shared, wake, seen.as_deref(), begun, &base, &mut problem);
    if let Some(s) = &seen {
        s.done.store(true, SeqCst);
    }
    ctl.stop(id);
    let _ = io.join();
    ctl.del(id);
    unsafe { libc::close(wake) };
    tell(&json!({"pid": std::process::id()}));
    if let Some(why) = problem {
        pause(&why);
        tell(&json!({"pid": 0}));
        return Ok(End::Problem);
    }
    Ok(r)
}

#[allow(clippy::too_many_arguments)]
fn watch(w: &Ways, dev: &str, size: u64, shared: &Shared, wake: i32, seen: Option<&Seen>, begun: Instant, base: &Value, problem: &mut Option<String>) -> End {
    let (mut off, mut off_since, mut next_off): (Option<Child>, Option<Instant>, Instant) = (None, None, Instant::now());
    let (mut quiet, mut waiting, mut full, mut opening): (Option<Instant>, String, bool, Option<Receiver<Result<(Card, f64), String>>>) = (None, String::new(), false, None);
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let has = shared.has_card.load(SeqCst);
        let give = |shared: &Shared| {
            shared.drop_card.store(true, SeqCst);
            crate::ring(wake);
        };
        if let Some(why) = shared.why.lock().ok().and_then(|mut x| x.take()) {
            problem.get_or_insert(why);
        }
        if shared.drive_failed.load(SeqCst) {
            problem.get_or_insert("the PC's drive couldn't be written or read".into());
        }
        if let Some(s) = seen {
            if (begun.elapsed().as_millis() as u64).saturating_sub(s.at.load(SeqCst)) > 10_000 && problem.is_none() {
                *problem = Some("the graphics driver stopped answering".into());
                give(shared);
            }
            let (game, low) = (s.game.load(SeqCst), s.free.load(SeqCst) < w.keeps / 2);
            if has && (game || low) {
                give(shared);
                quiet = Some(Instant::now());
                waiting = if game { "a game is running: the card has all its memory" } else { "the card needs its memory itself" }.into();
                kept::happened(if game { "A game started: the card got its memory back" } else { "The card needed its memory, and got it back" }, &format!("{} GB of it was lent to the PC. What was on it is on the drive.", size.div_ceil(GB)), "info");
            } else if game || low {
                quiet = Some(Instant::now());
            }
            // The card's again once it's been quiet for a while.
            if !has && problem.is_none() && off_since.is_none() && opening.is_none() && quiet.is_some_and(|q| q.elapsed() > w.quiet) {
                opening = Some(take(w));
            }
            if let Some(r) = opening.as_ref().and_then(|o| o.try_recv().ok()) {
                opening = None;
                match r {
                    Ok((c, _)) if c.size >= size / 4 && problem.is_none() && off_since.is_none() && !game => {
                        *shared.next.lock().unwrap() = Some(Link::to(c, wake));
                        crate::ring(wake);
                        (quiet, waiting) = (None, String::new());
                    }
                    // (too little room, or no answer yet: later)
                    _ => quiet = Some(Instant::now()),
                }
            }
        }
        // Ending it: everything back first.
        let (stop, sleep) = (STOP.load(SeqCst), Path::new(ASLEEP).exists() || Path::new(OFF).exists());
        if (stop || sleep || problem.is_some()) && off.is_none() && Instant::now() >= next_off {
            off_since.get_or_insert(Instant::now());
            full = false;
            off = swapoff(dev);
        }
        if let Some(Ok(Some(s))) = off.as_mut().map(|c| c.try_wait()) {
            off = None;
            if swap_used(dev).is_none() {
                return if stop { End::Stop } else { End::Sleep };
            }
            // No room for it all: it goes on answering, and tries again.
            (full, next_off) = (!s.success(), Instant::now() + Duration::from_secs(if stop || sleep { 1 } else { 30 }));
        }
        if !stop && !sleep && problem.is_none() {
            off_since = None;
        }
        if stop {
            let most = if Path::new("/run/hearth/stopping").exists() { 12 } else { 75 };
            if off_since.is_some_and(|t| t.elapsed().as_secs() > most) {
                eprintln!("memory: not everything on the card's drive could go back in time");
                return End::Stop;
            }
        }
        let mut v = base.clone();
        let n = |x: &AtomicU64| json!(x.load(Relaxed));
        (v["onCard"], v["waiting"], v["givingBack"], v["full"]) = (json!(has), json!(waiting), json!(off.is_some()), json!(full));
        (v["fromCard"], v["fromDrive"], v["written"], v["why"]) = (n(&shared.from_card), n(&shared.from_drive), n(&shared.written), json!(problem));
        tell(&v);
    }
}

