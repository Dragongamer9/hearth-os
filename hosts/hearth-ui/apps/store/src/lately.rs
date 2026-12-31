//! What the Store put in lately, and how the one before comes back (board 53's "Done lately", board 54's "Put an older version back").
//! One small file in the state folder: a record, never a setting. The versions themselves are kept by what installed them: hearth-part keeps
//! the copy before, an AppImage's file before stays beside it (appimagehub.rs), and Flathub still has a Flatpak's (its commit is noted here).

use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Done {
    /// "h:<our id>", "f:<Flathub id>" or "i:<AppImage>".
    pub key: String,
    pub name: String,
    pub from: String,
    pub to: String,
    pub at: i64,
    /// A Flatpak's commit from before, and whether it's everyone's.
    pub commit: String,
    pub system: bool,
}

/// Only the newest ones are kept.
const MOST: usize = 30;

fn file() -> PathBuf {
    if let Some(f) = crate::paths::fixture() {
        return f.join("lately.json");
    }
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| hearth_ui::paths::home().join(".local/state")).join("hearth/store-lately.json")
}

fn read(v: &Value) -> Vec<Done> {
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    v.as_array().map(|l| l.iter().map(|x| Done { key: s(x, "key"), name: s(x, "name"), from: s(x, "from"), to: s(x, "to"), at: x["at"].as_i64().unwrap_or(0), commit: s(x, "commit"), system: x["system"] == true }).filter(|d| !d.key.is_empty() && !d.name.is_empty()).collect()).unwrap_or_default()
}

/// Newest first.
pub fn list() -> Vec<Done> {
    std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).map(|v| read(&v)).unwrap_or_default()
}

fn with(mut l: Vec<Done>, d: Done) -> Vec<Done> {
    l.retain(|x| x.key != d.key);
    l.insert(0, d);
    l.truncate(MOST);
    l
}

pub fn add(d: Done) {
    if crate::paths::fixture().is_none() {
        write(&with(list(), d));
    }
}

/// It went back, or it was removed: there's nothing to go back to.
pub fn forget(key: &str) {
    if crate::paths::fixture().is_none() {
        let mut l = list();
        l.retain(|x| x.key != key);
        write(&l);
    }
}

fn write(l: &[Done]) {
    let v: Vec<Value> = l.iter().map(|d| json!({"key": d.key, "name": d.name, "from": d.from, "to": d.to, "at": d.at, "commit": d.commit, "system": d.system})).collect();
    let f = file();
    let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new("/")));
    let _ = crate::files::write_atomic(&f, Value::Array(v).to_string().as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_in_the_list_once_and_the_newest_is_first() {
        let d = |k: &str, to: &str| Done { key: k.into(), name: k.into(), to: to.into(), ..Default::default() };
        let l = with(with(with(Vec::new(), d("f:a", "1")), d("h:b", "1")), d("f:a", "2"));
        assert_eq!(l.iter().map(|x| (x.key.as_str(), x.to.as_str())).collect::<Vec<_>>(), [("f:a", "2"), ("h:b", "1")]);
        let many = (0..60).fold(Vec::new(), |l, i| with(l, d(&format!("f:{i}"), "1")));
        assert_eq!(many.len(), MOST);
        assert_eq!(read(&json!([{"key": "f:a", "name": "A", "at": 5, "system": true}, {"name": "no key"}, 3])), [Done { key: "f:a".into(), name: "A".into(), at: 5, system: true, ..Default::default() }]);
    }
}
