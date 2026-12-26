//! What happened last time: a start that ended without turning off properly is noticed. When the kernel itself crashed, its
//! last words, which the PC kept in its own memory (pstore: UEFI variables), are put with that start's logs.
//!
//!   /data/system/log/0      this start's logs (/run/log is the same folder), 1 the one before, up to 4 (early.rs keeps
//!                           them; `keep_starts` here does the same when it hasn't): every service's log, kernel.log,
//!                           start-times, and crash-*.txt when the kernel crashed in it
//!   /run/hearth/last-start.json     how the last one ended: clean, crash or stopped (power cut, hang, held button)

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const KEEP: usize = 5;
const LOGS: &str = "/data/system/log";

/// How a start ended, by its folder: its "ended" file says clean when it was turned off properly.
pub fn ended(dir: &Path, crashed: bool) -> &'static str {
    if crashed {
        "crash"
    } else if std::fs::read_to_string(dir.join("ended")).unwrap_or_default().starts_with("clean") {
        "clean"
    } else {
        "stopped"
    }
}

/// Moves each start's folder on by one (0 to 1, 1 to 2...) and makes a new 0.
pub fn keep_starts(base: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(base)?;
    let _ = std::fs::remove_dir_all(base.join((KEEP - 1).to_string()));
    for n in (0..KEEP - 1).rev() {
        let _ = std::fs::rename(base.join(n.to_string()), base.join((n + 1).to_string()));
    }
    std::fs::create_dir_all(base.join("0"))?;
    Ok(base.join("0"))
}

/// Moves the kernel's last words into `dir`: the PC's memory for them is small, so they're only taken away once they're
/// safely on the disk.
///
/// `leave`: Hearth runs from the USB stick, and the PC's memory is the PC's: nothing is taken out of it, and only what was said after
/// that time (since the last start from the stick) is this Hearth's own.
fn keep_crash(pstore: &Path, dir: &Path, leave: Option<std::time::SystemTime>) -> Vec<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(pstore).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    let mut kept = Vec::new();
    for f in files {
        if leave.is_some_and(|since| std::fs::metadata(&f).and_then(|m| m.modified()).map_or(true, |t| t < since)) {
            continue;
        }
        let mut data = Vec::new();
        if std::fs::File::open(&f).and_then(|mut h| h.read_to_end(&mut data)).is_err() || data.is_empty() {
            continue;
        }
        let name = format!("crash-{}.txt", f.file_name().unwrap_or_default().to_string_lossy());
        let saved = std::fs::File::create(dir.join(&name)).and_then(|mut o| o.write_all(&data).and_then(|()| o.sync_all()));
        if saved.is_ok() {
            if leave.is_none() {
                let _ = std::fs::remove_file(&f);
            }
            kept.push(name);
        }
    }
    kept
}

/// What the desktop (and Send logs) reads.
pub fn last_start_json(how: &str, dir: &Path, kept: &[String]) -> String {
    serde_json::json!({ "ended": how, "logs": dir.display().to_string(), "crash": kept }).to_string() + "\n"
}

/// Is something mounted on this very folder?
pub fn mounted(place: &str) -> bool {
    std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines().any(|l| l.split(' ').nth(1) == Some(place))
}

/// The whole of it, from hearth-init once your files are in place. `mount` as in layout.rs. `disk`: there's a data partition.
pub fn setup(disk: bool, mount: &dyn Fn(&str, &str, &str, libc::c_ulong) -> bool) -> Vec<String> {
    let mut said = Vec::new();
    let _ = std::fs::create_dir_all("/run/hearth");
    if Path::new("/sys/fs/pstore").exists() {
        mount("pstore", "/sys/fs/pstore", "pstore", 0);
    }
    if !disk {
        return said;
    }
    let base = Path::new(LOGS);
    if !mounted("/run/log") {
        match keep_starts(base) {
            Ok(dir) => {
                // What was written so far goes along, then /run/log is this start's folder.
                for e in std::fs::read_dir("/run/log").into_iter().flatten().flatten() {
                    let _ = std::fs::copy(e.path(), dir.join(e.file_name()));
                }
                mount(&dir.to_string_lossy(), "/run/log", "", libc::MS_BIND);
            }
            Err(e) => {
                said.push(format!("logs: can't be kept on the disk: {e}"));
                return said;
            }
        }
    }
    let last = base.join("1");
    if !last.is_dir() {
        return said;
    }
    // (when that start began: its oldest log)
    let leave = crate::keep::from_stick().then(|| {
        let began = std::fs::read_dir(&last).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()?.modified().ok()).min();
        began.unwrap_or_else(std::time::SystemTime::now)
    });
    let kept = keep_crash(Path::new("/sys/fs/pstore"), &last, leave);
    let how = ended(&last, !kept.is_empty());
    let words = match how {
        "clean" => "turned off properly",
        "crash" => "the kernel crashed",
        _ => "it stopped without turning off (a power cut, a hang, or the power button held)",
    };
    said.push(format!("last start: {words}; its logs: {}", last.display()));
    if !kept.is_empty() {
        said.push(format!("LAST-START-CRASHED: what the kernel said last is kept ({})", kept.join(", ")));
    }
    let _ = std::fs::write("/run/hearth/last-start.json", last_start_json(how, &last, &kept));
    said
}

/// The kernel's messages into /run/log/kernel.log as they come, and logs that grow too big started over.
pub fn follow_kernel() {
    std::thread::spawn(|| {
        let Ok(mut k) = std::fs::File::open("/dev/kmsg") else { return };
        let mut b = vec![0u8; 8192];
        loop {
            match k.read(&mut b) {
                Ok(0) => break,
                Ok(n) => {
                    if let Some(line) = kernel_line(&String::from_utf8_lossy(&b[..n])) {
                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/kernel.log") {
                            let _ = writeln!(f, "{line}");
                        }
                    }
                }
                // Some were lost (more came than were read): go on with the next.
                Err(e) if e.raw_os_error() == Some(libc::EPIPE) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
}

/// "6,339,5140900,-;NET: Registered" -> "[    5.140900] NET: Registered"
pub fn kernel_line(raw: &str) -> Option<String> {
    let (head, text) = raw.split_once(';')?;
    let us: u64 = head.split(',').nth(2)?.parse().ok()?;
    Some(format!("[{:5}.{:06}] {}", us / 1_000_000, us % 1_000_000, text.lines().next().unwrap_or("")))
}

/// Turned off properly: the last thing written before the disks are let go.
pub fn mark_clean() {
    let _ = std::fs::write("/run/log/ended", format!("clean {}\n", crate::files::since_start_ms()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_are_kept_and_told_apart() {
        let d = std::env::temp_dir().join(format!("hearth-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (logs, ps) = (d.join("logs"), d.join("pstore"));
        std::fs::create_dir_all(&ps).unwrap();
        let now = keep_starts(&logs).unwrap();
        std::fs::write(now.join("ended"), "clean 5\n").unwrap();
        keep_starts(&logs).unwrap();
        assert_eq!(ended(&logs.join("1"), false), "clean");
        // the next one never says it ended
        keep_starts(&logs).unwrap();
        assert_eq!(ended(&logs.join("1"), false), "stopped");
        assert_eq!(ended(&logs.join("2"), false), "clean");
        // the kernel's last words go with the start they belong to, and leave the PC's memory
        std::fs::write(ps.join("dmesg-efi_pstore-1"), "Kernel panic").unwrap();
        // from the USB stick: what the PC kept before isn't touched, nor taken for ours; what's new is copied and stays
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        assert!(keep_crash(&ps, &logs.join("2"), Some(later)).is_empty());
        assert_eq!(keep_crash(&ps, &logs.join("2"), Some(std::time::UNIX_EPOCH)).len(), 1);
        assert!(ps.join("dmesg-efi_pstore-1").exists());
        let kept = keep_crash(&ps, &logs.join("1"), None);
        assert_eq!(kept, ["crash-dmesg-efi_pstore-1.txt"]);
        assert!(logs.join("1").join(&kept[0]).exists() && !ps.join("dmesg-efi_pstore-1").exists());
        for _ in 0..10 {
            keep_starts(&logs).unwrap();
        }
        assert_eq!(std::fs::read_dir(&logs).unwrap().count(), KEEP);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn kernel_lines_read_like_dmesg() {
        assert_eq!(kernel_line("6,339,5140900,-;NET: Registered\n SUBSYSTEM=x\n").unwrap(), "[    5.140900] NET: Registered");
        assert!(kernel_line("rubbish").is_none());
    }
}
