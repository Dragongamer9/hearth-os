//! Formatting, renaming, checking and erasing drives (UDisks2's Block.Format, PartitionTable, Partition, Filesystem), for
//! sticks, cards and spare drives. **The drive Hearth runs from is refused here**, whoever asks and whatever they say
//! (guard): worked out from what's really open and what the PC started from, right before each step that writes. The tools
//! (mkfs, sfdisk...) are run with lists of words, never a shell, and open a drive for themselves alone, so one that's in use says so.

use crate::store;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

type R<T> = Result<T, String>;

/// What a PC looks like to the guard (tests make one up).
#[derive(Default, Debug)]
pub struct Pc {
    /// every device: (name, its disk, its partition's name, its partition's uuid)
    pub devices: Vec<(String, String, String, String)>,
    /// (device number's name, where it's open)
    pub open: Vec<(String, String)>,
    /// built on another (dm-0 on sda3): (the one on top, the one under it)
    pub on_top: Vec<(String, String)>,
    pub swap: Vec<String>,
    pub cmdline: String,
}

impl Pc {
    pub fn now() -> Pc {
        let mut pc = Pc { cmdline: store::read(Path::new("/proc/cmdline")), ..Default::default() };
        let mounts = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        for e in std::fs::read_dir("/sys/class/block").into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let real = std::fs::canonicalize(e.path()).unwrap_or_default();
            let part = real.join("partition").exists();
            let disk = if part { real.parent().and_then(|p| p.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default() } else { n.clone() };
            let u = store::pairs(&store::read(&real.join("uevent")));
            let g = |k: &str| u.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
            pc.devices.push((n.clone(), disk, g("PARTNAME"), g("PARTUUID")));
            for at in crate::drives::mounted_at(&mounts, &store::read(&real.join("dev")), &hearth_init::drives::btrfs_with(&n)) {
                pc.open.push((n.clone(), at));
            }
            for s in std::fs::read_dir(real.join("slaves")).into_iter().flatten().flatten() {
                pc.on_top.push((n.clone(), s.file_name().to_string_lossy().to_string()));
            }
            // A file on a disk shown as one (Hearth started from an image on it).
            if let Some(d) = Some(store::read(&real.join("loop/backing_file"))).filter(|f| !f.is_empty()) {
                pc.on_top.push((n, format!("file:{d}")));
            }
        }
        pc.swap = store::read(Path::new("/proc/swaps")).lines().skip(1).filter_map(|l| l.split_whitespace().next()).map(|d| d.trim_start_matches("/dev/").to_string()).collect();
        pc
    }

    fn disk_of(&self, dev: &str) -> Option<&str> {
        self.devices.iter().find(|d| d.0 == dev).map(|d| d.1.as_str())
    }

    /// The disks Hearth runs from, or uses: whatever's open anywhere but where drives open for people, what it started from,
    /// swap, and what those stand on.
    pub fn hearths(&self) -> BTreeSet<String> {
        let for_people = |at: &str| ["/run/media/", "/media/", "/mnt/", "/var/mnt/"].iter().any(|p| at.starts_with(p));
        let mut used: BTreeSet<String> = self.open.iter().filter(|(_, at)| !for_people(at)).map(|(d, _)| d.clone()).chain(self.swap.iter().cloned()).collect();
        let started = self.cmdline.split_whitespace().find_map(|w| w.strip_prefix("root=PARTUUID=")).unwrap_or("-");
        used.extend(self.devices.iter().filter(|d| !d.3.is_empty() && d.3.eq_ignore_ascii_case(started)).map(|d| d.0.clone()));
        let named: Vec<&(String, String, String, String)> = self.devices.iter().filter(|d| d.2.starts_with("HEARTH-")).collect();
        // Can't tell which of the Hearth disks this one runs from (started from memory): none of them is touched.
        if !named.iter().any(|d| used.contains(&d.0)) {
            used.extend(named.iter().map(|d| d.0.clone()));
        }
        // What they stand on, as deep as it goes.
        loop {
            let more: Vec<String> = self.on_top.iter().filter(|(t, _)| used.contains(t) || used.iter().any(|u| self.disk_of(u) == Some(t))).filter_map(|(_, under)| {
                if let Some(f) = under.strip_prefix("file:") {
                    // the deepest place that's open holds the file
                    self.open.iter().filter(|(_, at)| f.starts_with(at.as_str())).max_by_key(|(_, at)| at.len()).map(|(d, _)| d.clone())
                } else { Some(under.clone()) }
            }).filter(|u| !used.contains(u)).collect();
            if more.is_empty() {
                break;
            }
            used.extend(more);
        }
        used.iter().filter_map(|d| self.disk_of(d)).map(str::to_string).collect()
    }

    /// May this disk (or the one a partition is on) be changed?
    pub fn guard(&self, dev: &str) -> R<String> {
        let disk = self.disk_of(dev).ok_or(format!("/dev/{dev} isn't there any more"))?.to_string();
        if disk.is_empty() || self.hearths().contains(&disk) {
            return Err("Hearth runs from this drive, so it can't be erased or changed here. Nothing was changed.".into());
        }
        if hearth_init::keep::locked(&disk) {
            return Err("Hearth is running from the USB stick, so this PC's own drives can't be changed. Nothing was changed.".into());
        }
        if ["loop", "ram", "zram", "ublk", "dm-", "md", "sr"].iter().any(|p| disk.starts_with(p)) {
            return Err("Only a real drive can be formatted. Nothing was changed.".into());
        }
        Ok(disk)
    }
}

/// While something is being done to a disk hearth-drives leaves it alone (init/src/drives.rs: BUSY).
pub struct Busy(String);
impl Busy {
    pub fn new(disk: &str) -> R<Busy> {
        let f = Path::new(hearth_init::drives::BUSY);
        let now = std::fs::read_to_string(f).unwrap_or_default();
        if now.lines().any(|l| l == disk) {
            return Err("Something is being done to this drive already.".into());
        }
        std::fs::write(f, format!("{now}{disk}\n")).map_err(|e| e.to_string())?;
        // hearth-drives looks once a second: let what it's doing now end.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        Ok(Busy(disk.into()))
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        let f = Path::new(hearth_init::drives::BUSY);
        let left: String = std::fs::read_to_string(f).unwrap_or_default().lines().filter(|l| *l != self.0).map(|l| format!("{l}\n")).collect();
        let _ = std::fs::write(f, left);
    }
}

/// Runs a tool; what it said, or why it didn't work. `input`: typed into it.
fn run(words: &[&str], input: &str) -> R<(i32, String)> {
    let program = format!("/bin/{}", words[0]);
    if !Path::new(&program).exists() {
        return Err(format!("{} isn't on this system", words[0]));
    }
    let mut c = Command::new(program).args(&words[1..]).env("LC_ALL", "C").env("PATH", "/bin").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = c.stdin.take() {
        use std::io::Write;
        let _ = i.write_all(input.as_bytes());
    }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    Ok((o.status.code().unwrap_or(-1), said))
}

fn must(words: &[&str], input: &str) -> R<()> {
    let (code, said) = run(words, input)?;
    println!("{}: {code}", words.join(" "));
    if code == 0 { Ok(()) } else { Err(format!("{} said: {}", words[0], said.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("no"))) }
}

/// A name for a drive the file system can keep.
pub fn label(fs: &str, l: &str) -> R<String> {
    let most = match fs { "vfat" => 11, "exfat" => 15, "ext4" => 16, "ntfs" => 32, "btrfs" => 200, _ => 0 };
    if l.chars().count() > most || (fs == "ext4" && l.len() > 16) {
        return Err(format!("that name is too long ({most} letters at most)"));
    }
    if l.starts_with('-') || l.chars().any(|c| c.is_control() || (fs != "ext4" && fs != "btrfs" && "\"*/:<>?\\|+,.;=[]".contains(c)) || c == '/') {
        return Err("that name has a letter a drive's name can't have".into());
    }
    if fs == "vfat" && !l.is_ascii() {
        return Err("a FAT32 drive's name is plain letters and numbers".into());
    }
    Ok(if fs == "vfat" { l.to_uppercase() } else { l.to_string() })
}

/// The words that make a file system (quick), or None: not one Hearth makes.
pub fn make(fs: &str, dev: &str, label: &str, owner: (u32, u32)) -> Option<Vec<String>> {
    let own = format!("root_owner={}:{}", owner.0, owner.1);
    let mut w: Vec<&str> = match fs {
        // "I", "-F": the whole of a stick without a partition table is all right too
        "vfat" => vec!["mkfs.fat", "-F", "32", "-I"],
        "exfat" => vec!["mkfs.exfat"],
        "ntfs" => vec!["mkntfs", "-Q", "-F"],
        "ext4" => vec!["mke2fs", "-t", "ext4", "-F", "-q", "-m", "0", "-E", &own],
        "btrfs" => vec!["mkfs.btrfs", "-f", "-q"],
        _ => return None,
    };
    if !label.is_empty() {
        w.extend([if fs == "vfat" { "-n" } else { "-L" }, label]);
    }
    w.push(dev);
    Some(w.into_iter().map(str::to_string).collect())
}

pub fn can_make(fs: &str) -> (bool, String) {
    match make(fs, "", "", (0, 0)) {
        Some(w) if Path::new("/bin").join(&w[0]).exists() => (true, String::new()),
        Some(w) => (false, w[0].clone()),
        None => (false, String::new()),
    }
}

/// The device's own words: the kernel reads the partitions again and udev has caught up.
fn settle(disk: &str) {
    let _ = run(&["blockdev", "--rereadpt", &format!("/dev/{disk}")], "");
    let _ = run(&["udevadm", "settle", "--timeout=10"], "");
}

/// Everything on `disk` closed (only where people's drives open; the guard has passed).
fn close(disk: &str, only: Option<&str>) -> R<()> {
    let pc = Pc::now();
    for (d, at) in pc.open.iter().rev() {
        if pc.disk_of(d) == Some(disk) && only.is_none_or(|o| o == d) {
            let c = std::ffi::CString::new(at.as_str()).map_err(|e| e.to_string())?;
            if unsafe { libc::umount2(c.as_ptr(), 0) } != 0 {
                return Err(format!("target is busy: a program still has a file open on it ({at})"));
            }
            let _ = std::fs::remove_dir(at);
        }
    }
    Ok(())
}

fn zeros(dev: &str) -> R<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_EXCL).open(dev).map_err(|e| e.to_string())?;
    let b = vec![0u8; 4 << 20];
    loop {
        match f.write(&b) {
            Ok(0) => break,
            Ok(_) => {}
            // The end of the drive.
            Err(e) if e.raw_os_error() == Some(libc::ENOSPC) => break,
            Err(e) => return Err(format!("writing zeros: {e}")),
        }
    }
    f.sync_all().map_err(|e| e.to_string())
}

/// A new Btrfs drive's top folder becomes its person's (its tool has no word for that): opened out of sight for a moment.
fn give(dev: &str, owner: (u32, u32)) -> R<()> {
    let c = |s: &str| std::ffi::CString::new(s).map_err(|e| e.to_string());
    let at = format!("/run/hearth/new-drive-{}", std::process::id());
    std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
    let (d, a, k) = (c(dev)?, c(&at)?, c("btrfs")?);
    let mut r = Ok(());
    unsafe {
        if libc::mount(d.as_ptr(), a.as_ptr(), k.as_ptr(), libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC, std::ptr::null()) != 0 {
            r = Err(format!("the new drive didn't open: {}", std::io::Error::last_os_error()));
        } else {
            if libc::chown(a.as_ptr(), owner.0, owner.1) != 0 {
                r = Err(std::io::Error::last_os_error().to_string());
            }
            if libc::umount2(a.as_ptr(), 0) != 0 {
                r = Err(std::io::Error::last_os_error().to_string());
            }
        }
    }
    let _ = std::fs::remove_dir(&at);
    r
}

pub struct Wish<'a> {
    pub fs: &'a str,
    pub label: &'a str,
    pub zero: bool,
    pub owner: (u32, u32),
}

/// Makes a file system on a device (its partition stays), or on a whole disk a new empty partition table (gpt, dos, empty).
pub fn format(name: &str, w: &Wish) -> R<()> {
    let disk = Pc::now().guard(name)?;
    let dev = format!("/dev/{name}");
    let table = matches!(w.fs, "gpt" | "dos" | "empty");
    if table && name != disk {
        return Err("only a whole drive has a partition table".into());
    }
    let l = if table { String::new() } else { label(w.fs, w.label)? };
    let words = if table { vec![] } else { make(w.fs, &dev, &l, w.owner).ok_or(format!("Hearth can't make {} drives", w.fs))? };
    if let (false, tool) = can_make(w.fs) {
        if !table {
            return Err(format!("{} isn't on this system", if tool.is_empty() { w.fs } else { &tool }));
        }
    }
    let _busy = Busy::new(&disk)?;
    close(&disk, if name == disk { None } else { Some(name) })?;
    // Again now that it's closed: this is the last look before writing.
    Pc::now().guard(name)?;
    if w.zero {
        zeros(&dev)?;
    }
    if name == disk {
        // What the partitions held goes first, so nothing old shows up in the new ones.
        for (n, d, _, _) in &Pc::now().devices {
            if d == &disk && n != &disk {
                must(&["wipefs", "--all", "--quiet", &format!("/dev/{n}")], "")?;
            }
        }
    }
    must(&["wipefs", "--all", "--quiet", &dev], "")?;
    if matches!(w.fs, "gpt" | "dos") {
        must(&["sfdisk", "--quiet", "--wipe", "always", &dev], &format!("label: {}\n", w.fs))?;
    }
    if table {
        settle(&disk);
        return Ok(());
    }
    must(&words.iter().map(String::as_str).collect::<Vec<_>>(), "")?;
    if w.fs == "btrfs" && w.owner != (0, 0) {
        give(&dev, w.owner)?;
    }
    if name != disk {
        let scheme = store::pairs(&run(&["blkid", "-p", "-o", "export", &format!("/dev/{disk}")], "").unwrap_or_default().1).into_iter().find(|(k, _)| k == "PTTYPE").map(|p| p.1).unwrap_or_default();
        let number = store::read(&Path::new("/sys/class/block").join(name).join("partition"));
        if !number.is_empty() {
            // What kind of partition it is, for other systems. Not being able to say so doesn't undo the format.
            if let Err(e) = must(&["sfdisk", "--quiet", "--part-type", &format!("/dev/{disk}"), &number, kind(&scheme, w.fs)], "") {
                eprintln!("{name}: {e}");
            }
        }
    }
    settle(&disk);
    Ok(())
}

/// The partition type for a file system, in the table's own words.
pub fn kind(table: &str, fs: &str) -> &'static str {
    match (table, fs) {
        ("dos", "ext4" | "btrfs") => "83",
        ("dos", "vfat") => "c",
        ("dos", _) => "7",
        (_, "ext4" | "btrfs") => "0FC63DAF-8483-4772-8E79-3D69D8477DE4",
        _ => "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7",
    }
}

/// sfdisk's line for a new partition: lined up at 1 MiB, `size` 0 for all the room there is.
pub fn partition_line(table: &str, offset: u64, size: u64, fs: &str) -> String {
    const M: u64 = 1 << 20;
    let start = offset.div_ceil(M).max(1);
    let size = if size == 0 { "+".to_string() } else { format!("{}MiB", (size / M).max(1)) };
    format!("start={start}MiB, size={size}, type={}\n", kind(table, fs))
}

/// A new partition in free room, with nothing in it yet. Its device's name.
pub fn create(disk: &str, table: &str, offset: u64, size: u64, fs: &str) -> R<String> {
    if Pc::now().guard(disk)? != disk {
        return Err("a partition can only be made on a whole drive".into());
    }
    let _busy = Busy::new(disk)?;
    let names = || -> BTreeSet<String> { Pc::now().devices.iter().filter(|d| d.1 == disk && d.0 != disk).map(|d| d.0.clone()).collect() };
    let before = names();
    Pc::now().guard(disk)?;
    // --append only adds: the partitions there are stay as they are. (--no-reread: another one on this drive may be open.)
    must(&["sfdisk", "--quiet", "--append", "--no-reread", "--wipe-partitions", "always", &format!("/dev/{disk}")], &partition_line(table, offset, size, fs))?;
    let _ = run(&["partx", "--update", &format!("/dev/{disk}")], "");
    let _ = run(&["udevadm", "settle", "--timeout=10"], "");
    for _ in 0..50 {
        if let Some(n) = names().difference(&before).next() {
            return Ok(n.clone());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err("the new partition didn't show up".into())
}

pub fn delete(name: &str) -> R<()> {
    let disk = Pc::now().guard(name)?;
    let number = store::read(&Path::new("/sys/class/block").join(name).join("partition"));
    if number.is_empty() {
        return Err("that isn't a partition".into());
    }
    let _busy = Busy::new(&disk)?;
    close(&disk, Some(name))?;
    Pc::now().guard(name)?;
    must(&["sfdisk", "--quiet", "--no-reread", "--delete", &format!("/dev/{disk}"), &number], "")?;
    let _ = run(&["partx", "--delete", "--nr", &number, &format!("/dev/{disk}")], "");
    let _ = run(&["udevadm", "settle", "--timeout=10"], "");
    Ok(())
}

pub fn rename(name: &str, fs: &str, new: &str, open: Option<&str>) -> R<()> {
    let disk = Pc::now().guard(name)?;
    let l = label(fs, new)?;
    let dev = format!("/dev/{name}");
    if let (true, Some(at)) = (fs == "btrfs", open) {
        return must(&["btrfs", "filesystem", "label", at, &l], "");
    }
    let words: Vec<&str> = match fs {
        "vfat" if l.is_empty() => vec!["fatlabel", "--reset", &dev],
        "vfat" => vec!["fatlabel", &dev, &l],
        "exfat" => vec!["exfatlabel", &dev, &l],
        "ntfs" => vec!["ntfslabel", &dev, &l],
        "ext2" | "ext3" | "ext4" => vec!["tune2fs", "-L", &l, &dev],
        "btrfs" => vec!["btrfs", "filesystem", "label", &dev, &l],
        _ => return Err(format!("Hearth can't rename {fs} drives")),
    };
    if open.is_some() && !fs.starts_with("ext") {
        return Err("target is busy: close it first to rename it".into());
    }
    let _busy = Busy::new(&disk)?;
    must(&words, "")
}

/// Looks a file system over (repair: and puts right what's wrong). Ok(true): it's fine now.
pub fn check(name: &str, fs: &str, repair: bool) -> R<bool> {
    let pc = Pc::now();
    let disk = pc.guard(name)?;
    if pc.open.iter().any(|(d, _)| d == name) {
        return Err("target is busy: close it first to check it".into());
    }
    let dev = format!("/dev/{name}");
    // (words, the codes that mean "it's fine now")
    let (words, fine): (Vec<&str>, &[i32]) = match (fs, repair) {
        ("vfat", false) => (vec!["fsck.fat", "-n", &dev], &[0]),
        ("vfat", true) => (vec!["fsck.fat", "-a", "-w", &dev], &[0, 1]),
        ("exfat", false) => (vec!["fsck.exfat", "-n", &dev], &[0]),
        ("exfat", true) => (vec!["fsck.exfat", "-y", &dev], &[0, 1]),
        ("ext2" | "ext3" | "ext4", false) => (vec!["e2fsck", "-f", "-n", &dev], &[0]),
        ("ext2" | "ext3" | "ext4", true) => (vec!["e2fsck", "-f", "-y", &dev], &[0, 1, 2]),
        ("ntfs", false) => (vec!["ntfsfix", "-n", &dev], &[0]),
        ("ntfs", true) => (vec!["ntfsfix", "-d", &dev], &[0]),
        ("btrfs", false) => (vec!["btrfs", "check", "--readonly", &dev], &[0]),
        // Its own makers say not to run its repair without them: only looked at.
        ("btrfs", true) => return Err("Btrfs drives can only be checked here, not repaired".into()),
        _ => return Err(format!("Hearth can't check {fs} drives")),
    };
    let _busy = Busy::new(&disk)?;
    let (code, said) = run(&words, "")?;
    println!("{}: {code}", words.join(" "));
    // 8 and up: it couldn't look at all.
    if code >= 8 || code < 0 {
        return Err(format!("{} said: {}", words[0], said.lines().last().unwrap_or("")));
    }
    Ok(fine.contains(&code))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(n: &str, disk: &str, name: &str, uuid: &str) -> (String, String, String, String) {
        (n.into(), disk.into(), name.into(), uuid.into())
    }
    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }
    fn pc() -> Pc {
        Pc {
            devices: vec![dev("nvme0n1", "nvme0n1", "", ""), dev("nvme0n1p1", "nvme0n1", "HEARTH-ESP", "e"), dev("nvme0n1p2", "nvme0n1", "HEARTH-SYSTEM-A", "aa"), dev("nvme0n1p4", "nvme0n1", "HEARTH-DATA", "d"), dev("nvme0n1p5", "nvme0n1", "Basic data partition", "w"),
                dev("sda", "sda", "", ""), dev("sda1", "sda", "", "s1"), dev("sdb", "sdb", "", ""), dev("sdb2", "sdb", "HEARTH-SYSTEM-A", "old")],
            open: vec![pair("nvme0n1p4", "/data"), pair("sda1", "/run/media/chris/D")],
            cmdline: "root=PARTUUID=AA ro".into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_drive_hearth_runs_from_is_never_touched() {
        let p = pc();
        for d in ["nvme0n1", "nvme0n1p1", "nvme0n1p2", "nvme0n1p4", "nvme0n1p5"] {
            assert!(p.guard(d).unwrap_err().contains("Hearth runs from this drive"), "{d}: every part of that disk");
        }
        assert_eq!(p.guard("sda1").unwrap(), "sda", "a stick is fine, open or not");
        assert_eq!(p.guard("sdb").unwrap(), "sdb", "an old Hearth stick that isn't this one can be erased");
        assert!(p.guard("sdz").is_err() && p.guard("").is_err());
    }

    #[test]
    fn found_however_hearth_uses_it() {
        // Only the start line says so (nothing open yet).
        let mut p = pc();
        p.open.clear();
        assert!(p.guard("nvme0n1").is_err());
        // Started from memory: no Hearth disk is known to be this one, so none is touched.
        p.cmdline = String::new();
        assert!(p.guard("nvme0n1").is_err() && p.guard("sdb").is_err() && p.guard("sda").is_ok());
        // Through an unlocked encrypted partition, through swap, and an image file on a stick.
        p = pc();
        p.devices.push(dev("dm-0", "dm-0", "", ""));
        p.devices.push(dev("loop0", "loop0", "", ""));
        (p.open, p.on_top) = (vec![pair("dm-0", "/home")], vec![pair("dm-0", "sda1")]);
        assert!(p.guard("sda").is_err(), "under what's open as /home");
        p.open = vec![pair("loop0", "/"), pair("sda1", "/run/media/x/D")];
        p.on_top = vec![pair("loop0", "file:/run/media/x/D/hearth.img")];
        assert!(p.guard("sda").is_err(), "it holds the image Hearth runs from");
        p = pc();
        p.swap = vec!["sda1".into()];
        assert!(p.guard("sda").is_err());
    }

    #[test]
    fn names_and_tools() {
        assert_eq!(label("vfat", "My stick").unwrap(), "MY STICK");
        for (fs, l) in [("vfat", "twelve chars"), ("exfat", "a/b"), ("ext4", "-L"), ("ntfs", "a:b"), ("ext4", "a\nb"), ("vfat", "Bücher"), ("ext4", "ééééééééé")] {
            assert!(label(fs, l).is_err(), "{fs} {l:?}");
        }
        assert_eq!(make("exfat", "/dev/sda1", "MY STICK", (1000, 1000)).unwrap(), ["mkfs.exfat", "-L", "MY STICK", "/dev/sda1"]);
        assert!(make("ext4", "/dev/sda1", "", (1000, 1000)).unwrap().contains(&"root_owner=1000:1000".to_string()));
        assert!(make("zfs", "/dev/sda1", "", (0, 0)).is_none());
        assert_eq!(partition_line("dos", 1 << 20, 0, "exfat"), "start=1MiB, size=+, type=7\n");
        assert!(partition_line("gpt", 5, 10 << 20, "ext4").starts_with("start=1MiB, size=10MiB, type=0FC6"));
    }
}
