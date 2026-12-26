//! What every Linux program expects to find when it starts: terminals, shared memory and control groups, folders in /var
//! and /run that can be written, and the kernel's settings (sysctl.d). What's kept (logs, caches, what apps in /opt and
//! /usr/local brought) is on the data partition, which both system slots share. /etc is early.rs's.

use std::ffi::CString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::accounts;

/// mount(2), with its options. A folder already mounted is fine.
pub fn mount(source: &str, target: &str, kind: &str, flags: libc::c_ulong, options: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(target);
    let c = |s: &str| CString::new(s).unwrap_or_default();
    let (s, t, k, o) = (c(source), c(target), c(kind), c(options));
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), k.as_ptr(), flags, o.as_ptr() as *const libc::c_void) };
    if r != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EBUSY) {
            return Err(format!("{target}: {e}"));
        }
    }
    Ok(())
}

fn folder(path: &str, mode: u32) {
    let _ = std::fs::create_dir_all(path);
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

/// The kernel's own file systems besides /proc, /sys and /dev (terminals, shared memory, control groups).
pub fn kernel_folders() -> Vec<String> {
    let mut said = Vec::new();
    let _ = std::fs::set_permissions("/run", std::fs::Permissions::from_mode(0o755));
    let quiet = libc::MS_NOSUID | libc::MS_NOEXEC | libc::MS_NODEV;
    for (source, target, flags, options) in [
        ("devpts", "/dev/pts", libc::MS_NOSUID | libc::MS_NOEXEC, "gid=5,mode=620,ptmxmode=666"),
        ("tmpfs", "/dev/shm", libc::MS_NOSUID | libc::MS_NODEV, "mode=1777"),
        ("mqueue", "/dev/mqueue", quiet, ""),
        ("cgroup2", "/sys/fs/cgroup", quiet, "nsdelegate"),
        ("securityfs", "/sys/kernel/security", quiet, ""),
        ("efivarfs", "/sys/firmware/efi/efivars", quiet, ""),
        ("fusectl", "/sys/fs/fuse/connections", quiet, ""),
    ] {
        // Those in /sys are only there when the kernel (or the PC) has them.
        if target.starts_with("/sys") && !Path::new(target).exists() {
            continue;
        }
        // From the USB stick this PC's start-up list stays as it is (keep.rs); the installer opens it when it needs it.
        let flags = if source == "efivarfs" && crate::keep::from_stick() { flags | libc::MS_RDONLY } else { flags };
        if let Err(e) = mount(source, target, source, flags, options) {
            if !target.starts_with("/sys/firmware") {
                said.push(format!("couldn't mount {source} on {e}"));
            }
        }
    }
    for (link, to) in [("/dev/fd", "/proc/self/fd"), ("/dev/stdin", "/proc/self/fd/0"), ("/dev/stdout", "/proc/self/fd/1"), ("/dev/stderr", "/proc/self/fd/2")] {
        if std::fs::symlink_metadata(link).is_err() {
            let _ = std::os::unix::fs::symlink(to, link);
        }
    }
    folder("/run/lock", 0o1777);
    folder("/run/user", 0o755);
    folder("/run/hearth", 0o755);
    said
}

/// The folders in /var and beside it that programs write in, and the kernel's settings. /data must be there (layout.rs).
/// What can't be kept is said and works in memory until the restart: a start never stops here.
pub fn setup() -> Vec<String> {
    let mut said = Vec::new();
    for (kept, place, mode) in [
        ("/data/system/varlog", "/var/log", 0o755),
        ("/data/system/cache", "/var/cache", 0o755),
        ("/data/system/spool", "/var/spool", 0o755),
        ("/data/system/tmp", "/var/tmp", 0o1777),
        ("/data/system/root", "/root", 0o700),
        ("/data/system/opt", "/opt", 0o755),
        ("/data/system/local", "/usr/local", 0o755),
    ] {
        folder(kept, mode);
        // A system without the folder to put it on (read-only) can't have it: said below.
        if let Err(e) = mount(kept, place, "", libc::MS_BIND, "") {
            said.push(format!("couldn't keep {e}"));
        }
    }
    // Every service's log in one place, whichever name is used.
    if std::fs::symlink_metadata("/var/log/hearth").is_err() {
        let _ = std::os::unix::fs::symlink("/run/log", "/var/log/hearth");
    }
    said.extend(sysctls(&["/usr/lib/sysctl.d", "/etc/sysctl.d"], Path::new("/proc/sys")));
    said.extend(folders(&["/usr/lib/tmpfiles.d", "/etc/tmpfiles.d"]));
    said
}

fn files(dirs: &[&str]) -> Vec<std::path::PathBuf> {
    // The same name in a later folder takes the place of the earlier one.
    let mut by: std::collections::BTreeMap<String, std::path::PathBuf> = Default::default();
    for d in dirs {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".conf") {
                by.insert(n, e.path());
            }
        }
    }
    by.into_values().collect()
}

/// Kernel settings (`name = value` in sysctl.d). One this kernel doesn't have is passed over.
pub fn sysctls(dirs: &[&str], root: &Path) -> Vec<String> {
    let mut said = Vec::new();
    for f in files(dirs) {
        for l in std::fs::read_to_string(&f).unwrap_or_default().lines().map(str::trim) {
            if l.starts_with(['#', ';']) {
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            let k = k.trim().trim_start_matches('-');
            if k.contains("..") {
                continue;
            }
            let p = root.join(k.replace('.', "/"));
            if p.exists() {
                if let Err(e) = std::fs::write(&p, v.trim()) {
                    said.push(format!("kernel setting {k}: {e}"));
                }
            }
        }
    }
    said
}

/// Folders and links services need to find (tmpfiles.d: d, D, L, L+ and f lines; the rest isn't needed here).
pub fn folders(dirs: &[&str]) -> Vec<String> {
    let mut said = Vec::new();
    for f in files(dirs) {
        for l in std::fs::read_to_string(&f).unwrap_or_default().lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() < 2 || w[0].starts_with('#') || !w[1].starts_with('/') || w[1].contains('%') {
                continue;
            }
            let kind = w[0].trim_end_matches(['!', '-', '=']);
            let mode = w.get(2).and_then(|m| u32::from_str_radix(m.trim_start_matches(['~', ':']), 8).ok());
            let p = Path::new(w[1]);
            let done = match kind {
                "d" | "D" => std::fs::create_dir_all(p),
                "f" if !p.exists() => std::fs::write(p, w.get(6..).unwrap_or(&[]).join(" ")),
                "L" | "L+" => {
                    if kind == "L+" && std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir()) {
                        let _ = std::fs::remove_file(p);
                    }
                    if std::fs::symlink_metadata(p).is_err() { std::os::unix::fs::symlink(w.get(6).unwrap_or(&""), p) } else { Ok(()) }
                }
                _ => continue,
            };
            if let Err(e) = done {
                said.push(format!("{}: {e}", w[1]));
                continue;
            }
            if matches!(kind, "d" | "D" | "f") {
                if let Some(m) = mode {
                    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
                }
                let user = w.get(3).filter(|t| **t != "-").and_then(|t| accounts::lookup(t)).map(|p| p.uid);
                let group = w.get(4).filter(|t| **t != "-").and_then(|t| accounts::group(t));
                if user.is_some() || group.is_some() {
                    let _ = std::os::unix::fs::chown(p, user, group);
                }
            }
        }
    }
    said
}

/// Everything off the disks before the power goes: what was running is ended already.
pub fn unmount_all() {
    unsafe { libc::sync() };
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let mut list: Vec<(String, String)> = mounts.lines().filter_map(|l| Some((l.split(' ').nth(1)?.replace("\\040", " "), l.split(' ').nth(2)?.to_string()))).collect();
    list.reverse();
    // People's drives first. Once they're all closed properly, what a later look finds in one's journal isn't Hearth's (keep.rs).
    let drives: Vec<CString> = list.iter().filter(|(m, _)| m.starts_with("/run/media/")).filter_map(|(m, _)| CString::new(m.as_str()).ok()).collect();
    if drives.iter().fold(true, |all, c| unsafe { libc::umount2(c.as_ptr(), 0) } == 0 && all) {
        crate::keep::all_closed();
    }
    // Twice: some are held by others in the list.
    for _ in 0..2 {
        for (m, kind) in &list {
            if m == "/" || ["proc", "sysfs", "devtmpfs", "devpts", "cgroup2", "rootfs"].contains(&kind.as_str()) || (kind == "tmpfs" && m != "/data") {
                continue;
            }
            let c = CString::new(m.as_str()).unwrap_or_default();
            unsafe { libc::umount2(c.as_ptr(), 0) };
        }
    }
    // Still held: at least nothing more is written to it.
    for m in ["/data/home", "/data", "/boot/efi"] {
        let c = CString::new(m).unwrap_or_default();
        unsafe {
            libc::mount(std::ptr::null(), c.as_ptr(), std::ptr::null(), libc::MS_REMOUNT | libc::MS_RDONLY, std::ptr::null());
        }
    }
    unsafe { libc::sync() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_settings_and_folders_are_read() {
        let d = std::env::temp_dir().join(format!("hearth-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["a", "b", "sys/vm"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        std::fs::write(d.join("sys/vm/max_map_count"), "65530").unwrap();
        std::fs::write(d.join("a/60.conf"), "# games\nvm.max_map_count = 1\n").unwrap();
        std::fs::write(d.join("b/60.conf"), "vm.max_map_count = 2147483642\n-vm.not_here = 1\n").unwrap();
        let (a, b) = (d.join("a").display().to_string(), d.join("b").display().to_string());
        assert!(sysctls(&[&a, &b], &d.join("sys")).is_empty());
        assert_eq!(std::fs::read_to_string(d.join("sys/vm/max_map_count")).unwrap(), "2147483642", "the later folder's file wins");
        std::fs::write(d.join("a/60.conf"), format!("d {0}/made 0750 - - -\nL {0}/link - - - - made\nz /x\n", d.display())).unwrap();
        assert!(folders(&[&a]).is_empty());
        assert_eq!(std::fs::metadata(d.join("made")).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(std::fs::read_link(d.join("link")).unwrap(), Path::new("made"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
