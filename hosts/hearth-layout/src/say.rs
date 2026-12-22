//! Describe it inside Blocks (the owner, Dec 22, 2026: "The Describe it needs to be moved over and intigrated into the
//! new blocks edit system"): what you type in the Blocks editor, for whatever it's editing (a room's desktop, Today, a
//! page of an app, the bar and dock), turned into a few small changes to what's there.
//!
//! The editor says what there is ([`Ctx`]: the blocks it can add, the ones there now, the places, and the choices the
//! surface has) and puts the changes in place itself with its own rules: the others make room, nothing lands on top of
//! another, one Undo takes it all back, and nothing is kept until Done. So an answer can never empty a desktop or a
//! bar, and what wasn't mentioned stays exactly as it was. (Until Dec 22 the AI had to answer with a whole new layout;
//! 8 of 10 plain requests failed or came out wrong.)
//!
//! The common things are understood here, at once, with no AI: "add the weather top right", "make the clock bigger and
//! take away the battery", "a countdown to Christmas". An AI is only asked for the rest, and may only answer in the
//! shape given to it (a JSON schema with this editor's own words), so a small one can do it too. What there's no block
//! for, it makes (made.rs).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::made;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Ctx {
    /// what's being edited, in words ("your desktop", "the bar and dock")
    #[serde(default)]
    pub what: String,
    /// everything that can be added
    #[serde(default)]
    pub kinds: Vec<Kind>,
    /// what's there now
    #[serde(default)]
    pub blocks: Vec<Now>,
    /// the places it has ("top right" … on a desktop; "start", "middle", "end" in a bar)
    #[serde(default)]
    pub places: Vec<Word>,
    /// its choices (where the bar is, how big, the dock), each with its values
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// can a block be made bigger or smaller here; can new ones be made here
    #[serde(default)]
    pub sizes: bool,
    #[serde(default)]
    pub makes: bool,
}
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Kind {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub words: Vec<String>,
}
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Now {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub at: String,
}
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Word {
    pub id: String,
    #[serde(default)]
    pub words: Vec<String>,
}
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Choice {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub words: Vec<String>,
    #[serde(default)]
    pub values: Vec<Word>,
}

/// Words that say nothing about what to change.
const FILLER: &[&str] = &[
    "a", "an", "the", "my", "me", "some", "please", "can", "you", "could", "i", "i'd", "id", "want", "like", "would", "to", "it", "its", "it's", "be", "is", "on", "in", "at", "of", "for", "with", "block", "blocks", "widget", "widgets",
    "desktop", "screen", "here", "there", "just", "so", "that", "this", "one", "up", "corner", "side", "bit", "little", "lot", "much", "too", "also", "new", "from", "down", "bar's", "icon", "button", "all",
];
const ADD: &[&str] = &["add", "put", "show", "give", "place", "need", "bring"];
const REMOVE: &[&str] = &["remove", "hide", "delete", "take", "lose", "drop", "rid", "get", "away", "out", "off", "don't", "dont", "no", "without"];
const MOVE: &[&str] = &["move", "put", "place", "shift", "drag", "stick"];
const BIGGER: &[&str] = &["bigger", "larger", "wider", "taller", "big", "large", "huge", "grow", "enlarge"];
const SMALLER: &[&str] = &["smaller", "tiny", "small", "shrink", "narrower", "shorter"];

fn plain(t: &str) -> String {
    let t: String = t.to_lowercase().replace('’', "'").chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '-' || c == '%' { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The longest of these phrases said in `t`, as whole words (a plural or 's is the same word): its place and length.
fn said<'a>(t: &str, phrases: impl Iterator<Item = &'a str>) -> Option<(usize, usize)> {
    let hay = format!(" {t} ");
    let mut best: Option<(usize, usize)> = None;
    for p in phrases {
        let p = plain(p);
        if p.is_empty() {
            continue;
        }
        for form in [p.clone(), format!("{p}s"), format!("{p}'s"), p.trim_end_matches('s').to_string()] {
            if form.len() < 2 {
                continue;
            }
            if let Some(i) = hay.find(&format!(" {form} ")) {
                if best.map(|b| form.len() > b.1).unwrap_or(true) {
                    best = Some((i, form.len()));
                }
            }
        }
    }
    best
}
/// `t` without what was found in it.
fn without(t: &str, at: (usize, usize)) -> String {
    let e = (at.0 + at.1).min(t.len());
    plain(&format!("{} {}", &t[..at.0.min(t.len())], &t[e..]))
}
/// The parts of what was asked: "and", "then", a comma or a full stop between them.
fn parts(t: &str) -> Vec<String> {
    let t = t.replace(['\n', ';', '.', '!', '?'], ",").replace('&', " and ");
    let mut out = Vec::new();
    for p in t.split(',') {
        let p = plain(p);
        let mut cur: Vec<&str> = Vec::new();
        for w in p.split_whitespace() {
            if w == "and" || w == "then" {
                if !cur.is_empty() {
                    out.push(cur.join(" "));
                }
                cur.clear();
            } else {
                cur.push(w);
            }
        }
        if !cur.is_empty() {
            out.push(cur.join(" "));
        }
    }
    out
}

/// What was asked, understood here: the changes, only when every word of it was (else None: an AI is asked).
pub fn offline(text: &str, c: &Ctx) -> Option<Vec<Value>> {
    let mut out: Vec<Value> = Vec::new();
    let mut last = "";
    let mut kind_before = String::new();
    for p in parts(text) {
        let mut t = p;
        let mut done = false;
        // a choice of the surface: its value said, with the choice's own word or alone when only one has such a value
        for ch in &c.choices {
            let Some((v, vat)) = ch.values.iter().filter_map(|v| said(&t, v.words.iter().map(String::as_str)).map(|a| (v, a))).max_by_key(|x| x.1 .1) else { continue };
            let rest = without(&t, vat);
            let named = said(&rest, ch.words.iter().map(String::as_str).chain(std::iter::once(ch.name.as_str())));
            let rest = match named {
                Some(a) => without(&rest, a),
                None => continue,
            };
            if left(&rest, &[MOVE, ADD, &["make", "set", "have", "use", "turn"]]) {
                out.push(json!({"op": "set", "choice": ch.id, "value": v.id}));
                done = true;
                break;
            }
        }
        if done {
            continue;
        }
        let whole = t.clone();
        // the longest name first ("this pc" before "pc"), what's there before what could be
        let kind = c.kinds.iter().filter_map(|k| said(&t, k.words.iter().map(String::as_str).chain(std::iter::once(k.name.as_str()))).map(|a| (k, a))).max_by_key(|x| x.1 .1);
        let id = match kind {
            Some((k, a)) => {
                t = without(&t, a);
                k.id.clone()
            }
            // "… and make it bigger": the one just said
            None if !kind_before.is_empty() && whole.split(' ').any(|w| w == "it") => kind_before.clone(),
            None => return None,
        };
        let place = c.places.iter().filter_map(|w| said(&t, w.words.iter().map(String::as_str)).map(|a| (w, a))).max_by_key(|x| x.1 .1);
        if let Some((_, a)) = place {
            t = without(&t, a);
        }
        let has = |l: &[&str]| t.split(' ').any(|w| l.contains(&w));
        let there = c.blocks.iter().any(|b| b.kind == id) || out.iter().any(|o| o["op"] == "add" && o["block"] == json!(id));
        let (big, small) = (has(BIGGER), has(SMALLER));
        // (a verb that also means the other thing, "take", "get", "put", is read with what's there)
        let gone = t.split(' ').any(|w| ["remove", "hide", "delete", "lose", "rid", "away", "out", "off", "don't", "dont", "without", "no"].contains(&w)) || (t.is_empty() && last == "remove");
        let op = if gone && place.is_none() {
            "remove"
        } else if (big || small) && there {
            "size"
        } else if place.is_some() && there {
            "move"
        } else if has(ADD) || has(MOVE) || place.is_some() || ((left(&t, &[&["i'd", "want"]])) && (last == "add" || !there)) {
            "add"
        } else {
            return None;
        };
        if !left(&t, &[ADD, MOVE, REMOVE, BIGGER, SMALLER, &["make"]]) || (op == "remove" && !there) || (op == "size" && !c.sizes) {
            return None;
        }
        let mut o = json!({"op": op, "block": id});
        if let Some((w, _)) = place {
            o["where"] = json!(w.id);
        }
        if op == "size" {
            o["size"] = json!(if big { "bigger" } else { "smaller" });
        }
        kind_before = o["block"].as_str().unwrap_or("").to_string();
        last = match op { "remove" => "remove", "add" => "add", _ => "" };
        // made bigger or smaller where it also said where: both
        if op == "size" && place.is_some() {
            out.push(json!({"op": "move", "block": o["block"], "where": o["where"]}));
        }
        out.push(o);
    }
    (!out.is_empty()).then_some(out)
}
/// Is there nothing left in `t` but filler and these words?
fn left(t: &str, also: &[&[&str]]) -> bool {
    t.split_whitespace().all(|w| FILLER.contains(&w) || also.iter().any(|l| l.contains(&w)))
}

/// The words for a new block Hearth has the readings for, made here with no AI: free space, the processor, memory, how
/// hot, a countdown to a day.
pub fn own(text: &str) -> Option<made::Made> {
    let t = plain(text);
    let any = |l: &[&str]| l.iter().any(|w| format!(" {t} ").contains(&format!(" {w} ")));
    let mk = |id: &str, name: &str, title: &str, lines: &[&str], progress: &str, every: u32| {
        Some(made::Made {
            format: 1,
            id: id.into(),
            name: name.into(),
            asked: text.trim().chars().take(1000).collect(),
            by: "Hearth (no AI needed)".into(),
            reach: made::Reach { kind: "pc".into(), ..Default::default() },
            path: String::new(),
            shows: made::Shows { title: title.into(), lines: lines.iter().map(|x| x.to_string()).collect(), progress: progress.into(), ..Default::default() },
            every,
            on: true,
        })
    };
    if any(&["countdown", "days until", "days till", "days to", "how long until", "how long till"]) {
        let (day, name) = a_day(&t)?;
        return mk(&format!("countdown-{day}"), &format!("Countdown to {name}"), &format!("{{days:{day}}} days"), &[&format!("until {name}")], "", 1800);
    }
    // (only the plain asks: "my printer's temperature" is someone else's)
    if any(&["printer", "camera", "website", "stock", "price", "file", "news", "score"]) {
        return None;
    }
    if any(&["disk", "drive", "storage", "free space"]) && any(&["space", "full", "free", "left", "storage"]) {
        return mk("disk-space", "Free space", "{disk-free}", &["on this PC's drive"], "", 300);
    }
    if any(&["cpu temp", "cpu temperature", "processor temperature", "how hot"]) {
        return mk("cpu-heat", "Processor heat", "{cpu-temp}", &["the processor · {cpu} busy"], "cpu", 10);
    }
    if any(&["gpu temp", "gpu temperature", "graphics card temperature", "graphics temperature"]) {
        return mk("gpu-heat", "Graphics heat", "{gpu-temp}", &["the graphics card"], "", 10);
    }
    if any(&["memory", "ram"]) && !any(&["hearth memory"]) {
        return mk("memory-in-use", "Memory", "{memory}", &["memory in use"], "memory", 10);
    }
    if any(&["cpu", "processor"]) {
        return mk("cpu-busy", "Processor", "{cpu}", &["how busy the processor is", "{cpu-temp}"], "cpu", 10);
    }
    if any(&["updates"]) {
        return mk("updates-waiting", "Updates", "{updates}", &["updates waiting"], "", 1800);
    }
    None
}
/// A day said in words, as MM-DD, and what it's called.
fn a_day(t: &str) -> Option<(String, String)> {
    const DAYS: &[(&str, &str, &str)] = &[
        ("christmas eve", "12-24", "Christmas Eve"), ("christmas", "12-25", "Christmas"), ("xmas", "12-25", "Christmas"), ("new year's eve", "12-31", "New Year's Eve"),
        ("new year", "01-01", "New Year"), ("halloween", "10-31", "Halloween"), ("valentine", "02-14", "Valentine's Day"), ("independence day", "07-04", "the 4th of July"),
        ("4th of july", "07-04", "the 4th of July"), ("fourth of july", "07-04", "the 4th of July"), ("st patrick", "03-17", "St. Patrick's Day"), ("veterans day", "11-11", "Veterans Day"),
    ];
    if let Some(d) = DAYS.iter().find(|d| t.contains(d.0)) {
        return Some((d.1.into(), d.2.into()));
    }
    const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    const LONG: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let w: Vec<&str> = t.split(' ').collect();
    let num = |x: Option<&&str>| x.and_then(|x| x.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u32>().ok());
    for (i, x) in w.iter().enumerate() {
        let Some(m) = MONTHS.iter().position(|m| *m == *x || (x.len() == 3 && m.starts_with(x))) else { continue };
        let d = num(w.get(i + 1)).or_else(|| i.checked_sub(1).and_then(|j| num(w.get(j)))).or_else(|| (i >= 2 && w[i - 1] == "of").then(|| num(w.get(i - 2))).flatten())?;
        if d == 0 || d > LONG[m] {
            return None;
        }
        let name = MONTHS[m][..1].to_uppercase() + &MONTHS[m][1..];
        return Some((format!("{:02}-{d:02}", m + 1), format!("{name} {d}")));
    }
    None
}

/// Does it ask for a block to be made ("make a block that shows …", "a countdown to …")?
fn wants_new(t: &str) -> bool {
    let t = format!(" {} ", plain(t));
    [" countdown ", " block that ", " block which ", " block showing ", " block with ", " block for ", " widget that ", " widget for ", " make a block ", " make me a block ", " new block ", " days until ", " days till "].iter().any(|w| t.contains(w))
}

/// The shape the AI must answer in: this editor's own blocks, places, sizes and choices, nothing else.
pub fn schema(c: &Ctx) -> Value {
    let kinds: Vec<&str> = c.kinds.iter().map(|k| k.id.as_str()).collect();
    let places: Vec<&str> = std::iter::once("").chain(c.places.iter().map(|p| p.id.as_str())).collect();
    let mut any = Vec::new();
    if !kinds.is_empty() {
        let mut ops = vec!["add", "remove", "move"];
        let mut props = json!({"block": {"enum": kinds}, "where": {"enum": places}});
        let mut need = vec!["op", "block", "where"];
        if c.sizes {
            ops.push("size");
            props["size"] = json!({"enum": ["", "bigger", "smaller", "small", "medium", "wide", "large", "tall"]});
            need.push("size");
        }
        props["op"] = json!({"enum": ops});
        any.push(json!({"type": "object", "properties": props, "required": need, "additionalProperties": false}));
    }
    for ch in &c.choices {
        any.push(json!({"type": "object", "properties": {"op": {"enum": ["set"]}, "choice": {"enum": [ch.id]}, "value": {"enum": ch.values.iter().map(|v| v.id.as_str()).collect::<Vec<_>>()}}, "required": ["op", "choice", "value"], "additionalProperties": false}));
    }
    json!({"type": "object", "properties": {"do": {"type": "array", "maxItems": 12, "items": {"anyOf": any}}, "make": {"type": "string"}, "cant": {"type": "string"}}, "required": ["do", "make", "cant"], "additionalProperties": false})
}

fn rules(c: &Ctx) -> String {
    let kinds: Vec<String> = c.kinds.iter().map(|k| format!("{} ({})", k.id, k.name)).collect();
    let now: Vec<String> = c.blocks.iter().map(|b| if b.at.is_empty() { b.kind.clone() } else { format!("{} ({})", b.kind, b.at) }).collect();
    let places: Vec<&str> = c.places.iter().map(|p| p.id.as_str()).collect();
    let choices: Vec<String> = c.choices.iter().map(|ch| format!("{} ({}): {}", ch.id, ch.name, ch.values.iter().map(|v| v.id.as_str()).collect::<Vec<_>>().join(" | "))).collect();
    let mut s = format!(
        "You change {} for its owner. Answer with ONE JSON object and nothing else: {{\"do\": [changes], \"make\": \"\", \"cant\": \"\"}}.\n\
Only what they asked; everything you don't mention stays as it is.\n\
A change: {{\"op\": \"add\"|\"remove\"|\"move\"{}, \"block\": <one of the blocks>, \"where\": <a place or \"\">{}}}",
        if c.what.is_empty() { "the desktop" } else { &c.what },
        if c.sizes { "|\"size\"" } else { "" },
        if c.sizes { ", \"size\": \"\"|\"bigger\"|\"smaller\"|\"small\"|\"medium\"|\"wide\"|\"large\"|\"tall\"" } else { "" },
    );
    if !choices.is_empty() {
        s += &format!("\nor {{\"op\": \"set\", \"choice\", \"value\"}} with: {}", choices.join("; "));
    }
    s += &format!("\nblocks: {}\nplaces: {}\nthere now: {}", kinds.join(", "), places.join(", "), if now.is_empty() { "nothing".into() } else { now.join(", ") });
    s += if c.makes {
        "\nIf they want something none of these blocks shows, put what it should show, in their words, in \"make\" and leave \"do\" for the rest."
    } else {
        ""
    };
    s + "\nIf part of it can't be done with these, say what in \"cant\", in a few plain words (else \"\")."
}

/// The AI's changes, checked against this editor: only its own blocks, places, sizes and choices; anything else is left
/// out and said.
pub fn check(v: &Value, c: &Ctx) -> (Vec<Value>, Vec<String>) {
    let (mut ok, mut no) = (Vec::new(), Vec::new());
    let list = v.get("do").and_then(Value::as_array).cloned().unwrap_or_default();
    for o in list.into_iter().take(12) {
        let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        match s("op").as_str() {
            "set" => match c.choices.iter().find(|x| x.id == s("choice")).filter(|x| x.values.iter().any(|v| v.id == s("value"))) {
                Some(_) => ok.push(json!({"op": "set", "choice": s("choice"), "value": s("value")})),
                None => no.push(format!("{} can't be {}", s("choice"), s("value"))),
            },
            op @ ("add" | "remove" | "move" | "size") => {
                // its id, or its name (a small AI's)
                let b = s("block");
                let Some(k) = c.kinds.iter().find(|k| k.id == b).or_else(|| c.kinds.iter().find(|k| k.name.eq_ignore_ascii_case(&b))) else {
                    no.push(format!("there's no block called {b}"));
                    continue;
                };
                let there = c.blocks.iter().any(|x| x.kind == k.id) || ok.iter().any(|x: &Value| x["op"] == "add" && x["block"] == json!(k.id));
                if op != "add" && !there {
                    if op == "remove" {
                        no.push(format!("{} isn't there", k.name));
                        continue;
                    }
                }
                let mut r = json!({"op": if op != "add" && !there { "add" } else { op }, "block": k.id});
                if let Some(p) = c.places.iter().find(|p| p.id == s("where")) {
                    r["where"] = json!(p.id);
                } else if op == "move" && there {
                    continue;
                }
                let size = s("size");
                if c.sizes && ["bigger", "smaller", "small", "medium", "wide", "large", "tall"].contains(&size.as_str()) {
                    r["size"] = json!(size);
                }
                ok.push(r);
            }
            x => no.push(format!("\"{x}\" isn't something it can do")),
        }
    }
    (ok, no)
}

fn made_answer(m: made::Made, does: Vec<Value>, engine: &str, cant: &str) -> Value {
    json!({"ok": true, "kind": "made", "block": m, "asks": made::asks(&m), "do": does, "cant": cant, "engine": engine})
}

/// Describe it in the Blocks editor: {ok, kind: "do", do: [changes], cant} · {ok, kind: "made", block, asks, do} ·
/// {ok: false, error}.
pub fn say(text: &str, c: &Ctx) -> Value {
    const HERE: &str = "Hearth (no AI needed)";
    let text: String = text.trim().chars().take(1000).collect();
    if text.is_empty() {
        return json!({"ok": false, "error": "Say what you'd like changed."});
    }
    let ask_ai = std::env::var_os("HEARTH_DESCRIBE_ASK_AI").is_some();
    if !ask_ai {
        if c.makes && wants_new(&text) {
            if let Some(m) = own(&text) {
                return made_answer(m, Vec::new(), HERE, "");
            }
        }
        if let Some(d) = offline(&text, c) {
            return json!({"ok": true, "kind": "do", "do": d, "cant": "", "engine": HERE});
        }
        if c.makes {
            if let Some(m) = own(&text) {
                return made_answer(m, Vec::new(), HERE, "");
            }
        }
    }
    // a whole new block, said so: straight to making it
    if c.makes && wants_new(&text) {
        return made::make(&text);
    }
    let Some(e) = crate::describe::engine() else {
        return json!({"ok": false, "error": format!("{} Without one, Hearth understands plain asks like \"add the weather top right\" or \"make the clock bigger\".", crate::describe::NO_AI)});
    };
    let (system, sch) = (rules(c), schema(c));
    let mut user = text.clone();
    for attempt in 0..2 {
        let reply = match crate::describe::chat_as(&e, &system, &user, None, Some(&sch)) {
            Ok(r) => r,
            Err(m) => return json!({"ok": false, "error": m, "engine": e.label}),
        };
        let Some(v) = crate::describe::first_object(&reply) else {
            user = format!("{text}\n(Answer with only the JSON object.)");
            continue;
        };
        let (d, mut no) = check(&v, c);
        let word = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().chars().take(300).collect::<String>();
        let (make, cant) = (word("make"), word("cant"));
        if !cant.is_empty() {
            no.insert(0, cant);
        }
        if c.makes && !make.is_empty() {
            let r = own(&make).map(|m| made_answer(m, Vec::new(), &e.label, "")).unwrap_or_else(|| made::make(&make));
            if r["ok"] == true {
                let mut r = r;
                r["kind"] = json!("made");
                r["do"] = json!(d);
                r["cant"] = json!(no.join("; "));
                return r;
            }
            no.push(r["error"].as_str().unwrap_or("that block couldn't be made").to_string());
        }
        if !d.is_empty() {
            return json!({"ok": true, "kind": "do", "do": d, "cant": no.join("; "), "engine": e.label});
        }
        if attempt == 1 || !no.is_empty() {
            return json!({"ok": false, "error": if no.is_empty() { "Your AI didn't find anything to change. Say it another way.".to_string() } else { format!("Nothing was changed: {}.", no.join("; ").trim_end_matches('.')) }, "engine": e.label});
        }
        user = format!("{text}\n(Your last answer changed nothing. Answer with the changes that do what was asked.)");
    }
    json!({"ok": false, "error": "Your AI didn't give an answer Hearth can use. Say it another way.", "engine": e.label})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk() -> Ctx {
        let k = |id: &str, name: &str, words: &[&str]| Kind { id: id.into(), name: name.into(), words: words.iter().map(|w| w.to_string()).collect() };
        let p = |id: &str, words: &[&str]| Word { id: id.into(), words: words.iter().map(|w| w.to_string()).collect() };
        Ctx {
            what: "your desktop".into(),
            kinds: vec![k("clock", "Clock and weather", &["clock", "time"]), k("weather", "Weather", &["forecast"]), k("calendar", "Calendar", &["events"]), k("battery", "Battery", &[]), k("media", "Now playing", &["music"]), k("pcs", "Your PCs", &["pcs", "my pcs"]), k("thispc", "This PC", &["cpu"]), k("photos", "Photo frame", &["photos", "pictures"])],
            blocks: vec![Now { id: "a".into(), kind: "clock".into(), name: "Clock".into(), at: "top left".into() }, Now { id: "b".into(), kind: "battery".into(), ..Default::default() }],
            places: vec![p("top left", &["top left", "upper left"]), p("top right", &["top right", "upper right"]), p("bottom right", &["bottom right"]), p("top", &["top"]), p("middle", &["middle", "center", "centre"])],
            choices: Vec::new(),
            sizes: true,
            makes: true,
        }
    }
    fn bar() -> Ctx {
        let k = |id: &str, name: &str, words: &[&str]| Kind { id: id.into(), name: name.into(), words: words.iter().map(|w| w.to_string()).collect() };
        let p = |id: &str, words: &[&str]| Word { id: id.into(), words: words.iter().map(|w| w.to_string()).collect() };
        Ctx {
            what: "the bar and dock".into(),
            kinds: vec![k("weather", "Weather", &[]), k("search", "Search", &["search box"]), k("cpugpu", "CPU, GPU", &["cpu", "gpu"])],
            blocks: vec![Now { id: "search".into(), kind: "search".into(), ..Default::default() }],
            places: vec![p("start", &["start", "left"]), p("middle", &["middle"]), p("end", &["end", "right"])],
            choices: vec![
                Choice { id: "edge".into(), name: "bar".into(), words: vec!["bar".into(), "taskbar".into()], values: vec![p("top", &["top"]), p("bottom", &["bottom"]), p("left", &["left"])] },
                Choice { id: "size".into(), name: "bar".into(), words: vec!["bar".into()], values: vec![p("large", &["bigger", "taller", "large"]), p("small", &["smaller", "thinner"])] },
                Choice { id: "dock".into(), name: "dock".into(), words: vec!["dock".into()], values: vec![p("hide", &["hide", "hidden"]), p("float", &["floating", "float"])] },
            ],
            sizes: false,
            makes: false,
        }
    }

    #[test]
    fn plain_asks_need_no_ai() {
        let d = |t: &str| offline(t, &desk());
        assert_eq!(d("add the weather top right"), Some(vec![json!({"op": "add", "block": "weather", "where": "top right"})]));
        assert_eq!(d("make the clock bigger"), Some(vec![json!({"op": "size", "block": "clock", "size": "bigger"})]));
        assert_eq!(d("Make the clock bigger and take away the battery."), Some(vec![json!({"op": "size", "block": "clock", "size": "bigger"}), json!({"op": "remove", "block": "battery"})]));
        assert_eq!(d("add my calendar and my photos"), Some(vec![json!({"op": "add", "block": "calendar"}), json!({"op": "add", "block": "photos"})]));
        assert_eq!(d("move the clock to the bottom right corner"), Some(vec![json!({"op": "move", "block": "clock", "where": "bottom right"})]));
        assert_eq!(d("put the clock in the middle"), Some(vec![json!({"op": "move", "block": "clock", "where": "middle"})]));
        assert_eq!(d("remove the clock and battery"), Some(vec![json!({"op": "remove", "block": "clock"}), json!({"op": "remove", "block": "battery"})]));
    }

    #[test]
    fn what_isnt_understood_goes_to_the_ai_whole() {
        // nothing asked is quietly left out
        for t in ["add the weather and my printer's camera", "make it look like a spaceship", "remove the calendar", "something nice", "add the weather for tokyo"] {
            assert_eq!(offline(t, &desk()), None, "{t}");
        }
    }

    // The owner's laptop, Dec 22: these failed or came out wrong when the AI had to write a whole layout.
    #[test]
    fn the_bar_is_changed_not_replaced() {
        let d = |t: &str| offline(t, &bar());
        assert_eq!(d("move the bar to the top"), Some(vec![json!({"op": "set", "choice": "edge", "value": "top"})]));
        assert_eq!(d("make the bar taller"), Some(vec![json!({"op": "set", "choice": "size", "value": "large"})]));
        assert_eq!(d("hide the dock"), Some(vec![json!({"op": "set", "choice": "dock", "value": "hide"})]));
        assert_eq!(d("put the weather in the middle and make the bar bigger"), Some(vec![json!({"op": "add", "block": "weather", "where": "middle"}), json!({"op": "set", "choice": "size", "value": "large"})]));
        assert_eq!(d("move search to the right"), Some(vec![json!({"op": "move", "block": "search", "where": "end"})]));
    }

    #[test]
    fn blocks_hearth_can_make_itself() {
        let m = own("a block that shows how much disk space is left").unwrap();
        assert!(made::check(&m).is_empty(), "{:?}", made::check(&m));
        assert_eq!((m.id.as_str(), m.shows.title.as_str()), ("disk-space", "{disk-free}"));
        assert!(made::asks(&m).is_null(), "Hearth's own readings: nothing to ask");
        assert_eq!(own("a countdown to Christmas").unwrap().shows.title, "{days:12-25} days");
        assert_eq!(own("a countdown to July 19").unwrap().name, "Countdown to July 19");
        assert_eq!(own("countdown to the 3rd of March").unwrap().id, "countdown-03-03");
        assert!(own("my printer's camera and memory card").is_none());
        for t in ["a block that shows memory use", "how hot is it: cpu temperature", "a countdown to new year's eve"] {
            assert!(made::check(&own(t).unwrap()).is_empty(), "{t}");
        }
    }

    #[test]
    fn an_answer_only_does_what_the_editor_has() {
        let v = json!({"do": [{"op": "add", "block": "weather", "where": "top right", "size": "tall"}, {"op": "add", "block": "toaster"}, {"op": "move", "block": "calendar", "where": "top"}, {"op": "remove", "block": "media"}, {"op": "format", "block": "clock"}, {"op": "move", "block": "clock", "where": "the moon"}]});
        let (d, no) = check(&v, &desk());
        assert_eq!(d, vec![json!({"op": "add", "block": "weather", "where": "top right", "size": "tall"}), json!({"op": "add", "block": "calendar", "where": "top"})]);
        assert_eq!(no.len(), 3, "{no:?}");
        let s = schema(&bar()).to_string();
        assert!(s.contains("\"cpugpu\"") && s.contains("\"edge\"") && !s.contains("bigger\",\"smaller"), "{s}");
    }
}
