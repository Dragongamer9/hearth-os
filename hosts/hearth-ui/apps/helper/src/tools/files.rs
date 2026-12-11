//! Files: see a folder, read a text file, write a file. Looking is free; writing goes through `tools::make_change`
//! (only when changes are allowed, written down first) and can be undone exactly: the helper keeps the file as it was
//! in its own folder before it writes. Passwords, keys, sign-ins and tokens are never read or written here, by any
//! path: an AI doesn't need them, and they must not travel.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX_READ: usize = 200_000;
const MAX_WRITE: usize = 2_000_000;
const MAX_KEEP: u64 = 50_000_000;

fn path_of(args: &Value) -> Result<PathBuf, String> {
    let p = args.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| "\"path\" is missing".to_string())?;
    if p.len() > 4000 || p.contains('\0') {
        return Err("that isn't a path".into());
    }
    let home = hearth_ui::paths::home();
    let full = if p == "~" { home } else if let Some(rest) = p.strip_prefix("~/") { home.join(rest) } else { PathBuf::from(p) };
    if !full.is_absolute() {
        return Err(format!("\"{p}\" isn't a full path: start it with / or ~/"));
    }
    Ok(full)
}

/// Why this file is never read or written by the helper, if it is one of those.
pub fn private(p: &Path) -> Option<&'static str> {
    let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    for cand in [p, real.as_path()] {
        let s = cand.to_string_lossy().to_lowercase();
        let in_any = ["/.ssh/", "/.gnupg/", "/.password-store/", "/keyrings/", "/.aws/", "/.config/gh/", "/.config/tripo/", "/.claude/", "/.mozilla/", "/google-chrome/", "/chromium/", "/bravesoftware/", "/microsoft-edge/", "/kwalletd/", "/.config/rclone/", "/tailscale/", "/steam/config/", "/steam/userdata/"]
            .iter()
            .any(|d| s.contains(d));
        let named = [".kdbx", ".pem", ".key", "id_rsa", "id_ed25519", ".netrc", ".git-credentials", ".pgpass", "credentials.json", ".credentials", "/etc/shadow", "/etc/gshadow", "/etc/sudoers", "loginusers.vdf", ".claude.json", "wallet", "secret", "token"];
        let name = cand.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if in_any || named.iter().any(|n| if n.starts_with('/') { s == *n } else { name.contains(n) }) || s.ends_with("/.ssh") || s.ends_with("/.gnupg") {
            return Some("That's where passwords, keys or sign-ins are kept. The helper never reads or writes those; open it yourself if you need it.");
        }
    }
    None
}

pub fn list_dir(args: &Value) -> Result<Value, String> {
    let p = path_of(args)?;
    if let Some(why) = private(&p.join("x")) {
        return Err(why.to_string());
    }
    let rd = std::fs::read_dir(&p).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("There's no folder at {}.", p.display()),
        std::io::ErrorKind::PermissionDenied => format!("{} can't be opened as you (it needs admin rights).", p.display()),
        _ => format!("{} couldn't be read: {e}", p.display()),
    })?;
    let mut all: Vec<(String, Value)> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let meta = e.path().symlink_metadata().ok();
        let kind = match &meta {
            Some(m) if m.file_type().is_symlink() => "link",
            Some(m) if m.is_dir() => "folder",
            Some(_) => "file",
            None => "unknown",
        };
        let changed = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
        all.push((name.clone(), json!({"name": name, "kind": kind, "bytes": meta.as_ref().filter(|m| m.is_file()).map(|m| m.len()), "changed": changed.map(hearth_ui::time::when)})));
    }
    all.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    let count = all.len();
    let shown: Vec<Value> = all.into_iter().take(500).map(|(_, v)| v).collect();
    Ok(json!({"folder": p, "count": count, "shown": shown.len(), "entries": shown}))
}

pub fn read_file(args: &Value) -> Result<Value, String> {
    let p = path_of(args)?;
    if let Some(why) = private(&p) {
        return Err(why.to_string());
    }
    let meta = std::fs::metadata(&p).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("There's no file at {}.", p.display()),
        std::io::ErrorKind::PermissionDenied => format!("{} can't be read as you (it needs admin rights).", p.display()),
        _ => format!("{} couldn't be read: {e}", p.display()),
    })?;
    if meta.is_dir() {
        return Err(format!("{} is a folder (list_dir shows what's in it).", p.display()));
    }
    let bytes = std::fs::read(&p).map_err(|e| format!("{} couldn't be read: {e}", p.display()))?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Err(format!("{} isn't text ({} bytes), so it isn't shown.", p.display(), bytes.len()));
    }
    let end = args.get("part").and_then(Value::as_str) == Some("end");
    let cut = bytes.len() > MAX_READ;
    let part = if !cut { &bytes[..] } else if end { &bytes[bytes.len() - MAX_READ..] } else { &bytes[..MAX_READ] };
    Ok(json!({"file": p, "bytes": bytes.len(), "all_of_it": !cut, "part": if !cut { "all" } else if end { "the end" } else { "the start" }, "text": String::from_utf8_lossy(part)}))
}

/// Where the helper keeps files as they were, for Undo.
pub fn kept_dir() -> PathBuf {
    hearth_ui::paths::home().join(".local/share/nimbus/helper/kept")
}

enum From {
    Text(String),
    Kept(PathBuf),
    Gone,
}

fn wanted(args: &Value) -> Result<(PathBuf, From), String> {
    let p = path_of(args)?;
    if let Some(why) = private(&p) {
        return Err(why.to_string());
    }
    if p.is_dir() {
        return Err(format!("{} is a folder.", p.display()));
    }
    // how an Undo puts things back: the kept copy, or (for a file that wasn't there before) taking it away again
    if args.get("remove").and_then(Value::as_bool) == Some(true) {
        return Ok((p, From::Gone));
    }
    if let Some(k) = args.get("from_kept").and_then(Value::as_str) {
        let k = PathBuf::from(k);
        let ok = k.parent().map(|d| d == kept_dir()).unwrap_or(false) && k.is_file();
        return if ok { Ok((p, From::Kept(k))) } else { Err("the copy kept for Undo isn't there any more".into()) };
    }
    let text = args.get("content").and_then(Value::as_str).ok_or_else(|| "\"content\" is missing (the whole file's new text)".to_string())?;
    if text.len() > MAX_WRITE {
        return Err("that's more than 2 MB of text; write it in parts with a command instead".into());
    }
    Ok((p, From::Text(text.to_string())))
}

pub fn write_file_plan(args: &Value) -> Result<Plan, String> {
    let (p, from) = wanted(args)?;
    let From::Text(text) = &from else { return Err("that's only how an Undo puts a file back".into()) };
    let why = "taking the change back";
    match std::fs::metadata(&p) {
        Ok(m) => {
            if m.len() > MAX_KEEP {
                return Err(format!("{} is too big to keep a copy of for Undo, so the helper won't write over it.", p.display()));
            }
            let old = std::fs::read(&p).map_err(|e| format!("{} can't be read as you ({e}), so it can't be written over safely.", p.display()))?;
            if old == text.as_bytes() {
                return Err(format!("{} already says exactly that: nothing to change", p.display()));
            }
            std::fs::create_dir_all(kept_dir()).map_err(|e| format!("a copy for Undo couldn't be kept ({e}), so nothing was written"))?;
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let keep = kept_dir().join(format!("{stamp}-{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into())));
            std::fs::write(&keep, &old).map_err(|e| format!("a copy for Undo couldn't be kept ({e}), so nothing was written"))?;
            Ok(Plan { what: format!("Wrote {} ({} bytes; it was {} bytes)", p.display(), text.len(), old.len()), undo: Undo::Tool { tool: "write_file".into(), args: json!({"path": p, "from_kept": keep, "why": why}) } })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Plan { what: format!("Made the file {} ({} bytes)", p.display(), text.len()), undo: Undo::Tool { tool: "write_file".into(), args: json!({"path": p, "remove": true, "why": why}) } }),
        Err(e) => Err(format!("{} can't be reached as you: {e}", p.display())),
    }
}

pub fn write_file(args: &Value) -> Result<Value, String> {
    let (p, from) = wanted(args)?;
    let bytes = match from {
        From::Gone => {
            return match std::fs::remove_file(&p) {
                Ok(()) => Ok(json!({"file": p, "there": false})),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({"file": p, "there": false})),
                Err(e) => Err(format!("{} couldn't be taken away: {e}", p.display())),
            };
        }
        From::Kept(k) => std::fs::read(&k).map_err(|e| format!("the copy kept for Undo couldn't be read: {e}"))?,
        From::Text(t) => t.into_bytes(),
    };
    let dir = p.parent().ok_or_else(|| "that isn't a file's path".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("the folder {} couldn't be made: {e}", dir.display()))?;
    // whole or not at all: written beside it, then put in its place
    let tmp = dir.join(format!(".{}.hearth-helper-{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), std::process::id()));
    let mode = std::fs::metadata(&p).ok().map(|m| m.permissions());
    let put = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, &bytes)?;
        if let Some(m) = mode {
            std::fs::set_permissions(&tmp, m)?;
        }
        std::fs::rename(&tmp, &p)
    })();
    if let Err(e) = put {
        let _ = std::fs::remove_file(&tmp);
        return Err(match e.kind() {
            std::io::ErrorKind::PermissionDenied => format!("{} can't be written as you (it needs admin rights). Nothing was changed.", p.display()),
            _ => format!("{} couldn't be written: {e}. Nothing was changed.", p.display()),
        });
    }
    // read back, never assumed
    let now = std::fs::read(&p).map_err(|e| format!("it was written, but couldn't be read back: {e}"))?;
    if now != bytes {
        return Err("it was written, but the file doesn't say what was sent".into());
    }
    Ok(json!({"file": p, "there": true, "bytes": now.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal;
    use crate::tools::{self, gate};

    fn fake_home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("hearth-helper-files-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("Games")).unwrap();
        std::env::set_var("HOME", &home);
        home
    }

    #[test]
    fn a_folder_is_listed_and_a_text_file_is_read() {
        let home = fake_home("look");
        std::fs::write(home.join("Games/notes.txt"), "line one\nline two\n").unwrap();
        std::fs::write(home.join("Games/data.bin"), [1u8, 0, 2, 0]).unwrap();
        std::fs::create_dir_all(home.join("Games/Mods")).unwrap();
        let l = list_dir(&json!({"path": "~/Games"})).unwrap();
        let names: Vec<&str> = l["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["data.bin", "Mods", "notes.txt"]);
        assert_eq!(l["entries"][1]["kind"], "folder");
        assert_eq!(l["entries"][2]["bytes"], 18);
        let r = read_file(&json!({"path": "~/Games/notes.txt"})).unwrap();
        assert_eq!(r["text"], "line one\nline two\n");
        assert_eq!(r["all_of_it"], true);
        assert!(read_file(&json!({"path": "~/Games/data.bin"})).unwrap_err().contains("isn't text"));
        assert!(read_file(&json!({"path": "~/Games"})).unwrap_err().contains("is a folder"));
        assert!(read_file(&json!({"path": "~/Games/nope.txt"})).unwrap_err().contains("There's no file"));
        assert!(read_file(&json!({"path": "Games/notes.txt"})).unwrap_err().contains("isn't a full path"));
    }

    #[test]
    fn passwords_keys_and_sign_ins_are_never_read_or_written() {
        let home = fake_home("private");
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::write(home.join(".ssh/id_ed25519"), "KEY").unwrap();
        gate::allow_changes(true).unwrap();
        for p in ["~/.ssh/id_ed25519", "~/.ssh/config", "~/.gnupg/pubring.kbx", "~/.config/tripo/key", "~/.local/share/Steam/config/config.vdf", "~/.claude.json", "~/.mozilla/firefox/x/logins.json", "/etc/shadow", "~/Documents/vault.kdbx", "~/.netrc"] {
            assert!(read_file(&json!({"path": p})).unwrap_err().contains("never reads or writes"), "{p}");
            assert!(tools::make_change("write_file", &json!({"path": p, "content": "x", "why": "x"}), "Claude").unwrap_err().contains("never reads or writes"), "{p}");
        }
        assert!(list_dir(&json!({"path": "~/.ssh"})).unwrap_err().contains("never reads or writes"));
        assert_eq!(std::fs::read_to_string(home.join(".ssh/id_ed25519")).unwrap(), "KEY");
        // a link to one of them is the same file
        std::os::unix::fs::symlink(home.join(".ssh/id_ed25519"), home.join("Games/innocent.txt")).unwrap();
        assert!(read_file(&json!({"path": "~/Games/innocent.txt"})).unwrap_err().contains("never reads or writes"));
        // ordinary files nearby are fine
        std::fs::write(home.join("Games/keybinds.txt"), "w a s d").unwrap();
        assert_eq!(read_file(&json!({"path": "~/Games/keybinds.txt"})).unwrap()["text"], "w a s d");
    }

    #[test]
    fn a_file_is_written_only_when_allowed_and_put_back_exactly() {
        let home = fake_home("write");
        let f = home.join("Games/skyrim.ini");
        std::fs::write(&f, "[Display]\nfull=0\n").unwrap();
        let ask = json!({"path": "~/Games/skyrim.ini", "content": "[Display]\nfull=1\n", "why": "full screen"});
        assert_eq!(tools::make_change("write_file", &ask, "Claude").unwrap_err(), gate::HOW_TO_ALLOW);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[Display]\nfull=0\n");
        gate::allow_changes(true).unwrap();
        let r = tools::make_change("write_file", &ask, "Claude").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[Display]\nfull=1\n");
        assert!(r["changed"].as_str().unwrap().starts_with("Wrote "), "{r}");
        assert!(tools::make_change("write_file", &ask, "Claude").unwrap_err().contains("already says exactly that"));
        // a new file, in a folder that isn't there yet
        tools::make_change("write_file", &json!({"path": "~/Games/New/readme.txt", "content": "hello", "why": "a note"}), "Claude").unwrap();
        assert_eq!(std::fs::read_to_string(home.join("Games/New/readme.txt")).unwrap(), "hello");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list.len(), 2, "the refused write isn't in the list");
        assert!(list[0].what.starts_with("Made the file "));
        tools::undo(&list[0].id).unwrap();
        assert!(!home.join("Games/New/readme.txt").exists(), "a file that wasn't there before is taken away again");
        tools::undo(&list[1].id).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[Display]\nfull=0\n", "put back exactly");
        // an AI can't use the Undo's own doors to read or delete things
        assert!(tools::make_change("write_file", &json!({"path": "~/Games/skyrim.ini", "remove": true, "why": "x"}), "Claude").unwrap_err().contains("only how an Undo"));
        assert!(tools::make_change("write_file", &json!({"path": "~/Games/x.txt", "from_kept": "/etc/passwd", "why": "x"}), "Claude").unwrap_err().contains("isn't there any more"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[Display]\nfull=0\n");
    }
}
