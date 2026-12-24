//! hearth-ask-file: "which file?", asked with Hearth Files' own Open and Save window (Mantel's picker.qml). It answers to the
//! name `kdialog`, which Mantel's pages call for a wallpaper, a room, a VPN file and so on, in the words KDE's one uses:
//!
//!   kdialog --title T --getopenfilename FOLDER [FILTER]      the file, on one line; ends with 1 when it's cancelled
//!   kdialog --title T --getsavefilename FILE [FILTER]
//!   kdialog --title T --getexistingdirectory FOLDER
//!
//! FILTER: "image/png image/jpeg", "*.json *.txt" or "VPN files (*.conf *.ovpn)". KDE's other questions aren't answered (2).

use serde_json::{json, Value};
use std::path::Path;
use std::process::{exit, Command, Stdio};

const PICKER: &str = "/usr/share/nimbus/desktop/shell/picker.qml";

/// What the filter's words mean, as the picker wants them.
fn filter(text: &str) -> Option<Value> {
    let text = text.split('|').next().unwrap_or("").trim();
    let (name, inside) = match (text.find('('), text.rfind(')')) {
        (Some(a), Some(b)) if a < b => (text[..a].trim(), &text[a + 1..b]),
        _ => ("", text),
    };
    let words: Vec<&str> = inside.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let (mimes, globs): (Vec<&str>, Vec<&str>) = words.iter().partition(|w| w.contains('/'));
    let named = if !name.is_empty() {
        name.to_string()
    } else if !mimes.is_empty() && mimes.iter().all(|m| m.starts_with("image/")) {
        "Pictures".to_string()
    } else if globs.is_empty() {
        "Files".to_string()
    } else {
        globs.join(", ")
    };
    Some(json!({ "name": named, "globs": globs, "mimes": mimes }))
}

/// kdialog's words as the picker's request; None when it's a question this doesn't answer.
fn request(args: &[String], is_dir: &dyn Fn(&str) -> bool) -> Option<Value> {
    let mut title = String::new();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--title" => {
                title = next;
                i += 2;
            }
            how @ ("--getopenfilename" | "--getsavefilename" | "--getexistingdirectory") => {
                let save = how == "--getsavefilename";
                let dir = how == "--getexistingdirectory";
                let p = Path::new(&next);
                let (folder, name) = if next.is_empty() || is_dir(&next) {
                    (next.clone(), String::new())
                } else {
                    (p.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), if save { p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default() } else { String::new() })
                };
                let filters: Vec<Value> = args.get(i + 2).and_then(|f| filter(f)).into_iter().collect();
                return Some(json!({
                    "kind": if save { "save" } else { "open" }, "title": if title.is_empty() { "Choose" } else { &title }, "accept": if save { "Save" } else if dir { "Choose" } else { "Open" }, "multiple": false, "directory": dir,
                    "filters": if dir { vec![] } else { filters }, "filter": 0, "folder": folder.trim_end_matches('/'), "name": name, "files": [], "choices": [], "app": "",
                }));
            }
            _ => i += 1,
        }
    }
    None
}

fn picked(answer: &str) -> Option<String> {
    let v: Value = serde_json::from_str(answer).ok()?;
    v["paths"].get(0)?.as_str().map(String::from)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(req) = request(&args, &|p| Path::new(p).is_dir()) else {
        eprintln!("This kdialog is Hearth's: it only asks for a file or a folder.");
        exit(2);
    };
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let base = format!("{run}/hearth-ask-{}", std::process::id());
    let (q, a) = (format!("{base}.json"), format!("{base}.answer"));
    if let Err(e) = std::fs::write(&q, req.to_string()) {
        eprintln!("couldn't ask: {e}");
        exit(2);
    }
    let ran = Command::new("quickshell").args(["-p", PICKER]).env("HEARTH_PICK_REQUEST", &q).env("HEARTH_PICK_RESULT", &a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let answer = std::fs::read_to_string(&a).unwrap_or_default();
    let _ = std::fs::remove_file(&q);
    let _ = std::fs::remove_file(&a);
    if let Err(e) = ran {
        eprintln!("Hearth Files' window didn't open: {e}");
        exit(2);
    }
    match picked(&answer) {
        Some(p) => println!("{p}"),
        None => exit(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(words: &[&str]) -> Option<Value> {
        request(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>(), &|p| p.starts_with("/home/me") && !p.contains('.'))
    }

    #[test]
    fn a_wallpaper() {
        let r = ask(&["--title", "Choose a wallpaper", "--getopenfilename", "/home/me/Pictures", "image/jpeg image/png"]).unwrap();
        assert_eq!((r["kind"].as_str(), r["title"].as_str(), r["folder"].as_str()), (Some("open"), Some("Choose a wallpaper"), Some("/home/me/Pictures")));
        assert_eq!(r["filters"][0], json!({ "name": "Pictures", "globs": [], "mimes": ["image/jpeg", "image/png"] }));
        // (its yellow button had nothing on it)
        assert_eq!(r["accept"], "Open");
    }

    #[test]
    fn saving_a_room_keeps_its_name() {
        let r = ask(&["--title", "Export", "--getsavefilename", "/home/me/Documents/rooms.hearthroom", "*.hearthroom"]).unwrap();
        assert_eq!((r["kind"].as_str(), r["folder"].as_str(), r["name"].as_str()), (Some("save"), Some("/home/me/Documents"), Some("rooms.hearthroom")));
        assert_eq!(r["filters"][0]["globs"], json!(["*.hearthroom"]));
    }

    #[test]
    fn a_folder_and_named_filters() {
        assert_eq!(ask(&["--getexistingdirectory", "/home/me/"]).unwrap()["directory"], json!(true));
        assert_eq!(filter("VPN files (*.conf *.ovpn)").unwrap(), json!({ "name": "VPN files", "globs": ["*.conf", "*.ovpn"], "mimes": [] }));
    }

    #[test]
    fn other_questions_and_answers() {
        assert!(ask(&["--msgbox", "hello"]).is_none());
        assert_eq!(picked(r#"{"paths":["/home/me/a b.png"],"filter":0}"#).as_deref(), Some("/home/me/a b.png"));
        assert_eq!(picked(r#"{"cancel":true}"#), None);
        assert_eq!(picked(""), None);
    }
}
