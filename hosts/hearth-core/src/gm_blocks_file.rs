//! Game Mode's blocks in the one block format (the Mantel overhaul, item 22: "one block format for the desktop, bar and
//! dock, lock screen, Game Mode, Today, quick settings and apps"; docs/BLOCKS.md). Game Mode's web UI keeps its pages as
//! `nimbus.gmblocks` (ui/gm-blocks.js: {home: [...], library: [...], quick: [...]}, each block on a 24 × 14 grid). Once
//! hearth_blocks_move.py has moved them into ~/.config/nimbus/blocks.json ("b:*|gamemode.<page>|<id>", the block's
//! cells on the desktop's grid, the old block kept in its "from"), blocks.json is what Game Mode reads, so a change made
//! in Mantel's editor (its Game Mode tab) shows in Game Mode; and what Game Mode changes is written there too.
//!
//! Red flag 9: blocks.json is only read here unless Game Mode changed something; only that page's keys are merged in
//! (settings_file: locked, atomic, .bak); a blocks.json that can't be read is never written over (Game Mode keeps its
//! own copy and the change is in game-mode-ui.json as before).

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const PAGES: &[&str] = &["home", "library", "quick"];
const GM_COLS: f64 = 24.0;
const GM_ROWS: f64 = 14.0;
const GAP: f64 = 16.0;

/// hearth_blocks_move.py LEGACY: Game Mode's block names → the catalog's kinds (anything else is kept as it was).
fn kind_of(block: &str) -> &'static str {
    match block {
        "clock" => "clock",
        "weather" | "widget" => "weather",
        "media" | "music" => "media",
        "downloads" => "downloads",
        "hero" | "tilerow" | "iconrow" | "play" => "continue",
        "notes" | "list" => "fixlist",
        "text" => "note",
        "friends" | "profile" => "friends",
        "battery" | "status" => "battery",
        "tabs" | "guide" | "dock" | "bar" | "windows" => "apps",
        "own" => "own",
        _ => "kept",
    }
}

pub fn blocks_path() -> PathBuf {
    crate::paths::config_dir().join("blocks.json")
}

/// Python's round() (half to even), so the cells match hearth_blocks_move.py's exactly.
fn pyround(v: f64) -> f64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 {
        2.0 * (v / 2.0).round()
    } else {
        r
    }
}

/// The desktop's grid at 1920 × 1080, snug (blocks.js fit(), hearth_blocks_move.py fit()): what the move used.
fn grid() -> (f64, f64) {
    let (aw, ah) = (1920.0 - 2.0 * GAP, 1080.0 - 2.0 * GAP);
    (((aw + GAP) / (92.0 + GAP)).floor().max(4.0), ((ah + GAP) / (92.0 + GAP)).floor().max(3.0))
}

fn num(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(d)
}

/// A Game Mode block's cells on the desktop's grid (hearth_blocks_move.py cells_from_grid with 24 × 14).
pub fn cells(b: &Value) -> (f64, f64, f64, f64) {
    let (gc, gr) = grid();
    let (sx, sy) = (gc / GM_COLS, gr / GM_ROWS);
    let cx = pyround(num(b.get("x"), 0.0) * sx).min(gc - 1.0).max(0.0);
    let cy = pyround(num(b.get("y"), 0.0) * sy).min(gr - 1.0).max(0.0);
    let cw = pyround(num(b.get("w"), 4.0) * sx).min(gc - cx).max(1.0);
    let ch = pyround(num(b.get("h"), 2.0) * sy).min(gr - cy).max(1.0);
    (cx, cy, cw, ch)
}

fn index_of(rec: &Value) -> f64 {
    rec.get("from").and_then(|f| f.get("key")).and_then(Value::as_str).and_then(|k| k.split('[').nth(1)).and_then(|k| k.trim_end_matches(']').parse::<f64>().ok()).unwrap_or(1e9)
}

/// One page of Game Mode's blocks as Game Mode keeps them, from blocks.json's "gamemode.<page>" (None: blocks.json has
/// no such page, so Game Mode's own copy stands). A block that hasn't moved since it was moved in is exactly as it was;
/// one moved or sized in Mantel's editor comes back on Game Mode's 24 × 14 grid.
pub fn page_from(blocks: &Map<String, Value>, page: &str) -> Option<Vec<Value>> {
    let pre = format!("b:*|gamemode.{page}|");
    let has_surface = blocks.contains_key(&format!("s:*|gamemode.{page}"));
    let mut l: Vec<(&String, &Value)> = blocks.iter().filter(|(k, v)| k.starts_with(&pre) && v.is_object()).collect();
    if l.is_empty() && !has_surface {
        return None;
    }
    l.sort_by(|a, b| index_of(a.1).partial_cmp(&index_of(b.1)).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)));
    let (gc, gr) = grid();
    Some(
        l.into_iter()
            .map(|(k, r)| {
                let id = k[pre.len()..].to_string();
                let at = (num(r.get("x"), 0.0), num(r.get("y"), 0.0), num(r.get("w"), 1.0), num(r.get("h"), 1.0));
                let old = r.get("from").and_then(|f| f.get("rec")).filter(|x| x.is_object()).cloned();
                match old {
                    Some(o) if cells(&o) == at => o,
                    o => {
                        let mut b = o.and_then(|x| x.as_object().cloned()).unwrap_or_default();
                        for (ck, cv) in r.get("cfg").and_then(Value::as_object).cloned().unwrap_or_default() {
                            b.entry(ck).or_insert(cv);
                        }
                        b.entry("id").or_insert(json!(id));
                        if !b.contains_key("block") {
                            b.insert("block".into(), json!(r.get("kind").and_then(Value::as_str).unwrap_or("text")));
                        }
                        b.insert("x".into(), json!(pyround(at.0 * GM_COLS / gc).max(0.0)));
                        b.insert("y".into(), json!(pyround(at.1 * GM_ROWS / gr).max(0.0)));
                        b.insert("w".into(), json!(pyround(at.2 * GM_COLS / gc).max(1.0)));
                        b.insert("h".into(), json!(pyround(at.3 * GM_ROWS / gr).max(1.0)));
                        Value::Object(b)
                    }
                }
            })
            .collect(),
    )
}

/// What Game Mode reads (uiprefs.get): its file, with nimbus.gmblocks taken from blocks.json's pages where there are any.
pub fn overlay(prefs: &mut Value, blocks_file: &Path) {
    let Some(blocks) = crate::settings_file::read(blocks_file).map() else { return };
    let blocks = &blocks;
    let mut pages: Map<String, Value> = prefs.get("nimbus.gmblocks").and_then(Value::as_str).and_then(|s| serde_json::from_str::<Value>(s).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut any = false;
    for p in PAGES {
        if let Some(l) = page_from(blocks, p) {
            pages.insert(p.to_string(), Value::Array(l));
            any = true;
        }
    }
    if any {
        if let Some(o) = prefs.as_object_mut() {
            o.insert("nimbus.gmblocks".into(), json!(Value::Object(pages).to_string()));
        }
    }
}

/// The blocks.json changes for Game Mode's pages as it now keeps them (only keys that differ; removed blocks → Null).
pub fn changes_for(blocks: &Map<String, Value>, gm: &Map<String, Value>) -> Map<String, Value> {
    let mut ch = Map::new();
    for p in PAGES {
        let Some(list) = gm.get(*p).and_then(Value::as_array) else { continue };
        let pre = format!("b:*|gamemode.{p}|");
        let mut now = std::collections::HashSet::new();
        for (i, b) in list.iter().enumerate() {
            let Some(o) = b.as_object() else { continue };
            let id: String = o.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("b{i}")).chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect();
            let key = format!("{pre}{id}");
            now.insert(key.clone());
            let (x, y, w, h) = cells(b);
            let cfg: Map<String, Value> = o.iter().filter(|(k, _)| !["id", "block", "x", "y", "w", "h"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
            let rec = json!({"kind": kind_of(o.get("block").and_then(Value::as_str).unwrap_or("")), "page": 0, "x": x, "y": y, "w": w, "h": h, "float": true, "cfg": cfg,
                              "from": {"file": "game-mode-ui.json", "key": format!("{p}[{i}]"), "rec": b}});
            if blocks.get(&key) != Some(&rec) {
                ch.insert(key, rec);
            }
        }
        for k in blocks.keys().filter(|k| k.starts_with(&pre) && !now.contains(*k)) {
            ch.insert(k.clone(), Value::Null);
        }
        let sk = format!("s:*|gamemode.{p}");
        if !blocks.contains_key(&sk) {
            ch.insert(sk, json!({"pages": 1, "density": "snug"}));
        }
    }
    ch
}

/// Game Mode changed its blocks (uiprefs.set nimbus.gmblocks): the same pages into blocks.json, only once blocks.json
/// holds Game Mode's pages (the move ran) and only when it can be read. Returns whether anything was written.
pub fn write_through(blocks_file: &Path, gmblocks: &str) -> bool {
    let Ok(gm) = serde_json::from_str::<Value>(gmblocks) else { return false };
    let Some(gm) = gm.as_object() else { return false };
    let crate::settings_file::Read::Ok(cur) = crate::settings_file::read(blocks_file) else { return false };
    let cur = &cur;
    if !cur.keys().any(|k| k.contains("|gamemode.")) {
        return false; // not moved yet: hearth_blocks_move.py moves game-mode-ui.json as it is now
    }
    let ch = changes_for(cur, gm);
    !ch.is_empty() && crate::settings_file::merge_json(blocks_file, &ch).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_grid_is_the_moves() {
        assert_eq!(grid(), (17.0, 9.0));
        assert_eq!(pyround(2.5), 2.0);
        assert_eq!(pyround(3.5), 4.0);
        assert_eq!(pyround(2.6), 3.0);
    }

    #[test]
    fn game_mode_reads_blocks_json_exactly_as_it_was_until_it_changes() {
        let hero = json!({"id": "hero", "block": "hero", "x": 0, "y": 0, "w": 11, "h": 7});
        let (x, y, w, h) = cells(&hero);
        let mut f = Map::new();
        f.insert("b:*|gamemode.home|hero".into(), json!({"kind": "continue", "x": x, "y": y, "w": w, "h": h, "from": {"file": "game-mode-ui.json", "key": "home[0]", "rec": hero}}));
        f.insert("b:*|gamemode.home|clock".into(), json!({"kind": "clock", "x": 13, "y": 0, "w": 4, "h": 2, "cfg": {"style": "big"}}));
        let l = page_from(&f, "home").unwrap();
        assert_eq!(l[0], hero, "unmoved: exactly Game Mode's own block");
        assert_eq!(l[1]["block"], "clock");
        assert_eq!(l[1]["style"], "big");
        assert_eq!((l[1]["x"].as_f64(), l[1]["w"].as_f64()), (Some(18.0), Some(6.0)), "added in Mantel: on Game Mode's 24-column grid");
        assert!(page_from(&f, "library").is_none(), "no such page in blocks.json: Game Mode's own copy stands");
    }

    #[test]
    fn game_modes_change_goes_into_blocks_json_and_only_what_changed() {
        let hero = json!({"id": "hero", "block": "hero", "x": 0, "y": 0, "w": 11, "h": 7});
        let gm: Map<String, Value> = serde_json::from_value(json!({"home": [hero]})).unwrap();
        let first = changes_for(&Map::new(), &gm);
        assert!(first.contains_key("b:*|gamemode.home|hero"));
        let mut f = Map::new();
        for (k, v) in &first {
            f.insert(k.clone(), v.clone());
        }
        f.insert("b:*|gamemode.home|gone".into(), json!({"kind": "clock"}));
        let again = changes_for(&f, &gm);
        assert_eq!(again.len(), 1, "unchanged blocks aren't written again");
        assert_eq!(again["b:*|gamemode.home|gone"], Value::Null, "a block taken out in Game Mode is taken out");
        // and reading it back gives Game Mode's block exactly
        f.remove("b:*|gamemode.home|gone");
        assert_eq!(page_from(&f, "home").unwrap(), vec![json!({"id": "hero", "block": "hero", "x": 0, "y": 0, "w": 11, "h": 7})]);
    }

    #[test]
    fn an_unreadable_blocks_json_is_never_written() {
        let d = std::env::temp_dir().join(format!("gmb-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // a blocks.json that can't be read (here: a folder in its place) is left alone
        let p = d.join("blocks.json");
        std::fs::create_dir_all(&p).unwrap();
        assert!(!write_through(&p, r#"{"home": []}"#));
        assert!(p.is_dir());
        std::fs::remove_dir_all(&p).unwrap();
        std::fs::write(&p, br#"{"b:default|desktop|a": {}}"#).unwrap();
        assert!(!write_through(&p, r#"{"home": []}"#), "not moved yet: nothing written");
        let _ = std::fs::remove_dir_all(&d);
    }
}
