//! The name people read in the Rust apps, by the system they run on (words.rs of hearth-apptheme, where the rule is). A text that's drawn is changed only as
//! far as it stands in Hearth's own sources (build.rs collects those): a file somebody called "Hearth plans" is shown as it's called.

#[path = "../../hearth-apptheme/words.rs"]
mod rule;
pub use rule::{command, here, word};

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// This build's own word. What's built for Brackhorn says so there (brand.py): then the texts are right already, and what still says Hearth has to.
const OURS: &str = crate::app::NAME;

/// Every text in the sources that says Hearth, one a line; \x1f where something is put in, \x1e for a new line.
static TEXTS: &str = include_str!(concat!(env!("OUT_DIR"), "/texts.txt"));

/// Off: a text that's nothing but the word stays (Hearth Files: folders are called that).
static BARE: AtomicBool = AtomicBool::new(true);
pub fn bare(on: bool) {
    BARE.store(on, Ordering::Relaxed);
}

fn texts() -> &'static Vec<Vec<String>> {
    static T: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    T.get_or_init(|| TEXTS.lines().map(|l| l.split('\x1f').map(|p| p.replace('\x1e', "\n")).collect()).collect())
}

/// Whether the whole text is this one with something put in where that's done.
fn is_one(text: &str, parts: &[String]) -> bool {
    let Some(mut rest) = text.strip_prefix(parts[0].as_str()) else { return false };
    for (n, p) in parts.iter().enumerate().skip(1) {
        if n + 1 == parts.len() {
            return rest.ends_with(p.as_str());
        }
        let Some(at) = rest.find(p.as_str()) else { return false };
        rest = &rest[at + p.len()..];
    }
    rest.is_empty()
}

/// Only the pieces that stand in the sources are changed, never what was put in between.
fn ours(text: &str, all: &[Vec<String>], bare: bool) -> Option<String> {
    let mut out = text.to_string();
    // the longest first: "Hearth Files is open" before "Hearth Files"
    let mut pieces: Vec<&str> = Vec::new();
    for parts in all {
        let whole = is_one(text, parts);
        for p in parts.iter().filter(|p| p.contains("earth") || p.contains("HEARTH")) {
            let t = p.trim();
            // (the word by itself, or a letter or two with it, says nothing about where it's from: then all of the text has to fit)
            let telling = t.len() >= "Hearth".len() + 4;
            if !telling && !whole || t == "Hearth" && parts.len() == 1 && !bare {
                continue;
            }
            if text.contains(p.as_str()) {
                pieces.push(p);
            }
        }
    }
    pieces.sort_by_key(|p| std::cmp::Reverse(p.len()));
    pieces.dedup();
    for p in pieces {
        out = out.replace(p, &rule::page(p));
    }
    (out != text).then_some(out)
}

/// A text as it's drawn.
pub fn shown(text: Cow<'_, str>) -> Cow<'_, str> {
    if !here() || !OURS.starts_with('H') || !(text.contains("Hearth") || text.contains("HEARTH OS")) {
        return text;
    }
    // (the same few texts are drawn again and again)
    static SEEN: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if seen.len() > 2000 {
        seen.clear();
    }
    let is = seen.entry(text.to_string()).or_insert_with(|| ours(&text, texts(), BARE.load(Ordering::Relaxed))).clone();
    is.map_or(text, Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(l: &[&str]) -> Vec<Vec<String>> {
        l.iter().map(|t| t.split("{}").map(str::to_string).collect()).collect()
    }

    #[test]
    fn only_what_stands_in_the_sources() {
        let a = all(&["Hearth", "Hearth {} is ready", "It comes with Hearth OS.", "Hearth Files", "Open {} in Hearth Files"]);
        let is = |t: &str| ours(t, &a, true).unwrap_or_else(|| t.into());
        assert_eq!(is("Hearth"), "Brackhorn");
        assert_eq!(is("Hearth 1.18 is ready"), "Brackhorn 1.18 is ready");
        assert_eq!(is("couldn't: It comes with Hearth OS."), "couldn't: It comes with Brackhorn.");
        assert_eq!(is("Open Hearth plans.txt in Hearth Files"), "Open Hearth plans.txt in Brackhorn Files");
        for theirs in ["Hearth plans.txt", "My Hearth", "Hearth and home", "the Hearth poem"] {
            assert_eq!(is(theirs), theirs);
        }
        assert_eq!(ours("Hearth", &a, false), None);
    }

    #[test]
    fn the_sources_texts_are_collected() {
        // (a build for Brackhorn has few left)
        assert!(!OURS.starts_with('H') || texts().len() > 200, "{}", texts().len());
        assert!(texts().iter().all(|t| !t.is_empty()));
    }
}
