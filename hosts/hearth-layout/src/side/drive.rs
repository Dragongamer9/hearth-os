//! "What's filling my drive?", answered from the real drive: your home folder is measured (as the drive counts it: blocks, a
//! file with two names once, nothing on another drive), and what's biggest is found: a game, a folder, or many files alike
//! ("Build, 1 to 28"). And moving files to one of your PCs over Hearth Link, which checks every byte over there (its own
//! hash) before it keeps one and says so; only then does the one here go. And a quiet song from your Music folder.

use super::{ithil, line, no};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Smaller than this isn't told apart; what's smaller than a hundredth of the drive's use isn't shown.
const NOTE: u64 = 20 << 20;
const LIMIT: Duration = Duration::from_secs(90);

#[derive(Default)]
struct Dir {
    path: PathBuf,
    size: u64,
    newest: i64,
    dirs: Vec<Dir>,
    files: Vec<(String, u64, i64)>,
}
struct Walk {
    dev: u64,
    seen: HashSet<u64>,
    end: Instant,
    cut: bool,
}
fn measure(p: &Path, w: &mut Walk, deep: u32) -> Dir {
    let mut d = Dir { path: p.to_path_buf(), ..Default::default() };
    let Ok(rd) = std::fs::read_dir(p) else { return d };
    for e in rd.flatten() {
        if Instant::now() > w.end {
            w.cut = true;
            break;
        }
        let Ok(m) = e.metadata() else { continue };      // (a link is looked at itself, never followed)
        if m.dev() != w.dev || (m.nlink() > 1 && !m.is_dir() && !w.seen.insert(m.ino())) {
            continue;
        }
        let own = m.blocks() * 512;
        if m.is_dir() {
            if deep > 60 {
                continue;
            }
            let mut s = measure(&e.path(), w, deep + 1);
            s.size += own;
            d.size += s.size;
            d.newest = d.newest.max(s.newest);
            if s.size >= NOTE {
                d.dirs.push(s);
            }
        } else {
            d.size += own;
            d.newest = d.newest.max(m.mtime());
            if m.is_file() && own >= 1 << 20 {
                d.files.push((e.file_name().to_string_lossy().into_owned(), own, m.mtime()));
            }
        }
    }
    d
}

/// What a folder's space is called ("" = look inside it).
fn kind(rel: &str) -> &'static str {
    let first = rel.split('/').next().unwrap_or("");
    if rel.split('/').any(|x| x == "steamapps") || ["Games", ".steam", ".wine", ".local/share/Steam", ".local/share/lutris", ".var/app/com.valvesoftware.Steam"].iter().any(|g| rel == *g || rel.starts_with(&format!("{g}/"))) {
        return "Games";
    }
    match first {
        "Downloads" => "Downloads",
        "Videos" => "Videos",
        "Pictures" => "Pictures",
        "Music" => "Music",
        "Documents" => "Documents",
        "Desktop" => "The desktop",
        ".ollama" | "colibri-models" => "AI models",
        ".cache" => "Apps' temporary files",
        _ if rel.starts_with(".local/share/Trash") => "The Trash",
        _ if rel.starts_with(".local/share/containers") => "Containers",
        _ if rel.starts_with(".local/share/flatpak") || first == ".var" => "Apps",
        _ => "",
    }
}
fn rel(p: &Path, home: &Path) -> String {
    p.strip_prefix(home).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default()
}
fn kinds(d: &Dir, home: &Path, out: &mut Vec<(String, u64)>) {
    let r = rel(&d.path, home);
    let mut left = d.size;
    if r.is_empty() || r == ".local" || r == ".local/share" || r == ".config" {
        for s in &d.dirs {
            left -= s.size.min(left);
            kinds(s, home, out);
        }
    }
    let k = match kind(&r) {
        "" if r.is_empty() || r.starts_with('.') => "Everything else".to_string(),
        "" => r,
        k => k.to_string(),
    };
    match out.iter_mut().find(|x| x.0 == k) {
        Some(x) => x.1 += left,
        None => out.push((k, left)),
    }
}

struct Thing {
    title: String,
    sub: String,
    size: u64,
    newest: i64,
    show: PathBuf,
    /// The files it is, when it's files; empty for a folder.
    files: Vec<PathBuf>,
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
/// (the name with its last number left out, that number): "build-12.tar" is ("build-", ".tar", 12)
fn numbered(n: &str) -> Option<(String, String, u64)> {
    let stem = n.find('.').filter(|i| *i > 0).unwrap_or(n.len());
    let b = n.as_bytes();
    let e = (0..stem).rev().find(|i| b[*i].is_ascii_digit())? + 1;
    let s = (0..e).rev().take_while(|i| b[*i].is_ascii_digit()).last()?;
    Some((n[..s].to_string(), n[e..].to_string(), n[s..e].parse().ok()?))
}
/// Three or more files alike in one folder, the newest left out of it (that's the one in use).
fn alike(d: &Dir, home: &Path) -> Vec<Thing> {
    let mut sets: Vec<((String, String), Vec<(u64, &(String, u64, i64))>)> = Vec::new();
    for f in &d.files {
        if let Some((a, z, n)) = numbered(&f.0) {
            match sets.iter_mut().find(|s| s.0 .0 == a && s.0 .1 == z) {
                Some(s) => s.1.push((n, f)),
                None => sets.push(((a, z), vec![(n, f)])),
            }
        }
    }
    let mut out = Vec::new();
    for ((a, _), mut l) in sets.into_iter().filter(|s| s.1.len() >= 3) {
        l.sort_by_key(|x| (x.1 .2, x.0));
        l.pop();
        l.sort_by_key(|x| x.0);
        let word = a.replace(['-', '_', '.'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(Thing {
            title: format!("{}, {} to {}", if word.is_empty() { "Files".into() } else { cap(&word) }, l[0].0, l[l.len() - 1].0),
            sub: place(&d.path, home),
            size: l.iter().map(|x| x.1 .1).sum(),
            newest: l.iter().map(|x| x.1 .2).max().unwrap_or(0),
            show: d.path.clone(),
            files: l.iter().map(|x| d.path.join(&x.1 .0)).collect(),
        });
    }
    out
}
fn place(p: &Path, home: &Path) -> String {
    if p == home { "Home".into() } else { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
}
/// The biggest single things: goes into a folder only when it's one that holds things, or nearly all of it is one folder.
fn things(d: &Dir, home: &Path, out: &mut Vec<Thing>, floor: u64) {
    if d.size < floor {
        return;
    }
    let r = rel(&d.path, home);
    let name = place(&d.path, home);
    let game = d.path.parent().is_some_and(|p| p.ends_with("steamapps/common"));
    let holds = !game && (r.is_empty()
        || r == ".local" || r == ".local/share" || r == ".config" || r == ".local/share/Steam" || r == ".var" || r == ".var/app"
        || ["steamapps", "common", "Games", "Downloads", "Videos", "Pictures", "Music", "Documents", "Desktop", "Projects"].contains(&name.as_str())
        || d.dirs.iter().any(|s| s.size as f64 >= d.size as f64 * 0.6));
    let sets = alike(d, home);
    let set_size: u64 = sets.iter().map(|t| t.size).sum();
    if !holds && (set_size as f64) < d.size as f64 * 0.6 {
        let sub = d.path.parent().map(|p| place(p, home)).unwrap_or_default();
        let sub = if sub == "common" { "A Steam game".to_string() } else { sub };
        out.push(Thing { title: name, sub, size: d.size, newest: d.newest, show: d.path.clone(), files: Vec::new() });
        return;
    }
    let used: HashSet<PathBuf> = sets.iter().flat_map(|t| t.files.iter().cloned()).collect();
    out.extend(sets.into_iter().filter(|t| t.size >= floor));
    for (n, s, m) in &d.files {
        let p = d.path.join(n);
        if *s >= floor && !used.contains(&p) {
            out.push(Thing { title: n.clone(), sub: name.clone(), size: *s, newest: *m, show: p.clone(), files: vec![p] });
        }
    }
    d.dirs.iter().for_each(|s| things(s, home, out, floor));
}
/// Why its files can't go to another PC from here ("" when they can).
fn stays(t: &Thing, home: &Path) -> &'static str {
    let r = rel(&t.show, home);
    if kind(&r) == "Games" && r.contains("steamapps") {
        "Steam moves its own games"
    } else if r.starts_with('.') || r.contains("/.") {
        "an app keeps it there"
    } else if t.files.is_empty() {
        "Hearth Link sends files, not whole folders"
    } else {
        ""
    }
}

fn space(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| {
        let b = s.f_frsize as u64;
        (s.f_blocks as u64 * b, s.f_bavail as u64 * b)
    })
}
pub fn look() -> Value {
    let home = crate::paths::home();
    let Ok(m) = std::fs::metadata(&home) else { return no("Your home folder can't be read.") };
    let Some((total, free)) = space(&home) else { return no("The drive can't be read.") };
    let mut w = Walk { dev: m.dev(), seen: HashSet::new(), end: Instant::now() + LIMIT, cut: false };
    let d = measure(&home, &mut w, 0);
    let mut ks = Vec::new();
    kinds(&d, &home, &mut ks);
    ks.sort_by_key(|k| std::cmp::Reverse(k.1));
    let mut ts = Vec::new();
    things(&d, &home, &mut ts, (d.size / 100).max(NOTE));
    ts.sort_by_key(|t| std::cmp::Reverse(t.size));
    json!({
        "ok": true, "total": total, "free": free, "used": total.saturating_sub(free), "home": d.size, "cut": w.cut,
        "kinds": ks.iter().filter(|k| k.1 >= NOTE).take(6).map(|k| json!({ "name": k.0, "size": k.1 })).collect::<Vec<_>>(),
        "things": ts.iter().take(3).map(|t| json!({ "title": t.title, "sub": t.sub, "size": t.size, "changed": t.newest, "show": t.show, "files": t.files, "stays": stays(t, &home) })).collect::<Vec<_>>(),
    })
}

// ------------------------------------------------------------------ to another PC

fn mark(p: &Path) -> Option<(u64, i64, i64, u64)> {
    std::fs::symlink_metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.len(), m.mtime(), m.mtime_nsec(), m.ino()))
}
/// {paths, to}: one after another. A file goes from here only when the other PC says it kept every byte of it (its hash is
/// checked there first) and it hasn't changed here meanwhile; anything else, and it stays and the rest aren't tried.
pub fn send(v: &Value) -> Value {
    let to = super::text(v, "to");
    let home = std::fs::canonicalize(crate::paths::home()).unwrap_or_else(|_| crate::paths::home());
    let paths: Vec<PathBuf> = v["paths"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(PathBuf::from)).collect()).unwrap_or_default();
    if to.is_empty() || paths.is_empty() {
        return no("Pick what to move, and where.");
    }
    // only files of yours, in your home folder, outside the folders apps keep for themselves
    for p in &paths {
        let ok = std::fs::canonicalize(p).ok().filter(|r| r.strip_prefix(&home).is_ok_and(|x| !x.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'))));
        if ok.is_none() || mark(p).is_none() {
            return no(format!("{} can't be moved from here.", place(p, &home)));
        }
    }
    let (mut moved, mut bytes) = (0usize, 0u64);
    let stop = |moved: usize, bytes: u64, why: String| json!({ "ok": false, "error": why, "moved": moved, "of": paths.len(), "bytes": bytes });
    for p in &paths {
        line(&json!({ "moving": place(p, &home), "n": moved + 1, "of": paths.len() }));
        let Some(before) = mark(p) else { return stop(moved, bytes, format!("{} isn't there any more.", place(p, &home))) };
        let r = match ithil::link("files.send", &json!({ "peer": to, "path": p, "wait": true }), 6 * 3600) {
            Ok(r) => r,
            Err(e) => return stop(moved, bytes, e),
        };
        if r["state"] != "sent" || r["saved"].as_str().unwrap_or("").is_empty() || r["bytes"].as_u64() != Some(before.0) {
            return stop(moved, bytes, format!("{to} didn't say it has all of {}, so it stays here.", place(p, &home)));
        }
        if mark(p) != Some(before) {
            return stop(moved, bytes, format!("{} changed while it was being sent, so it stays here too.", place(p, &home)));
        }
        if let Err(e) = std::fs::remove_file(p) {
            return stop(moved, bytes, format!("{} is on {to} now, but it couldn't be taken away here ({e}).", place(p, &home)));
        }
        moved += 1;
        bytes += before.0;
    }
    json!({ "ok": true, "moved": moved, "of": paths.len(), "bytes": bytes, "to": to })
}

// ------------------------------------------------------------------ a quiet song

const QUIET: &[&str] = &["quiet", "calm", "ambient", "piano", "sleep", "soft", "acoustic", "lofi", "lo-fi", "relax", "gentle", "lullaby", "night", "rain", "chill", "peace", "constellation"];
pub fn quiet_song() -> Value {
    let home = crate::paths::home();
    let dirs = std::fs::read_to_string(std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("user-dirs.dirs")).unwrap_or_default();
    let music = dirs.lines().find_map(|l| l.strip_prefix("XDG_MUSIC_DIR=")).map(|v| PathBuf::from(v.trim_matches('"').replace("$HOME", &home.to_string_lossy()))).filter(|p| *p != home).unwrap_or_else(|| home.join("Music"));
    let (mut todo, mut found, mut looked) = (vec![music.clone()], Vec::new(), 0);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            looked += 1;
            let (p, Ok(t)) = (e.path(), e.file_type()) else { continue };
            if t.is_dir() {
                todo.push(p);
                continue;
            }
            let song = p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["mp3", "flac", "ogg", "opus", "m4a", "wav"].contains(&x.to_lowercase().as_str()));
            let words = rel(&p, &music).to_lowercase();
            let is = words.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| QUIET.contains(&w));
            if song && is {
                found.push(p);
            }
        }
        if looked > 20_000 {
            break;
        }
    }
    found.sort();
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
    match found.len() {
        0 => json!({ "ok": true, "path": "" }),
        l => json!({ "ok": true, "path": found[n % l] }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(p: &Path, mb: usize) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        use std::io::Write;
        let (mut f, piece) = (std::fs::File::create(p).unwrap(), vec![7u8; 1 << 20]);
        (0..mb).for_each(|_| f.write_all(&piece).unwrap());
    }
    #[test]
    fn numbers_in_a_name() {
        assert_eq!(numbered("build-12.tar.zst"), Some(("build-".into(), ".tar.zst".into(), 12)));
        assert_eq!(numbered("clip 3 (1).mp4"), Some(("clip 3 (".into(), ").mp4".into(), 1)));
        assert_eq!(numbered("notes.mp3"), None);
    }
    #[test]
    fn the_biggest_things_and_what_they_are() {
        let t = tempfile::tempdir().unwrap();
        let h = t.path();
        for n in 1..=4 {
            put(&h.join(format!("Iron Horizon/build-{n}.tar")), 12);
        }
        put(&h.join("Games/steamapps/common/Quad/data.bin"), 70);
        put(&h.join("Videos/recap.mp4"), 25);
        std::os::unix::fs::symlink(h.join("Games"), h.join("again")).unwrap();
        std::fs::hard_link(h.join("Videos/recap.mp4"), h.join("Videos/same.mp4")).unwrap();
        let mut w = Walk { dev: std::fs::metadata(h).unwrap().dev(), seen: HashSet::new(), end: Instant::now() + LIMIT, cut: false };
        let d = measure(h, &mut w, 0);
        assert!((142 << 20..150 << 20).contains(&d.size), "a link isn't followed and a second name isn't counted: {}", d.size >> 20);
        let mut k = Vec::new();
        kinds(&d, h, &mut k);
        k.sort_by_key(|x| std::cmp::Reverse(x.1));
        assert_eq!(k[..3].iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Games", "Iron Horizon", "Videos"]);
        let mut l = Vec::new();
        things(&d, h, &mut l, NOTE);
        l.sort_by_key(|x| std::cmp::Reverse(x.size));
        let is: Vec<_> = l.iter().map(|x| (x.title.as_str(), x.sub.as_str(), x.files.len(), stays(x, h))).collect();
        assert_eq!(is[0], ("Quad", "A Steam game", 0, "Steam moves its own games"));
        assert_eq!(is[1], ("Build, 1 to 3", "Iron Horizon", 3, ""), "the newest one isn't in it");
        assert_eq!((is[2].1, is[2].2, is[2].3), ("Videos", 1, ""));
    }
}
