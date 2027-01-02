//! org.freedesktop.UDisks2, the part Hearth uses: every disk and what's on it, opening and closing a drive, disc images
//! (a loop device), taking a drive out safely, and formatting, renaming and checking (format.rs), which the drive Hearth
//! runs from is always refused. Changing a partition's size isn't here yet, and says so.
//!
//! Also fun.hearth.System1: the screen's brightness for the person at the PC (brightnessctl).

use crate::{auth, format, smart, store};
use hearth_init::drives as letters;
use hearth_init::keep;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zbus::message::Header;
use zbus::zvariant::{OwnedFd, OwnedObjectPath, OwnedValue};
use zbus::{fdo, interface, Connection};

const ROOT: &str = "/org/freedesktop/UDisks2";
type Options = HashMap<String, OwnedValue>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub disk: String,
    pub size: u64,
    pub read_only: bool,
    pub kind: String,
    pub usage: String,
    pub label: String,
    pub uuid: String,
    pub version: String,
    /// The table this disk holds (gpt, dos).
    pub table: String,
    pub part: Option<Part>,
    pub loop_file: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub number: u32,
    pub offset: u64,
    pub kind: String,
    pub name: String,
    pub uuid: String,
}

impl Info {
    fn dev(&self) -> String {
        format!("/dev/{}", self.name)
    }
    fn hearths(&self) -> bool {
        self.part.as_ref().is_some_and(|p| p.name.starts_with("HEARTH-"))
    }
}

/// A D-Bus name for a device or drive (what isn't a letter or number becomes _xx, as udisks does).
fn safe(n: &str) -> String {
    n.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("_{b:02x}") }).collect()
}
fn block_path(name: &str) -> String {
    format!("{ROOT}/block_devices/{}", safe(name))
}
fn drive_path(disk: &str) -> String {
    format!("{ROOT}/drives/{}", safe(&drive_name(disk)))
}
fn object(p: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(p).unwrap_or_else(|_| OwnedObjectPath::try_from("/").expect("/ is a path"))
}
fn sys(name: &str) -> PathBuf {
    Path::new("/sys/class/block").join(name)
}
fn sysread(name: &str, what: &str) -> String {
    store::read(&sys(name).join(what))
}
fn drive_name(disk: &str) -> String {
    let (m, s) = (sysread(disk, "device/model"), sysread(disk, "device/serial"));
    let n = [m.trim(), s.trim()].iter().filter(|x| !x.is_empty()).map(|x| x.replace(' ', "_")).collect::<Vec<_>>().join("_");
    if n.is_empty() { disk.to_string() } else { format!("{n}_{disk}") }
}

/// Everything blkid says about a device (NAME=value lines); without blkid, what Hearth reads itself.
fn probe(dev: &str) -> HashMap<String, String> {
    if let Ok(o) = std::process::Command::new("/bin/blkid").args(["-p", "-o", "export", dev]).output() {
        if !o.stdout.is_empty() {
            return store::pairs(&String::from_utf8_lossy(&o.stdout)).into_iter().map(|(k, v)| (k, v.replace("\\ ", " "))).collect();
        }
    }
    let mut m = HashMap::new();
    if let Some(f) = letters::read_start(dev).as_deref().and_then(letters::probe) {
        m.insert("TYPE".into(), if f.kind == "ntfs3" { "ntfs".into() } else { f.kind.to_string() });
        m.insert("USAGE".into(), "filesystem".into());
        m.insert("UUID".into(), f.id);
        m.insert("LABEL".into(), f.label);
    }
    m
}

fn look(name: &str) -> Info {
    let get = |m: &HashMap<String, String>, k: &str| m.get(k).cloned().unwrap_or_default();
    let real = std::fs::canonicalize(sys(name)).unwrap_or_default();
    let partition = real.join("partition").exists();
    let disk = if partition { real.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { name.to_string() };
    let m = probe(&format!("/dev/{name}"));
    let part = partition.then(|| {
        let uevent = store::pairs(&sysread(name, "uevent"));
        Part {
            number: sysread(name, "partition").parse().unwrap_or(0),
            offset: sysread(name, "start").parse::<u64>().unwrap_or(0) * 512,
            kind: get(&m, "PART_ENTRY_TYPE"),
            name: uevent.into_iter().find(|(k, _)| k == "PARTNAME").map(|(_, v)| v).unwrap_or_default(),
            uuid: get(&m, "PART_ENTRY_UUID"),
        }
    });
    Info {
        name: name.to_string(),
        disk,
        size: sysread(name, "size").parse::<u64>().unwrap_or(0) * 512,
        read_only: sysread(name, "ro") == "1",
        kind: get(&m, "TYPE"),
        usage: get(&m, "USAGE"),
        label: get(&m, "LABEL"),
        uuid: get(&m, "UUID"),
        version: get(&m, "VERSION"),
        table: if partition { String::new() } else { get(&m, "PTTYPE") },
        part,
        loop_file: sysread(name, "loop/backing_file"),
    }
}

/// The devices there now, with what tells a change (size, read-only, what a loop device shows).
fn present() -> BTreeMap<String, String> {
    let Ok(rd) = std::fs::read_dir("/sys/class/block") else { return Default::default() };
    rd.flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !n.starts_with("ram") && !n.starts_with("zram") && !n.starts_with("ublk"))
        .filter_map(|n| {
            let size = sysread(&n, "size");
            let back = sysread(&n, "loop/backing_file");
            (size != "0" || n.starts_with("sr")).then(|| (n.clone(), format!("{size} {} {back} {}", sysread(&n, "ro"), sysread(&n, "diskseq"))))
        })
        .collect()
}

/// \040 and the like in /proc/self/mountinfo.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if let Some(n) = std::str::from_utf8(&b[i + 1..i + 4]).ok().and_then(|o| u8::from_str_radix(o, 8).ok()) {
                out.push(n);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Where a device is open (its number, "8:1", in mountinfo; `with`: the devices of a Btrfs it's part of).
pub fn mounted_at(info: &str, number: &str, with: &[String]) -> Vec<String> {
    hearth_init::drives::open_at(info, number, with).iter().map(|p| unescape(p)).collect()
}
fn mounts_of(name: &str) -> Vec<String> {
    mounted_at(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default(), &sysread(name, "dev"), &hearth_init::drives::btrfs_with(name))
}

/// Paths and device names are bytes with a zero at the end in udisks.
fn bytes(s: &str) -> Vec<u8> {
    let mut v = s.as_bytes().to_vec();
    v.push(0);
    v
}
fn failed(e: impl ToString) -> fdo::Error {
    fdo::Error::Failed(e.to_string())
}
fn last() -> String {
    std::io::Error::last_os_error().to_string()
}
fn cstr(s: &str) -> Result<std::ffi::CString, fdo::Error> {
    std::ffi::CString::new(s).map_err(|_| fdo::Error::InvalidArgs("a zero in a name".into()))
}
fn ask(o: &Options) -> bool {
    !matches!(o.get("auth.no_user_interaction").map(|v| bool::try_from(v)), Some(Ok(true)))
}

/// (name, uid, gid) of who asks.
fn person(uid: u32) -> (String, u32, u32) {
    let t = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let f = t.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.get(2).and_then(|u| u.parse().ok()) == Some(uid));
    match f {
        Some(f) => (f[0].to_string(), uid, f.get(3).and_then(|g| g.parse().ok()).unwrap_or(uid)),
        None => (uid.to_string(), uid, uid),
    }
}

/// The folder a drive opens in: its letter's (hearth-drives gave it one), else its label in /run/media/<you>.
fn folder(list: &str, i: &Info, who: &str) -> String {
    let l: serde_json::Value = serde_json::from_str(list).unwrap_or_default();
    if let Some(p) = l.as_array().and_then(|a| a.iter().find(|d| d["device"] == i.dev().as_str())).and_then(|d| d["path"].as_str()) {
        return p.to_string();
    }
    let clean: String = (if i.label.is_empty() { &i.uuid } else { &i.label }).chars().map(|c| if c == '/' || c.is_control() { '_' } else { c }).collect();
    let clean = if clean.trim_matches('.').is_empty() { i.name.clone() } else { clean };
    format!("/run/media/{who}/{clean}")
}

fn open_drive(i: &Info, uid: u32, read_only: bool) -> Result<String, fdo::Error> {
    if i.hearths() {
        return Err(fdo::Error::AccessDenied("That's Hearth's own partition".into()));
    }
    if let Some(at) = mounts_of(&i.name).first() {
        // hearth-drives opens drives by itself: asked just after, this is where it is.
        return Ok(at.clone());
    }
    let fs = match i.kind.as_str() {
        "ntfs" => "ntfs3",
        k @ ("vfat" | "exfat" | "ext2" | "ext3" | "ext4" | "btrfs" | "xfs" | "f2fs" | "iso9660" | "udf") => k,
        "" => return Err(failed("There's nothing on it Hearth can read (it may need formatting)")),
        k => return Err(failed(format!("Hearth can't open {k} drives"))),
    };
    let (who, uid, gid) = person(uid);
    let at = folder(&std::fs::read_to_string("/run/hearth/drives.json").unwrap_or_default(), i, &who);
    std::fs::create_dir_all(&at).map_err(failed)?;
    if let Some(p) = Path::new(&at).parent() {
        let _ = std::os::unix::fs::chown(p, Some(uid), Some(gid));
    }
    // Windows' file systems don't know Linux's owners: everything on them is yours.
    let data = match fs {
        "vfat" => format!("uid={uid},gid={gid},umask=022,utf8=1,flush"),
        "exfat" | "ntfs3" | "udf" | "iso9660" => format!("uid={uid},gid={gid}"),
        _ => String::new(),
    };
    // Another system's drive, one that wasn't closed properly and this PC's own from the USB stick stay as they are (keep.rs).
    match keep::open(&i.dev(), fs, &i.uuid, &at, &data, read_only || i.read_only, true) {
        Ok(o) => {
            if !o.why.is_empty() {
                println!("[hearth-sys] {} is open read-only: {}", i.dev(), o.why);
            }
            Ok(at)
        }
        Err(e) => {
            let _ = std::fs::remove_dir(&at);
            Err(failed(format!("Error mounting {} at {at}: {e}", i.dev())))
        }
    }
}

fn close_drive(i: &Info, force: bool) -> Result<(), fdo::Error> {
    let all = mounts_of(&i.name);
    if i.hearths() || all.iter().any(|m| !m.starts_with("/run/media/") && !m.starts_with("/media/") && !m.starts_with("/mnt/")) {
        return Err(fdo::Error::AccessDenied("Hearth itself uses it".into()));
    }
    if all.is_empty() {
        return Err(failed(format!("{} isn't open", i.dev())));
    }
    for m in all {
        if unsafe { libc::umount2(cstr(&m)?.as_ptr(), if force { libc::MNT_DETACH } else { 0 }) } != 0 {
            let e = std::io::Error::last_os_error();
            return Err(failed(if e.raw_os_error() == Some(libc::EBUSY) { format!("Error unmounting {}: target is busy (a program still has a file open on it)", i.dev()) } else { format!("Error unmounting {}: {e}", i.dev()) }));
        }
        let _ = std::fs::remove_dir(&m);
    }
    if !force {
        keep::closed(&i.uuid);
    }
    Ok(())
}

const NO: &str = "Hearth from scratch can't do that to a drive yet. Nothing was changed.";
/// Before anything that changes a drive: is it one that may be (the drive Hearth runs from isn't, whoever asks), and may this
/// person? Sticks and cards are for whoever is at the PC; a drive inside it asks for an administrator's password.
async fn may_change(name: &str, options: &Options, conn: &Connection, hdr: &Header<'_>) -> fdo::Result<()> {
    format::Pc::now().guard(name).map_err(fdo::Error::AccessDenied)?;
    let disk = look_disk(name);
    let outside = Drive(disk.clone()).usb().is_some() || sysread(&disk, "removable") == "1" || disk.starts_with("mmcblk");
    auth::check(conn, hdr, if outside { "org.freedesktop.udisks2.modify-device" } else { "org.freedesktop.udisks2.modify-device-system" }, ask(options), outside).await
}

fn look_disk(name: &str) -> String {
    let real = std::fs::canonicalize(sys(name)).unwrap_or_default();
    if real.join("partition").exists() { real.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { name.into() }
}

/// Long work off the bus's own thread, so everything else goes on answering.
async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> fdo::Result<T> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(f());
    });
    rx.recv().await.unwrap_or_else(|_| Err("it stopped in the middle".into())).map_err(fdo::Error::Failed)
}

fn text(o: &Options, k: &str) -> String {
    o.get(k).and_then(|v| <&str>::try_from(v).ok()).unwrap_or("").to_string()
}

/// What the bus shows about a disk's devices is looked at anew.
async fn look_again(disk: &str, conn: &Connection) {
    update(conn).await;
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().filter(|(n, _)| n.starts_with(disk)).for_each(|(_, v)| v.0 = "changed".into());
    update(conn).await;
}

/// Makes a file system on a device for who asks, and waits for it to be on the bus.
async fn make(name: String, fs: String, o: Options, conn: &Connection, hdr: &Header<'_>) -> fdo::Result<()> {
    let uid = auth::sender_uid(conn, hdr).await?;
    let mine = matches!(o.get("take-ownership").map(|v| bool::try_from(v)), Some(Ok(true)));
    let owner = if mine { let p = person(uid); (p.1, p.2) } else { (0, 0) };
    let (n, label, zero) = (name.clone(), text(&o, "label"), text(&o, "erase") == "zero");
    let r = work(move || format::format(&n, &format::Wish { fs: &fs, label: &label, zero, owner })).await;
    look_again(&look_disk(&name), conn).await;
    r
}

fn no() -> fdo::Error {
    fdo::Error::NotSupported(NO.into())
}

pub struct Manager;
#[interface(name = "org.freedesktop.UDisks2.Manager")]
impl Manager {
    #[zbus(property)]
    fn version(&self) -> &str {
        "2.10.1"
    }
    #[zbus(property)]
    fn supported_filesystems(&self) -> Vec<String> {
        ["vfat", "exfat", "ntfs", "ext4", "btrfs"].iter().filter(|f| format::can_make(f).0).map(|f| f.to_string()).collect()
    }
    fn get_block_devices(&self, _options: Options) -> Vec<OwnedObjectPath> {
        present().keys().map(|n| object(&block_path(n))).collect()
    }
    fn can_format(&self, kind: String) -> (bool, String) {
        if kind == "gpt" || kind == "dos" || kind == "empty" { (true, String::new()) } else { format::can_make(&kind) }
    }
    fn can_resize(&self, _kind: String) -> (bool, u64, String) {
        (false, 0, String::new())
    }
    fn can_check(&self, kind: String) -> (bool, String) {
        (matches!(kind.as_str(), "vfat" | "exfat" | "ntfs" | "ext4" | "btrfs"), String::new())
    }
    fn can_repair(&self, kind: String) -> (bool, String) {
        (matches!(kind.as_str(), "vfat" | "exfat" | "ntfs" | "ext4"), String::new())
    }
    async fn loop_setup(&self, fd: OwnedFd, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<OwnedObjectPath> {
        let what = "open a disk image".to_string();
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.udisks2.loop-setup", ask(&options), true).await?;
            let uid = auth::sender_uid(conn, &hdr).await?;
            let ro = matches!(options.get("read-only").map(|v| bool::try_from(v)), Some(Ok(true)));
            let name = show_image(&fd, ro)?;
            LOOPS.lock().unwrap_or_else(|e| e.into_inner()).insert(name.clone(), uid);
            update(conn).await;
            Ok(object(&block_path(&name)))
        })
        .await
    }
}

/// Who set up each loop device.
static LOOPS: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

/// linux/loop.h's struct loop_config (with its loop_info64).
#[repr(C)]
struct LoopConfig {
    fd: u32,
    block_size: u32,
    numbers: [u64; 5],
    lo_number: u32,
    encrypt_type: u32,
    encrypt_key_size: u32,
    flags: u32,
    file_name: [u8; 64],
    crypt_name: [u8; 64],
    encrypt_key: [u8; 32],
    init: [u64; 2],
    reserved: [u64; 8],
}
const LOOP_CTL_GET_FREE: u64 = 0x4C82;
const LOOP_CONFIGURE: u64 = 0x4C0A;
const LOOP_CLR_FD: u64 = 0x4C01;

fn show_image(fd: &OwnedFd, read_only: bool) -> Result<String, fdo::Error> {
    use std::os::fd::{AsFd, AsRawFd};
    let raw = fd.as_fd().as_raw_fd();
    let path = std::fs::read_link(format!("/proc/self/fd/{raw}")).unwrap_or_default();
    if !std::fs::metadata(format!("/proc/self/fd/{raw}")).is_ok_and(|m| m.is_file()) {
        return Err(fdo::Error::InvalidArgs("only a file can be opened as a disc".into()));
    }
    let ctl = std::fs::OpenOptions::new().read(true).write(true).open("/dev/loop-control").map_err(|e| failed(format!("this system can't open disc images: {e}")))?;
    for _ in 0..8 {
        let n = unsafe { libc::ioctl(ctl.as_raw_fd(), LOOP_CTL_GET_FREE as _) };
        if n < 0 {
            return Err(failed(last()));
        }
        let name = format!("loop{n}");
        // The device file appears a moment after the kernel made it.
        let dev = (0..50).find_map(|_| {
            std::fs::OpenOptions::new().read(true).write(!read_only).open(format!("/dev/{name}")).ok().or_else(|| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                None
            })
        });
        let dev = dev.ok_or_else(|| failed(format!("/dev/{name} didn't appear")))?;
        let mut c: LoopConfig = unsafe { std::mem::zeroed() };
        c.fd = raw as u32;
        c.flags = 8 | if read_only { 1 } else { 0 };
        let p = path.to_string_lossy();
        let b = &p.as_bytes()[..p.len().min(63)];
        c.file_name[..b.len()].copy_from_slice(b);
        if unsafe { libc::ioctl(dev.as_raw_fd(), LOOP_CONFIGURE as _, &c) } == 0 {
            return Ok(name);
        }
        // Somebody else took it in between: the next one.
        if std::io::Error::last_os_error().raw_os_error() != Some(libc::EBUSY) {
            return Err(failed(last()));
        }
    }
    Err(failed("no free loop device"))
}

pub struct Block(Info);
#[interface(name = "org.freedesktop.UDisks2.Block")]
impl Block {
    #[zbus(property)]
    fn device(&self) -> Vec<u8> {
        bytes(&self.0.dev())
    }
    #[zbus(property)]
    fn preferred_device(&self) -> Vec<u8> {
        bytes(&self.0.dev())
    }
    #[zbus(property)]
    fn symlinks(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
    #[zbus(property)]
    fn device_number(&self) -> u64 {
        let d = sysread(&self.0.name, "dev");
        d.split_once(':').and_then(|(a, b)| Some(libc::makedev(a.parse().ok()?, b.parse().ok()?))).unwrap_or(0) as u64
    }
    #[zbus(property)]
    fn id(&self) -> String {
        if self.0.uuid.is_empty() { String::new() } else { format!("by-uuid-{}", self.0.uuid) }
    }
    #[zbus(property)]
    fn size(&self) -> u64 {
        self.0.size
    }
    #[zbus(property)]
    fn read_only(&self) -> bool {
        self.0.read_only
    }
    #[zbus(property)]
    fn drive(&self) -> OwnedObjectPath {
        object(&if self.0.disk.starts_with("loop") { "/".to_string() } else { drive_path(&self.0.disk) })
    }
    #[zbus(property)]
    fn id_usage(&self) -> String {
        self.0.usage.clone()
    }
    #[zbus(property)]
    fn id_type(&self) -> String {
        self.0.kind.clone()
    }
    #[zbus(property)]
    fn id_version(&self) -> String {
        self.0.version.clone()
    }
    #[zbus(property)]
    fn id_label(&self) -> String {
        self.0.label.clone()
    }
    #[zbus(property, name = "IdUUID")]
    fn id_uuid(&self) -> String {
        self.0.uuid.clone()
    }
    #[zbus(property)]
    fn configuration(&self) -> Vec<(String, HashMap<String, OwnedValue>)> {
        Vec::new()
    }
    #[zbus(property)]
    fn crypto_backing_device(&self) -> OwnedObjectPath {
        object("/")
    }
    #[zbus(property)]
    fn hint_partitionable(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn hint_system(&self) -> bool {
        self.0.hearths() || letters::kind_of(&self.0.dev()) == "drive"
    }
    #[zbus(property)]
    fn hint_ignore(&self) -> bool {
        self.0.hearths()
    }
    #[zbus(property)]
    fn hint_auto(&self) -> bool {
        letters::kind_of(&self.0.dev()) != "drive"
    }
    #[zbus(property)]
    fn hint_name(&self) -> String {
        self.0.part.as_ref().map(|p| p.name.clone()).unwrap_or_default()
    }
    async fn format(&self, kind: String, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("format {} as {kind}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            make(self.0.name.clone(), kind, options, conn, &hdr).await
        })
        .await
    }
    /// "Open by itself at every start" is what hearth-drives does with every drive already, at its letter.
    fn add_configuration_item(&self, item: (String, HashMap<String, OwnedValue>), _options: Options) -> fdo::Result<()> {
        if item.0 == "fstab" && !self.0.hearths() { Ok(()) } else { Err(no()) }
    }
    fn rescan(&self, _options: Options) -> fdo::Result<()> {
        KNOWN.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0.name);
        Ok(())
    }
}

pub struct Filesystem(Info);
#[interface(name = "org.freedesktop.UDisks2.Filesystem")]
impl Filesystem {
    #[zbus(property)]
    fn mount_points(&self) -> Vec<Vec<u8>> {
        mounts_of(&self.0.name).iter().map(|m| bytes(m)).collect()
    }
    #[zbus(property)]
    fn size(&self) -> u64 {
        self.0.size
    }
    async fn mount(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<String> {
        let what = format!("open the drive {} ({})", self.0.name, self.0.kind);
        crate::told::told(conn, &hdr, what, async {
            let inside = letters::kind_of(&self.0.dev()) == "drive" && self.0.loop_file.is_empty();
            auth::check(conn, &hdr, if inside { "org.freedesktop.udisks2.filesystem-mount-system" } else { "org.freedesktop.udisks2.filesystem-mount" }, ask(&options), true).await?;
            let ro = options.get("options").and_then(|v| <&str>::try_from(v).ok()).is_some_and(|o| o.split(',').any(|x| x == "ro"));
            open_drive(&self.0, auth::sender_uid(conn, &hdr).await?, ro)
        })
        .await
    }
    async fn unmount(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("close the drive {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.udisks2.filesystem-mount", ask(&options), true).await?;
            close_drive(&self.0, matches!(options.get("force").map(|v| bool::try_from(v)), Some(Ok(true))))
        })
        .await
    }
    async fn set_label(&self, label: String, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("name the drive {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            let (n, fs, at) = (self.0.name.clone(), self.0.kind.clone(), mounts_of(&self.0.name).first().cloned());
            let r = work(move || format::rename(&n, &fs, &label, at.as_deref())).await;
            look_again(&self.0.name, conn).await;
            r
        })
        .await
    }
    fn resize(&self, _size: u64, _options: Options) -> fdo::Result<()> {
        Err(no())
    }
    async fn check(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<bool> {
        let what = format!("check the drive {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            let (n, fs) = (self.0.name.clone(), self.0.kind.clone());
            work(move || format::check(&n, &fs, false)).await
        })
        .await
    }
    async fn repair(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<bool> {
        let what = format!("repair the drive {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            let (n, fs) = (self.0.name.clone(), self.0.kind.clone());
            work(move || format::check(&n, &fs, true)).await
        })
        .await
    }
}

pub struct Partition(Info);
#[interface(name = "org.freedesktop.UDisks2.Partition")]
impl Partition {
    #[zbus(property)]
    fn number(&self) -> u32 {
        self.0.part.as_ref().map(|p| p.number).unwrap_or(0)
    }
    #[zbus(property, name = "Type")]
    fn kind(&self) -> String {
        self.0.part.as_ref().map(|p| p.kind.clone()).unwrap_or_default()
    }
    #[zbus(property)]
    fn flags(&self) -> u64 {
        0
    }
    #[zbus(property)]
    fn offset(&self) -> u64 {
        self.0.part.as_ref().map(|p| p.offset).unwrap_or(0)
    }
    #[zbus(property)]
    fn size(&self) -> u64 {
        self.0.size
    }
    #[zbus(property)]
    fn name(&self) -> String {
        self.0.part.as_ref().map(|p| p.name.clone()).unwrap_or_default()
    }
    #[zbus(property, name = "UUID")]
    fn uuid(&self) -> String {
        self.0.part.as_ref().map(|p| p.uuid.clone()).unwrap_or_default()
    }
    #[zbus(property)]
    fn table(&self) -> OwnedObjectPath {
        object(&block_path(&self.0.disk))
    }
    #[zbus(property)]
    fn is_container(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn is_contained(&self) -> bool {
        false
    }
    async fn delete(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("delete the partition {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            let n = self.0.name.clone();
            let r = work(move || format::delete(&n)).await;
            look_again(&self.0.disk, conn).await;
            r
        })
        .await
    }
    fn resize(&self, _size: u64, _options: Options) -> fdo::Result<()> {
        Err(no())
    }
}

pub struct PartitionTable(Info);
#[interface(name = "org.freedesktop.UDisks2.PartitionTable")]
impl PartitionTable {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> String {
        self.0.table.clone()
    }
    #[zbus(property)]
    fn partitions(&self) -> Vec<OwnedObjectPath> {
        present().keys().filter(|n| **n != self.0.name && sys(&self.0.name).join(n).exists()).map(|n| object(&block_path(n))).collect()
    }
    async fn create_partition(&self, offset: u64, size: u64, _kind: String, _name: String, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<OwnedObjectPath> {
        let what = format!("make a partition on {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            let (disk, table) = (self.0.name.clone(), self.0.table.clone());
            let n = work(move || format::create(&disk, &table, offset, size, "exfat")).await?;
            look_again(&self.0.name, conn).await;
            Ok(object(&block_path(&n)))
        })
        .await
    }
    #[allow(clippy::too_many_arguments)]
    async fn create_partition_and_format(&self, offset: u64, size: u64, _kind: String, _name: String, options: Options, format: String, format_options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<OwnedObjectPath> {
        let what = format!("make a partition on {}, {format}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            may_change(&self.0.name, &options, conn, &hdr).await?;
            // Wrong words are said before anything is made.
            format::label(&format, &text(&format_options, "label")).map_err(fdo::Error::InvalidArgs)?;
            let (disk, table, fs) = (self.0.name.clone(), self.0.table.clone(), format.clone());
            let n = work(move || format::create(&disk, &table, offset, size, &fs)).await?;
            make(n.clone(), format, format_options, conn, &hdr).await?;
            Ok(object(&block_path(&n)))
        })
        .await
    }
}

pub struct Loop(Info);
#[interface(name = "org.freedesktop.UDisks2.Loop")]
impl Loop {
    #[zbus(property)]
    fn backing_file(&self) -> Vec<u8> {
        bytes(&self.0.loop_file)
    }
    #[zbus(property)]
    fn autoclear(&self) -> bool {
        sysread(&self.0.name, "loop/autoclear") == "1"
    }
    #[zbus(property, name = "SetupByUID")]
    fn setup_by_uid(&self) -> u32 {
        LOOPS.lock().unwrap_or_else(|e| e.into_inner()).get(&self.0.name).copied().unwrap_or(0)
    }
    async fn delete(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("close the disk image {}", self.0.name);
        crate::told::told(conn, &hdr, what, async {
            use std::os::fd::AsRawFd;
            // Yours to close without a question; somebody else's isn't.
            if auth::sender_uid(conn, &hdr).await? != self.setup_by_uid() {
                auth::check(conn, &hdr, "org.freedesktop.udisks2.loop-delete-others", ask(&options), false).await?;
            }
            if !mounts_of(&self.0.name).is_empty() {
                close_drive(&self.0, false)?;
            }
            let d = std::fs::File::open(self.0.dev()).map_err(failed)?;
            if unsafe { libc::ioctl(d.as_raw_fd(), LOOP_CLR_FD as _, 0) } != 0 {
                return Err(failed(last()));
            }
            LOOPS.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0.name);
            Ok(())
        })
        .await
    }
}

pub struct Drive(String);
impl Drive {
    fn usb(&self) -> Option<PathBuf> {
        let real = std::fs::canonicalize(sys(&self.0)).ok()?;
        real.ancestors().find(|p| p.join("idVendor").exists()).map(Path::to_path_buf)
    }
    fn closed(&self) -> fdo::Result<()> {
        for n in present().keys().filter(|n| **n == self.0 || sys(&self.0).join(n).exists()) {
            if let Some(m) = mounts_of(n).first() {
                return Err(failed(format!("/dev/{n} is still open at {m}")));
            }
        }
        unsafe { libc::sync() };
        Ok(())
    }
}
#[interface(name = "org.freedesktop.UDisks2.Drive")]
impl Drive {
    #[zbus(property)]
    fn vendor(&self) -> String {
        sysread(&self.0, "device/vendor")
    }
    #[zbus(property)]
    fn model(&self) -> String {
        sysread(&self.0, "device/model")
    }
    #[zbus(property)]
    fn revision(&self) -> String {
        sysread(&self.0, "device/rev")
    }
    #[zbus(property)]
    fn serial(&self) -> String {
        sysread(&self.0, "device/serial")
    }
    #[zbus(property)]
    fn id(&self) -> String {
        drive_name(&self.0)
    }
    #[zbus(property)]
    fn media(&self) -> String {
        if self.0.starts_with("mmcblk") { "flash_sd".into() } else if self.0.starts_with("sr") { "optical".into() } else { String::new() }
    }
    #[zbus(property)]
    fn media_compatibility(&self) -> Vec<String> {
        if self.0.starts_with("sr") { vec!["optical_cd".into(), "optical_dvd".into()] } else { Vec::new() }
    }
    #[zbus(property)]
    fn media_removable(&self) -> bool {
        sysread(&self.0, "removable") == "1"
    }
    #[zbus(property)]
    fn media_available(&self) -> bool {
        sysread(&self.0, "size") != "0"
    }
    #[zbus(property)]
    fn removable(&self) -> bool {
        self.usb().is_some() || sysread(&self.0, "removable") == "1" || self.0.starts_with("mmcblk")
    }
    #[zbus(property)]
    fn ejectable(&self) -> bool {
        self.0.starts_with("sr") || sysread(&self.0, "removable") == "1"
    }
    #[zbus(property)]
    fn can_power_off(&self) -> bool {
        self.usb().is_some()
    }
    #[zbus(property)]
    fn size(&self) -> u64 {
        sysread(&self.0, "size").parse::<u64>().unwrap_or(0) * 512
    }
    #[zbus(property)]
    fn rotation_rate(&self) -> i32 {
        if sysread(&self.0, "queue/rotational") == "1" { -1 } else { 0 }
    }
    #[zbus(property)]
    fn optical(&self) -> bool {
        self.0.starts_with("sr")
    }
    #[zbus(property)]
    fn connection_bus(&self) -> &str {
        if self.usb().is_some() { "usb" } else if self.0.starts_with("mmcblk") { "sdio" } else { "" }
    }
    #[zbus(property)]
    fn seat(&self) -> &str {
        "seat0"
    }
    async fn eject(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("eject {}", self.0);
        crate::told::told(conn, &hdr, what, async {
            use std::os::fd::AsRawFd;
            use std::os::unix::fs::OpenOptionsExt;
            auth::check(conn, &hdr, "org.freedesktop.udisks2.eject-media", ask(&options), true).await?;
            if !self.ejectable() {
                return Err(fdo::Error::NotSupported("it has nothing that comes out".into()));
            }
            self.closed()?;
            let d = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(format!("/dev/{}", self.0)).map_err(failed)?;
            const CDROMEJECT: u64 = 0x5309;
            if unsafe { libc::ioctl(d.as_raw_fd(), CDROMEJECT as _, 0) } != 0 {
                return Err(failed(last()));
            }
            Ok(())
        })
        .await
    }
    async fn power_off(&self, options: Options, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("turn off the drive {}", self.0);
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.udisks2.power-off-drive", ask(&options), true).await?;
            let usb = self.usb().ok_or_else(|| fdo::Error::NotSupported("only a USB drive can be turned off this way".into()))?;
            self.closed()?;
            std::fs::write(usb.join("remove"), "1").map_err(failed)
        })
        .await
    }
}

type Attributes = Vec<(u8, String, u16, i32, i32, i32, i64, i32, HashMap<String, OwnedValue>)>;

pub struct Ata(String);
#[interface(name = "org.freedesktop.UDisks2.Drive.Ata")]
impl Ata {
    #[zbus(property)]
    fn smart_supported(&self) -> bool {
        smart::of(&self.0).supported
    }
    #[zbus(property)]
    fn smart_enabled(&self) -> bool {
        smart::of(&self.0).enabled
    }
    #[zbus(property)]
    fn smart_updated(&self) -> u64 {
        smart::of(&self.0).updated
    }
    #[zbus(property)]
    fn smart_failing(&self) -> bool {
        smart::of(&self.0).failing
    }
    #[zbus(property)]
    fn smart_temperature(&self) -> f64 {
        smart::of(&self.0).kelvin
    }
    #[zbus(property)]
    fn smart_power_on_seconds(&self) -> u64 {
        smart::of(&self.0).hours * 3600
    }
    #[zbus(property)]
    fn smart_num_attributes_failing(&self) -> i32 {
        smart::of(&self.0).failing_attributes
    }
    #[zbus(property)]
    fn smart_num_bad_sectors(&self) -> i64 {
        smart::of(&self.0).bad_sectors
    }
    #[zbus(property)]
    fn smart_selftest_status(&self) -> String {
        smart::of(&self.0).selftest
    }
    #[zbus(property)]
    fn smart_selftest_percent_remaining(&self) -> i32 {
        smart::of(&self.0).selftest_left
    }
    fn smart_get_attributes(&self, _options: Options) -> Attributes {
        smart::of(&self.0).attributes.into_iter().map(|a| (a.id, a.name, a.flags, a.value, a.worst, a.threshold, a.pretty, a.unit, HashMap::new())).collect()
    }
    fn smart_update(&self, _options: Options) {
        smart::forget(&self.0);
    }
    fn smart_selftest_start(&self, _kind: String, _options: Options) -> fdo::Result<()> {
        Err(no())
    }
}

pub struct Nvme(String);
#[interface(name = "org.freedesktop.UDisks2.NVMe.Controller")]
impl Nvme {
    #[zbus(property)]
    fn smart_updated(&self) -> u64 {
        smart::of(&self.0).updated
    }
    #[zbus(property)]
    fn smart_critical_warning(&self) -> Vec<String> {
        smart::of(&self.0).warnings
    }
    #[zbus(property)]
    fn smart_power_on_hours(&self) -> u64 {
        smart::of(&self.0).hours
    }
    #[zbus(property)]
    fn smart_temperature(&self) -> u16 {
        smart::of(&self.0).kelvin as u16
    }
    #[zbus(property)]
    fn smart_percent_used(&self) -> u8 {
        smart::of(&self.0).percent_used
    }
    #[zbus(property)]
    fn smart_selftest_status(&self) -> String {
        smart::of(&self.0).selftest
    }
    #[zbus(property)]
    fn smart_selftest_percent_remaining(&self) -> i32 {
        smart::of(&self.0).selftest_left
    }
    fn smart_get_attributes(&self, _options: Options) -> HashMap<String, OwnedValue> {
        let h = smart::of(&self.0);
        [("avail_spare", OwnedValue::from(h.spare)), ("spare_thresh", h.spare_threshold.into()), ("percent_used", h.percent_used.into()), ("media_errors", h.media_errors.into()), ("unsafe_shutdowns", h.unsafe_shutdowns.into()), ("power_cycles", h.power_cycles.into())]
            .into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }
    fn smart_update(&self, _options: Options) {
        smart::forget(&self.0);
    }
    fn smart_selftest_start(&self, _kind: String, _options: Options) -> fdo::Result<()> {
        Err(no())
    }
}

/// What's shown on the bus now: device -> (what tells a change, what it was).
static KNOWN: Mutex<BTreeMap<String, (String, Info)>> = Mutex::new(BTreeMap::new());

/// Makes the bus show the devices there are now.
pub async fn update(conn: &Connection) {
    // One at a time: a look started before a change mustn't end after it.
    static ONE: async_lock::Mutex<()> = async_lock::Mutex::new(());
    let _one = ONE.lock().await;
    let now = present();
    let known: BTreeMap<String, (String, Info)> = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if now.len() == known.len() && now.iter().all(|(n, s)| known.get(n).is_some_and(|(k, _)| k == s)) {
        return;
    }
    let os = conn.object_server();
    let disks: Vec<String> = now.keys().filter(|n| !sys(n).join("partition").exists() && !n.starts_with("loop")).cloned().collect();
    for (n, (s, i)) in &known {
        if now.get(n) == Some(s) {
            continue;
        }
        let p = block_path(n);
        let _ = os.remove::<Block, _>(p.as_str()).await;
        let _ = os.remove::<Filesystem, _>(p.as_str()).await;
        let _ = os.remove::<Partition, _>(p.as_str()).await;
        let _ = os.remove::<PartitionTable, _>(p.as_str()).await;
        let _ = os.remove::<Loop, _>(p.as_str()).await;
        if i.disk == *n {
            if let Some(d) = DRIVES.lock().unwrap_or_else(|e| e.into_inner()).remove(n) {
                DROP.lock().unwrap_or_else(|e| e.into_inner()).push(d);
            }
        }
    }
    let gone: Vec<String> = std::mem::take(&mut *DROP.lock().unwrap_or_else(|e| e.into_inner()));
    for d in gone {
        let _ = os.remove::<Drive, _>(d.as_str()).await;
        let _ = os.remove::<Ata, _>(d.as_str()).await;
        let _ = os.remove::<Nvme, _>(d.as_str()).await;
    }
    let mut next = BTreeMap::new();
    for (n, s) in &now {
        if let Some(k) = known.get(n).filter(|(k, _)| k == s) {
            next.insert(n.clone(), k.clone());
            continue;
        }
        let i = look(n);
        let p = block_path(n);
        let _ = os.at(p.as_str(), Block(i.clone())).await;
        if i.usage == "filesystem" {
            let _ = os.at(p.as_str(), Filesystem(i.clone())).await;
        }
        if i.part.is_some() {
            let _ = os.at(p.as_str(), Partition(i.clone())).await;
        }
        if !i.table.is_empty() {
            let _ = os.at(p.as_str(), PartitionTable(i.clone())).await;
        }
        if !i.loop_file.is_empty() {
            let _ = os.at(p.as_str(), Loop(i.clone())).await;
        }
        next.insert(n.clone(), (s.clone(), i));
    }
    for d in disks {
        let new = !DRIVES.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&d);
        if new {
            let p = drive_path(&d);
            let _ = os.at(p.as_str(), Drive(d.clone())).await;
            if d.starts_with("nvme") {
                let _ = os.at(p.as_str(), Nvme(d.clone())).await;
            } else if d.starts_with("sd") && smart::of(&d).supported {
                let _ = os.at(p.as_str(), Ata(d.clone())).await;
            }
            DRIVES.lock().unwrap_or_else(|e| e.into_inner()).insert(d, p);
        }
    }
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = next;
}
/// disk -> its drive's place on the bus (the name can't be worked out once it's gone).
static DRIVES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
static DROP: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn serve(conn: &zbus::blocking::Connection) -> zbus::Result<()> {
    let os = conn.object_server();
    os.at(ROOT, fdo::ObjectManager)?;
    os.at("/org/freedesktop/UDisks2/Manager", Manager)?;
    zbus::block_on(update(conn.inner()));
    Ok(())
}

pub fn tick(conn: &zbus::blocking::Connection) {
    zbus::block_on(update(conn.inner()));
}

pub struct HearthSystem;
#[interface(name = "fun.hearth.System1")]
impl HearthSystem {
    /// The screen's or a keyboard's light, as brightnessctl asks for it.
    async fn set_brightness(&self, class: String, name: String, value: u32, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("the light {name}");
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "fun.hearth.System1.set-brightness", false, true).await?;
            if (class != "backlight" && class != "leds") || name.contains('/') || name.starts_with('.') {
                return Err(fdo::Error::InvalidArgs("that isn't a light".into()));
            }
            let d = Path::new("/sys/class").join(&class).join(&name);
            let max: u32 = store::read(&d.join("max_brightness")).parse().map_err(|_| fdo::Error::InvalidArgs("there's no such light".into()))?;
            std::fs::write(d.join("brightness"), value.min(max).to_string()).map_err(failed)
        })
        .await
    }
    /// A Thunderbolt or USB4 device: "once", "always" or "forget" (plugged.rs).
    async fn thunderbolt(&self, uuid: String, how: String, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("a Thunderbolt device: {how}");
        crate::told::told(conn, &hdr, what, async {
            if !["once", "always", "forget"].contains(&how.as_str()) {
                return Err(fdo::Error::InvalidArgs("once, always or forget".into()));
            }
            auth::check(conn, &hdr, "fun.hearth.System1.thunderbolt", true, false).await?;
            crate::plugged::thunderbolt(&uuid, &how).map_err(fdo::Error::Failed)
        })
        .await
    }
    /// A USB device: "block", "once" or "always" (plugged.rs).
    async fn usb(&self, path: String, how: String, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("the USB device {path}: {how}");
        crate::told::told(conn, &hdr, what, async {
            if !["block", "once", "always"].contains(&how.as_str()) {
                return Err(fdo::Error::InvalidArgs("block, once or always".into()));
            }
            auth::check(conn, &hdr, "fun.hearth.System1.usb", true, false).await?;
            crate::plugged::usb(&path, &how).map_err(fdo::Error::Failed)
        })
        .await
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_device_is_open() {
        let t = "36 25 8:1 / /run/media/hearth/My\\040Stick rw,nosuid shared:1 - vfat /dev/sda1 rw\n37 25 8:17 / /data rw - ext4 /dev/sdb1 rw\n";
        assert_eq!(mounted_at(t, "8:1", &[]), ["/run/media/hearth/My Stick"]);
        assert!(mounted_at(t, "8:2", &[]).is_empty());
    }

    #[test]
    fn a_drive_opens_at_its_letter_or_its_name() {
        let i = Info { name: "sda1".into(), label: "../../etc".into(), uuid: "AB-CD".into(), ..Default::default() };
        assert_eq!(folder("[{\"device\": \"/dev/sda1\", \"path\": \"/run/media/hearth/D\"}]", &i, "hearth"), "/run/media/hearth/D");
        assert_eq!(folder("", &i, "hearth"), "/run/media/hearth/.._.._etc", "a label can't lead out of the folder");
        let dots = Info { name: "sda1".into(), label: "..".into(), ..Default::default() };
        assert_eq!(folder("", &dots, "hearth"), "/run/media/hearth/sda1");
    }

    #[test]
    fn hearths_own_partitions_are_never_opened_or_closed() {
        let i = Info { name: "nvme0n1p4".into(), kind: "ext4".into(), part: Some(Part { name: "HEARTH-DATA".into(), ..Default::default() }), ..Default::default() };
        assert!(open_drive(&i, 1000, false).is_err() && close_drive(&i, true).is_err());
    }

    #[test]
    fn the_loop_struct_is_the_kernels() {
        assert_eq!(std::mem::size_of::<LoopConfig>(), 304);
        assert_eq!(safe("nvme0n1p1"), "nvme0n1p1");
        assert_eq!(safe("a-b"), "a_2db");
    }
}
