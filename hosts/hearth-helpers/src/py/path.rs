//! os.path and the bits of os and shutil the programs use, on the text form of mod.rs.
use super::{cstr, env, from_bytes, from_os, p};
use std::os::unix::fs::MetadataExt;

pub type Meta = std::fs::Metadata;

pub fn home() -> String { abspath(&expanduser("~")) }
pub fn expanduser(s: &str) -> String {
    let Some(rest) = s.strip_prefix('~') else { return s.to_string() };
    let (who, tail) = match rest.find('/') { Some(i) => rest.split_at(i), None => (rest, "") };
    let h = if who.is_empty() { env("HOME").or_else(|| user_of(uid()).map(|u| u.1)) } else { home_of(who) };
    let Some(h) = h else { return s.to_string() };
    let h = h.trim_end_matches('/');
    let r = format!("{h}{tail}");
    if r.is_empty() { "/".into() } else { r }
}
pub fn normpath(s: &str) -> String {
    if s.is_empty() { return ".".into(); }
    // POSIX: exactly two slashes at the start stay two.
    let root = if s.starts_with("//") && !s.starts_with("///") { "//" } else if s.starts_with('/') { "/" } else { "" };
    let mut out: Vec<&str> = Vec::new();
    for c in s.split('/') {
        match c {
            "" | "." => {}
            ".." if root.is_empty() && out.last().is_none_or(|l| *l == "..") => out.push(".."),
            ".." => { out.pop(); }
            c => out.push(c),
        }
    }
    let r = format!("{root}{}", out.join("/"));
    if r.is_empty() { ".".into() } else { r }
}
pub fn abspath(s: &str) -> String {
    if s.starts_with('/') { return normpath(s); }
    let cwd = std::env::current_dir().map(|d| from_os(d.as_os_str())).unwrap_or_else(|_| "/".into());
    normpath(&join(&cwd, s))
}
/// `abspath(expanduser(s))`
pub fn full(s: &str) -> String { abspath(&expanduser(s)) }
pub fn join(a: &str, b: &str) -> String {
    if b.starts_with('/') { b.into() } else if a.is_empty() || a.ends_with('/') { format!("{a}{b}") } else { format!("{a}/{b}") }
}
pub fn joins(a: &str, b: &[&str]) -> String { b.iter().fold(a.to_string(), |a, b| join(&a, b)) }
pub fn basename(s: &str) -> &str { s.rfind('/').map(|i| &s[i + 1..]).unwrap_or(s) }
pub fn dirname(s: &str) -> &str {
    let head = s.rfind('/').map(|i| &s[..=i]).unwrap_or("");
    let t = head.trim_end_matches('/');
    if t.is_empty() { head } else { t }
}
pub fn splitext(s: &str) -> (&str, &str) {
    let b = s.rfind('/').map(|i| i + 1).unwrap_or(0);
    match s[b..].rfind('.') { Some(d) if s[b..b + d].bytes().any(|c| c != b'.') => s.split_at(b + d), _ => (s, "") }
}
pub fn relpath(path: &str, start: &str) -> String {
    let (a, b) = (abspath(start), abspath(path));
    let f = |s: &str| s.split('/').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (a, b) = (f(&a), f(&b));
    let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let out: Vec<String> = std::iter::repeat_n("..".to_string(), a.len() - n).chain(b[n..].iter().cloned()).collect();
    if out.is_empty() { ".".into() } else { out.join("/") }
}
/// `os.path.realpath`: every link resolved as far as there is something there (what isn't there stays as written).
pub fn realpath(s: &str) -> String {
    let s = if s.starts_with('/') { s.to_string() } else { join(&std::env::current_dir().map(|d| from_os(d.as_os_str())).unwrap_or_else(|_| "/".into()), s) };
    let mut left: Vec<String> = s.split('/').rev().map(str::to_string).collect();
    let mut out = String::from("/");
    let mut links = 0;
    while let Some(c) = left.pop() {
        match c.as_str() {
            "" | "." => {}
            ".." => out = dirname(&out).to_string(),
            c => {
                let next = join(&out, c);
                match readlink(&next) {
                    Ok(t) if links < 200 => {
                        links += 1;
                        if t.starts_with('/') { out = "/".into(); }
                        left.extend(t.split('/').rev().map(str::to_string));
                    }
                    _ => out = next,       // not a link, not there, or links going round in a circle
                }
            }
        }
    }
    out
}

pub fn lstat(s: &str) -> std::io::Result<Meta> { std::fs::symlink_metadata(p(s)) }
pub fn stat(s: &str) -> std::io::Result<Meta> { std::fs::metadata(p(s)) }
pub fn readlink(s: &str) -> std::io::Result<String> { std::fs::read_link(p(s)).map(|t| from_os(t.as_os_str())) }
pub fn lexists(s: &str) -> bool { lstat(s).is_ok() }
pub fn exists(s: &str) -> bool { stat(s).is_ok() }
pub fn isdir(s: &str) -> bool { stat(s).is_ok_and(|m| m.is_dir()) }
pub fn isfile(s: &str) -> bool { stat(s).is_ok_and(|m| m.is_file()) }
pub fn islink(s: &str) -> bool { lstat(s).is_ok_and(|m| m.file_type().is_symlink()) }
/// A folder itself, not a link to one.
pub fn realdir(s: &str) -> bool { lstat(s).is_ok_and(|m| m.is_dir()) }
pub fn ismount(s: &str) -> bool {
    let Ok(a) = lstat(s) else { return false };
    if a.file_type().is_symlink() { return false; }
    let Ok(b) = lstat(&realpath(&join(s, ".."))) else { return false };
    a.dev() != b.dev() || a.ino() == b.ino()
}
/// `os.listdir`, in the order the folder gives them.
pub fn listdir(s: &str) -> std::io::Result<Vec<String>> {
    std::fs::read_dir(p(s))?.map(|e| e.map(|e| from_os(&e.file_name()))).collect()
}
pub fn sorted(mut v: Vec<String>) -> Vec<String> { v.sort(); v }
pub fn access(s: &str, how: i32) -> bool {
    // SAFETY: a NUL-terminated path.
    cstr(s).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), how) } == 0)
}
/// `os.walk(followlinks=False)`: (folder, folders in it, the rest). A link to a folder is listed as a folder but not
/// gone into; a folder that can't be read is passed over. `prune` may change the folders before they're gone into.
pub fn walk(top: &str, prune: &mut dyn FnMut(&mut Vec<String>), each: &mut dyn FnMut(&str, &[String], &[String]) -> bool) -> bool {
    let mut stack = vec![top.to_string()];
    while let Some(d) = stack.pop() {
        let Ok(it) = std::fs::read_dir(p(&d)) else { continue };
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for e in it.flatten() {
            let n = from_os(&e.file_name());
            let dir = match e.file_type() { Ok(t) if t.is_symlink() => isdir(&join(&d, &n)), Ok(t) => t.is_dir(), Err(_) => false };
            if dir { dirs.push(n) } else { files.push(n) }
        }
        prune(&mut dirs);
        if !each(&d, &dirs, &files) { return false; }
        for n in dirs.iter().rev() { let f = join(&d, n); if !islink(&f) { stack.push(f); } }
    }
    true
}

pub fn uid() -> u32 { unsafe { libc::getuid() } }          // SAFETY: getuid can't fail
// Read from the files themselves: this program is built without the system's libraries, and asking glibc would load them.
fn row(file: &str, hit: impl Fn(&[&str]) -> bool, name: usize, more: usize) -> Option<(String, String)> {
    let t = std::fs::read(file).ok()?;
    from_bytes(&t).lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.len() > more && hit(f)).map(|f| (f[name].to_string(), f[more].to_string()))
}
/// (name, home folder) of a user number.
pub fn user_of(uid: u32) -> Option<(String, String)> { let u = uid.to_string(); row("/etc/passwd", |f| f[2] == u, 0, 5) }
fn home_of(name: &str) -> Option<String> { row("/etc/passwd", |f| f[0] == name, 0, 5).map(|u| u.1) }
pub fn user() -> String { user_of(uid()).map(|u| u.0).or_else(|| env("USER")).unwrap_or_default() }
pub fn group_name(gid: u32) -> String { let g = gid.to_string(); row("/etc/group", |f| f[2] == g, 0, 2).map(|r| r.0).unwrap_or(g) }

/// (free for you, whole size) of the drive a path is on.
pub fn free_space(s: &str) -> (Option<u64>, Option<u64>) {
    match statvfs(s) { Some(v) => (Some(v.f_bavail as u64 * v.f_frsize as u64), Some(v.f_blocks as u64 * v.f_frsize as u64)), None => (None, None) }
}
pub fn statvfs(s: &str) -> Option<libc::statvfs> {
    let c = cstr(s).ok()?;
    // SAFETY: a zeroed statvfs filled by the call.
    unsafe { let mut v: libc::statvfs = std::mem::zeroed(); (libc::statvfs(c.as_ptr(), &mut v) == 0).then_some(v) }
}

/// `stat.filemode`: "-rwxr-xr-x"
pub fn filemode(m: u32) -> String {
    let mut o = String::new();
    o.push(match m & libc::S_IFMT { libc::S_IFLNK => 'l', libc::S_IFSOCK => 's', libc::S_IFREG => '-', libc::S_IFBLK => 'b', libc::S_IFDIR => 'd', libc::S_IFCHR => 'c', libc::S_IFIFO => 'p', _ => '?' });
    for (sh, set, on, off) in [(6, 0o4000, 's', 'S'), (3, 0o2000, 's', 'S'), (0, 0o1000, 't', 'T')] {
        let b = m >> sh;
        o.push(if b & 4 != 0 { 'r' } else { '-' });
        o.push(if b & 2 != 0 { 'w' } else { '-' });
        o.push(match (m & set != 0, b & 1 != 0) { (true, true) => on, (true, false) => off, (false, true) => 'x', _ => '-' });
    }
    o
}

/// An extended attribute's value, of the thing itself (not what a link points to).
pub fn getxattr(s: &str, name: &str) -> Option<Vec<u8>> {
    let (c, n) = (cstr(s).ok()?, cstr(name).ok()?);
    let mut buf = vec![0u8; 65536];
    // SAFETY: at most buf.len() bytes are written.
    let r = unsafe { libc::lgetxattr(c.as_ptr(), n.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    if r < 0 { return None; }
    buf.truncate(r as usize);
    Some(buf)
}
/// `shutil.copystat`: times, extended attributes and permissions. A drive that can't keep one of them is fine.
pub fn copystat(src: &str, dst: &str) {
    let Ok(m) = lstat(src) else { return };
    let (Ok(cs), Ok(cd)) = (cstr(src), cstr(dst)) else { return };
    let t = [libc::timespec { tv_sec: m.atime(), tv_nsec: m.atime_nsec() }, libc::timespec { tv_sec: m.mtime(), tv_nsec: m.mtime_nsec() }];
    // SAFETY: NUL-terminated paths, buffers with their own lengths.
    unsafe {
        let mut names = vec![0u8; 65536];
        let n = libc::llistxattr(cs.as_ptr(), names.as_mut_ptr().cast(), names.len());
        if n > 0 {
            for name in names[..n as usize].split(|b| *b == 0).filter(|b| !b.is_empty()) {
                let name = from_bytes(name);
                if let (Some(v), Ok(cn)) = (getxattr(src, &name), cstr(&name)) { libc::lsetxattr(cd.as_ptr(), cn.as_ptr(), v.as_ptr().cast(), v.len(), 0); }
            }
        }
        libc::chmod(cd.as_ptr(), m.mode() & 0o7777);
        libc::utimensat(libc::AT_FDCWD, cd.as_ptr(), t.as_ptr(), libc::AT_SYMLINK_NOFOLLOW);
    }
}

/// {mount point: (device, file system)} in the order of /proc/mounts, later ones over earlier ones.
pub fn mounts() -> Vec<(String, String, String)> {
    let text = std::fs::read("/proc/mounts").map(|b| from_bytes(&b)).unwrap_or_default();
    let mut out: Vec<(String, String, String)> = Vec::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 3 { continue; }
        let mp = octal(f[1]);
        match out.iter_mut().find(|m| m.0 == mp) { Some(m) => { m.1 = f[0].into(); m.2 = f[2].into(); } None => out.push((mp, f[0].into(), f[2].into())) }
    }
    out
}
/// "\040" in /proc/mounts is a space.
pub fn octal(s: &str) -> String {
    let b = super::to_bytes(s);
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            o.push(b[i + 1..i + 4].iter().fold(0u32, |a, c| a * 8 + (c - b'0') as u32) as u8);
            i += 4;
        } else { o.push(b[i]); i += 1; }
    }
    from_bytes(&o)
}

/// Renames only onto a free name: never over something that appeared meanwhile. EEXIST when it's taken.
pub fn rename_new(a: &str, b: &str) -> std::io::Result<()> {
    let (ca, cb) = (cstr(a)?, cstr(b)?);
    // SAFETY: NUL-terminated paths.
    let r = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, ca.as_ptr(), libc::AT_FDCWD, cb.as_ptr(), 1u32 /* RENAME_NOREPLACE */) };
    if r == 0 { return Ok(()); }
    let e = std::io::Error::last_os_error();
    // A file system (FUSE, some network shares) that doesn't know it: look first, then rename, as before.
    if !matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)) { return Err(e); }
    if lexists(b) { return Err(std::io::Error::from_raw_os_error(libc::EEXIST)); }
    std::fs::rename(p(a), p(b))
}
pub fn sync_dir(d: &str) { if let Ok(f) = std::fs::File::open(p(d)) { let _ = f.sync_all(); } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_taken_apart_as_python_does() {
        for (s, want) in [("/a/../b//c/.", "/b/c"), ("//x", "//x"), ("///x", "/x"), ("a/..", "."), ("../../a", "../../a"), ("/..", "/"), ("", ".")] { assert_eq!(normpath(s), want, "{s}"); }
        for (s, want) in [("a.tar.gz", ("a.tar", ".gz")), (".bashrc", (".bashrc", "")), ("..a", ("..a", "")), ("x.d/f", ("x.d/f", "")), (".a.b", (".a", ".b")), ("a.", ("a", "."))] { assert_eq!(splitext(s), want, "{s}"); }
        for (s, want) in [("/a", "/"), ("a", ""), ("/a/b", "/a"), ("/a//b", "/a"), ("/", "/")] { assert_eq!(dirname(s), want, "{s}"); }
        assert_eq!(relpath("/a/b", "/a/c/d"), "../../b");
        assert_eq!(relpath("/a", "/a"), ".");
        assert_eq!(filemode(0o104755), "-rwsr-xr-x");
        assert_eq!(filemode(0o041777), "drwxrwxrwt");
    }

    #[test]
    fn links_are_followed_as_far_as_they_go() {
        let d = tempfile::tempdir().unwrap();
        let r = realpath(&from_os(d.path().as_os_str()));
        std::fs::create_dir(p(&join(&r, "a"))).unwrap();
        std::os::unix::fs::symlink("a", p(&join(&r, "l"))).unwrap();
        std::os::unix::fs::symlink("round", p(&join(&r, "round"))).unwrap();
        assert_eq!(realpath(&join(&r, "l/not/there")), join(&r, "a/not/there"));
        assert_eq!(realpath(&join(&r, "l/..")), r);
        assert_eq!(realpath(&join(&r, "round")), join(&r, "round"));
    }

    #[test]
    fn a_rename_never_lands_on_something() {
        let d = tempfile::tempdir().unwrap();
        let r = from_os(d.path().as_os_str());
        let (a, b) = (join(&r, "a"), join(&r, "b"));
        std::fs::write(p(&a), "a").unwrap();
        std::fs::write(p(&b), "b").unwrap();
        assert_eq!(rename_new(&a, &b).unwrap_err().raw_os_error(), Some(libc::EEXIST));
        assert_eq!(std::fs::read(p(&b)).unwrap(), b"b");
        std::fs::remove_file(p(&b)).unwrap();
        rename_new(&a, &b).unwrap();
        assert_eq!(std::fs::read(p(&b)).unwrap(), b"a");
    }
}
