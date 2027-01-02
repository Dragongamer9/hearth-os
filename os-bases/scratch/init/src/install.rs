//! Putting Hearth on a PC: what hearth-install does (its commands: src/bin/hearth-install.rs). The questions, the plan
//! and the progress lines are the Debian edition's (os/live/src/hearth-install), so Hearth's installer screens
//! (ui/installer.html through hearth-core, and the app here) work with either.
//!
//! What makes it safe:
//!  * the plan carries the drive's `id` (its model, serial number and size) as it was shown to the person; when the
//!    drive at that name isn't that one any more (another was plugged in), nothing is touched;
//!  * the drive Hearth is running from is never offered and never written to;
//!  * `whole` opens the drive for itself alone: with anything on it still in use, it stops before the first write;
//!  * `beside` only ever writes inside space no partition uses, and adds to the partition table without changing a
//!    byte of what's in it. It makes its own EFI partition: Windows' isn't touched. When it fails, its own partitions
//!    are taken out again.

use std::collections::BTreeMap;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::early::mount;
use crate::gpt::{self, Gpt, Part};
use crate::update::{copy_checked, copy_onto, stage};
use crate::{drives, keep, layers, layout, moving, slots};

const GIB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;
/// The smallest place Hearth goes on: drives sold as 32 GB, which hold 29 GiB or a little more (the owner, Dec 24: "Hearth
/// should not take more then 32gb"; his Chromebook's drive). The system is about 1.3 GB, twice.
pub const MIN: u64 = 28 * GIB;
/// A folder for each partition while installing.
pub(crate) const AT: &str = "/run/hearth/install";
/// The disk being installed on: hearth-drives leaves it alone while this is here.
pub const BUSY: &str = "/run/hearth/installing";

pub(crate) type R<T> = Result<T, String>;

pub(crate) fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn sys(disk: &str, f: &str) -> String {
    std::fs::read_to_string(format!("/sys/block/{disk}/{f}")).unwrap_or_default().trim().to_string()
}

// ------------------------------------------------------------------ the drives

/// What a drive calls itself. Built-in storage (eMMC) and SD cards say it in a file of their own.
pub(crate) fn model(disk: &str) -> String {
    ["device/model", "device/name"].iter().map(|f| sys(disk, f)).find(|s| !s.is_empty()).unwrap_or_default()
}

/// Never a place to put Hearth: not a drive, or one of the small ones inside built-in storage (mmcblk0boot0, mmcblk0rpmb).
pub(crate) fn not_a_drive(name: &str) -> bool {
    ["loop", "ram", "zram", "ublk", "sr", "dm-", "md", "fd", "mtdblock"].iter().any(|p| name.starts_with(p)) || name.contains("boot") || name.contains("rpmb")
}

/// What makes a drive the same drive: what it's called, its serial number and its size. One without a serial number (many USB
/// sticks and card readers), or with the same one as another drive that's plugged in, also by where it's plugged in and what
/// its first sectors hold: two that look the same are never mixed up.
pub(crate) fn id_of(disk: &str) -> String {
    let base = |d: &str| {
        let serial = ["device/serial", "serial", "device/wwid", "wwid"].iter().map(|f| sys(d, f)).find(|s| !s.is_empty()).unwrap_or_default();
        (format!("{}|{}|{}", model(d), serial, sys(d, "size")), serial.is_empty())
    };
    let (id, nameless) = base(disk);
    let twin = || std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).any(|d| d != disk && !not_a_drive(&d) && base(&d).0 == id);
    if !nameless && !twin() {
        return id;
    }
    let mut start = vec![0u8; 64 << 10];
    let n = File::open(format!("/dev/{disk}")).and_then(|f| f.read_at(&mut start, 0)).unwrap_or(0);
    let place = std::fs::canonicalize(format!("/sys/block/{disk}")).map(|p| p.display().to_string()).unwrap_or_default();
    format!("{id}|{place}|{:08x}", hearth_bootstate::crc32(&start[..n]))
}

fn transport(disk: &str) -> &'static str {
    let p = std::fs::canonicalize(format!("/sys/block/{disk}")).map(|p| p.display().to_string()).unwrap_or_default();
    match () {
        _ if p.contains("/usb") => "usb",
        _ if disk.starts_with("nvme") => "nvme",
        _ if disk.starts_with("mmcblk") => "mmc",
        _ if p.contains("/ata") => "sata",
        _ if p.contains("/virtio") => "virtio",
        _ => "",
    }
}

pub(crate) fn partitions(disk: &str) -> Vec<String> {
    let mut v: Vec<(u32, String)> = std::fs::read_dir(format!("/sys/block/{disk}"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((std::fs::read_to_string(e.path().join("partition")).ok()?.trim().parse().ok()?, e.file_name().to_string_lossy().to_string())))
        .collect();
    v.sort();
    v.into_iter().map(|p| p.1).collect()
}

/// What Hearth's new partitions are called until everything on them is there. An install that was stopped halfway (the power went)
/// leaves these: there has never been anything of anybody's on them, so the next one may take their place.
pub(crate) const UNFINISHED: &str = "HEARTH-UNFINISHED-";
const LABELS: [&str; 4] = ["HEARTH-ESP", "HEARTH-SYSTEM-A", "HEARTH-SYSTEM-B", "HEARTH-DATA"];

/// Takes what an unfinished install left out of a table (not yet on the disk). Which partitions they were.
fn without_unfinished(g: &mut Gpt) -> Vec<Part> {
    let left: Vec<Part> = g.parts().into_iter().filter(|p| p.name.starts_with(UNFINISHED)).collect();
    for p in &left {
        g.remove(p.number);
    }
    left
}

const WINDOWS_DATA: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";

/// Every drive Hearth could go on, for the installer's screens.
pub fn disks() -> Value {
    let ours = slots::our_disk();
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    let mut out = Vec::new();
    for d in names {
        if not_a_drive(&d) {
            continue;
        }
        let size = sys(&d, "size").parse::<u64>().unwrap_or(0) * 512;
        if size < 8 * GIB || (sys(&d, "ro") == "1" && !keep::locked(&d)) {
            continue;
        }
        let dev = format!("/dev/{d}");
        let table = File::open(&dev).ok().and_then(|f| Gpt::read(&f).ok());
        let parts: Vec<Value> = partitions(&d)
            .iter()
            .map(|p| {
                let number: u32 = sys(&d, &format!("{p}/partition")).parse().unwrap_or(0);
                let g = table.as_ref().and_then(|t| t.parts().into_iter().find(|x| x.number == number));
                let start = drives::read_start(&format!("/dev/{p}")).unwrap_or_default();
                let fs = if start.get(3..11) == Some(b"-FVE-FS-") { "BitLocker" } else { drives::probe(&start).map(|f| f.kind).unwrap_or("") };
                json!({"dev": format!("/dev/{p}"), "size": sys(&d, &format!("{p}/size")).parse::<u64>().unwrap_or(0) * 512, "fs": fs,
                    "type": g.as_ref().map(|g| g.kind.to_lowercase()).unwrap_or_default(), "partlabel": g.map(|g| g.name).unwrap_or_default()})
            })
            .collect();
        let windows = |p: &&Value| (p["fs"] == "ntfs3" || p["fs"] == "BitLocker") && p["size"].as_u64() > Some(30 * GIB) && (p["type"] == "" || p["type"] == WINDOWS_DATA.to_lowercase());
        let mut systems = Vec::new();
        if let Some(p) = parts.iter().find(windows) {
            systems.push(json!({"kind": "windows", "name": "Windows", "part": p["dev"]}));
        }
        if let Some(p) = parts.iter().find(|p| p["partlabel"] == "HEARTH-DATA") {
            systems.push(json!({"kind": "linux", "name": "Brackhorn", "part": p["dev"]}));
        } else if let Some(p) = parts.iter().filter(|p| (p["fs"] == "ext4" || p["fs"] == "btrfs") && !p["partlabel"].as_str().unwrap_or("").starts_with(UNFINISHED)).max_by_key(|p| p["size"].as_u64()) {
            systems.push(json!({"kind": "linux", "name": "Linux", "part": p["dev"]}));
        }
        let free = table.clone().and_then(|mut t| {
            without_unfinished(&mut t);
            t.free().first().map(|r| r.1 * t.sector)
        });
        let free = free.unwrap_or(0);
        let model = model(&d);
        out.push(json!({"dev": dev, "id": id_of(&d), "size": size, "model": if model.is_empty() { "Drive".to_string() } else { model }, "tran": transport(&d),
            "removable": sys(&d, "removable") == "1", "live": ours.as_deref() == Some(d.as_str()), "parts": parts, "windows": systems.iter().any(|s| s["kind"] == "windows"),
            "systems": systems, "tooSmall": size < MIN, "free": free, "beside": !table.as_ref().is_none_or(|t| t.parts().is_empty()) && free >= MIN}));
    }
    json!({"edition": "scratch", "offline": true, "efi": Path::new("/sys/firmware/efi").is_dir(), "secureBoot": secure_boot(), "needs": MIN, "disks": out})
}

pub(crate) fn secure_boot() -> bool {
    efivars();
    std::fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c").is_ok_and(|b| b.last() == Some(&1))
}

// ------------------------------------------------------------------ the plan

#[derive(Debug, Clone)]
pub struct Plan {
    pub whole: bool,
    pub disk: String,
    pub id: String,
    pub name: String,
    pub full: String,
    /// None: no password.
    password: Option<String>,
    pub host: String,
    pub timezone: String,
    pub layout: String,
    pub variant: String,
    pub signin: String,
    /// What the PC opens when it starts: "desktop" or "game" (empty: nobody was asked).
    pub start: String,
    pub look: Value,
    pub firmware: bool,
    pub kargs: Vec<String>,
    /// A PC that moves here from Hearth OS on Debian: its people and settings (moving.rs). Their folders stay where they are.
    pub from: Option<moving::Brought>,
}

const RESERVED: &str = "root bin daemon adm lp sync shutdown halt mail operator games ftp nobody liveuser admin system systemd dbus polkitd sddm gdm wheel users audio video input render kvm tty disk dialout plugdev sudo utmp sys cdrom sshd nogroup kmem mem floppy tape messagebus hearth";

pub fn check_plan(v: &Value) -> R<Plan> {
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let whole = match v["mode"].as_str() {
        Some("whole") => true,
        Some("beside") => false,
        _ => return Err("choose how to install: on the whole drive, or in its free space".into()),
    };
    let disk = s(&v["disk"]);
    if !disk.strip_prefix("/dev/").is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_alphanumeric())) {
        return Err("choose a drive".into());
    }
    let u = &v["user"];
    let name = s(&u["name"]);
    let first = |c: u8| c.is_ascii_lowercase() || c == b'_';
    if name.is_empty() || name.len() > 32 || !first(name.as_bytes()[0]) || !name.bytes().all(|c| first(c) || c.is_ascii_digit() || c == b'-') {
        return Err("the user name can only have small letters, numbers, - and _, and has to start with a letter".into());
    }
    if RESERVED.split(' ').any(|r| r == name) {
        return Err(format!("\"{name}\" is used by the system: pick another user name"));
    }
    let password = u["password"].as_str().filter(|p| !p.is_empty()).map(str::to_string);
    let none = u["nopassword"].as_bool().unwrap_or(false);
    if password.is_none() && !none {
        return Err("choose a password (or choose no password)".into());
    }
    if password.as_deref().is_some_and(|p| p.contains('\n')) {
        return Err("the password can't have a line break in it".into());
    }
    let mut host = s(&v["hostname"]).to_lowercase().replace('_', "-").trim_matches('-').to_string();
    if host.is_empty() {
        host = "brackhorn".into();
    }
    if host.len() > 63 || !host.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
        return Err("the device name can only have letters, numbers and -".into());
    }
    let word = |t: String, or: &str| if t.is_empty() { or.to_string() } else { t };
    let timezone = word(s(&v["timezone"]), "UTC");
    if timezone.contains("..") || timezone.starts_with('/') || !timezone.bytes().all(|c| c.is_ascii_alphanumeric() || b"_+/-".contains(&c)) {
        return Err("unknown time zone".into());
    }
    let (layout, variant) = (word(s(&v["keyboard"]["layout"]), "us"), s(&v["keyboard"]["variant"]));
    if !format!("{layout}{variant}").bytes().all(|c| c.is_ascii_alphanumeric() || b"_-,()".contains(&c)) {
        return Err("unknown keyboard".into());
    }
    let signin = if none { "auto".into() } else { Some(s(&v["signin"])).filter(|x| ["auto", "start", "always"].contains(&x.as_str())).unwrap_or("start".into()) };
    let kargs: Vec<String> = v["kargs"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|k| k.starts_with("console=") || k.starts_with("hearth.test") || *k == "hearth.desktop=before").map(str::to_string).collect();
    Ok(Plan {
        whole,
        disk,
        id: v["id"].as_str().unwrap_or("").into(),
        full: s(&u["full"]).replace([':', '\n', ','], " "),
        name,
        password,
        host,
        timezone,
        layout,
        variant,
        signin,
        start: Some(s(&v["start"])).filter(|x| ["desktop", "game"].contains(&x.as_str())).unwrap_or_default(),
        look: v["look"].clone(),
        firmware: v["firmware"].as_bool().unwrap_or(true),
        kargs,
        from: None,
    })
}

/// The least that's kept for your files.
pub const FILES: u64 = 16 * GIB;

/// How the space is divided, in bytes: the EFI partition, each system slot, and your files (the rest, `least` or more).
pub fn divide(room: u64, system: u64, least: u64) -> R<(u64, u64, u64)> {
    let esp = GIB;
    // room to grow: the slots are never made bigger later
    let slot = match room {
        r if r >= 120 * GIB => 12 * GIB,
        r if r >= 64 * GIB => 8 * GIB,
        _ => 4 * GIB,
    };
    if system * 3 / 2 > slot {
        return Err("the system is too big for its place on the drive".into());
    }
    let data = room.checked_sub(esp + 2 * slot + 4 * MIB).filter(|d| *d >= least).ok_or("there isn't room for Hearth: it needs at least 31 GB")?;
    Ok((esp, slot, data / MIB * MIB))
}

// ------------------------------------------------------------------ installing

pub(crate) struct Source {
    /// The running system's partition, how much of it is the system, and its start-up files.
    pub(crate) system: File,
    dev: String,
    pub(crate) size: u64,
    kernel: PathBuf,
    ucode: Option<PathBuf>,
    /// The system's number, when it has one (hearth-update's system_version).
    version: Option<String>,
    pub(crate) loader: PathBuf,
}

impl Source {
    /// A slot's own start-up files beside its start line: the kernel, the processors' fixes, and the system's number.
    pub(crate) fn put_boot(&self, dir: &Path) -> R<()> {
        crate::update::put_kernel(&self.kernel, dir)?;
        if let Some(u) = &self.ucode {
            copy_checked(u, &dir.join("ucode.img"))?;
        }
        match &self.version {
            Some(v) => crate::update::write_file(&dir.join("version"), format!("{v}\n").as_bytes()),
            None => {
                let _ = std::fs::remove_file(dir.join("version"));
                Ok(())
            }
        }
    }
}

/// What a slot is started with. `screen`: a test's words for where to say things.
pub(crate) fn start_line(screen: &str, id: &[u8; 16]) -> String {
    let screen = if screen.is_empty() { "console=tty0 quiet loglevel=3 vt.global_cursor_default=0" } else { screen };
    format!("{screen} root=PARTUUID={} rootfstype=squashfs ro rootwait init=/init panic=10", gpt::guid_text(id).to_lowercase())
}

/// What gets installed is what's running: the system on the USB stick (without Store updates on top, if it has any).
pub(crate) fn source() -> R<Source> {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let slot = cmdline.split_whitespace().find_map(|w| w.strip_prefix("hearth.slot=")).ok_or("Hearth didn't start from a disk, so there's nothing to copy")?;
    let dev = slots::partition_named(&format!("HEARTH-SYSTEM-{}", slot.to_uppercase())).ok_or("can't find the system on this drive")?;
    let system = File::open(&dev).map_err(e2s)?;
    let mut head = [0u8; 96];
    system.read_exact_at(&mut head, 0).map_err(e2s)?;
    let size = layers::squashfs_size(&head).ok_or("the system on this drive can't be read")?.next_multiple_of(4096);
    let esp = Path::new("/boot/efi");
    let kernel = esp.join(format!("hearth/{slot}/linux.efi"));
    let loader = esp.join("EFI/BOOT/BOOTX64.EFI");
    for f in [&kernel, &loader] {
        if !f.exists() {
            return Err(format!("{} is missing", f.display()));
        }
    }
    let ucode = Some(esp.join(format!("hearth/{slot}/ucode.img"))).filter(|u| u.exists());
    let version = crate::update::system_version(&esp.join("hearth"), slot);
    Ok(Source { system, dev, size, kernel, ucode, version, loader })
}

/// Closes everything open on a drive (hearth-drives opens what it finds). An error when something stays in use.
pub(crate) fn release(disk: &str) -> R<()> {
    let name = disk.trim_start_matches("/dev/");
    let mine: Vec<String> = partitions(name).iter().map(|p| format!("/dev/{p}")).chain([disk.to_string()]).collect();
    for _ in 0..3 {
        let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        let open: Vec<&str> = mounts.lines().filter(|l| mine.iter().any(|m| l.split(' ').next() == Some(m))).filter_map(|l| l.split(' ').nth(1)).collect();
        if open.is_empty() {
            return Ok(());
        }
        for at in open.iter().rev() {
            if let Ok(c) = std::ffi::CString::new(at.replace("\\040", " ")) {
                unsafe { libc::umount2(c.as_ptr(), 0) };
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("something on that drive is in use: close what's open from it and try again. Nothing was changed".into())
}

struct Places {
    esp: Part,
    a: Part,
    b: Part,
    data: Part,
    ids: [[u8; 16]; 4],
}

fn make_partitions(p: &Plan, system: u64) -> R<(Places, u64)> {
    let name = p.disk.trim_start_matches("/dev/");
    let mut o = File::options();
    o.read(true).write(true);
    if p.whole {
        // Refused by the kernel while anything on the drive is in use.
        o.custom_flags(libc::O_EXCL);
    }
    let f = o.open(&p.disk).map_err(|e| format!("can't open the drive ({e}). Nothing was changed"))?;
    let (sector, bytes) = gpt::geometry(&f).map_err(e2s)?;
    let mut g = if p.whole {
        Gpt::new(sector, bytes).map_err(e2s)?
    } else {
        Gpt::read(&f).map_err(|e| format!("the drive's partitions can't be read ({e}). Nothing was changed"))?
    };
    let left = without_unfinished(&mut g);
    let (start, n) = *g.free().first().ok_or("there's no free space on that drive. Nothing was changed")?;
    let (esp, slot, data) = divide(n * sector, system, if p.from.is_some() { moving::FILES } else { FILES }).map_err(|e| format!("{e}. Nothing was changed"))?;
    let ids = [gpt::new_guid(), gpt::new_guid(), gpt::new_guid(), gpt::new_guid()].map(|g| g.map_err(e2s));
    let [i0, i1, i2, i3] = ids;
    let ids = [i0?, i1?, i2?, i3?];
    let mut at = start;
    let mut parts = Vec::new();
    for (i, (label, size, kind)) in [("ESP", esp, gpt::ESP), ("A", slot, gpt::LINUX), ("B", slot, gpt::LINUX), ("DATA", data, gpt::LINUX)].into_iter().enumerate() {
        let sectors = size / sector;
        parts.push(g.add(at, sectors, kind, ids[i], &format!("{UNFINISHED}{label}")).map_err(e2s)?);
        at += sectors;
    }
    if p.whole {
        stage("disk", 1.0, "Erasing the drive");
        // The old table and file systems' marks at both ends go first, so nothing finds the old system any more.
        let zero = vec![0u8; MIB as usize];
        f.write_all_at(&zero, 0).map_err(|e| format!("the drive can't be written to: {e}"))?;
        f.write_all_at(&zero, bytes / MIB * MIB - MIB).map_err(e2s)?;
    } else {
        stage("disk", 1.0, "Making Brackhorn's partitions in the free space");
    }
    // Old marks where the new partitions start (that space is Hearth's now).
    for q in &parts {
        f.write_all_at(&vec![0u8; MIB as usize], q.first * sector).map_err(e2s)?;
    }
    g.write(&f, p.whole).map_err(|e| format!("the drive's partitions can't be written: {e}"))?;
    if p.whole {
        if gpt::reread(&f).is_err() {
            for n in partitions(name) {
                let number = sys(name, &format!("{n}/partition")).parse().unwrap_or(0);
                let _ = gpt::tell_kernel(&f, gpt::Tell::Remove, sector, &Part { number, ..parts[0].clone() });
            }
            for q in &parts {
                gpt::tell_kernel(&f, gpt::Tell::Add, sector, q).map_err(|e| format!("the new partitions can't be used yet ({e}): restart and try again"))?;
            }
        }
    } else {
        for q in &left {
            let _ = gpt::tell_kernel(&f, gpt::Tell::Remove, sector, q);
        }
        for q in &parts {
            if let Err(e) = gpt::tell_kernel(&f, gpt::Tell::Add, sector, q) {
                drop(f);
                take_out(p, &parts.iter().map(|q| q.number).collect::<Vec<_>>());
                return Err(format!("the new partitions can't be used ({e}). They were taken out again"));
            }
        }
    }
    drop(f);
    for q in &parts {
        if !gpt::wait_for(&gpt::part_dev(&p.disk, q.number)) {
            return Err("the new partitions didn't show up: restart and try again".into());
        }
    }
    let [esp, a, b, data]: [Part; 4] = parts.try_into().map_err(|_| "partitions")?;
    Ok((Places { esp, a, b, data, ids }, sector))
}

/// Takes partitions this install added out of the table again (`beside`, when it failed).
fn take_out(p: &Plan, numbers: &[u32]) {
    let Ok(f) = File::options().read(true).write(true).open(&p.disk) else { return };
    let Ok(mut g) = Gpt::read(&f) else { return };
    let ours: Vec<Part> = g.parts().into_iter().filter(|q| numbers.contains(&q.number) && q.name.starts_with("HEARTH-")).collect();
    for q in &ours {
        let _ = gpt::tell_kernel(&f, gpt::Tell::Remove, g.sector, q);
        g.remove(q.number);
    }
    let _ = g.write(&f, false);
}

/// Everything is there: the partitions get their own names, which is what Hearth finds them by.
fn finished(p: &Plan, at: &Places) -> R<()> {
    let f = File::options().read(true).write(true).open(&p.disk).map_err(e2s)?;
    let mut g = Gpt::read(&f).map_err(e2s)?;
    for (q, label) in [&at.esp, &at.a, &at.b, &at.data].into_iter().zip(LABELS) {
        g.rename(q.number, label);
    }
    g.write(&f, false).map_err(|e| format!("the drive's partitions can't be written: {e}"))
}

fn open_at(dev: &str, name: &str, kind: &str, data: &str) -> R<PathBuf> {
    let at = Path::new(AT).join(name);
    std::fs::create_dir_all(&at).map_err(e2s)?;
    mount(dev, &at.to_string_lossy(), kind, 0, data).map_err(|e| format!("can't open {dev}: {e}"))?;
    Ok(at)
}

pub(crate) fn close_all() {
    for n in ["esp", "data", "from"] {
        if let Ok(c) = std::ffi::CString::new(format!("{AT}/{n}")) {
            unsafe { libc::umount2(c.as_ptr(), 0) };
        }
    }
}

pub(crate) fn format_esp(dev: &str, sector: u64) -> R<()> {
    let f = File::options().read(true).write(true).open(dev).map_err(e2s)?;
    let (_, bytes) = gpt::geometry(&f).map_err(e2s)?;
    let mut b = fscommon::BufStream::new(f);
    let o = fatfs::FormatVolumeOptions::new()
        .fat_type(fatfs::FatType::Fat32)
        .bytes_per_sector(sector as u16)
        .bytes_per_cluster(4096)
        .total_sectors((bytes / sector) as u32)
        .volume_label(*b"HEARTH-ESP ");
    fatfs::format_volume(&mut b, o).map_err(|e| format!("the start-up partition can't be made: {e}"))?;
    std::io::Write::flush(&mut b).map_err(e2s)?;
    drop(b);
    File::open(dev).and_then(|f| f.sync_all()).map_err(e2s)
}

/// How the partition for your files is made. An SSD is told first that all of it is free; built-in storage (eMMC) and SD cards
/// aren't: many erase piece by piece when they're told, and "Preparing the drive" would stand still for a very long time.
fn ext4_options(disk: &str) -> Vec<&'static str> {
    let mut v = vec!["-t", "ext4", "-F", "-q", "-m", "1", "-L", "HEARTH-DATA"];
    if disk.starts_with("/dev/mmcblk") {
        v.extend(["-E", "nodiscard"]);
    }
    v
}

fn write(to: &Path, text: &str, mode: u32) -> R<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(e2s)?;
    }
    crate::etc::replace(to, text, mode).map_err(|e| format!("can't write {}: {e}", to.display()))
}

/// Somebody who gets an account on the new PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub full: String,
    pub uid: u32,
    pub gid: u32,
    /// shadow's part after the name: the hashed password, and how old it may get.
    pub secret: String,
    /// May change the system.
    pub admin: bool,
    /// The numbers their containers use, as "first:how many".
    pub sub: [String; 2],
}

/// The account files for the new PC, from the system's own (`etc`) and the plan: the image's placeholder person
/// becomes the person installing, in the same groups. (file name, text, permissions)
pub fn accounts(p: &Plan, hash: &str, etc: &BTreeMap<&str, String>, days: u64) -> Vec<(&'static str, String, u32)> {
    let sub = "524288:65536".to_string();
    accounts_of(&[Account { name: p.name.clone(), full: p.full.clone(), uid: 1000, gid: 1000, secret: format!("{hash}:{days}:0:99999:7:::"), admin: true, sub: [sub.clone(), sub] }], etc, days)
}

pub fn accounts_of(people: &[Account], etc: &BTreeMap<&str, String>, days: u64) -> Vec<(&'static str, String, u32)> {
    let get = |n: &str| etc.get(n).cloned().unwrap_or_default();
    let not_hearth = |l: &&str| l.split(':').next() != Some("hearth") && !l.is_empty();
    let shell = get("passwd").lines().find(|l| l.starts_with("hearth:")).and_then(|l| l.rsplit(':').next().map(str::to_string)).unwrap_or("/bin/sh".into());
    let mut passwd: Vec<String> = get("passwd").lines().filter(not_hearth).map(str::to_string).collect();
    passwd.extend(people.iter().map(|p| format!("{0}:x:{1}:{2}:{3}:/home/{0}:{shell}", p.name, p.uid, p.gid, p.full)));
    let mut wheel = false;
    let mut group: Vec<String> = get("group")
        .lines()
        .filter(not_hearth)
        .map(|l| {
            let mut f: Vec<&str> = l.split(':').collect();
            let mut m: Vec<&str> = f.get(3).map(|m| m.split(',').filter(|m| !m.is_empty()).collect()).unwrap_or_default();
            let (had, admins) = (m.contains(&"hearth"), f[0] == "wheel");
            m.retain(|x| *x != "hearth");
            m.extend(people.iter().filter(|p| if admins { p.admin } else { had }).map(|p| p.name.as_str()));
            wheel |= admins;
            let members = m.join(",");
            f.truncate(3);
            format!("{}:{members}", f.join(":"))
        })
        .collect();
    if !wheel {
        group.push(format!("wheel:x:10:{}", people.iter().filter(|p| p.admin).map(|p| p.name.as_str()).collect::<Vec<_>>().join(",")));
    }
    group.extend(people.iter().map(|p| format!("{}:x:{}:", p.name, p.gid)));
    let mut shadow: Vec<String> = get("shadow").lines().filter(not_hearth).map(str::to_string).collect();
    for l in &passwd {
        let n = l.split(':').next().unwrap_or("");
        if !people.iter().any(|p| p.name == n) && !shadow.iter().any(|s| s.split(':').next() == Some(n)) {
            shadow.push(format!("{n}:!*:{days}::::::"));
        }
    }
    shadow.extend(people.iter().map(|p| format!("{}:{}", p.name, p.secret)));
    let mut v = vec![("passwd", passwd.join("\n") + "\n", 0o644), ("group", group.join("\n") + "\n", 0o644), ("shadow", shadow.join("\n") + "\n", 0o600)];
    for (i, n) in ["subuid", "subgid"].into_iter().enumerate() {
        v.push((n, people.iter().map(|p| format!("{}:{}\n", p.name, p.sub[i])).collect(), 0o644));
    }
    v
}

fn password_hash(p: &str) -> R<String> {
    let params = sha_crypt::Sha512Params::new(sha_crypt::ROUNDS_DEFAULT).map_err(|_| "couldn't set the password")?;
    sha_crypt::sha512_simple(p, &params).map_err(|_| "couldn't set the password".into())
}

/// Everything on the data partition of a new Hearth: the person, their folder, and this PC's settings.
fn set_up(p: &Plan, src: &Source, data: &Path) -> R<()> {
    stage("user", 88.0, "Creating your account");
    let upper = data.join("system/etc/upper");
    std::fs::create_dir_all(&upper).map_err(e2s)?;
    // The system's own files, from the system itself (this USB stick's /etc may have been changed).
    let from = open_at(&src.dev, "from", "squashfs", "").or_else(|_| {
        mount(&src.dev, &format!("{AT}/from"), "squashfs", libc::MS_RDONLY, "").map(|_| Path::new(AT).join("from")).map_err(e2s)
    })?;
    let own: BTreeMap<&str, String> = ["passwd", "group", "shadow"].into_iter().map(|n| (n, std::fs::read_to_string(from.join("etc").join(n)).unwrap_or_default())).collect();
    if own["passwd"].is_empty() {
        return Err("the system's account files are missing".into());
    }
    let hash = match &p.password {
        Some(w) => password_hash(w)?,
        None => String::new(),
    };
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0);
    let files = match &p.from {
        Some(b) => b.accounts(&own, days)?,
        None => accounts(p, &hash, &own, days),
    };
    for (n, text, mode) in files {
        write(&upper.join(n), &text, mode)?;
    }
    write(&upper.join("hostname"), &format!("{}\n", p.host), 0o644)?;
    write(&upper.join("hosts"), &format!("127.0.0.1 localhost\n127.0.1.1 {}\n::1 localhost ip6-localhost\n", p.host), 0o644)?;
    write(&upper.join("timezone"), &format!("{}\n", p.timezone), 0o644)?;
    if !zone_known(&from.join("usr/share/zoneinfo"), &p.timezone) {
        return Err(format!("the system doesn't have the time zone {}", p.timezone));
    }
    std::os::unix::fs::symlink(format!("../usr/share/zoneinfo/{}", p.timezone), upper.join("localtime")).map_err(e2s)?;
    if let Some(b) = &p.from {
        // Their folders stay where they are, and nothing is made in them.
        b.put(data, &own["group"])?;
        return write(&data.join("system/install.json"), &(json!({"mode": "moved", "edition": "scratch", "disk": p.disk, "days": days}).to_string() + "\n"), 0o644);
    }
    write(&upper.join("default/keyboard"), &format!("XKBMODEL=\"pc105\"\nXKBLAYOUT=\"{}\"\nXKBVARIANT=\"{}\"\nXKBOPTIONS=\"\"\n", p.layout, p.variant), 0o644)?;
    write(&upper.join("hearth/signin.json"), &(json!({"mode": p.signin, "user": p.name}).to_string() + "\n"), 0o644)?;
    // The Wi-Fi networks joined here come along.
    let nets = Path::new("/etc/NetworkManager/system-connections");
    for e in std::fs::read_dir(nets).into_iter().flatten().flatten() {
        if let (true, Ok(text)) = (e.path().extension().is_some_and(|x| x == "nmconnection"), std::fs::read_to_string(e.path())) {
            write(&upper.join("NetworkManager/system-connections").join(e.file_name()), &text, 0o600)?;
        }
    }
    for d in ["NetworkManager", "NetworkManager/system-connections", "hearth", "default"] {
        if upper.join(d).is_dir() {
            let mode = if d.ends_with("connections") { 0o700 } else { 0o755 };
            let _ = std::fs::set_permissions(upper.join(d), std::fs::Permissions::from_mode(mode));
        }
    }
    // Your folder, and the look picked in the installer (Mantel's desktop.json; nothing when none was picked).
    let home = data.join("home").join(&p.name);
    layout::person_folders(&home);
    let mut look = look_changes(&p.look);
    if p.signin == "always" {
        look["lockOnWake"] = true.into();
    }
    if look.as_object().is_some_and(|m| !m.is_empty()) {
        write(&home.join(".local/share/nimbus/desktop.json"), &(serde_json::to_string_pretty(&look).unwrap_or_default() + "\n"), 0o644)?;
    }
    // What it opens with (nimbus-session reads it; Settings writes the same line), and Brackhorn Desktop in light, when that was picked:
    // the rest of its settings are its own (src/config.rs there fills in what a file doesn't say).
    if !p.start.is_empty() {
        write(&home.join(".config/nimbus/session.conf"), &format!("NIMBUS_START_MODE={}\n", p.start), 0o644)?;
    }
    if p.look["mode"] == "light" {
        write(&home.join(".config/brackhorn/config.toml"), "[appearance]\ndark = false\n", 0o644)?;
    }
    layout::own_all(&home, 1000, 1000);
    let _ = std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700));
    write(&data.join("system/install.json"), &(json!({"mode": if p.whole { "whole" } else { "beside" }, "edition": "scratch", "disk": p.disk, "days": days}).to_string() + "\n"), 0o644)
}

/// desktop.json's keys for a picked look (the Debian installer's look_changes).
pub fn look_changes(look: &Value) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(n) = look["name"].as_str().filter(|n| ["hearth", "steam", "gaming", "zen", "glass", "synthwave", "cabin", "console"].contains(n)) {
        m.insert("look".into(), n.into());
    }
    match look["mode"].as_str() {
        Some(x @ ("dark" | "light")) => drop(m.insert("mode".into(), x.into())),
        Some("auto") => drop(m.insert("sunset".into(), true.into())),
        _ => {}
    }
    Value::Object(m)
}

fn zone_known(zoneinfo: &Path, zone: &str) -> bool {
    std::fs::read(zoneinfo.join(zone)).is_ok_and(|b| b.starts_with(b"TZif"))
}

/// Runs the whole plan. The result, for the screens.
pub fn run(v: &Value) -> R<Value> {
    let p = check_plan(v)?;
    let name = p.disk.trim_start_matches("/dev/").to_string();
    if !Path::new("/sys/firmware/efi").is_dir() {
        return Err("this PC started in legacy (BIOS) mode: Brackhorn needs UEFI. Pick the USB stick's UEFI entry in the PC's boot menu".into());
    }
    if slots::our_disk().is_none() || slots::our_disk().as_deref() == Some(name.as_str()) {
        return Err("Brackhorn can't be installed on the drive it's running from".into());
    }
    if !Path::new(&format!("/sys/block/{name}")).is_dir() || p.id.is_empty() || p.id != id_of(&name) {
        return Err("that drive isn't the one you picked any more (was something plugged in or taken out?). Nothing was changed: pick it again".into());
    }
    let size = sys(&name, "size").parse::<u64>().unwrap_or(0) * 512;
    if size < MIN {
        return Err("that drive is too small: Hearth needs at least 31 GB".into());
    }
    // What's installed is what's running, so its time zones are here. Without this one the clock would quietly be in UTC.
    if !zone_known(Path::new("/usr/share/zoneinfo"), &p.timezone) {
        return Err(format!("this Hearth doesn't know the time zone {}. Nothing was changed: pick another one", p.timezone));
    }
    let src = source()?;
    let _ = std::fs::write(BUSY, &name);
    // Picked and confirmed: this drive, and no other, can be written to until it's done (keep.rs).
    let r = keep::Unlocked::new(&name).map_err(|e| format!("that drive can't be unlocked ({e}). Nothing was changed")).and_then(|_open| {
        let r = put_on(&p, &src);
        close_all();
        unsafe { libc::sync() };
        r
    });
    let _ = std::fs::remove_file(BUSY);
    r
}

/// Tells udev to leave the drive alone until this is dropped (a lock on the whole drive, systemd's own rule for it). Without
/// it udev reads the partition table again whenever the drive was written to, and the partitions' files are gone for a moment
/// just as they're needed.
pub(crate) fn hold(disk: &str) -> Option<File> {
    let f = File::open(disk).ok()?;
    for _ in 0..50 {
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Some(f);
        }
        // udev is looking at it right now
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    println!("log: the drive couldn't be held; going on");
    Some(f)
}

pub(crate) fn put_on(p: &Plan, src: &Source) -> R<Value> {
    // hearth-drives looks every second: give it the time to notice it's to leave this drive alone
    std::thread::sleep(std::time::Duration::from_millis(1500));
    release(&p.disk)?;
    let _held = hold(&p.disk);
    let (at, sector) = make_partitions(p, src.size)?;
    let r = fill(p, src, &at, sector);
    if r.is_err() && !p.whole {
        close_all();
        take_out(p, &[at.esp.number, at.a.number, at.b.number, at.data.number]);
    }
    r
}

fn fill(p: &Plan, src: &Source, at: &Places, sector: u64) -> R<Value> {
    let dev = |q: &Part| gpt::part_dev(&p.disk, q.number);
    stage("format", 4.0, "Preparing the drive");
    format_esp(&dev(&at.esp), sector)?;
    let out = Command::new("/bin/mke2fs")
        .args(ext4_options(&p.disk))
        .arg(dev(&at.data))
        .output()
        .map_err(|e| format!("the partition for your files can't be made: {e}"))?;
    if !out.status.success() {
        return Err(format!("the partition for your files can't be made: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    // Both slots get the system: from the first day there's one to go back to.
    let mut f = src.system.try_clone().map_err(e2s)?;
    for (i, (slot, q)) in [("a", &at.a), ("b", &at.b)].into_iter().enumerate() {
        let mut told = 0;
        copy_onto(&mut f, src.size, &dev(q), |done| {
            let pct = 8.0 + 38.0 * (i as f64 + done as f64 / src.size as f64);
            if pct as u32 != told {
                told = pct as u32;
                stage("download", pct, if slot == "a" { "Copying Brackhorn" } else { "Copying the spare Brackhorn" });
            }
        })?;
    }
    stage("boot", 84.0, "Setting up start-up");
    let esp = open_at(&dev(&at.esp), "esp", "vfat", "umask=0077")?;
    for d in ["EFI/BOOT", "EFI/Hearth", "hearth/a", "hearth/b"] {
        std::fs::create_dir_all(esp.join(d)).map_err(e2s)?;
    }
    copy_checked(&src.loader, &esp.join("EFI/BOOT/BOOTX64.EFI"))?;
    copy_checked(&src.loader, &esp.join("EFI/Hearth/hearth-boot.efi"))?;
    for (slot, id) in [("a", at.ids[1]), ("b", at.ids[2])] {
        let dir = esp.join("hearth").join(slot);
        src.put_boot(&dir)?;
        std::fs::write(dir.join("cmdline"), start_line(&p.kargs.join(" "), &id) + "\n").map_err(e2s)?;
    }
    let mut state = slots::State::new("a");
    state.before = Some("b".into());
    slots::write(&esp.join("hearth"), &state).map_err(e2s)?;
    let data = open_at(&dev(&at.data), "data", "ext4", "")?;
    set_up(p, src, &data)?;
    stage("finish", 95.0, "Finishing up");
    // Everything's on the drive itself before it's called finished.
    close_all();
    unsafe { libc::sync() };
    for q in [&at.esp, &at.a, &at.b, &at.data] {
        flush(&dev(q));
    }
    finished(p, at)?;
    // The PC still starts from the drive without its own entry (EFI/BOOT/BOOTX64.EFI is where firmware looks by itself).
    let entry = if p.firmware { boot_entry(&at.esp, &at.ids[0], sector, p.from.is_some()).map_err(|e| println!("log: the PC's start-up list wasn't changed: {e}")).is_ok() } else { false };
    unsafe { libc::sync() };
    stage("done", 100.0, "Brackhorn is installed");
    Ok(json!({"disk": p.disk, "user": p.name, "hostname": p.host, "entry": entry}))
}

// ------------------------------------------------------------------ the firmware's start-up list

const VARS: &str = "/sys/firmware/efi/efivars";
const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";

fn efivars() {
    if !Path::new(&format!("{VARS}/BootCurrent-{GLOBAL}")).exists() {
        let _ = mount("efivarfs", VARS, "efivarfs", 0, "");
    }
}

/// A firmware start-up entry (EFI_LOAD_OPTION) for a file on a partition.
pub fn load_option(title: &str, part: &Part, id: &[u8; 16], sector: u64, file: &str) -> Vec<u8> {
    let wide = |s: &str| s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
    let mut path = vec![4, 1, 42, 0];
    path.extend(part.number.to_le_bytes());
    path.extend(part.first.to_le_bytes());
    path.extend(part.sectors().to_le_bytes());
    path.extend(id);
    path.extend([2, 2]); // GPT, named by its GUID
    let _ = sector;
    let f = wide(file);
    path.extend([4, 4]);
    path.extend((f.len() as u16 + 4).to_le_bytes());
    path.extend(f);
    path.extend([0x7f, 0xff, 4, 0]);
    let mut b = 1u32.to_le_bytes().to_vec(); // active
    b.extend((path.len() as u16).to_le_bytes());
    b.extend(wide(title));
    b.extend(path);
    b
}

fn var(n: &str) -> String {
    format!("{VARS}/{n}-{GLOBAL}")
}

/// One of the firmware's own settings, without the kernel's four bytes in front. None: it doesn't have it.
pub(crate) fn firmware_get(n: &str) -> Option<Vec<u8>> {
    std::fs::read(var(n)).ok().filter(|b| b.len() > 4).map(|b| b[4..].to_vec())
}

pub(crate) fn firmware_set(n: &str, data: &[u8]) -> R<()> {
    let mut b = 7u32.to_le_bytes().to_vec(); // kept, and usable before and after the system starts
    b.extend(data);
    std::fs::write(var(n), b).map_err(|e| format!("{n}: {e}"))
}

pub(crate) fn firmware_forget(n: &str) {
    let _ = std::fs::remove_file(var(n));
}

/// The numbers of a list like BootOrder.
pub(crate) fn numbers(b: &[u8]) -> Vec<u16> {
    b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
}

pub(crate) fn boot_order() -> Vec<u16> {
    firmware_get("BootOrder").map(|b| numbers(&b)).unwrap_or_default()
}

pub(crate) fn set_boot_order(o: &[u16]) -> R<()> {
    firmware_set("BootOrder", &o.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>())
}

/// Opens the firmware's settings, to be changed.
pub(crate) fn firmware_open() -> R<()> {
    efivars();
    if keep::from_stick() {
        // read-only until now
        let c = std::ffi::CString::new(VARS).map_err(e2s)?;
        unsafe { libc::umount2(c.as_ptr(), 0) };
        mount("efivarfs", VARS, "efivarfs", 0, "").map_err(e2s)?;
    }
    Ok(())
}

/// The entries in the firmware's list that start something from the partition with this number (its GUID).
pub(crate) fn entries_on(id: &[u8; 16]) -> Vec<u16> {
    entries().into_iter().filter(|n| firmware_get(&format!("Boot{n:04X}")).is_some_and(|b| b.windows(16).any(|w| w == id))).collect()
}

/// The numbers of all its lines, also those that aren't in its order.
pub(crate) fn entries() -> Vec<u16> {
    efivars();
    let mut v: Vec<u16> = std::fs::read_dir(VARS)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().strip_suffix(GLOBAL)?.strip_prefix("Boot")?.trim_end_matches('-').to_string();
            (n.len() == 4).then(|| u16::from_str_radix(&n, 16).ok())?
        })
        .collect();
    v.sort();
    v
}

/// A new line in the firmware's list, not in its order yet: its number.
pub(crate) fn add_option(title: &str, esp: &Part, id: &[u8; 16], file: &str) -> R<u16> {
    let n = (0..=u16::MAX).find(|n| !Path::new(&var(&format!("Boot{n:04X}"))).exists()).ok_or("the list is full")?;
    firmware_set(&format!("Boot{n:04X}"), &load_option(title, esp, id, 512, file))?;
    Ok(n)
}

/// Adds "Brackhorn" to the firmware's list and puts it first; the other entries stay, in their order. `once`: it goes last, and only the
/// next start is Hearth's: what started first until now goes on doing so.
pub(crate) fn boot_entry(esp: &Part, id: &[u8; 16], sector: u64, once: bool) -> R<()> {
    firmware_open()?;
    let order = boot_order();
    let _ = sector;
    let n = add_option("Brackhorn", esp, id, "\\EFI\\Hearth\\hearth-boot.efi")?;
    let rest = order.into_iter().filter(|o| *o != n);
    if once {
        set_boot_order(&rest.chain([n]).collect::<Vec<_>>())?;
        return firmware_set("BootNext", &n.to_le_bytes());
    }
    set_boot_order(&std::iter::once(n).chain(rest).collect::<Vec<_>>())
}

/// Has the drive's own cache written out, for a restart right after.
pub fn flush(dev: &str) {
    if let Ok(f) = File::open(dev) {
        unsafe { libc::fsync(f.as_raw_fd()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Value {
        json!({"mode": "whole", "disk": "/dev/nvme0n1", "id": "x", "user": {"name": "sam", "full": "Sam: Smith", "password": "pw"}, "hostname": "Sams_PC", "timezone": "America/Chicago"})
    }

    #[test]
    fn plans_are_checked() {
        let p = check_plan(&plan()).unwrap();
        assert_eq!((p.host.as_str(), p.full.as_str(), p.signin.as_str(), p.layout.as_str()), ("sams-pc", "Sam  Smith", "start", "us"));
        for (at, v) in [("/mode", json!("reuse")), ("/disk", json!("/dev/../sda")), ("/disk", json!("")), ("/user/name", json!("Sam")), ("/user/name", json!("root")), ("/user/password", json!("")), ("/user/password", json!("a\nb")), ("/timezone", json!("../../etc/shadow")), ("/hostname", json!("a b"))] {
            let mut x = plan();
            *x.pointer_mut(at).unwrap() = v.clone();
            assert!(check_plan(&x).is_err(), "{at} {v}");
        }
        let mut x = plan();
        x["user"] = json!({"name": "sam", "nopassword": true});
        x["kargs"] = json!(["console=ttyS0", "init=/bin/sh"]);
        let p = check_plan(&x).unwrap();
        assert_eq!((p.signin.as_str(), p.kargs.len()), ("auto", 1));
        assert_eq!(p.start, "", "nobody was asked what it opens with");
        x["start"] = "game".into();
        assert_eq!(check_plan(&x).unwrap().start, "game");
        x["start"] = "$(reboot)".into();
        assert_eq!(check_plan(&x).unwrap().start, "");
    }

    #[test]
    fn the_space_is_divided_with_room_to_grow() {
        let (e, s, d) = divide(1000 * GIB, 2 * GIB, FILES).unwrap();
        assert_eq!((e, s), (GIB, 12 * GIB));
        assert!(d > 970 * GIB && e + 2 * s + d < 1000 * GIB);
        assert_eq!(divide(64 * GIB, 2 * GIB, FILES).unwrap().1, 8 * GIB);
        // a drive sold as 32 GB (this many bytes on real ones), and the smallest place allowed
        let (_, s, d) = divide(31_268_536_320, 1300 * MIB, FILES).unwrap();
        assert!(s == 4 * GIB && d > 20 * GIB, "{d}");
        assert!(divide(MIN, 1300 * MIB, FILES).unwrap().2 > 18 * GIB);
        assert!(divide(24 * GIB, 1300 * MIB, FILES).is_err());
        assert!(divide(MIN, 3 * GIB, FILES).is_err());
        assert!(divide(100 * GIB, 7 * GIB, FILES).is_err());
    }

    #[test]
    fn the_person_takes_the_placeholders_place() {
        let p = check_plan(&plan()).unwrap();
        let etc = BTreeMap::from([("passwd", "root:x:0:0:root:/root:/bin/sh\nhearth:x:1000:1000:Hearth:/home/hearth:/bin/bash\n".to_string()), ("group", "root:x:0:\nwheel:x:10:hearth\nvideo:x:44:hearth\nhearth:x:1000:\n".to_string()), ("shadow", String::new())]);
        let v = accounts(&p, "$6$salt$hash", &etc, 20000);
        let get = |n: &str| v.iter().find(|x| x.0 == n).unwrap().1.clone();
        assert!(get("passwd").ends_with("sam:x:1000:1000:Sam  Smith:/home/sam:/bin/bash\n"));
        assert_eq!(get("group"), "root:x:0:\nwheel:x:10:sam\nvideo:x:44:sam\nsam:x:1000:\n");
        assert_eq!(get("shadow"), "root:!*:20000::::::\nsam:$6$salt$hash:20000:0:99999:7:::\n");
        assert!(!v.iter().any(|x| x.1.contains("hearth")));
    }

    #[test]
    fn passwords_are_hashed_the_way_linux_reads_them() {
        let h = password_hash("correct horse").unwrap();
        assert!(h.starts_with("$6$") && !h.contains("horse"), "{h}");
        assert!(sha_crypt::sha512_check("correct horse", &h).is_ok());
    }

    #[test]
    fn the_firmware_entry_names_the_partition_and_the_file() {
        let part = Part { number: 5, kind: String::new(), id: String::new(), first: 2048, last: 4095, name: String::new() };
        let b = load_option("Brackhorn", &part, &[9; 16], 512, "\\EFI\\x.efi");
        assert_eq!(b[0], 1);
        let path_len = u16::from_le_bytes([b[4], b[5]]) as usize;
        let path = &b[b.len() - path_len..];
        assert_eq!(&path[..8], [4, 1, 42, 0, 5, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(path[16..24].try_into().unwrap()), 2048);
        assert_eq!(&path[path.len() - 4..], [0x7f, 0xff, 4, 0]);
    }

    #[test]
    fn the_start_up_partition_is_one_the_kernel_can_read() {
        let p = std::env::temp_dir().join(format!("hearth-esp-{}", std::process::id()));
        File::create(&p).unwrap().set_len(GIB).unwrap();
        format_esp(p.to_str().unwrap(), 512).unwrap();
        let start = drives::read_start(p.to_str().unwrap()).unwrap();
        assert_eq!(drives::probe(&start).unwrap().kind, "vfat");
        // the build machine's own checker finds nothing wrong
        if let Ok(o) = Command::new("fsck.vfat").args(["-n", p.to_str().unwrap()]).output() {
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
        }
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn built_in_storage_is_a_drive_and_its_small_parts_are_not() {
        assert!(!not_a_drive("mmcblk0") && !not_a_drive("nvme0n1") && !not_a_drive("sda"));
        assert!(not_a_drive("mmcblk0boot0") && not_a_drive("mmcblk0boot1") && not_a_drive("mmcblk0rpmb") && not_a_drive("loop0"));
        assert_eq!((gpt::part_dev("/dev/mmcblk0", 1), gpt::part_dev("/dev/sda", 1)), ("/dev/mmcblk0p1".to_string(), "/dev/sda1".to_string()));
        let mut x = plan();
        x["disk"] = json!("/dev/mmcblk0");
        assert_eq!(check_plan(&x).unwrap().disk, "/dev/mmcblk0");
        assert!(ext4_options("/dev/mmcblk0").contains(&"nodiscard") && !ext4_options("/dev/nvme0n1").contains(&"nodiscard"));
    }

    #[test]
    fn a_time_zone_is_one_with_its_data() {
        let d = std::env::temp_dir().join(format!("hearth-zones-{}", std::process::id()));
        std::fs::create_dir_all(d.join("America")).unwrap();
        std::fs::write(d.join("America/Chicago"), b"TZif2...").unwrap();
        std::fs::write(d.join("zone.tab"), "US").unwrap();
        assert!(zone_known(&d, "America/Chicago"));
        assert!(!zone_known(&d, "America/Nowhere") && !zone_known(&d, "America") && !zone_known(&d, "zone.tab"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn looks_are_only_known_ones() {
        assert_eq!(look_changes(&json!({"name": "glass", "mode": "auto"})), json!({"look": "glass", "sunset": true}));
        assert_eq!(look_changes(&json!({"name": "../x", "mode": 5})), json!({}));
    }
}
