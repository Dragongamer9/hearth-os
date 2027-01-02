//! Brackhorn's setup, started from a PC's own drive instead of a USB stick: the first program of a start that happens once.
//!
//! Hearth OS put two things on the drive: this start-up file (kernel, this program and the "frame": a USB stick's own picture without its
//! system) on its start-up partition, and the system beside its own files. This makes the stick again **in memory**, checks every byte of the
//! system by the number that's inside this start-up file, closes the drive, and starts Brackhorn from there exactly as from a stick. So all
//! that comes after it is what a stick does, and nothing it runs from is on the drive it changes.
//!
//! Here nothing on the drive is written, but one small file that says why, when it doesn't work. Then the PC starts again, and that start is
//! Hearth OS's: this one was asked for once (BootNext).
//! ../MOVE-FROM-DEBIAN.md, "Without a stick".

mod find;
mod frame;

use sha2::{Digest, Sha256};
use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;

/// On the start-up partition of Hearth OS.
const PLACE: &str = "EFI/brackhorn-setup";
const STICK: &str = "/mem/stick";

/// Into the kernel's log: the start-up screen stays quiet, and Brackhorn's own log has it later.
fn say(t: &str) {
    if let Ok(mut k) = File::options().write(true).open("/dev/kmsg") {
        let _ = k.write_all(format!("<5>[brackhorn-step] {t}\n").as_bytes());
    }
}

fn mount(from: &str, to: &str, kind: &str, flags: libc::c_ulong, data: &str) -> R<()> {
    let _ = std::fs::create_dir_all(to);
    let c = |s: &str| CString::new(s).unwrap_or_default();
    let (f, t, k, d) = (c(from), c(to), c(kind), c(data));
    match unsafe { libc::mount(f.as_ptr(), t.as_ptr(), k.as_ptr(), flags, d.as_ptr().cast()) } {
        0 => Ok(()),
        _ => Err(format!("{from} doesn't open: {}", std::io::Error::last_os_error())),
    }
}

fn close(at: &str) {
    let c = CString::new(at).unwrap_or_default();
    unsafe { libc::umount2(c.as_ptr(), 0) };
}

fn main() {
    for (from, to, kind, data) in [("proc", "/proc", "proc", ""), ("sys", "/sys", "sysfs", ""), ("dev", "/dev", "devtmpfs", "mode=0755"), ("mem", "/mem", "tmpfs", "size=90%,mode=0700")] {
        if let Err(e) = mount(from, to, kind, 0, data) {
            say(&e);
        }
    }
    let mut esp = None;
    let e = match go(&mut esp) {
        Ok(never) => match never {},
        Err(e) => e,
    };
    say(&format!("STEP-STOPPED: {e}"));
    tell(esp.as_deref(), &e);
    std::thread::sleep(Duration::from_secs(1));
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_AUTOBOOT);
    }
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// Why it didn't work, for Hearth OS to show.
fn tell(esp: Option<&Path>, why: &str) {
    let Some(dev) = esp else { return };
    close("/esp");
    if mount(&dev.display().to_string(), "/esp", "vfat", 0, "umask=0077,flush").is_ok() {
        let t = serde_json::json!({"ok": false, "at": "start", "why": why}).to_string();
        let _ = File::create(Path::new("/esp").join(PLACE).join("result.json")).and_then(|mut f| f.write_all(t.as_bytes()).and_then(|()| f.sync_all()));
        close("/esp");
    }
}

/// Looks again until it's there: a drive shows up a moment after the kernel starts.
fn wait<T>(what: &str, f: impl Fn() -> Option<T>) -> R<T> {
    let begun = Instant::now();
    loop {
        if let Some(t) = f() {
            return Ok(t);
        }
        if begun.elapsed() > Duration::from_secs(30) {
            return Err(format!("{what} wasn't found"));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn go(esp: &mut Option<PathBuf>) -> R<std::convert::Infallible> {
    let text = std::fs::read_to_string("/system.json").map_err(|e| format!("what belongs to this start can't be read: {e}"))?;
    let system: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let n = |k: &str| system[k].as_u64().ok_or(format!("this start doesn't say its system's {k}"));
    let (at, size, sum) = (n("at")?, n("size")?, system["sha256"].as_str().unwrap_or_default().to_string());

    // ---- what Hearth OS left
    let (dev, plan) = wait("what Hearth OS left for this start", || {
        find::partitions().into_iter().map(|p| Path::new("/dev").join(p)).filter(|d| find::is_fat(d)).find_map(|d| {
            mount(&d.display().to_string(), "/esp", "vfat", libc::MS_RDONLY, "").ok()?;
            let plan = std::fs::read(Path::new("/esp").join(PLACE).join("plan.json")).ok();
            close("/esp");
            Some((d, plan?))
        })
    })?;
    *esp = Some(dev);
    let plan: serde_json::Value = serde_json::from_slice(&plan).map_err(|_| "what Hearth OS left for this start can't be read".to_string())?;
    let (drive, files) = (plan["uuid"].as_str().unwrap_or_default().to_string(), plan["files"].as_array().cloned().unwrap_or_default());
    let files: Vec<String> = files.iter().filter_map(|f| f.as_str()).map(str::to_string).collect();
    if files.is_empty() || !files.iter().all(|f| find::inside(f)) {
        return Err("where the system is isn't said".into());
    }

    // ---- room
    let have = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.split_whitespace().next()?.parse::<u64>().ok())).unwrap_or(0) << 10;
    if have < size + (1200 << 20) {
        return Err(format!("this PC has {} MB of memory free and the setup needs {}", have >> 20, (size >> 20) + 1200));
    }

    // ---- the stick, in memory
    let stick = File::options().read(true).write(true).create(true).truncate(true).open(STICK).map_err(|e| e.to_string())?;
    let whole = frame::lay(File::open("/frame").map_err(|e| e.to_string())?, &stick).map_err(|e| format!("the setup can't be made ready: {e}"))?;
    let _ = std::fs::remove_file("/frame");
    if at.checked_add(size).is_none_or(|e| e > whole) {
        return Err("the system doesn't fit where it goes".into());
    }
    let from = wait("the drive Hearth OS is on", || find::partitions().into_iter().map(|p| Path::new("/dev").join(p)).find(|d| find::btrfs(d).is_some_and(|u| u == drive)))?;
    // (nologreplay: read-only really writes nothing then)
    mount(&from.display().to_string(), "/from", "btrfs", libc::MS_RDONLY, "subvolid=5,rescue=nologreplay")?;
    let begun = Instant::now();
    let r = bring(&files, &stick, at, size, &sum);
    close("/from");
    r?;
    say(&format!("the system is in memory, whole: {} MB in {:.1} s", size >> 20, begun.elapsed().as_secs_f32()));

    // ---- what the setup is told, on the stick's own start-up partition
    let l = loop_device(&stick)?;
    drop(stick);
    let part = |n: u32| PathBuf::from(format!("/dev/{l}p{n}"));
    wait("the setup's own partitions", || (part(1).exists() && part(2).exists()).then_some(()))?;
    mount(&part(1).display().to_string(), "/stick-esp", "vfat", 0, "")?;
    std::fs::write("/stick-esp/hearth/step.json", plan.to_string()).map_err(|e| format!("the plan can't be handed on: {e}"))?;
    close("/stick-esp");

    change_over(&part(2))
}

/// The system, from its pieces on the drive, into its place, and its number.
fn bring(files: &[String], to: &File, at: u64, size: u64, sum: &str) -> R<()> {
    let (mut h, mut done, mut b) = (Sha256::new(), 0u64, vec![0u8; 4 << 20]);
    for f in files {
        let mut r = File::open(Path::new("/from").join(f)).map_err(|e| format!("the download can't be opened: {e}"))?;
        loop {
            let n = r.read(&mut b).map_err(|e| format!("the download can't be read: {e}"))?;
            if n == 0 {
                break;
            }
            if done + n as u64 > size {
                return Err("the download is bigger than it should be".into());
            }
            h.update(&b[..n]);
            to.write_all_at(&b[..n], at + done).map_err(|e| format!("it doesn't fit in this PC's memory: {e}"))?;
            done += n as u64;
        }
    }
    let got: String = h.finalize().iter().map(|x| format!("{x:02x}")).collect();
    if done != size || got != sum {
        return Err("the download isn't what it should be: it was damaged or changed".into());
    }
    Ok(())
}

/// The file as a drive with partitions: its name ("loop0").
fn loop_device(f: &File) -> R<String> {
    let e = |t: &str| format!("{t}: {}", std::io::Error::last_os_error());
    let c = File::options().read(true).write(true).open("/dev/loop-control").map_err(|e| format!("a drive in memory can't be made: {e}"))?;
    // LOOP_CTL_GET_FREE
    let n = unsafe { libc::ioctl(c.as_raw_fd(), 0x4C82 as _) };
    if n < 0 {
        return Err(e("a drive in memory can't be made"));
    }
    let d = wait("the drive in memory", || File::options().read(true).write(true).open(format!("/dev/loop{n}")).ok())?;
    // struct loop_config: the file, the size of a block, loop_info64 (232 bytes; its flags at 52: partitions), 64 bytes for later
    let mut b = [0u8; 8 + 232 + 64];
    b[..4].copy_from_slice(&(f.as_raw_fd() as u32).to_ne_bytes());
    b[4..8].copy_from_slice(&512u32.to_ne_bytes());
    b[8 + 52..8 + 56].copy_from_slice(&8u32.to_ne_bytes());
    // LOOP_CONFIGURE
    if unsafe { libc::ioctl(d.as_raw_fd(), 0x4C0A as _, b.as_ptr()) } != 0 {
        return Err(e("the drive in memory can't be made"));
    }
    // (kept open for good: without partitions in use the kernel could let go of it)
    std::mem::forget(d);
    Ok(format!("loop{n}"))
}

/// The rest of this start is Brackhorn's own, from the drive in memory.
fn change_over(root: &Path) -> R<std::convert::Infallible> {
    const NEW: &str = "/new";
    mount(&root.display().to_string(), NEW, "squashfs", libc::MS_RDONLY, "")?;
    if !Path::new(NEW).join("init").exists() {
        return Err("the system in memory has no start".into());
    }
    let e = |t: &str| format!("{t}: {}", std::io::Error::last_os_error());
    mount("/dev", &format!("{NEW}/dev"), "", libc::MS_MOVE, "")?;
    for d in ["/proc", "/sys"] {
        close(d);
    }
    // What this start brought along isn't needed in memory any more. (The stick stays: the drive made of it holds it.)
    for f in ["/system.json", STICK] {
        let _ = std::fs::remove_file(f);
    }
    std::env::set_current_dir(NEW).map_err(|e| e.to_string())?;
    mount(".", "/", "", libc::MS_MOVE, "")?;
    if unsafe { libc::chroot(c".".as_ptr()) } != 0 {
        return Err(e("the system in memory can't be changed to"));
    }
    std::env::set_current_dir("/").map_err(|e| e.to_string())?;
    use std::os::unix::process::CommandExt;
    Err(format!("the system in memory didn't start: {}", std::process::Command::new("/init").exec()))
}
