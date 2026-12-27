//! The first moments of a start, before drivers, services or anything of the system's is used:
//!
//!  1. the data partition: made as big as the disk allows on a USB stick's first start (asked for by a file on its EFI
//!     partition, never on a disk that doesn't have it), checked and repaired (e2fsck), opened at /data;
//!  2. this start's updates from the Hearth Store (layers.rs) go on top of the slot, and hearth-init starts again from
//!     there, so every program, driver and library after this is the updated one;
//!  3. /etc with this PC's changes on top (etc.rs), and the logs, kept for the last few starts.
//!
//! Nothing here can stop the start: what doesn't work is said (and in /run/hearth/problems) and Hearth goes on
//! without it: without updates, or with your files in memory until the next start. The one exception is an update's
//! first try: if a part of it can't be used the PC restarts, which goes back to the one before.

use std::ffi::CString;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;

use crate::{etc, gpt, gpu, held, keep, layers, layout, slots};

/// Set for the second hearth-init, the one started from the updated system.
const SECOND: &str = "HEARTH_UPDATED_ROOT";

pub fn second() -> bool {
    std::env::var_os(SECOND).is_some()
}

type Say<'a> = &'a dyn Fn(&str);

fn c(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

pub fn mount(source: &str, target: &str, kind: &str, flags: libc::c_ulong, data: &str) -> std::io::Result<()> {
    let (s, t, k, d) = (c(source), c(target), c(kind), c(data));
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), k.as_ptr(), flags, if data.is_empty() { std::ptr::null() } else { d.as_ptr().cast() }) };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

pub fn problem(say: Say, text: &str) {
    say(text);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/hearth/problems") {
        let _ = writeln!(f, "{text}");
    }
}

/// Steps 1 and 2. Returns when there's nothing (more) to put on top; doesn't return when hearth-init starts again.
pub fn begin(say: Say) {
    if second() {
        return;
    }
    let _ = std::fs::create_dir_all("/run/hearth");
    if let Some(d) = slots::our_disk() {
        let _ = std::fs::write(slots::DISK_NOTE, d);
    }
    if let Some(esp) = slots::partition_named("HEARTH-ESP") {
        if let Err(e) = mount(&esp, "/boot/efi", "vfat", 0, "umask=0077") {
            problem(say, &format!("couldn't open the EFI partition {esp}: {e}"));
        }
    }
    // From the USB stick: this PC's own drives are locked before anything could open one.
    match keep::at_start(Path::new("/boot/efi"), crate::crash::mounted("/boot/efi")) {
        None => {}
        Some(Ok(done)) => {
            say("started from the USB stick: this PC's own drives and its start-up list are left as they are");
            for l in done {
                say(&l);
            }
        }
        Some(Err(why)) => stop_here(say, &why),
    }
    if let Some(dev) = slots::partition_named("HEARTH-DATA") {
        open_data(&dev, say);
    }
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let Some(entry) = slots::running(&cmdline) else { return };
    let system = Path::new(layers::SYSTEM);
    let (mut set, mut unreadable) = (layers::Set { entry: entry.clone(), slot: entry.clone(), title: String::new(), made: 0, layers: Vec::new() }, None);
    if entry.starts_with('g') {
        match layers::Set::read(system, &entry) {
            Ok(s) => set = s,
            Err(e) => unreadable = Some(e),
        }
    }
    let trying = entry.starts_with('g') && slots::read(Path::new("/boot/efi/hearth")).is_some_and(|s| s.trying.as_deref() == Some(entry.as_str()));
    // Nvidia's own driver, on a PC with a card it supports only (gpu.rs): the Store's when there's one, or the system's.
    let store = set.layers.iter().position(|l| l.id == "nvidia").map(|i| set.layers.remove(i));
    let nvidia = gpu::choose(store.as_ref(), &say);
    let done = match unreadable {
        Some(e) => Err(e),
        None if set.layers.is_empty() && nvidia.is_none() => return,
        None => put_on_top(&entry, &set, nvidia, trying, say),
    };
    if let Err(e) = done {
        gpu::not_on_top(&e);
        problem(say, &format!("the updates in {entry} can't be used: {e}"));
        if trying {
            say("going back to the Hearth before this update");
            restart_now();
        }
        say("Hearth starts without them (the Hearth Store can get them again)");
    }
}

fn restart_now() -> ! {
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_AUTOBOOT);
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// From the USB stick, when this PC's drives can't be kept safe: says so on the screen, and turns the PC off. Nothing was opened yet.
fn stop_here(say: Say, why: &str) -> ! {
    say(&format!("STOPPED: {why}"));
    let _ = Command::new("/bin/pkill").args(["-x", "hearth-splash"]).status();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let text = format!("\x1b[2J\x1b[H\r\n  Hearth stopped, to keep this PC's drives safe.\r\n\r\n  From the USB stick, Hearth locks every drive in the PC so nothing on them can change.\r\n  This time it couldn't: {why}.\r\n\r\n  Nothing on this PC was opened or changed.\r\n\r\n  The PC turns itself off in two minutes. You can also hold the power button now.\r\n  Take the stick out, and the PC starts as it always did.\r\n");
    for t in ["/dev/tty0", "/dev/console"] {
        let _ = std::fs::OpenOptions::new().write(true).open(t).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
    }
    std::thread::sleep(std::time::Duration::from_secs(120));
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_POWER_OFF);
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

// ------------------------------------------------------------------ the data partition

fn open_data(dev: &str, say: Say) {
    let grow = Path::new("/boot/efi/hearth/grow");
    if grow.exists() {
        match grow_partition(dev) {
            Ok(Some(mb)) => say(&format!("made room for your files: the data partition now reaches the end of this drive ({} GB)", mb / 1000)),
            Ok(None) => {}
            Err(e) => problem(say, &format!("couldn't use all of this drive for your files: {e}")),
        }
    }
    let opened = match held::says(dev, &Path::new("/boot/efi").join(held::NOTE)) {
        held::Says::Is(held::Kind::Ext4) => {
            repair(dev, say);
            mount(dev, "/data", "ext4", libc::MS_NOATIME, "").or_else(|e| {
                say(&format!("the data partition didn't open ({e}): looking for a fault in it"));
                let _ = Command::new("/bin/e2fsck").args(["-f", "-y", dev]).output();
                mount(dev, "/data", "ext4", libc::MS_NOATIME, "")
            })
        }
        held::Says::Unknown => Err(std::io::Error::other("it isn't clear what's on it, so nothing was tried on it")),
        says => open_btrfs(dev, says, say),
    };
    match opened {
        Ok(()) => {
            if grow.exists() {
                match grow_files(dev) {
                    Ok(()) => {
                        let _ = std::fs::remove_file(grow);
                    }
                    Err(e) => problem(say, &format!("couldn't make the data partition's files area bigger: {e}")),
                }
            }
        }
        // layout.rs says it and keeps your files in memory
        Err(e) => {
            tell(say, "closed", "your files' partition couldn't be opened, and nothing on it was changed. What you do now is only kept until the PC restarts. Start Hearth's USB stick and pick Recovery: it can copy your files off and look at what's wrong");
            say(&format!("{dev}: {e}"));
        }
    }
}

/// Trouble with people's files is told on the desktop too (SpaceWatch.qml, an ordinary notice): what kind it is, and the words.
fn tell(say: Say, what: &str, text: &str) {
    problem(say, text);
    let _ = std::fs::write(held::SAID, format!("{what}\n{text}\n"));
}

/// Btrfs, in the steps of held.rs. When it can only be read, it's opened beneath /data with what's changed kept in memory on top: everybody signs in
/// with their files there, and is told.
fn open_btrfs(dev: &str, says: held::Says, say: Say) -> std::io::Result<()> {
    let mut mend = || {
        let ok = Command::new(held::tool()).args(["rescue", "super-recover", "-y", dev]).output().is_ok_and(|o| matches!(o.status.code(), Some(0 | 2)));
        if !ok {
            say("the first block of your files' partition is damaged and couldn't be put right");
        }
        ok
    };
    let opened = held::open(says, &held::options(dev), &mut |flags, options| {
        if flags & libc::MS_RDONLY == 0 {
            return mount(dev, "/data", "btrfs", flags, options);
        }
        std::fs::create_dir_all(held::BENEATH)?;
        mount(dev, held::BENEATH, "btrfs", flags, options)
    }, &mut mend)?;
    let trouble = Path::new("/boot/efi").join(held::TROUBLE);
    if opened != held::Opened::ToRead && trouble.exists() {
        let _ = std::fs::remove_file(&trouble);
    }
    match opened {
        // (after a save, only the first block says where its log is; the copy doesn't)
        held::Opened::Whole if says == held::Says::Damaged => tell(say, "mended", "your files' partition had a damaged first block: it was put right from its copy. If the power went before this, what was saved in the last seconds may be missing"),
        held::Opened::Whole => {}
        held::Opened::Older => tell(say, "mended", "your files' partition had a fault in its newest records: it was opened as it was a moment before. What was saved in the last seconds before the PC went off may be missing"),
        held::Opened::ToRead => {
            let now = "/run/hearth/files-now";
            for d in ["upper", "work"] {
                std::fs::create_dir_all(format!("{now}/{d}"))?;
            }
            mount("hearth-files", "/data", "overlay", libc::MS_NOATIME, &format!("lowerdir={},upperdir={now}/upper,workdir={now}/work", held::BENEATH))?;
            let why = "your files' partition is damaged and can only be read: your files are all shown, but nothing you change or save now is kept when the PC turns off. Copy what matters to another drive, then start Hearth's USB stick and pick Recovery";
            let _ = std::fs::write(held::READ_ONLY, why);
            let _ = std::fs::write(&trouble, why);
            tell(say, "read", why);
            return Ok(());
        }
    }
    match held::make_room(Path::new("/data"), dev) {
        Ok(Some(l)) => problem(say, &l),
        Ok(None) => {}
        Err(e) => problem(say, &format!("your drive is full, and the room kept aside couldn't be used ({e}): delete something you don't need")),
    }
    Ok(())
}

/// e2fsck's quick look (the journal, and a full check only when the disk wasn't closed properly or it's due), and a
/// thorough repair when it asks for one.
fn repair(dev: &str, say: Say) {
    if !Path::new("/bin/e2fsck").exists() {
        return;
    }
    let run = |args: &[&str]| Command::new("/bin/e2fsck").args(args).arg(dev).output().ok().and_then(|o| o.status.code().map(|c| (c, String::from_utf8_lossy(&o.stdout).to_string())));
    match run(&["-p"]) {
        Some((0, _)) => {}
        Some((n, t)) if n & 4 == 0 && n < 8 => say(&format!("your files' partition was checked and put right: {}", t.lines().last().unwrap_or("").trim())),
        Some((n, _)) if n & 4 != 0 => {
            say("your files' partition needs a thorough repair: this can take a few minutes");
            match run(&["-f", "-y"]) {
                Some((n, _)) if n & 4 == 0 && n < 8 => say("your files' partition was repaired"),
                r => tell(say, "fault", &format!("your files' partition couldn't be repaired completely (e2fsck: {:?})", r.map(|r| r.0))),
            }
        }
        r => say(&format!("couldn't check your files' partition (e2fsck: {:?})", r.map(|r| r.0))),
    }
}

/// Makes the partition reach the end of the disk, when it's the last one. In MB, or None when there's nothing to do.
fn grow_partition(dev: &str) -> std::io::Result<Option<u64>> {
    let name = dev.trim_start_matches("/dev/");
    let number: u32 = std::fs::read_to_string(format!("/sys/class/block/{name}/partition"))?.trim().parse().map_err(|_| std::io::ErrorKind::InvalidData)?;
    let disk = slots::our_disk().ok_or(std::io::ErrorKind::NotFound)?;
    let f = std::fs::File::options().read(true).write(true).open(format!("/dev/{disk}"))?;
    let mut g = gpt::Gpt::read(&f)?;
    let Some(sectors) = g.grow_last(number) else { return Ok(None) };
    g.write(&f, false)?;
    if let Some(p) = g.parts().iter().find(|p| p.number == number) {
        gpt::tell_kernel(&f, gpt::Tell::Resize, g.sector, p)?;
    }
    Ok(Some(sectors * g.sector / 1_000_000))
}

/// Has ext4 use all of its partition (while it's open: the kernel does it). Only a USB stick asks for it, and a stick is always ext4.
fn grow_files(dev: &str) -> std::io::Result<()> {
    let name = dev.trim_start_matches("/dev/");
    let sectors: u64 = std::fs::read_to_string(format!("/sys/class/block/{name}/size"))?.trim().parse().map_err(|_| std::io::ErrorKind::InvalidData)?;
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    let d = std::fs::File::open("/data")?;
    if unsafe { libc::fstatfs(d.as_raw_fd(), &mut s) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let blocks: u64 = sectors * 512 / s.f_bsize as u64;
    // EXT4_IOC_RESIZE_FS
    if unsafe { libc::ioctl(d.as_raw_fd(), 0x4008_6610 as _, &blocks) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

// ------------------------------------------------------------------ the updates on top

/// Puts the set's layers on top of the slot and starts hearth-init again from there.
fn put_on_top(entry: &str, set: &layers::Set, nvidia: Option<gpu::Choice>, trying: bool, say: Say) -> Result<(), String> {
    let system = Path::new(layers::SYSTEM);
    let mut lower = Vec::new();
    // Right on the slot, under the updates. Whatever is wrong with it, it never stops an update or a start.
    if let Some(n) = nvidia {
        let at = "/run/hearth/l/nvidia";
        let open = || -> Result<(), String> {
            std::fs::create_dir_all(at).map_err(|e| e.to_string())?;
            let (_dev, path) = layers::loop_device(&n.file).map_err(|e| e.to_string())?;
            mount(&path, at, "squashfs", libc::MS_RDONLY, "").map_err(|e| format!("its part of the system doesn't open: {e}"))?;
            if !Path::new(at).join("lib/modules").join(gpu::release()).join("modules.dep").exists() {
                return Err("it's made for another kernel".into());
            }
            n.used().map_err(|e| format!("couldn't write down that it's being tried: {e}"))
        };
        match open() {
            Ok(()) => {
                say(&format!("graphics: {}: Nvidia's own driver {} on top", n.card, n.version));
                lower.push(at.to_string());
            }
            Err(e) => {
                problem(say, &format!("NVIDIA-FELL-BACK: {}: {e}; the open driver (nouveau) is used instead", n.card));
                n.not_used(&e);
            }
        }
    }
    for (i, l) in set.layers.iter().enumerate() {
        let at = format!("/run/hearth/l/{i}");
        let one = || -> Result<(), String> {
            let file = layers::check(system, l, trying)?;
            std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
            let (_dev, path) = layers::loop_device(&file).map_err(|e| format!("{}: {e}", l.name))?;
            mount(&path, &at, "squashfs", libc::MS_RDONLY, "").map_err(|e| format!("{} {} doesn't open: {e}", l.name, l.version))
        };
        match one() {
            Ok(()) => lower.push(at),
            // an update being tried is all or nothing; one that worked before goes on without the part that broke
            Err(e) if trying => return Err(e),
            Err(e) => problem(say, &format!("{e}: the copy Hearth came with is used")),
        }
    }
    if lower.is_empty() {
        return if set.layers.is_empty() { Ok(()) } else { Err("none of its parts can be used".into()) };
    }
    lower.reverse();
    lower.push("/".into());
    // /home is an empty folder of the slot's: the new root goes there, then takes the old one's place.
    let new = "/home";
    mount("hearth", new, "overlay", libc::MS_RDONLY, &format!("lowerdir={}", lower.join(":"))).map_err(|e| format!("couldn't put them on top: {e}"))?;
    if !Path::new(new).join("init").exists() {
        return Err("there's no hearth-init in it".into());
    }
    let names: Vec<String> = set.layers.iter().map(|l| format!("{} {}", l.name, l.version)).collect();
    if !names.is_empty() {
        say(&format!("updates from the Hearth Store on top ({entry}): {}", names.join(", ")));
    }
    for d in ["/data", "/boot/efi", "/tmp", "/dev", "/sys", "/proc", "/run"] {
        // one that isn't open (no data partition) has nothing to move
        if let Err(e) = mount(d, &format!("{new}{d}"), "", libc::MS_MOVE, "") {
            if d != "/data" && d != "/boot/efi" {
                return Err(format!("couldn't move {d}: {e}"));
            }
        }
    }
    std::env::set_current_dir(new).map_err(|e| e.to_string())?;
    mount(".", "/", "", libc::MS_MOVE, "").map_err(|e| format!("couldn't change over: {e}"))?;
    let dot = c(".");
    if unsafe { libc::chroot(dot.as_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let _ = std::env::set_current_dir("/");
    use std::os::unix::process::CommandExt;
    let e = Command::new("/init").args(std::env::args().skip(1)).env(SECOND, entry).exec();
    // Only when it couldn't be started: PID 1 goes on as it is, from the updated system.
    say(&format!("couldn't start the updated hearth-init: {e}"));
    Ok(())
}

// ------------------------------------------------------------------ /etc and the logs

/// Step 3, once /data is there (`kept`: on a disk, not in memory).
pub fn settle(kept: bool) -> Vec<String> {
    let mut said = Vec::new();
    let base = if kept { "/data/system/etc" } else { "/run/hearth/etc" };
    // Files that can only be read (held.rs): this PC's own settings lie beneath, and what's changed now is kept in memory. (What's in memory
    // on top of them is an overlay itself, and Linux doesn't put another one's changes on that.)
    let beneath = format!("{}/system/etc/upper", held::BENEATH);
    let to_read = kept && Path::new(held::READ_ONLY).exists();
    let base = if to_read { "/run/hearth/etc-now" } else { base };
    let lower = if to_read && Path::new(&beneath).is_dir() { format!("{beneath}:/etc") } else { "/etc".into() };
    let try_at = |base: &str, said: &mut Vec<String>| {
        said.extend(etc::prepare(Path::new("/etc"), Path::new(base)));
        mount("hearth-etc", "/etc", "overlay", 0, &format!("lowerdir={lower},upperdir={base}/upper,workdir={base}/work"))
    };
    if let Err(e) = try_at(base, &mut said) {
        said.push(format!("couldn't open this PC's own settings (/etc): {e}; changes to them last until the next start"));
        if let Err(e) = try_at("/run/hearth/etc-now", &mut said) {
            said.push(format!("/etc can't be changed at all this time: {e}"));
        }
    }
    // The PC's own number, the same at every start (made at the first).
    let id = Path::new(if kept { "/data/system/machine-id" } else { "/run/hearth/machine-id" });
    let whole = |t: &str| t.trim().len() == 32 && t.trim().bytes().all(|c| c.is_ascii_hexdigit());
    let text = std::fs::read_to_string(id).ok().filter(|t| whole(t)).unwrap_or_else(|| {
        let t = gpt::new_guid().map(|g| layers::hex(&g)).unwrap_or_default() + "\n";
        let _ = etc::replace(id, &t, 0o444);
        t
    });
    if whole(&text) {
        let _ = std::fs::write("/run/machine-id", text);
    }
    if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
        let h = h.trim();
        if !h.is_empty() && h.len() <= 63 {
            unsafe { libc::sethostname(h.as_ptr().cast(), h.len()) };
        }
    }
    if kept {
        said.extend(logs());
    }
    said
}

/// How many starts' logs are kept.
const STARTS: usize = 5;

/// /run/log on the data partition: /data/system/log/0 is this start's, 1 the one before... Not when the disk is
/// nearly full: then they're in memory as before.
fn logs() -> Vec<String> {
    let base = Path::new("/data/system/log");
    if layout::free_bytes("/data").is_some_and(|b| b < 200 << 20) {
        return vec!["the disk is nearly full: this start's logs are kept in memory only".into()];
    }
    let _ = std::fs::create_dir_all(base);
    let _ = std::fs::remove_dir_all(base.join((STARTS - 1).to_string()));
    for n in (0..STARTS - 1).rev() {
        let _ = std::fs::rename(base.join(n.to_string()), base.join((n + 1).to_string()));
    }
    let now = base.join("0");
    if let Err(e) = std::fs::create_dir_all(&now) {
        return vec![format!("couldn't keep this start's logs: {e}")];
    }
    for f in std::fs::read_dir("/run/log").into_iter().flatten().flatten() {
        let _ = std::fs::copy(f.path(), now.join(f.file_name()));
    }
    match mount("/data/system/log/0", "/run/log", "", libc::MS_BIND, "") {
        Ok(()) => Vec::new(),
        Err(e) => vec![format!("couldn't keep this start's logs: {e}")],
    }
}

// ------------------------------------------------------------------ started properly

/// Watches (in the background) for Hearth to be on the screen, and then makes this start count: a tried update is the
/// main one from then on. The sign-in screen or the desktop says so by making /run/hearth/started-ok.
pub fn confirm_when_up(entry: String, now: bool, say: impl Fn(&str) + Send + 'static) {
    // Kept with this start's logs, for Hearth Recovery (recovery.rs): which one started, and that it got to the screen.
    let _ = std::fs::write("/run/log/entry", format!("{entry}\n"));
    let watch = move || {
        let begun = std::time::Instant::now();
        let dir = Path::new("/boot/efi/hearth");
        let up = Path::new("/run/hearth/started-ok");
        let mut long = false;
        while !now && !up.exists() {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if !long && begun.elapsed() > std::time::Duration::from_secs(180) {
                long = true;
                // The main one that's been running this long isn't one that can't start; an update still has to show.
                if let Some(mut s) = slots::read(dir).filter(|s| s.trying.as_deref() != Some(entry.as_str()) && s.starts > 0) {
                    s.starts = 0;
                    let _ = slots::write(dir, &s);
                }
                say("nothing has said it's on the screen yet (/run/hearth/started-ok): an update being tried isn't kept until it does");
            }
        }
        gpu::came_up();
        let _ = std::fs::write("/run/log/up", "");
        for l in crate::loader::confirm(dir, &std::fs::read_to_string("/proc/cmdline").unwrap_or_default()) {
            say(&l);
        }
        let Some(mut state) = slots::read(dir) else {
            say("the slot state on the EFI partition can't be read; leaving it alone");
            return;
        };
        let fell = state.failed.clone();
        let (changed, said) = slots::started(&mut state, &entry);
        for l in said {
            say(&l);
        }
        let _ = std::fs::write("/run/hearth/start.json", serde_json::json!({"entry": entry, "main": state.good, "before": state.before, "fellBack": fell.filter(|_| state.failed.is_some())}).to_string());
        if changed {
            match slots::write(dir, &state) {
                Ok(()) => say(&format!("slot state now: {}", state.text().replace('\n', " ").trim())),
                Err(e) => say(&format!("couldn't keep the update: {e} (it'll be tried again)")),
            }
        }
    };
    if now {
        watch();
    } else {
        std::thread::spawn(watch);
    }
}
