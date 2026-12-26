//! Each system service in a control group of its own (/sys/fs/cgroup/hearth/<name>), so stopping one ends everything it
//! started, whatever it did to hide. Without control groups the manager goes by process groups alone.

use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const ROOT: &str = "/sys/fs/cgroup";

fn dir(name: &str) -> PathBuf {
    PathBuf::from(ROOT).join("hearth").join(name.replace('/', "_"))
}

/// Opened before the service starts; the new process writes "0" into it to move itself in.
pub fn procs(name: &str) -> Option<std::fs::File> {
    if !PathBuf::from(ROOT).join("cgroup.procs").exists() {
        return None;
    }
    std::fs::create_dir_all(dir(name)).ok()?;
    std::fs::OpenOptions::new().write(true).custom_flags(libc::O_CLOEXEC).open(dir(name).join("cgroup.procs")).ok()
}

/// Ends whatever is left of a service.
pub fn kill(name: &str, system: bool) {
    if system && !name.is_empty() {
        let _ = std::fs::write(dir(name).join("cgroup.kill"), "1");
    }
}

// ------------------------------------------------------------------ which cores (cpuset)
// While a game has cores of its own (hearth-hwset's Game cores), the PC's services are kept on the others.

/// The one service that's left alone: signing in, whose group may still hold what people started, their games too.
pub const PEOPLES: &str = "login";

/// "0-3,8" as the numbers in it; None when it isn't a list of cores.
pub fn core_list(text: &str) -> Option<Vec<u32>> {
    let mut v = Vec::new();
    for part in text.split([',', ' ']).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
        if a > b || b > 8191 {
            return None;
        }
        v.extend(a..=b);
    }
    v.sort_unstable();
    v.dedup();
    Some(v)
}

/// Whether these are cores this PC has (and at least one).
pub fn real_cores(text: &str, online: &str) -> bool {
    match (core_list(text), core_list(online.trim())) {
        (Some(v), Some(on)) => !v.is_empty() && v.iter().all(|c| on.contains(c)),
        _ => false,
    }
}

pub fn online() -> String {
    std::fs::read_to_string("/sys/devices/system/cpu/online").unwrap_or_default()
}

/// Keeps one service on these cores ("": every core again).
pub fn cores(name: &str, list: &str) -> std::io::Result<()> {
    cores_at(Path::new(ROOT), name, list)
}

fn cores_at(root: &Path, name: &str, list: &str) -> std::io::Result<()> {
    let ours = root.join("hearth");
    let group = ours.join(name.replace('/', "_"));
    if name == PEOPLES || !group.is_dir() {
        return Ok(());
    }
    if !group.join("cpuset.cpus").exists() {
        if list.is_empty() {
            return Ok(());
        }
        // The kernel hands this kind of limit down one level at a time.
        std::fs::write(root.join("cgroup.subtree_control"), "+cpuset")?;
        std::fs::write(ours.join("cgroup.subtree_control"), "+cpuset")?;
    }
    std::fs::write(group.join("cpuset.cpus"), format!("{list}\n"))
}

/// The service a program belongs to ("" when it's nobody's: somebody typed it).
pub fn service_of(pid: i32) -> String {
    service_in(&std::fs::read_to_string(format!("/proc/{pid}/cgroup")).unwrap_or_default())
}

fn service_in(text: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix("0::/hearth/")).and_then(|r| r.split('/').next()).filter(|n| *n != PEOPLES).unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_of_cores() {
        assert_eq!(core_list("0-2,5"), Some(vec![0, 1, 2, 5]));
        assert_eq!(core_list("3 1,1"), Some(vec![1, 3]));
        assert_eq!((core_list("2-1"), core_list("x"), core_list("0-99999")), (None, None, None));
        assert!(real_cores("0,1", "0-3\n") && !real_cores("", "0-3") && !real_cores("3-4", "0-3"), "never none, never ones it hasn't got");
    }

    #[test]
    fn who_asked() {
        assert_eq!(service_in("0::/hearth/hearth-gamecores\n"), "hearth-gamecores");
        assert_eq!(service_in("0::/hearth/box/inner\n"), "box");
        assert_eq!((service_in("0::/\n"), service_in("0::/hearth/login\n")), (String::new(), String::new()));
    }

    #[test]
    fn a_service_is_kept_on_some_cores_and_let_go() {
        let d = std::env::temp_dir().join(format!("hearth-cores-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["updates", "login"] {
            std::fs::create_dir_all(d.join("hearth").join(n)).unwrap();
        }
        let read = |f: &str| std::fs::read_to_string(d.join(f)).ok();
        cores_at(&d, "updates", "").unwrap();
        assert_eq!(read("hearth/updates/cpuset.cpus"), None, "nothing to give back: nothing is touched");
        cores_at(&d, "updates", "0-1").unwrap();
        assert_eq!((read("cgroup.subtree_control").as_deref(), read("hearth/cgroup.subtree_control").as_deref()), (Some("+cpuset"), Some("+cpuset")));
        assert_eq!(read("hearth/updates/cpuset.cpus").as_deref(), Some("0-1\n"));
        cores_at(&d, "updates", "").unwrap();
        assert_eq!(read("hearth/updates/cpuset.cpus").as_deref(), Some("\n"));
        cores_at(&d, "login", "0-1").unwrap();
        cores_at(&d, "not-running", "0-1").unwrap();
        assert_eq!(read("hearth/login/cpuset.cpus"), None, "what people started is never held to the system's cores");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
