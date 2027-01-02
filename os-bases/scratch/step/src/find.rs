//! Where things are on this PC's drives, by what's really on them. Nothing here writes.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

/// Every partition there is, as the kernel calls it ("nvme0n1p3").
pub fn partitions() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/sys/class/block").into_iter().flatten().flatten().filter(|e| e.path().join("partition").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with("loop")).collect();
    v.sort();
    v
}

/// The number of the Btrfs on it, as it's written everywhere ("0d7ae2de-3d2e-...").
pub fn btrfs(dev: &Path) -> Option<String> {
    let mut b = [0u8; 0x48];
    File::open(dev).ok()?.read_exact_at(&mut b, 0x10000).ok()?;
    (&b[0x40..0x48] == b"_BHRfS_M").then(|| uuid(&b[0x20..0x30]))
}

pub fn uuid(b: &[u8]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

pub fn is_fat(dev: &Path) -> bool {
    let mut b = [0u8; 512];
    File::open(dev).is_ok_and(|f| f.read_exact_at(&mut b, 0).is_ok()) && b[510..] == [0x55, 0xaa] && (&b[82..87] == b"FAT32" || b[54..57] == *b"FAT")
}

/// A path inside a file system somebody else wrote down: never out of it.
pub fn inside(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && p.split('/').all(|x| !x.is_empty() && x != "." && x != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_as_everywhere_else() {
        let b: Vec<u8> = (0..16).collect();
        assert_eq!(uuid(&b), "00010203-0405-0607-0809-0a0b0c0d0e0f");
    }

    #[test]
    fn a_path_cannot_leave_its_file_system() {
        for (p, ok) in [("root/var/lib/x", true), ("../etc", false), ("/etc", false), ("a//b", false), ("a/./b", false), ("", false)] {
            assert_eq!(inside(p), ok, "{p}");
        }
    }
}
