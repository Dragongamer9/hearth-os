//! Words you typed but didn't save, kept while you type: a crash or a power cut loses a few seconds, not the text.
//! One file a tab in Hearth Text's own state folder (~/.local/state/hearth-text/unsaved on Linux), readable only by
//! you, written whole or not at all. Your own file is never touched: the next start offers the copy, and only Save
//! writes. A copy goes when its tab is saved, or closed with "Don't save".

use crate::appfile;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn dir() -> Option<PathBuf> {
    dirs::state_dir().or_else(dirs::data_local_dir).map(|d| d.join("hearth-text").join("unsaved"))
}

/// The page's own names only (letters, digits, -): anything else could reach outside the folder.
fn file(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.len() > 60 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err("bad name for a kept copy".into()); }
    Ok(dir.join(format!("{id}.json")))
}

/// Keeps `copy` (name, path, text, encoding, bom, eol, mtime) as `id`, over that tab's copy before.
pub fn save_in(dir: &Path, id: &str, copy: &Value) -> Result<(), String> {
    let p = file(dir, id)?;
    let mut c = copy.clone();
    let o = c.as_object_mut().ok_or("nothing to keep")?;
    o.insert("id".into(), json!(id));
    o.insert("pid".into(), json!(std::process::id()));
    o.insert("time".into(), json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)));
    appfile::write_private(&p, &serde_json::to_vec(&c).map_err(|e| e.to_string())?).map_err(|e| crate::files::friendly(&e, &p))
}

pub fn clear_in(dir: &Path, id: &str) -> Result<(), String> {
    match std::fs::remove_file(file(dir, id)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// The copies left by a Text that closed without asking (a crash, a power cut), oldest first. Not those of a Text
/// that's still open, and one that can't be read is left where it is.
pub fn left_in(dir: &Path) -> Vec<Value> {
    let mut out: Vec<Value> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.path().file_stem()?.to_string_lossy().into_owned(), serde_json::from_slice::<Value>(&std::fs::read(e.path()).ok()?).ok()?)))
        .filter(|(id, v)| v["id"].as_str() == Some(id) && v["text"].is_string() && !appfile::open_elsewhere(v["pid"].as_u64().unwrap_or(0)))
        .map(|(_, v)| v)
        .collect();
    out.sort_by_key(|v| (v["time"].as_u64().unwrap_or(0), v["id"].to_string()));
    out
}

pub fn save(id: &str, copy: &Value) -> Result<(), String> { save_in(&dir().ok_or("no folder for it")?, id, copy) }
pub fn clear(id: &str) -> Result<(), String> { clear_in(&dir().ok_or("no folder for it")?, id) }
pub fn left() -> Vec<Value> { dir().map(|d| left_in(&d)).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_kept_offered_and_cleared() {
        let d = std::env::temp_dir().join(format!("hearth-text-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(left_in(&d).is_empty(), "no folder yet");
        save_in(&d, "k1", &json!({"name": "Untitled", "path": null, "text": "dear"})).unwrap();
        save_in(&d, "k1", &json!({"name": "Untitled", "path": null, "text": "dear Sam"})).unwrap();
        save_in(&d, "k2", &json!({"name": "a.txt", "path": "/home/me/a.txt", "text": "é"})).unwrap();
        let l = left_in(&d);
        assert_eq!(l.iter().map(|v| v["text"].as_str().unwrap()).collect::<Vec<_>>(), ["dear Sam", "é"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(d.join("k1.json")).unwrap().permissions().mode() & 0o777, 0o600, "only you can read it");
        }
        // one cut short is skipped and stays; names can't leave the folder
        std::fs::write(d.join("k3.json"), "{\"id\": \"k3\", \"te").unwrap();
        assert_eq!(left_in(&d).len(), 2);
        assert!(d.join("k3.json").exists());
        assert!(save_in(&d, "../x", &json!({"text": ""})).is_err() && clear_in(&d, "a/b").is_err());
        clear_in(&d, "k1").unwrap();
        clear_in(&d, "k1").unwrap();
        assert_eq!(left_in(&d).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
