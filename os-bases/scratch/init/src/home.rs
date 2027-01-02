//! People's folders on another partition of the PC, where they were before Hearth from scratch came: a PC that moved here from Hearth
//! OS on Debian keeps them in that system's `home` (btrfs), and both use the same ones (../../MOVE-FROM-DEBIAN.md).
//!
//! `/data/system/home.json` says where: `{"fs": "btrfs", "uuid": "...", "folder": "home"}`. Without it they're on Hearth's own data
//! partition, as always. With it:
//!  * nothing in those folders is made, moved or changed by a start (no AppData, no new owner: layout.rs does that for its own only);
//!  * when it can't be opened, **nobody can sign in** and the login screen says why (`MISSING`, `/run/nologin`): an empty home would look
//!    like lost files, and what's changed in it would be in the wrong place. Restarting tries again;
//!  * a system that's asleep (hibernated) has that partition open in its memory: it isn't opened then either;
//!  * what's made for one of the two systems only is each system's own, in the same place: the Store's copies of Hearth's apps
//!    (`OWN`), and what an older version of a program can't open any more once a newer one had it (`COPIED`, the browser's profile), kept on
//!    Hearth's data partition and laid over the other's.

use std::path::Path;

use serde_json::{json, Value};

use crate::{drives, early, etc, keep};

pub const FILE: &str = "/data/system/home.json";
/// Why people's folders aren't there, in words for them; the file isn't there when they are.
pub const MISSING: &str = "/run/hearth/home-missing";
const NOLOGIN: &str = "/run/nologin";
/// Where each person's own-to-this-system folders are really kept.
const KEPT: &str = "/data/system/home-own";
/// In each person's folder: made for the system that's running, not for whoever's files they are.
pub(crate) const OWN: [&str; 2] = [".local/share/hearth/parts", ".local/state/hearth/parts"];
/// ... and what the older of two versions of a program refuses once the newer has had it: each system goes on with a copy of its own from
/// the first start on. Hearth Browser's profile: a Firefox won't open one a newer Firefox used.
const COPIED: [&str; 1] = [".local/share/nimbus/hearth-browser"];

/// What a home server's apps keep in a person's folder: databases, that one system's program at a time may write and an older one may not be able
/// to read once a newer one had them. So each system has its own from the move on, made while nothing ran (moving.rs), and Debian's are never
/// written to from here. Podman's own store too: this system's is newer than Debian's. And the helpers' states (never settings): which image of a
/// container is the right one is written there, and Debian's would refuse its own after an install here.
pub const SERVER_DATA: [&str; 6] = [".local/state/nimbus", "Server apps", ".local/share/hearth/vaultwarden", ".local/share/hearth/nextcloud", ".local/share/hearth/homeassistant", ".local/share/hearth/containers"];
const SERVER_AT: &str = "/run/hearth-server-data";

#[derive(Clone, Debug, PartialEq)]
pub struct Elsewhere {
    pub uuid: String,
    /// The folder of it (a btrfs subvolume) with people's folders in it.
    pub folder: String,
    /// Another folder of it, with this system's own copy of the apps from Flathub that were there (moving.rs).
    pub flatpak: Option<String>,
    /// Another one, with this system's own copy of what a home server's apps keep (`SERVER_DATA`).
    pub server: Option<String>,
}

impl Elsewhere {
    pub fn from_json(v: &Value) -> Option<Elsewhere> {
        let s = |k: &str| v[k].as_str().map(str::to_string).filter(|s| !s.is_empty());
        let e = Elsewhere { uuid: s("uuid")?.to_lowercase(), folder: s("folder")?, flatpak: s("flatpak"), server: s("server") };
        let plain = |t: &str| t.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_@.".contains(&c));
        (v["fs"] == "btrfs" && plain(&e.uuid) && [Some(&e.folder), e.flatpak.as_ref(), e.server.as_ref()].into_iter().flatten().all(|f| plain(f) && !f.contains(".."))).then_some(e)
    }

    pub fn json(&self) -> Value {
        let mut v = json!({"fs": "btrfs", "uuid": self.uuid, "folder": self.folder});
        if let Some(f) = &self.flatpak {
            v["flatpak"] = f.as_str().into();
        }
        if let Some(f) = &self.server {
            v["server"] = f.as_str().into();
        }
        v
    }
}

/// Where people's folders are: None on Hearth's own partition. A file that's there but can't be read is an error, never "here".
pub fn read(file: &Path) -> Result<Option<Elsewhere>, String> {
    let bad = || "Hearth's note of where they are is damaged".to_string();
    match std::fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).ok().and_then(|v| Elsewhere::from_json(&v)).map(Some).ok_or_else(bad),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(bad()),
    }
}

/// The partition people's folders are on, when that's another one: not a drive to give a letter to (hearth-drives).
pub fn device() -> Option<String> {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    mounts.lines().map(|l| l.split(' ').collect::<Vec<_>>()).find(|f| f.get(1) == Some(&"/data/home") && f.get(2) == Some(&"btrfs")).map(|f| f[0].to_string())
}

/// The partition with this btrfs on it.
pub fn find(uuid: &str) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir("/sys/class/block").ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !["loop", "ram", "zram", "ublk", "sr"].iter().any(|p| n.starts_with(p))).collect();
    names.sort();
    names.into_iter().map(|n| format!("/dev/{n}")).find(|d| drives::read_start(d).as_deref().and_then(drives::probe).is_some_and(|f| f.kind == "btrfs" && f.id == uuid))
}

/// A swap file or partition with a sleeping Linux in it: the kernel's mark at the end of its first page.
pub fn holds_a_sleeper(page: &[u8]) -> bool {
    page.get(4086..4096).is_some_and(|m| m.starts_with(b"S1SUSPEND") || m.starts_with(b"S2SUSPEND") || m.starts_with(b"ULSUSPEND") || m.starts_with(b"LINHIB0001"))
}

fn first_page(p: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut b = Vec::new();
    if let Ok(f) = std::fs::File::open(p) {
        let _ = f.take(4096).read_to_end(&mut b);
    }
    b
}

/// Is a Linux on this PC asleep with its drives open? `top`: the btrfs, opened read-only at its top. Its swap files are looked at where
/// the Debian edition makes them, and every partition of the PC.
pub fn asleep(top: &Path) -> bool {
    let mut looked: Vec<std::path::PathBuf> = std::fs::read_dir("/sys/class/block").into_iter().flatten().flatten().filter(|e| e.path().join("partition").exists()).map(|e| Path::new("/dev").join(e.file_name())).collect();
    for root in ["root", "root/ostree/deploy/default"] {
        looked.extend(std::fs::read_dir(top.join(root).join("var/swap")).into_iter().flatten().flatten().map(|e| e.path()));
    }
    looked.iter().any(|p| holds_a_sleeper(&first_page(p)))
}

/// Opens it at `at`. What's wrong otherwise, in words that follow "Your files can't be opened: ".
fn open(e: &Elsewhere, at: &str) -> Result<String, String> {
    // A drive may take a moment to show up.
    let dev = (0..40).find_map(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        find(&e.uuid)
    });
    let dev = dev.ok_or("the part of the drive they're on isn't there")?;
    let look = "/run/hearth/look-home";
    std::fs::create_dir_all(look).map_err(|e| e.to_string())?;
    early::mount(&dev, look, "btrfs", libc::MS_RDONLY, &format!("subvolid=5,{}", keep::leave_alone("btrfs"))).map_err(|e| format!("that part of the drive is damaged ({e})"))?;
    let sleeping = asleep(Path::new(look));
    let there = Path::new(look).join(&e.folder).is_dir();
    let c = std::ffi::CString::new(look).unwrap_or_default();
    if unsafe { libc::umount2(c.as_ptr(), 0) } != 0 {
        return Err("that part of the drive is still in use".into());
    }
    if sleeping {
        return Err("the other Hearth is asleep and still has them open (start that one, and turn it off)".into());
    }
    if !there {
        return Err("the folder they were in isn't there".into());
    }
    early::mount(&dev, at, "btrfs", libc::MS_NOATIME | libc::MS_NOSUID | libc::MS_NODEV, &format!("subvol=/{},compress=zstd:1", e.folder)).map_err(|e| format!("that part of the drive doesn't open ({e})"))?;
    // The kernel can open a damaged one and only let it be read.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new(at).unwrap_or_default();
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0 && s.f_flag & libc::ST_RDONLY != 0 {
        unsafe { libc::umount2(c.as_ptr(), 0) };
        return Err("that part of the drive can only be read, not written".into());
    }
    Ok(dev)
}

/// At a start, before anything uses people's folders. None: they're on Hearth's own partition. True: open; false: they can't be.
pub fn setup(at: &str, people: &[etc::Person], said: &mut Vec<String>) -> Option<bool> {
    let _ = std::fs::remove_file(MISSING);
    let mut server = None;
    let r = match read(Path::new(FILE)) {
        Ok(None) => return None,
        Ok(Some(e)) => open(&e, at).inspect(|d| server = e.server.as_ref().map(|s| (d.clone(), s.clone()))).map(|d| said.push(format!("people's folders are on {d}, shared with the Hearth that was here before"))),
        Err(e) => Err(e),
    };
    let Err(why) = r else {
        for p in people {
            said.extend(own(Path::new(at), p));
        }
        if let Some((dev, folder)) = server {
            said.extend(server_data(&dev, &folder, Path::new(at), people));
        }
        return Some(true);
    };
    let text = format!("Your files can't be opened: {why}. Hearth hasn't changed them. Restart this PC to try again, or pick the Hearth from before in its start menu.");
    said.push(format!("HOME-MISSING: {text}"));
    let _ = std::fs::write(MISSING, format!("{text}\n"));
    // Nobody signs in to a folder that isn't theirs (PAM's own way, session/pam.d/system-login; root still can).
    let _ = std::fs::write(NOLOGIN, format!("{text}\n"));
    // What a program could still write there would be lost, or in the wrong place: nothing can.
    let _ = early::mount("hearth-no-home", at, "tmpfs", libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV, "size=4k,mode=755");
    Some(false)
}

/// The apps from Flathub that came along, in their place (once /var/lib is there). Without them the PC only has fewer apps.
pub fn apps(said: &mut Vec<String>) {
    let Ok(Some(Elsewhere { flatpak: Some(f), .. })) = read(Path::new(FILE)) else { return };
    let Some(dev) = device() else { return };
    let at = "/var/lib/flatpak";
    let r = std::fs::create_dir_all(at).and_then(|()| early::mount(&dev, at, "btrfs", libc::MS_NOATIME | libc::MS_NOSUID | libc::MS_NODEV, &format!("subvol=/{f},compress=zstd:1")));
    if let Err(e) = r {
        said.push(format!("the apps from Flathub that came along can't be opened: {e}"));
    }
}

/// This system's own copy of what the server apps keep, over the other's. Where it can't be opened nothing is there and nothing can be written:
/// an app that doesn't start is better than two systems in one database.
fn server_data(dev: &str, folder: &str, homes: &Path, people: &[etc::Person]) -> Vec<String> {
    let mut said = Vec::new();
    let opened = std::fs::create_dir_all(SERVER_AT).and_then(|()| early::mount(dev, SERVER_AT, "btrfs", libc::MS_NOATIME | libc::MS_NOSUID | libc::MS_NODEV, &format!("subvol=/{folder},compress=zstd:1")));
    if let Err(e) = &opened {
        said.push(format!("SERVER-APPS-OFF: this system's own copy of the server apps' data can't be opened ({e}). The other Hearth's is left alone"));
    }
    for p in people.iter().filter(|p| homes.join(&p.name).is_dir()) {
        let home = homes.join(&p.name);
        for f in SERVER_DATA {
            let (kept, at) = (Path::new(SERVER_AT).join(&p.name).join(f), home.join(f));
            let to = at.to_string_lossy().into_owned();
            let r = folders(&home, f, p).and_then(|()| match &opened {
                Ok(()) => folders(Path::new(SERVER_AT), &format!("{}/{f}", p.name), p).and_then(|()| early::mount(&kept.to_string_lossy(), &to, "", libc::MS_BIND, "")),
                Err(e) => Err(std::io::Error::other(e.to_string())),
            });
            if let Err(e) = r {
                said.push(format!("{}'s {f} is closed: {e}", p.name));
                let _ = early::mount("hearth-closed", &to, "tmpfs", libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV, "size=4k,mode=755");
            }
        }
    }
    said
}

/// This system's own copies in a person's folder, over the other system's.
fn own(homes: &Path, p: &etc::Person) -> Vec<String> {
    let mut said = Vec::new();
    let home = homes.join(&p.name);
    if !home.is_dir() {
        return said;
    }
    for f in COPIED {
        said.extend(copy_once(&home.join(f), &Path::new(KEPT).join(&p.name).join(f)));
    }
    for f in OWN.into_iter().chain(COPIED) {
        let (kept, at) = (Path::new(KEPT).join(&p.name).join(f), home.join(f));
        // (one that's made here is only theirs to look in, as the program itself makes it: Debian's browser keeps the rights it finds)
        let private = COPIED.contains(&f);
        let new = [&kept, &at].map(|d| private && !d.exists());
        let made = std::fs::create_dir_all(&kept).and_then(|()| give(&kept, p)).and_then(|()| folders(&home, f, p));
        let made = made.and_then(|()| [&kept, &at].into_iter().zip(new).filter(|(_, n)| *n).try_for_each(|(d, _)| only_theirs(d)));
        if let Err(e) = made.and_then(|()| early::mount(&kept.to_string_lossy(), &at.to_string_lossy(), "", libc::MS_BIND, "")) {
            said.push(format!("{}: this system's own copies of Hearth's apps aren't used: {e}", p.name));
        }
    }
    said
}

/// This system's own copy of a folder, made once (whole, or not at all: under another name until it's done).
fn copy_once(from: &Path, to: &Path) -> Option<String> {
    if to.exists() || !from.is_dir() {
        return None;
    }
    let half = to.with_extension("half");
    let _ = std::fs::remove_dir_all(&half);
    let made = std::fs::create_dir_all(to.parent()?).and_then(|()| crate::btrfs::copy_tree(from, &half)).and_then(|_| crate::btrfs::sync(&std::fs::File::open(&half)?)).and_then(|()| std::fs::rename(&half, to));
    let e = made.err()?;
    // (never the other system's own instead: it couldn't open it any more)
    let _ = std::fs::remove_dir_all(&half);
    Some(format!("a copy of {} couldn't be made ({e}): it starts empty here, and is as it was in the other Hearth", from.display()))
}

fn give(at: &Path, p: &etc::Person) -> std::io::Result<()> {
    std::os::unix::fs::lchown(at, Some(p.uid), Some(p.gid))
}

fn only_theirs(d: &Path) -> std::io::Result<()> {
    std::fs::set_permissions(d, std::os::unix::fs::PermissionsExt::from_mode(0o700))
}

/// Makes the folders down to `f` where they aren't yet, the person's own. Never follows a link out of their folder.
fn folders(home: &Path, f: &str, p: &etc::Person) -> std::io::Result<()> {
    let mut at = home.to_path_buf();
    for part in f.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(std::io::Error::other(format!("{} isn't a folder", at.display()))),
            Err(_) => {
                std::fs::create_dir(&at)?;
                give(&at, p)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_that_cant_be_read_is_never_taken_for_none() {
        let d = std::env::temp_dir().join(format!("hearth-home-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("home.json");
        assert_eq!(read(&f), Ok(None));
        let e = Elsewhere { uuid: "0f0e-11".into(), folder: "home".into(), flatpak: Some("hearth-flatpak".into()), server: Some("hearth-server".into()) };
        std::fs::write(&f, e.json().to_string()).unwrap();
        assert_eq!(read(&f), Ok(Some(e)));
        for t in ["", "{", "{}", "\0\0\0", r#"{"fs":"btrfs","uuid":"a","folder":"../x"}"#, r#"{"fs":"btrfs","uuid":"a","folder":"home,ro"}"#, r#"{"fs":"ext4","uuid":"a","folder":"home"}"#] {
            std::fs::write(&f, t).unwrap();
            assert!(read(&f).is_err(), "{t}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_sleeping_linux_is_seen() {
        let mut b = vec![0u8; 4096];
        b[4086..4096].copy_from_slice(b"SWAPSPACE2");
        assert!(!holds_a_sleeper(&b) && !holds_a_sleeper(&[]) && !holds_a_sleeper(&b[..100]));
        b[4086..4096].copy_from_slice(b"S1SUSPEND\0");
        assert!(holds_a_sleeper(&b));
    }

    #[test]
    fn a_copy_is_made_once_and_whole() {
        let d = std::env::temp_dir().join(format!("hearth-home-c-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p/x")).unwrap();
        std::fs::write(d.join("p/x/places"), "1").unwrap();
        assert_eq!(copy_once(&d.join("p"), &d.join("own/p")), None);
        std::fs::write(d.join("p/x/places"), "2").unwrap();
        assert_eq!(copy_once(&d.join("p"), &d.join("own/p")), None);
        assert_eq!(std::fs::read_to_string(d.join("own/p/x/places")).unwrap(), "1", "its own from then on");
        assert_eq!(copy_once(&d.join("not there"), &d.join("own/q")), None);
        assert!(!d.join("own/q").exists() && !d.join("own/p.half").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn folders_are_made_only_inside_a_persons_own() {
        let d = std::env::temp_dir().join(format!("hearth-home-f-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sam/.local")).unwrap();
        let p = etc::Person { name: "sam".into(), uid: unsafe { libc::getuid() }, gid: unsafe { libc::getgid() } };
        folders(&d.join("sam"), OWN[0], &p).unwrap();
        assert!(d.join("sam/.local/share/hearth/parts").is_dir());
        folders(&d.join("sam"), COPIED[0], &p).unwrap();
        only_theirs(&d.join("sam").join(COPIED[0])).unwrap();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(d.join("sam").join(COPIED[0])).unwrap().permissions()) & 0o777, 0o700);
        std::os::unix::fs::symlink("/tmp", d.join("sam/.local/state")).unwrap();
        assert!(folders(&d.join("sam"), OWN[1], &p).is_err(), "never through a link");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
