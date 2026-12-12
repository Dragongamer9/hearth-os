//! Trivet's settings (~/.config/nimbus/trivet.json; red flag 9): read with appfile (a broken file is put back from its
//! .bak, never overwritten with defaults), and written only when the person changes one, merged into the file as it is
//! then (appfile::update, under its lock), atomically with a .bak. Defaults are never saved. The Settings apps
//! (Settings › Hearth › Trivet, both of them) write the same file the same way.

use serde_json::{json, Map, Value};
use std::path::PathBuf;

pub fn path() -> PathBuf {
    std::env::var_os("HEARTH_TRIVET_SETTINGS").map(PathBuf::from).unwrap_or_else(|| crate::config_dir().join("nimbus/trivet.json"))
}

/// What a setting is when the file doesn't say.
pub fn defaults() -> Value {
    json!({
        "spots": ["claude", "chatgpt", "grok"],
        "autoHandOff": true,
        "askBefore": "nobody",
        "maxHandOffs": 12,
        "waitWhileTyping": true,
        "layout": "side",
        "sizes": {"side": [1.0, 1.0, 1.0], "stacked": [1.15, 1.0, 1.0]},
        "popOut": "remember",
        "popPlaces": {},
        "newChatPerJob": true,
        "rules": crate::rules::DEFAULT_RULES,
        "rulesFrom": "",
        "rulesUpdated": 0,
        "readers": {},
        "repo": "",
        "howItWorks": true,
        "setupDone": false,
        "teamRoom": false,
        "pause": 6
    })
}

/// The settings as they are: the file over the defaults. `None` from the file (it couldn't be read and had no good
/// .bak) gives the defaults for this run, and nothing is written over it.
pub fn read() -> Value {
    let file = crate::appfile::read_json(&path()).unwrap_or(Value::Null);
    merged(&file)
}

pub fn merged(file: &Value) -> Value {
    let mut d = defaults();
    if let (Some(o), Some(f)) = (d.as_object_mut(), file.as_object()) {
        for (k, v) in f {
            if let Some(ok) = checked(k, v) {
                o.insert(k.clone(), ok);
            }
        }
    }
    d
}

/// A value for a key, if it's one Trivet knows and of the right kind (anything else in the file is left alone and
/// not used).
pub fn checked(key: &str, v: &Value) -> Option<Value> {
    let ai = |x: &Value| x.as_str().map(|s| crate::sites::site(s).is_some()).unwrap_or(false);
    let ok = match key {
        "spots" => v.as_array().map(|a| {
            let mut ids: Vec<&str> = a.iter().filter_map(|x| x.as_str()).collect();
            ids.len() == 3 && a.iter().all(ai) && { ids.sort(); ids.dedup(); ids.len() == 3 }
        }).unwrap_or(false),
        "autoHandOff" | "waitWhileTyping" | "newChatPerJob" | "howItWorks" | "setupDone" | "teamRoom" => v.is_boolean(),
        "askBefore" => v.as_str().map(|s| s == "nobody" || s == "everyone" || crate::sites::site(s).is_some()).unwrap_or(false),
        "maxHandOffs" => v.as_i64().map(|n| (1..=50).contains(&n)).unwrap_or(false),
        "pause" => v.as_i64().map(|n| (3..=60).contains(&n)).unwrap_or(false),
        "layout" => v.as_str().map(|s| s == "side" || s == "stacked").unwrap_or(false),
        "popOut" => v.as_str().map(|s| s == "remember" || s == "beside").unwrap_or(false),
        "sizes" => v.as_object().map(|o| o.iter().all(|(k, x)| (k == "side" || k == "stacked") && x.as_array().map(|a| a.len() == 3 && a.iter().all(|n| n.as_f64().map(|f| f > 0.05 && f < 20.0).unwrap_or(false))).unwrap_or(false))).unwrap_or(false),
        "popPlaces" | "readers" => v.is_object(),
        "rules" => v.as_array().map(|a| a.len() <= 60 && a.iter().all(|r| r.as_str().map(|s| !s.trim().is_empty() && s.len() <= 600).unwrap_or(false))).unwrap_or(false),
        "rulesFrom" | "repo" => v.is_string(),
        "rulesUpdated" => v.is_i64() || v.is_u64(),
        _ => false,
    };
    ok.then(|| v.clone())
}

/// Changes the settings the person changed (only those keys), merged into the file as it is now. Err: what went wrong,
/// in plain words; a value Trivet doesn't take is refused.
pub fn set(changes: &Map<String, Value>) -> Result<Value, String> {
    for (k, v) in changes {
        if checked(k, v).is_none() {
            return Err(format!("Trivet doesn't take that for {k}"));
        }
    }
    let ch = changes.clone();
    crate::appfile::update(&path(), move |old| {
        let mut o = match old {
            Some(Value::Object(m)) => m,
            Some(_) => return (None, Err("trivet.json isn't readable; it was kept as it is".to_string())),
            None => Map::new(),
        };
        let before = Value::Object(o.clone());
        for (k, v) in ch {
            o.insert(k, v);
        }
        let after = Value::Object(o);
        if after == before { (None, Ok(())) } else { (Some(after), Ok(())) }
    })
    .map_err(|e| format!("Couldn't save Trivet's settings: {e}"))??;
    Ok(read())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_file<T>(f: impl FnOnce(&std::path::Path) -> T) -> T {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("trivet.json");
        std::env::set_var("HEARTH_TRIVET_SETTINGS", &p);
        let r = f(&p);
        std::env::remove_var("HEARTH_TRIVET_SETTINGS");
        r
    }

    #[test]
    fn reading_writes_nothing_and_defaults_are_never_saved() {
        with_file(|p| {
            let s = read();
            assert_eq!(s["layout"], "side");
            assert_eq!(s["spots"][0], "claude");
            assert!(!p.exists(), "reading saved a file");
        });
    }

    #[test]
    fn a_change_keeps_everything_else_in_the_file() {
        with_file(|p| {
            std::fs::write(p, r#"{"layout": "stacked", "someoneElses": 5}"#).unwrap();
            let mut m = Map::new();
            m.insert("maxHandOffs".into(), json!(8));
            let s = set(&m).unwrap();
            assert_eq!(s["maxHandOffs"], 8);
            assert_eq!(s["layout"], "stacked");
            let f: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
            assert_eq!(f["someoneElses"], 5, "a key Trivet doesn't know stays");
            assert!(f.get("autoHandOff").is_none(), "a default was saved");
        });
    }

    #[test]
    fn bad_values_are_refused_and_not_used() {
        with_file(|p| {
            let mut m = Map::new();
            m.insert("spots".into(), json!(["claude", "claude", "grok"]));
            assert!(set(&m).is_err());
            assert!(!p.exists());
            std::fs::write(p, r#"{"maxHandOffs": 999, "layout": "diagonal"}"#).unwrap();
            let s = read();
            assert_eq!(s["maxHandOffs"], 12);
            assert_eq!(s["layout"], "side");
        });
    }

    #[test]
    fn a_broken_file_is_never_replaced_with_defaults() {
        with_file(|p| {
            std::fs::write(p, "{\"layout\": \"stac").unwrap();
            let s = read();
            assert_eq!(s["layout"], "side");
            let mut m = Map::new();
            m.insert("pause".into(), json!(9));
            let _ = set(&m);
            let kept = std::fs::read_dir(p.parent().unwrap()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("broken"));
            let now = std::fs::read_to_string(p).unwrap_or_default();
            assert!(kept || now.contains("stac"), "the broken file was lost");
        });
    }
}
