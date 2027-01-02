//! hearth-win: Windows paths and real ones, both ways, for the terminal and anything else that shows a path
//! (Hearth from scratch, where Users, Program Files, Games, Windows and ProgramData are real folders at the top of
//! the disk, and AppData is real inside each person's folder).
//!
//!   hearth-win real 'C:\Users\hearth\Documents'   /Users/hearth/Documents (letters are case-insensitive, as on
//!                                                 Windows; D: E: ... from your drive letters); exit 1 if it isn't
//!                                                 a Windows path or the drive isn't there
//!   hearth-win show /home/hearth/.config          C:\Users\hearth\AppData\Roaming
//!   hearth-win var APPDATA                        %APPDATA% and the other Windows names (USERPROFILE, LOCALAPPDATA,
//!                                                 TEMP, PROGRAMFILES, PROGRAMDATA, SYSTEMROOT, WINDIR, HOMEDRIVE,
//!                                                 HOMEPATH, USERNAME, COMPUTERNAME, PUBLIC), as Windows paths

use std::path::{Path, PathBuf};

fn home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".into())
}

fn user() -> String {
    std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| Path::new(&home()).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
}

/// Your drive letters (drive-letters.json, the same file Hearth Files and hearth-drives use): letter -> where it is.
fn letters() -> Vec<(char, String)> {
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{}/.config", home()));
    let t = std::fs::read_to_string(format!("{cfg}/hearth/drive-letters.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&t).unwrap_or_default();
    let mut out = Vec::new();
    if let Some(d) = v["drives"].as_object() {
        for x in d.values() {
            if let (Some(l), Some(p)) = (x["letter"].as_str().and_then(|l| l.chars().next()), x["path"].as_str()) {
                if !p.is_empty() {
                    out.push((l.to_ascii_uppercase(), p.to_string()));
                }
            }
        }
    }
    // Folders of other PCs, which Files gives Z: and down: there while they're open.
    let t = std::fs::read_to_string(format!("{cfg}/brackhorn/files/network-letters.json")).unwrap_or_default();
    if let (Ok(serde_json::Value::Object(m)), Ok(run)) = (serde_json::from_str(&t), std::env::var("XDG_RUNTIME_DIR")) {
        for (k, l) in m {
            let p = format!("{run}/gvfs/{k}");
            if let Some(l) = l.as_str().and_then(|l| l.chars().next()).filter(|l| !out.iter().any(|(o, _)| o == l) && Path::new(&p).is_dir()) {
                out.push((l, p));
            }
        }
    }
    out
}

/// Each part found the way Windows finds it: the exact name, else the one that differs only in capitals.
fn resolve(root: &str, rest: &str) -> PathBuf {
    let mut p = PathBuf::from(root);
    for part in rest.split(['\\', '/']).filter(|s| !s.is_empty() && *s != ".") {
        if part == ".." {
            p.pop();
            continue;
        }
        let exact = p.join(part);
        if exact.exists() || std::fs::symlink_metadata(&exact).is_ok() {
            p = exact;
            continue;
        }
        let found = std::fs::read_dir(&p).ok().and_then(|rd| rd.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|e| e.path()));
        p = found.unwrap_or(exact);
    }
    p
}

pub fn real(text: &str) -> Option<String> {
    let text = expand(text);
    let b = text.as_bytes();
    if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' || (b.len() > 2 && b[2] != b'\\' && b[2] != b'/') {
        return None;
    }
    let letter = (b[0] as char).to_ascii_uppercase();
    let rest = &text[2..];
    let root = if letter == 'C' { "/".to_string() } else { letters().into_iter().find(|(l, _)| *l == letter)?.1 };
    Some(resolve(&root, rest).to_string_lossy().to_string())
}

/// The Windows names, as Windows paths.
fn var(name: &str) -> Option<String> {
    let u = user();
    let profile = format!("C:\\Users\\{u}");
    Some(match name.to_ascii_uppercase().as_str() {
        "USERPROFILE" => profile,
        "APPDATA" => format!("{profile}\\AppData\\Roaming"),
        "LOCALAPPDATA" => format!("{profile}\\AppData\\Local"),
        "TEMP" | "TMP" => format!("{profile}\\AppData\\Local\\Temp"),
        "PROGRAMFILES" | "PROGRAMFILES(X86)" | "PROGRAMW6432" => "C:\\Program Files".into(),
        "PROGRAMDATA" | "ALLUSERSPROFILE" => "C:\\ProgramData".into(),
        "SYSTEMROOT" | "WINDIR" => "C:\\Windows".into(),
        "SYSTEMDRIVE" | "HOMEDRIVE" => "C:".into(),
        "HOMEPATH" => format!("\\Users\\{u}"),
        "USERNAME" => u,
        "COMPUTERNAME" => std::fs::read_to_string("/proc/sys/kernel/hostname").map(|h| h.trim().to_uppercase()).unwrap_or_else(|_| "HEARTH".into()),
        "PUBLIC" => "C:\\Users\\Public".into(),
        _ => return None,
    })
}

/// %APPDATA%\Hearth and the like, as on Windows (names it doesn't know are left as they are).
fn expand(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('%') {
        let after = &rest[i + 1..];
        match after.find('%') {
            Some(j) if j > 0 => match var(&after[..j]) {
                Some(v) => {
                    out.push_str(&rest[..i]);
                    out.push_str(&v);
                    rest = &after[j + 1..];
                }
                None => {
                    out.push_str(&rest[..i + 1]);
                    rest = after;
                }
            },
            _ => {
                out.push_str(&rest[..i + 1]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn show(path: &str) -> String {
    let p = std::fs::canonicalize(path).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| path.to_string());
    let win = |prefix: &str, rest: &str| format!("{prefix}{}", rest.replace('/', "\\"));
    // drives first (they're mounted somewhere under /run)
    let mut ls = letters();
    ls.sort_by_key(|(_, p)| std::cmp::Reverse(p.len()));
    for (l, root) in ls {
        if p == root || p.starts_with(&format!("{root}/")) {
            return win(&format!("{l}:\\"), p[root.len()..].trim_start_matches('/'));
        }
    }
    let h = home();
    let real_home = std::fs::canonicalize(&h).map(|p| p.to_string_lossy().to_string()).unwrap_or(h.clone());
    // your Linux names for AppData's folders, the way Windows would name them
    for (linux, w) in [(".config", "AppData\\Roaming"), (".local/share", "AppData\\Local"), (".cache", "AppData\\Local\\Temp")] {
        for base in [&h, &real_home] {
            let lp = format!("{base}/{linux}");
            if p == lp || p.starts_with(&format!("{lp}/")) {
                return format!("C:\\Users\\{}\\{w}{}", user(), p[lp.len()..].replace('/', "\\"));
            }
        }
    }
    for (real, w) in [("/data/home", "C:\\Users"), ("/home", "C:\\Users"), ("/data/apps", "C:\\Program Files"), ("/data/games", "C:\\Games"), ("/data/programdata", "C:\\ProgramData"), ("/var/lib", "C:\\ProgramData"), ("/usr", "C:\\Windows")] {
        if p == real || p.starts_with(&format!("{real}/")) {
            return win(w, &p[real.len()..]);
        }
    }
    if p == "/" { "C:\\".into() } else { win("C:", &p) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match (a.first().map(String::as_str), a.get(1)) {
        (Some("real"), Some(t)) => match real(t) {
            Some(p) => println!("{p}"),
            None => std::process::exit(1),
        },
        (Some("show"), Some(p)) => println!("{}", show(p)),
        (Some("show"), None) => println!("{}", show(&std::env::current_dir().map(|d| d.to_string_lossy().to_string()).unwrap_or("/".into()))),
        (Some("var"), Some(n)) => match var(n) {
            Some(v) => println!("{v}"),
            None => std::process::exit(1),
        },
        (Some("expand"), Some(t)) => println!("{}", expand(t)),
        _ => {
            eprintln!("usage: hearth-win real WINDOWS_PATH | show [PATH] | var NAME | expand TEXT");
            std::process::exit(2);
        }
    }
}
