//! What the helper changed. Every change is written here BEFORE it's made, with what was there before, so "Undo" in
//! Settings › Hearth Helper › What the helper changed can put back exactly that. One file per person
//! (~/.local/share/nimbus/helper/changes.json), written only through settings_file (atomic, .bak, never written over
//! when it can't be read: red flag 9).

use hearth_ui::settings_file as sf;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The most changes kept; older ones drop off the end of the list (they can no longer be undone from Hearth).
pub const KEEP: usize = 500;

/// How a change is taken back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "kebab-case")]
pub enum Undo {
    /// Run this tool with these arguments (the value that was there before).
    Tool { tool: String, args: Value },
    /// Nothing to take back, and why in plain words ("made again by the game itself").
    Nothing { why: String },
}

/// How it turned out, once known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    #[default]
    NotKnown,
    FixedIt,
    DidntHelp,
}

/// One thing the helper changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Its own id: the time and its place in the list.
    #[serde(default)]
    pub id: String,
    /// When, in seconds since 1970.
    pub at: i64,
    /// In plain words, with the old value: "Elden Ring: Proton 8.0-5 → Proton 10".
    pub what: String,
    /// What the person asked, in their words.
    pub asked: String,
    /// Which AI did the thinking ("Claude", "Ithil").
    pub ai: String,
    /// The tool that made the change and what it was given.
    pub tool: String,
    #[serde(default)]
    pub args: Value,
    pub undo: Undo,
    #[serde(default)]
    pub outcome: Outcome,
    /// Taken back (when, seconds since 1970); 0: still in place.
    #[serde(default)]
    pub undone_at: i64,
}

impl Change {
    /// Can "Undo" still do something for this one?
    pub fn can_undo(&self) -> bool {
        self.undone_at == 0 && matches!(self.undo, Undo::Tool { .. })
    }
}

/// The person's journal file.
pub fn file() -> PathBuf {
    hearth_ui::paths::home().join(".local/share/nimbus/helper/changes.json")
}

/// What reading the journal found. Unreadable is said, never treated as empty (the list in Settings must not claim
/// "nothing was changed" when it simply couldn't read: red flag 18).
#[derive(Debug, PartialEq)]
pub enum Listed {
    Changes(Vec<Change>),
    Unreadable,
}

/// Every change, newest first.
pub fn list(path: &Path) -> Listed {
    let map = match sf::read(path) {
        sf::Read::Missing => return Listed::Changes(Vec::new()),
        sf::Read::Unreadable => return Listed::Unreadable,
        sf::Read::Ok(m) | sf::Read::Restored(m) => m,
    };
    let mut v: Vec<Change> = map
        .get("changes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|c| serde_json::from_value(c.clone()).ok()).collect())
        .unwrap_or_default();
    v.reverse();
    Listed::Changes(v)
}

/// Writes a change down (call this before making it). Gives it its id and returns it.
pub fn record(path: &Path, mut change: Change) -> std::io::Result<Change> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let (_, done) = sf::update_json(path, |m| {
        let list = m.entry("changes").or_insert_with(|| json!([]));
        if !list.is_array() {
            *list = json!([]);
        }
        let a = list.as_array_mut().expect("just made an array");
        let n = m_next(a);
        change.id = format!("{}-{}", change.at, n);
        a.push(serde_json::to_value(&change).unwrap_or(Value::Null));
        if a.len() > KEEP {
            let extra = a.len() - KEEP;
            a.drain(0..extra);
        }
        change.clone()
    })?;
    Ok(done)
}

/// The next place in the list: one more than the highest so far (ids stay different after old ones drop off).
fn m_next(a: &[Value]) -> u64 {
    a.iter()
        .filter_map(|c| c.get("id").and_then(Value::as_str))
        .filter_map(|id| id.rsplit('-').next().and_then(|n| n.parse::<u64>().ok()))
        .max()
        .map(|n| n + 1)
        .unwrap_or(1)
}

/// Changes one entry in place (how it turned out, or that it was taken back). False: no change has that id.
pub fn amend(path: &Path, id: &str, f: impl FnOnce(&mut Change)) -> std::io::Result<bool> {
    let (_, found) = sf::update_json(path, |m| {
        let Some(a) = m.get_mut("changes").and_then(Value::as_array_mut) else { return false };
        for slot in a.iter_mut() {
            if slot.get("id").and_then(Value::as_str) != Some(id) {
                continue;
            }
            let Ok(mut c) = serde_json::from_value::<Change>(slot.clone()) else { return false };
            f(&mut c);
            *slot = serde_json::to_value(&c).unwrap_or(Value::Null);
            return true;
        }
        false
    })?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-helper-journal-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("changes.json")
    }

    fn change(at: i64, what: &str) -> Change {
        Change {
            id: String::new(),
            at,
            what: what.into(),
            asked: "Elden Ring won't start".into(),
            ai: "Ithil".into(),
            tool: "steam_set_proton".into(),
            args: json!({"app": "1245620", "tool": "proton_10"}),
            undo: Undo::Tool { tool: "steam_set_proton".into(), args: json!({"app": "1245620", "tool": "proton_8"}) },
            outcome: Outcome::NotKnown,
            undone_at: 0,
        }
    }

    #[test]
    fn a_change_is_kept_with_what_was_there_before_newest_first() {
        let p = tmp("keep");
        assert_eq!(list(&p), Listed::Changes(vec![]), "no file yet: nothing was changed");
        let a = record(&p, change(100, "Elden Ring: Proton 8.0-5 → Proton 10")).unwrap();
        let b = record(&p, change(200, "Sound: output set to HDMI")).unwrap();
        assert_ne!(a.id, b.id);
        let Listed::Changes(v) = list(&p) else { panic!("unreadable") };
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].what, "Sound: output set to HDMI", "newest first");
        assert_eq!(v[1].undo, Undo::Tool { tool: "steam_set_proton".into(), args: json!({"app": "1245620", "tool": "proton_8"}) });
        assert!(v[1].can_undo());
    }

    #[test]
    fn taking_one_back_and_how_it_turned_out_are_remembered() {
        let p = tmp("amend");
        let a = record(&p, change(100, "one")).unwrap();
        record(&p, change(200, "two")).unwrap();
        assert!(amend(&p, &a.id, |c| {
            c.outcome = Outcome::FixedIt;
            c.undone_at = 300;
        })
        .unwrap());
        assert!(!amend(&p, "no-such-id", |c| c.undone_at = 1).unwrap());
        let Listed::Changes(v) = list(&p) else { panic!("unreadable") };
        assert_eq!(v[1].outcome, Outcome::FixedIt);
        assert!(!v[1].can_undo(), "already taken back");
        assert!(v[0].can_undo(), "the other one is untouched");
    }

    #[test]
    fn nothing_to_undo_says_why() {
        let p = tmp("nothing");
        let mut c = change(100, "Elden Ring: cleared saved shaders (2.1 GB)");
        c.undo = Undo::Nothing { why: "made again by the game itself".into() };
        record(&p, c).unwrap();
        let Listed::Changes(v) = list(&p) else { panic!("unreadable") };
        assert!(!v[0].can_undo());
        assert_eq!(v[0].undo, Undo::Nothing { why: "made again by the game itself".into() });
    }

    #[test]
    fn a_journal_that_cant_be_read_is_said_not_shown_as_empty() {
        let p = tmp("broken");
        std::fs::write(&p, b"{ this is not json").unwrap();
        // no .bak to put back: it can't be read, and that's what's said
        assert_eq!(list(&p), Listed::Unreadable);
    }

    #[test]
    fn only_the_newest_are_kept_and_ids_stay_different() {
        let p = tmp("cap");
        let mut last = String::new();
        for i in 0..(KEEP as i64 + 3) {
            last = record(&p, change(1000, &format!("change {i}"))).unwrap().id;
        }
        let Listed::Changes(v) = list(&p) else { panic!("unreadable") };
        assert_eq!(v.len(), KEEP);
        assert_eq!(v[0].id, last);
        let mut ids: Vec<&str> = v.iter().map(|c| c.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), KEEP, "every id is its own");
    }
}
