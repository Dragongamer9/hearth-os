//! Picking a file, a folder or where to save, the same way in every app: Hearth's own Open / Save window
//! (hearth-file-chooser, which takes its request as a file: hosts/hearth-ui/apps/files/src/chooser.rs), else zenity,
//! else kdialog (neither KDE's nor GTK's dialog is sure to be there). Cancel is an answer: no second window opens.

use serde_json::{json, Value};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the window ended with.
#[derive(Debug, Clone, PartialEq)]
pub enum Picked {
    Path(PathBuf),
    Cancelled,
    /// No window to pick with is on this PC.
    NoPicker,
}

impl Picked {
    pub fn path(self) -> Option<PathBuf> {
        match self {
            Picked::Path(p) => Some(p),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Open,
    Folder,
    Save,
}

/// One file to open; `globs` like "*.png" (none: every file).
pub fn open(title: &str, globs: &[&str]) -> Picked {
    ask(&["hearth-file-chooser", "zenity", "kdialog"], What::Open, title, globs, &crate::paths::home())
}

/// One folder.
pub fn folder(title: &str) -> Picked {
    ask(&["hearth-file-chooser", "zenity", "kdialog"], What::Folder, title, &[], &crate::paths::home())
}

/// Where to save; `start`: the folder and name it begins with.
pub fn save(title: &str, start: &Path, globs: &[&str]) -> Picked {
    ask(&["hearth-file-chooser", "zenity", "kdialog"], What::Save, title, globs, start)
}

/// `f` (one of the above) off the window's thread.
pub fn off<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = Option<T>> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-pick".into()).spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.ok() }
}

/// The request hearth-file-chooser reads.
fn request(what: What, title: &str, globs: &[&str], start: &Path) -> Value {
    let (folder, name) = match what {
        What::Save => (start.parent().unwrap_or(Path::new("/")), start.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
        _ => (start, String::new()),
    };
    let filters = if globs.is_empty() { json!([]) } else { json!([{"name": title, "globs": globs, "mimes": []}, {"name": "All files", "globs": ["*"], "mimes": []}]) };
    json!({"kind": if what == What::Save { "save" } else { "open" }, "title": title, "multiple": false, "directory": what == What::Folder,
        "filters": filters, "folder": folder.to_string_lossy(), "name": name})
}

/// The chooser's answer file: the path, cancelled, or None (it never answered: another window is tried).
fn answer(text: &str) -> Option<Picked> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v["cancel"] == true {
        return Some(Picked::Cancelled);
    }
    v["paths"].get(0).and_then(Value::as_str).filter(|p| !p.is_empty()).map(|p| Picked::Path(PathBuf::from(p)))
}

/// tools: Hearth's window, zenity and kdialog (their names, or paths in the tests), tried in that order.
fn ask(tools: &[&str; 3], what: What, title: &str, globs: &[&str], start: &Path) -> Picked {
    if let Some(p) = hearths(tools[0], what, title, globs, start) {
        return p;
    }
    let s = start.to_string_lossy().to_string();
    let mut z = vec!["--file-selection".to_string(), format!("--title={title}")];
    let mut k = vec!["--title".to_string(), title.to_string()];
    match what {
        What::Folder => {
            z.extend(["--directory".into(), format!("--filename={s}/")]);
            k.extend(["--getexistingdirectory".into(), s]);
        }
        What::Open => {
            z.push(format!("--filename={s}/"));
            k.extend(["--getopenfilename".into(), s]);
        }
        What::Save => {
            z.extend(["--save".into(), format!("--filename={s}")]);
            k.extend(["--getsavefilename".into(), s]);
        }
    }
    if !globs.is_empty() {
        z.push(format!("--file-filter={}", globs.join(" ")));
        k.push(globs.join(" "));
    }
    for (tool, args) in [(tools[1], z), (tools[2], k)] {
        // Not installed: the next one. It ran: what it said is the answer (nothing: cancelled).
        if let Ok(o) = Command::new(tool).args(&args).stdin(Stdio::null()).output() {
            let p = String::from_utf8_lossy(&o.stdout).trim_end_matches(['\n', '\r']).to_string();
            return if o.status.success() && !p.is_empty() { Picked::Path(PathBuf::from(p)) } else { Picked::Cancelled };
        }
    }
    Picked::NoPicker
}

fn hearths(tool: &str, what: What, title: &str, globs: &[&str], start: &Path) -> Option<Picked> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let id = format!("hearth-pick-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let (req, res) = (dir.join(format!("{id}.json")), dir.join(format!("{id}-answer.json")));
    std::fs::write(&req, request(what, title, globs, start).to_string()).ok()?;
    let ran = Command::new(tool).env("HEARTH_PICK_REQUEST", &req).env("HEARTH_PICK_RESULT", &res).stdin(Stdio::null()).stdout(Stdio::null()).status();
    let said = std::fs::read_to_string(&res).ok();
    let _ = std::fs::remove_file(&req);
    let _ = std::fs::remove_file(&res);
    let ok = ran.map(|s| s.success()).unwrap_or(false);
    match said.as_deref().and_then(answer) {
        Some(a) => Some(a),
        // Closed without an answer: cancelled. Not there, or it couldn't start: another window.
        None if ok => Some(Picked::Cancelled),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(dir: &Path, name: &str, body: &str) -> String {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.to_string_lossy().to_string()
    }

    #[test]
    fn hearths_own_window_is_asked_with_a_request_and_cancel_opens_no_second_window() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        let seen = d.join("seen.json");
        let second = script(d, "zenity", &format!("touch {}; echo /from/zenity", d.join("second").display()));
        let yes = script(d, "yes", &format!("cp \"$HEARTH_PICK_REQUEST\" {}; echo '{{\"paths\": [\"/a b/c.png\"]}}' > \"$HEARTH_PICK_RESULT\"", seen.display()));
        assert_eq!(ask(&[&yes, &second, "/none"], What::Open, "A picture", &["*.png"], d), Picked::Path("/a b/c.png".into()));
        let r: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
        assert_eq!(r["filters"][0]["globs"][0], "*.png", "the name the chooser reads");
        assert_eq!(r["kind"], "open");
        let no = script(d, "no", "echo '{\"cancel\": true}' > \"$HEARTH_PICK_RESULT\"");
        assert_eq!(ask(&[&no, &second, "/none"], What::Open, "A picture", &[], d), Picked::Cancelled);
        assert!(!d.join("second").exists(), "cancel is an answer");
    }

    #[test]
    fn another_window_only_when_hearths_isnt_there() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        let broken = script(d, "broken", "exit 1");
        let z = script(d, "zenity", &format!("echo \"$@\" > {}; echo '/x/My notes.txt'", d.join("args").display()));
        assert_eq!(ask(&[&broken, &z, "/none"], What::Save, "Save it", &["*.txt"], Path::new("/home/me/Documents/a.txt")), Picked::Path("/x/My notes.txt".into()));
        let a = std::fs::read_to_string(d.join("args")).unwrap();
        assert!(a.contains("--save") && a.contains("--filename=/home/me/Documents/a.txt"), "{a}");
        assert_eq!(ask(&["/none", "/none", "/none"], What::Folder, "A folder", &[], d), Picked::NoPicker);
    }

    #[test]
    fn a_save_starts_in_its_folder_with_its_name() {
        let r = request(What::Save, "Save", &[], Path::new("/home/me/Documents/a.srt"));
        assert_eq!((r["folder"].as_str(), r["name"].as_str(), r["kind"].as_str()), (Some("/home/me/Documents"), Some("a.srt"), Some("save")));
        assert_eq!(request(What::Folder, "F", &[], Path::new("/home/me"))["directory"], true);
    }
}
