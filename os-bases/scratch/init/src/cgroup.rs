//! Each system service in a control group of its own (/sys/fs/cgroup/hearth/<name>), so stopping one ends everything it
//! started, whatever it did to hide. Without control groups the manager goes by process groups alone.

use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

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
