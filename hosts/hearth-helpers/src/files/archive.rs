//! Which files are archives. (Packing and unpacking are still the Python's.)
pub const EXT: [&str; 22] = [".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tbz", ".tar.zst", ".tzst", ".tar", ".zip", ".7z", ".rar", ".gz", ".xz", ".bz2", ".zst", ".iso", ".cbz", ".cbr", ".jar", ".apk"];
pub const TYPES: [&str; 14] = ["application/zip", "application/x-tar", "application/x-compressed-tar", "application/x-xz-compressed-tar", "application/x-bzip2-compressed-tar", "application/x-zstd-compressed-tar",
    "application/gzip", "application/x-gzip", "application/x-xz", "application/x-bzip2", "application/zstd", "application/x-7z-compressed", "application/vnd.rar", "application/x-rar"];
pub fn is_archive(name: &str) -> bool { let l = name.to_lowercase(); EXT.iter().any(|e| l.ends_with(e)) }
