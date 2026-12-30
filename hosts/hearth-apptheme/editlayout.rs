//! Blocks in Hearth's web apps (edit.js): what Done kept, for each app, and Describe it for it.
//!
//! apptheme.rs puts edit.js in each of the app's own pages with what's kept, and answers `hearthedit://localhost/`:
//!   get              what's kept: {"pages": {PAGE: {KEY: {"parts": {ID: {"at", "pad", "off"}}, "own": {…}}}}}
//!   keep?q=JSON      one layout kept ({"page", "key", "layout"}; layout null: the app's own again)
//!   say?q=[TEXT,CTX] `hearth-layout say TEXT CTX`: small changes to what's there (say.rs)
//! Kept in ~/.config/nimbus/web-apps/APP.json with the shared safe files (appfile.rs: atomic, APP.json.bak, a damaged
//! file put back, never defaults over one that can't be read; red flag 9). Only numbers and short names are taken, so
//! nothing a page says can put anything else in a window's CSS.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[path = "appfile.rs"]
mod appfile;

const JS: &str = include_str!("edit.js");

pub fn app_id() -> String {
    let n = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_default();
    let n: String = n.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).take(60).collect();
    if n.is_empty() { "app".into() } else { n }
}
fn file() -> Option<PathBuf> {
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(conf.join("nimbus/web-apps").join(format!("{}.json", app_id())))
}
fn kept() -> Value {
    let v = file().and_then(|f| appfile::read(&f).value()).unwrap_or(Value::Null);
    if v.get("pages").map(Value::is_object).unwrap_or(false) { v } else { json!({"pages": {}}) }
}

/// The page's part: what's kept and the editor, only in the app's own pages (never in a site an app shows).
pub fn script() -> String {
    let kept = kept().to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    format!(
        "(function(){{ if (!/^(tauri|file|theater):$/.test(location.protocol) && location.hostname !== 'tauri.localhost') return; window.__hearthEditKept = {kept}; window.__hearthEditApp = {{ id: '{}' }}; window.__hearthEditTry = {};\ntry {{\n{JS}\n}} catch (e) {{ console.error('Edit layout', e); }}\n}})();",
        app_id(),
        // CI's pictures: open (the editor by itself), change (and one part sized, kept a few seconds later)
        match std::env::var("HEARTH_EDIT_LAYOUT").as_deref() { Ok("open") => "'open'", Ok("change") => "'change'", _ => "''" }
    )
}

fn num(v: &Value, lo: f64, hi: f64) -> Option<Value> {
    v.as_f64().filter(|n| n.is_finite() && *n >= lo && *n <= hi).map(|n| json!(n))
}
fn short(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control)
}
/// A layout as edit.js makes them, everything else left out; None when it isn't one.
fn ok_layout(v: &Value) -> Option<Value> {
    let mut parts = Map::new();
    let p = v.get("parts")?.as_object().filter(|p| !p.is_empty() && p.len() <= 40)?;
    for (id, r) in p {
        if !short(id) {
            return None;
        }
        let at = r.get("at")?.as_array().filter(|a| a.len() == 4)?;
        let at: Option<Vec<Value>> = at.iter().map(|l| {
            let l = l.as_array().filter(|l| l.len() == 2)?;
            Some(json!([num(&l[0], -4.0, 5.0)?, num(&l[1], -20000.0, 20000.0)?]))
        }).collect();
        let pad: Option<Vec<Value>> = r.get("pad")?.as_array().filter(|a| a.len() == 4)?.iter().map(|n| num(n, 0.0, 400.0)).collect();
        let mut o = json!({"at": at?, "pad": pad?});
        if r.get("off") == Some(&json!(true)) {
            o["off"] = json!(true);
        }
        parts.insert(id.clone(), o);
    }
    if parts.values().all(|x| x.get("off").is_some()) {
        return None; // an app with nothing left in it
    }
    let mut own = Map::new();
    if let Some(m) = v.get("own").and_then(Value::as_object) {
        for (id, o) in m.iter().take(40) {
            let list = |k: &str| -> Vec<Value> { o.get(k).and_then(Value::as_array).map(|a| a.iter().filter(|s| s.as_str().map(short).unwrap_or(false)).take(60).cloned().collect()).unwrap_or_default() };
            if short(id) {
                own.insert(id.clone(), json!({"order": list("order"), "off": list("off")}));
            }
        }
    }
    Some(json!({"parts": parts, "own": own}))
}
fn put(doc: &mut Value, q: &Value) -> Result<(), String> {
    let page = q.get("page").and_then(Value::as_str).filter(|p| short(p)).ok_or("which page isn't said")?;
    let key = q.get("key").and_then(Value::as_str).filter(|k| !k.is_empty() && k.len() <= 4000).ok_or("which parts isn't said")?;
    let lay = match q.get("layout") {
        None | Some(Value::Null) => None,
        Some(l) => Some(ok_layout(l).ok_or("it isn't a layout")?),
    };
    if !doc.get("pages").map(Value::is_object).unwrap_or(false) {
        *doc = json!({"pages": {}});
    }
    let pages = doc["pages"].as_object_mut().ok_or("the file isn't as it should be")?;
    let pg = pages.entry(page.to_string()).or_insert_with(|| json!({}));
    if !pg.is_object() {
        *pg = json!({});
    }
    let pg = pg.as_object_mut().ok_or("the file isn't as it should be")?;
    match lay {
        Some(l) => { pg.insert(key.to_string(), l); }
        None => { pg.remove(key); }
    }
    Ok(())
}
fn keep_in(f: &Path, q: &Value) -> Result<(), String> {
    // (read and written under one lock, so a second window of the app doesn't undo this one's; a file that can't be
    // read at all is left alone)
    appfile::update(f, |now| {
        let mut doc = now.unwrap_or_else(|| json!({"pages": {}}));
        match put(&mut doc, q) {
            Ok(()) => (Some(doc), Ok(())),
            Err(e) => (None, Err(e)),
        }
    })
    .map_err(|e| e.to_string())?
}

/// `hearth-layout`: the newest one the Hearth Store put in (it comes with Mantel), else the built-in one.
fn layout_program() -> PathBuf {
    let parts = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).map(|d| d.join("hearth/parts/mantel"));
    let num = |p: &Path| -> Vec<u64> { p.file_name().map(|n| n.to_string_lossy().split('.').map(|x| x.parse().unwrap_or(0)).collect()).unwrap_or_default() };
    let mut have: Vec<PathBuf> = parts.and_then(|d| std::fs::read_dir(d).ok()).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.join("bin/hearth-layout").is_file()).collect()).unwrap_or_default();
    have.sort_by_key(|p| num(p));
    have.pop().map(|p| p.join("bin/hearth-layout")).unwrap_or_else(|| PathBuf::from("hearth-layout"))
}
fn say(q: &Value) -> Value {
    let (Some(text), Some(ctx)) = (q.get(0).and_then(Value::as_str), q.get(1)) else { return json!({"ok": false, "error": "Nothing was asked."}) };
    let text: String = text.chars().take(500).collect();
    match std::process::Command::new(layout_program()).args(["say", &text, &ctx.to_string()]).stdin(std::process::Stdio::null()).output() {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            s.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()).filter(Value::is_object)
                .unwrap_or_else(|| json!({"ok": false, "error": "Describe it needs Mantel's newest update from the Hearth Store."}))
        }
        Err(_) => json!({"ok": false, "error": "Describe it isn't on this PC: it comes with Mantel, in the Hearth Store."}),
    }
}

/// What a page sent along (q=…).
pub fn asked(query: &str) -> Value {
    query.split('&').find_map(|p| p.strip_prefix("q=")).map(decoded).and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null)
}

/// An answer to edit.js: `path` is /get, /keep or /say; `query` q=….
pub fn answer(path: &str, query: &str) -> Value {
    let q = asked(query);
    match path.trim_matches('/') {
        "get" => kept(),
        "keep" => match file().ok_or_else(|| "there's no home folder".to_string()).and_then(|f| keep_in(&f, &q)) {
            Ok(()) => json!({"ok": true}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        "say" => say(&q),
        _ => json!({"ok": false, "error": "?"}),
    }
}
fn decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => { o.push((h * 16 + l) as u8); i += 3; }
            (c, _, _) => { o.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay() -> Value {
        json!({"parts": {"#side": {"at": [[0, 0], [0, 48], [0, 260], [1, -40]], "pad": [0, 8, 0, 0]}, "main": {"at": [[0, 260], [0, 48.5], [1, 0], [1, -40]], "pad": [0, 0, 0, 8], "off": true}},
               "own": {"#side": {"order": ["a", "b"], "off": ["b"]}}})
    }

    #[test]
    fn keeps_a_layout_and_gives_it_back() {
        let d = std::env::temp_dir().join(format!("hearth-editlayout-{}", std::process::id()));
        let f = d.join("t.json");
        let _ = std::fs::remove_dir_all(&d);
        keep_in(&f, &json!({"page": "index", "key": "#side|main", "layout": lay()})).unwrap();
        keep_in(&f, &json!({"page": "index", "key": "other", "layout": lay()})).unwrap();
        let v = appfile::read(&f).value().unwrap();
        assert_eq!(v["pages"]["index"]["#side|main"]["parts"]["main"]["off"], true);
        assert_eq!(v["pages"]["index"]["#side|main"]["own"]["#side"]["off"][0], "b");
        keep_in(&f, &json!({"page": "index", "key": "other", "layout": null})).unwrap();
        let v = appfile::read(&f).value().unwrap();
        assert!(v["pages"]["index"].get("other").is_none() && v["pages"]["index"].get("#side|main").is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_layouts_are_kept() {
        assert!(ok_layout(&lay()).is_some());
        for bad in [json!({}), json!({"parts": {}}), json!({"parts": {"a": {"at": [["0}*{display:none", 0], [0, 0], [1, 0], [1, 0]], "pad": [0, 0, 0, 0]}}}),
                    json!({"parts": {"a": {"at": [[0, 0], [0, 0], [1, 0], [1, 0]], "pad": [0, 0, 0, 0], "off": true}}})] {
            assert!(ok_layout(&bad).is_none(), "{bad}");
        }
        assert!(put(&mut json!({"pages": {}}), &json!({"page": "x", "key": "y", "layout": {"parts": 3}})).is_err());
    }

    #[test]
    fn reads_what_the_page_asks() {
        assert_eq!(decoded("%5B%22a%20b%22%2C%7B%7D%5D"), "[\"a b\",{}]");
        assert_eq!(decoded("%E2%9C%8E%zz"), "✎%zz");
        assert_eq!(answer("/what", "")["ok"], false);
        assert!(script().contains("tauri.localhost") && !script().contains("</script"));
    }
}
