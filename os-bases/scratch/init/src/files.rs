//! Small files Hearth keeps for itself: read with a second copy to fall back on, written whole or not at all.

use std::io::Write;
use std::path::{Path, PathBuf};

fn beside(p: &Path, end: &str) -> PathBuf {
    let mut n = p.file_name().unwrap_or_default().to_os_string();
    n.push(end);
    p.with_file_name(n)
}

/// Writes `text` to `p`: a new file first, put in its place when it's all on the disk; the one before stays as .bak.
pub fn write_whole(p: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let new = beside(p, ".new");
    let mut f = std::fs::File::create(&new)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    if p.exists() {
        let _ = std::fs::copy(p, beside(p, ".bak"));
    }
    std::fs::rename(&new, p)
}

/// Reads `p`, or its .bak when `good` says the first can't be right. None when neither can be read.
pub fn read_good(p: &Path, good: &dyn Fn(&str) -> bool) -> Option<String> {
    [p.to_path_buf(), beside(p, ".bak")].iter().find_map(|f| std::fs::read_to_string(f).ok().filter(|t| good(t)))
}

/// Milliseconds since the kernel started (time asleep counted too).
pub fn since_start_ms() -> u64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
    t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000
}

/// Notes when something in the start was reached (/run/log/start-times: "1234 drivers loaded"), to see what waits.
pub fn mark(what: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/start-times") {
        let _ = writeln!(f, "{} {what}", since_start_ms());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_read_from_its_copy() {
        let d = std::env::temp_dir().join(format!("hearth-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("state");
        let good = |t: &str| t.starts_with("v1\n");
        assert!(read_good(&p, &good).is_none());
        write_whole(&p, "v1\na").unwrap();
        write_whole(&p, "v1\nb").unwrap();
        assert_eq!(read_good(&p, &good).unwrap(), "v1\nb");
        std::fs::write(&p, "").unwrap();
        assert_eq!(read_good(&p, &good).unwrap(), "v1\na");
        let _ = std::fs::remove_dir_all(&d);
    }
}
