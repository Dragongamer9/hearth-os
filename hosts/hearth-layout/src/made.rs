//! Blocks your AI makes (build-anything board 5): when Hearth hasn't got a block for what you asked ("my 3D printer's
//! camera and how far the print is, in the corner"), your AI writes a new one on the spot. It isn't code: it's a recipe
//! of what to read (one address on your home network, one web address, or one file of yours) and how to show it (a
//! title, lines with values from what was read, a progress bar, a picture), checked here before anything runs.
//!
//! It runs on its own, so nothing else can break: `hearth-layout run-block ID` is its own small program, started by the
//! Mantel that shows it, stopped by itself after 2 s of processor time or 256 MB of memory (setrlimit) and after 10 s
//! whatever it's doing. It can't touch starting up, Hearth's system or your settings (it only reads, and only what it
//! was allowed). It asks before it reaches anything: Allow (remembered), Just this once, or No. Turn any of them off in
//! Settings › Your desktop › Your blocks.
//!
//! ~/.config/nimbus/blocks/<id>.json is the block (written with settings_file: atomic, a .bak), allowed.json what you
//! said to each one's ask.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Reach {
    /// "address" (one address on your home network), "internet" (one https address), "file" (one file of yours),
    /// "printer" (one of your 3D printers, by its id in Settings › Hearth › 3D printers: read by Hearth's printer helper,
    /// its check code never in the block), "" none
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub value: String,
    /// what it's for, in a few words ("your printer")
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Shows {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// lines with {a.b.c} for a value from what was read (JSON), {text} for all of it (plain text), {time}
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// a value 0-100 (or 0-1) from what was read: a progress bar
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub progress: String,
    /// a picture from the same address (a camera's snapshot): its path on it ("/webcam/?action=snapshot"); for a
    /// printer, "camera" (one picture from its own camera)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// "Live · Anycubic Chiron": the small chip on top
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Made {
    pub format: u32,
    pub id: String,
    pub name: String,
    /// what you asked, kept with it
    #[serde(default)]
    pub asked: String,
    /// who made it ("Claude (your AI team)")
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default)]
    pub reach: Reach,
    /// the path read at that address ("/api/job"); for a file or an internet address, empty
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    #[serde(default)]
    pub shows: Shows,
    /// seconds between looks (5-3600)
    #[serde(default = "every")]
    pub every: u32,
    /// off in Settings › Your desktop › Your blocks
    #[serde(default = "yes")]
    pub on: bool,
}
fn every() -> u32 {
    30
}
fn yes() -> bool {
    true
}

pub fn dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".config")).join("nimbus/blocks")
}
fn file(id: &str) -> PathBuf {
    dir().join(format!("{id}.json"))
}
fn allowed_file() -> PathBuf {
    dir().join("allowed.json")
}

/// An address on your home network: 192.168.x.x, 10.x.x.x, 172.16-31.x.x, or a name ending .local / .lan; a port is fine.
pub fn home_address(a: &str) -> bool {
    let host = a.split(':').next().unwrap_or("");
    if host.ends_with(".local") || host.ends_with(".lan") {
        return host.len() < 80 && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    }
    let p: Vec<u8> = host.split('.').filter_map(|x| x.parse::<u8>().ok()).collect();
    let port_ok = a.split(':').nth(1).map(|p| p.parse::<u16>().is_ok()).unwrap_or(true);
    p.len() == 4 && host.split('.').count() == 4 && port_ok && (p[0] == 192 && p[1] == 168 || p[0] == 10 || p[0] == 172 && (16..=31).contains(&p[1]))
}

/// Everything wrong with a block, in plain words (empty: it can run).
pub fn check(m: &Made) -> Vec<String> {
    let mut e = Vec::new();
    if m.format != 1 {
        e.push("A made block is format 1.".into());
    }
    if !crate::is_slug(&m.id) {
        e.push("A block's id is short, lowercase letters, digits and dashes.".into());
    }
    if m.name.trim().is_empty() || m.name.chars().count() > 60 {
        e.push("A block has a short name.".into());
    }
    if !(5..=3600).contains(&m.every) {
        e.push("It looks again every 5 seconds to an hour.".into());
    }
    match m.reach.kind.as_str() {
        "" => {
            if !m.reach.value.is_empty() {
                e.push("Nothing to reach, so no address.".into());
            }
        }
        "address" => {
            if !home_address(&m.reach.value) {
                e.push("A home network address is like 192.168.1.40 (or printer.local), nothing on the internet.".into());
            }
        }
        "internet" => {
            let v = &m.reach.value;
            if !v.starts_with("https://") || v.len() > 300 || v.contains(char::is_whitespace) || v.contains('@') {
                e.push("An internet address is one https address.".into());
            }
        }
        "file" => {
            let v = &m.reach.value;
            if !v.starts_with("~/") || v.contains("..") || v.len() > 300 || v.contains("/.ssh") || v.contains("/.config/nimbus") || v.contains("/.gnupg") {
                e.push("A file is one of yours in your home folder (not a hidden settings or key folder).".into());
            }
        }
        "pc" => {
            if !m.reach.value.is_empty() || !m.path.is_empty() {
                e.push("This PC's own readings need no address.".into());
            }
            for k in keys(m) {
                if !k.starts_with("days:") && k != "time" && !crate::feature::SOURCES.iter().any(|(id, _)| *id == k) {
                    e.push(format!("\"{k}\" isn't one of this PC's readings."));
                } else if k.strip_prefix("days:").map(|d| days_to(d, chrono::Local::now().date_naive()).is_none()).unwrap_or(false) {
                    e.push(format!("\"{k}\" isn't a day (days:12-25)."));
                }
            }
        }
        "printer" => {
            if !crate::is_slug(&m.reach.value) {
                e.push("A printer is one of yours, by its id in Settings › Hearth › 3D printers.".into());
            }
            if !m.path.is_empty() {
                e.push("A printer block reads the printer itself, with no path.".into());
            }
        }
        k => e.push(format!("\"{k}\" isn't something a block can reach (this PC's readings, an address at home, the internet, a file, or one of your 3D printers).")),
    }
    if !m.path.is_empty() && (!m.path.starts_with('/') || m.path.len() > 200 || m.path.contains(char::is_whitespace) || m.path.contains("..")) {
        e.push("The path at the address starts with / and has no spaces.".into());
    }
    if m.reach.kind == "printer" {
        if !m.shows.picture.is_empty() && m.shows.picture != "camera" {
            e.push("A printer block's picture is its camera (\"camera\").".into());
        }
    } else if !m.shows.picture.is_empty() && (m.reach.kind != "address" || !m.shows.picture.starts_with('/') || m.shows.picture.contains(char::is_whitespace)) {
        e.push("A picture comes from the same home address, by its path.".into());
    }
    if m.shows.lines.len() > 8 || m.shows.lines.iter().any(|l| l.chars().count() > 160) || m.shows.title.chars().count() > 80 {
        e.push("Up to 8 short lines.".into());
    }
    e
}

/// Every {value} a block uses, and its progress.
fn keys(m: &Made) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in std::iter::once(&m.shows.title).chain(m.shows.lines.iter()) {
        let mut rest = t.as_str();
        while let Some(i) = rest.find('{') {
            let Some(j) = rest[i..].find('}') else { break };
            out.push(rest[i + 1..i + j].to_string());
            rest = &rest[i + j + 1..];
        }
    }
    if !m.shows.progress.is_empty() {
        out.push(m.shows.progress.clone());
    }
    out.sort();
    out.dedup();
    out
}

/// How many days to the next "MM-DD" (0: it's today).
pub fn days_to(day: &str, today: chrono::NaiveDate) -> Option<i64> {
    use chrono::Datelike;
    let (m, d) = day.split_once('-')?;
    let (m, d): (u32, u32) = (m.parse().ok()?, d.parse().ok()?);
    // (up to eight years on: a February 29 that isn't in the next one)
    (0..9).filter_map(|y| chrono::NaiveDate::from_ymd_opt(today.year() + y, m, d)).find(|x| *x >= today).map(|x| (x - today).num_days())
}

/// An AI's answer in a slightly different shape: a picture where there's nothing to picture is left out, a progress with
/// its braces on loses them, and words that came as something else are read as words.
fn tidy(v: &Value) -> Value {
    let mut v = v.clone();
    let kind = v.pointer("/reach/kind").and_then(Value::as_str).unwrap_or("").to_string();
    if let Some(s) = v.get_mut("shows").and_then(Value::as_object_mut) {
        for k in ["title", "progress", "picture", "chip"] {
            match s.get(k) {
                Some(Value::String(t)) if k == "progress" => {
                    let t = t.trim().trim_matches(|c| c == '{' || c == '}').to_string();
                    s.insert(k.into(), json!(t));
                }
                Some(Value::String(_)) | None => {}
                Some(Value::Number(n)) => {
                    let n = n.to_string();
                    s.insert(k.into(), json!(n));
                }
                Some(_) => {
                    s.remove(k);
                }
            }
        }
        if kind != "address" && kind != "printer" {
            s.remove("picture");
        }
        if let Some(Value::String(l)) = s.get("lines").cloned() {
            s.insert("lines".into(), json!([l]));
        }
    }
    v
}

/// What the AI is told about made blocks (Describe it's rules for a block that isn't here).
pub fn rules() -> String {
    "A new block (when Hearth hasn't got one): {\"kind\": \"block\", \"block\": {\"format\": 1, \"id\": \"<lowercase-dashes>\", \"name\": \"...\", \"asked\": \"<their words>\", \
\"reach\": {\"kind\": \"address\"|\"internet\"|\"file\"|\"\", \"value\": \"192.168.1.40\" | \"https://...\" | \"~/file\", \"what\": \"your printer\"}, \"path\": \"/api/...\", \
\"shows\": {\"title\": \"{job.file} · {progress.completion}%\", \"lines\": [\"{progress.printTimeLeft} s left\"], \"progress\": \"progress.completion\", \"picture\": \"/webcam/?action=snapshot\", \"chip\": \"Live · ...\"}, \
\"every\": 5-3600}, \"changes\": [...]}. It only reads; values from what it read go in {dotted.path}. Never code, commands or passwords. \
For something about this PC itself: \"reach\": {\"kind\": \"pc\"}, no path, no picture, with only these values: {cpu} {memory} {cpu-temp} {gpu-temp} {disk-free} {battery} {network} {volume} {weather} {now-playing} {game-running} {updates} {downloads} {date} {time}, and {days:MM-DD} for the days left until a day (a countdown). \
Only \"address\" and a printer have a \"picture\". \
For one of the owner's 3D printers: \"reach\": {\"kind\": \"printer\", \"value\": \"<its id>\", \"what\": \"your 3D printer\"}, no path, \"picture\": \"camera\", \
and the values {stateText} {progress} {layer} {layers} {leftText} {file} {nozzleText} {bedText}."
        .into()
}

pub fn parse(v: &Value) -> Result<Made, Vec<String>> {
    let m: Made = serde_json::from_value(tidy(v)).map_err(|e| vec![format!("The block couldn't be read ({e}).")])?;
    let e = check(&m);
    if e.is_empty() { Ok(m) } else { Err(e) }
}

/// Your AI makes a block for what you asked (Describe it in the block editor: "Describe a block that isn't here").
pub fn make(asked: &str) -> Value {
    let asked: String = asked.trim().chars().take(1000).collect();
    if asked.is_empty() {
        return json!({ "ok": false, "error": "Say what the block should show." });
    }
    let Some(e) = crate::describe::engine() else {
        return json!({ "ok": false, "error": crate::describe::NO_AI });
    };
    let system = format!("You make one new block for Hearth OS's desktop. Answer with ONE JSON object and nothing else.\n{}", rules());
    let mut user = format!("The owner asks: {asked}");
    for attempt in 0..2 {
        let reply = match crate::describe::chat(&e, &system, &user, None) {
            Ok(r) => r,
            Err(m) => return json!({ "ok": false, "error": m }),
        };
        let Some(v) = crate::describe::first_object(&reply) else {
            user = format!("{user}\nAnswer with only the JSON object.");
            continue;
        };
        let b = v.get("block").cloned().unwrap_or(v.clone());
        match parse(&b) {
            Ok(mut m) => {
                m.asked = asked.clone();
                if m.by.is_empty() {
                    m.by = e.label.clone();
                }
                return json!({ "ok": true, "kind": "block", "block": m, "asks": asks(&m), "engine": e.label });
            }
            Err(why) if attempt == 0 => user = format!("{user}\nYour last answer can't be used: {}. Answer again, fixed.", why.join(" ")),
            Err(why) => return json!({ "ok": false, "error": format!("Your AI's block couldn't be used: {}", why.join(" ")) }),
        }
    }
    json!({ "ok": false, "error": "Your AI didn't make a block Hearth can use. Try again, or say it another way." })
}

/// What it asks to reach, as the board says it: "It asks to reach your printer at 192.168.1.40".
pub fn asks(m: &Made) -> Value {
    match m.reach.kind.as_str() {
        // (Hearth's own readings of this PC: what the bar already shows, nothing to ask)
        "" | "pc" => Value::Null,
        k => {
            let what = if m.reach.what.is_empty() { "something".to_string() } else { m.reach.what.clone() };
            let (title, sub) = match k {
                "address" => (format!("It asks to reach {what} at {}", m.reach.value), "Only that address on your home network: nothing on the internet, none of your files.".to_string()),
                "printer" => (format!("It asks to see {what} ({})", m.reach.value), "Only that printer's state and camera, through Hearth's printer helper: nothing else, and its check code never leaves the password store.".to_string()),
                "internet" => (format!("It asks to reach {}", m.reach.value), "Only that address on the internet: nothing at home, none of your files.".to_string()),
                _ => (format!("It asks to read {}", m.reach.value), "Only that file, to read: nothing else of yours, nothing on the network.".to_string()),
            };
            json!({ "kind": k, "value": m.reach.value, "title": title, "sub": sub })
        }
    }
}

/// Keep a block (Keep this): written as yours, on.
pub fn keep(m: &Made) -> Result<(), String> {
    let e = check(m);
    if !e.is_empty() {
        return Err(e.join(" "));
    }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    crate::settings_file::write_json(&file(&m.id), &serde_json::to_value(m).unwrap_or(Value::Null)).map(|_| ()).map_err(|e| e.to_string())
}

pub fn get(id: &str) -> Option<Made> {
    if !crate::is_slug(id) {
        return None;
    }
    serde_json::from_value(crate::settings_file::read_json(&file(id))).ok().filter(|m: &Made| check(m).is_empty())
}

/// Every block you kept, with what you said to its ask.
pub fn mine() -> Value {
    let allowed = crate::settings_file::read_json(&allowed_file());
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir()) {
        let mut names: Vec<String> = rd.flatten().filter_map(|x| x.file_name().to_str().map(str::to_string)).filter(|n| n.ends_with(".json") && n != "allowed.json").collect();
        names.sort();
        for n in names {
            if let Some(m) = get(n.trim_end_matches(".json")) {
                out.push(json!({ "id": m.id, "name": m.name, "asked": m.asked, "by": m.by, "on": m.on, "reach": m.reach, "allowed": allowed.get(&m.id).and_then(Value::as_str).unwrap_or("") }));
            }
        }
    }
    json!(out)
}

/// A block on or off (Settings › Your desktop › Your blocks).
pub fn set_on(id: &str, on: bool) -> Result<(), String> {
    let mut m = get(id).ok_or("That block isn't one of yours.")?;
    m.on = on;
    keep(&m)
}

/// What you said to a block's ask: "always" (Allow), "no", or "" (ask again). Just this once isn't written.
pub fn allow(id: &str, answer: &str) -> Result<(), String> {
    if !crate::is_slug(id) || !["always", "no", ""].contains(&answer) {
        return Err("Allow, No, or ask again.".into());
    }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    crate::settings_file::update_json(&allowed_file(), |m: &mut Map<String, Value>| {
        if answer.is_empty() {
            m.remove(id);
        } else {
            m.insert(id.to_string(), json!(answer));
        }
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// A value from what was read, by a dotted path ("progress.completion", "temps.0.nozzle").
fn pick<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = v;
    for k in path.split('.').filter(|k| !k.is_empty()) {
        cur = match cur {
            Value::Object(m) => m.get(k)?,
            Value::Array(a) => a.get(k.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}
fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.chars().take(200).collect(),
        Value::Number(n) => n.as_f64().map(|f| if f.fract() == 0.0 { format!("{}", f as i64) } else { format!("{f:.1}") }).unwrap_or_default(),
        Value::Bool(b) => if *b { "yes".into() } else { "no".into() },
        Value::Null => "—".into(),
        _ => "…".into(),
    }
}
/// "{job.file} · {progress.completion}%" with the values put in.
pub fn fill(t: &str, data: &Value, text: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let key = &rest[i + 1..i + j];
        out.push_str(&match key {
            "text" => text.chars().take(300).collect(),
            "time" => chrono::Local::now().format("%H:%M").to_string(),
            k => pick(data, k).map(show).unwrap_or_else(|| "—".into()),
        });
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

/// The limits it runs under: 2 s of processor, 256 MB of memory (it stops itself past them).
fn box_in() {
    unsafe {
        let cpu = libc::rlimit { rlim_cur: 2, rlim_max: 3 };
        libc::setrlimit(libc::RLIMIT_CPU, &cpu);
        let mem = libc::rlimit { rlim_cur: 256 << 20, rlim_max: 256 << 20 };
        libc::setrlimit(libc::RLIMIT_AS, &mem);
    }
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    // CI's pictures: what the address would answer, from a folder of files (HEARTH_BLOCK_FAKE: "<dir>", the URL's path)
    if let Ok(d) = std::env::var("HEARTH_BLOCK_FAKE") {
        let name = url.split("://").nth(1).and_then(|r| r.split_once('/')).map(|(_, p)| p.replace(['/', '?', '&', '='], "_")).unwrap_or_default();
        return std::fs::read(std::path::Path::new(&d).join(name)).map_err(|e| e.to_string());
    }
    let out = Command::new("curl")
        .args(["-sS", "--max-time", "6", "--max-filesize", "2000000", "--proto", "=http,https", "--max-redirs", "0", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("couldn't reach it ({})", String::from_utf8_lossy(&out.stderr).trim().chars().take(120).collect::<String>()));
    }
    Ok(out.stdout)
}

/// One look (`hearth-layout run-block ID`, boxed in): {ok, title, lines, progress, picture, chip} or {asks} or {error}.
/// `once`: you said Just this once (for this look only).
pub fn run(id: &str, once: bool) -> Value {
    box_in();
    look(id, once)
}
/// The look itself. The tests call this one: the limits are for the whole program and can't be taken off again, so boxed in
/// by one test, every test after it had 256 MB and 2 s of processor to share.
fn look(id: &str, once: bool) -> Value {
    let Some(m) = get(id) else { return json!({ "ok": false, "error": "That block isn't here any more." }) };
    if !m.on {
        return json!({ "ok": false, "off": true, "error": "Off in Settings › Your desktop › Your blocks." });
    }
    let said = crate::settings_file::read_json(&allowed_file()).get(id).and_then(Value::as_str).unwrap_or("").to_string();
    if m.reach.kind == "pc" {
        return pc_look(&m);
    }
    if !m.reach.kind.is_empty() && said != "always" && !once {
        return json!({ "ok": false, "no": said == "no", "asks": asks(&m) });
    }
    if m.reach.kind == "printer" {
        return printer_look(&m);
    }
    let (mut data, mut text) = (Value::Null, String::new());
    let base = match m.reach.kind.as_str() {
        "address" => format!("http://{}", m.reach.value),
        _ => String::new(),
    };
    let got: Result<Vec<u8>, String> = match m.reach.kind.as_str() {
        "address" => fetch(&format!("{base}{}", m.path)),
        "internet" => fetch(&m.reach.value),
        "file" => {
            let p = crate::paths::home().join(m.reach.value.trim_start_matches("~/"));
            match std::fs::metadata(&p) {
                Ok(md) if md.len() <= 1_000_000 => std::fs::read(&p).map_err(|e| e.to_string()),
                Ok(_) => Err("the file is over 1 MB".into()),
                Err(e) => Err(e.to_string()),
            }
        }
        _ => Ok(Vec::new()),
    };
    match got {
        Ok(b) => {
            text = String::from_utf8_lossy(&b).chars().take(4000).collect();
            data = serde_json::from_slice(&b).unwrap_or(Value::Null);
        }
        Err(e) => return json!({ "ok": false, "error": format!("{}: {e}", m.name) }),
    }
    let progress = if m.shows.progress.is_empty() { Value::Null } else {
        pick(&data, &m.shows.progress).and_then(Value::as_f64).map(|f| json!(if f <= 1.0 { f * 100.0 } else { f.min(100.0) })).unwrap_or(Value::Null)
    };
    json!({
        "ok": true, "name": m.name,
        "title": fill(&m.shows.title, &data, &text),
        "lines": m.shows.lines.iter().map(|l| fill(l, &data, &text)).collect::<Vec<_>>(),
        "progress": progress,
        "picture": if m.shows.picture.is_empty() || base.is_empty() { Value::Null } else { json!(format!("{base}{}", m.shows.picture)) },
        "chip": m.shows.chip, "every": m.every,
    })
}

// ------------------------------------------------------------------ a block of this PC's own readings

/// The reader Mantel's own features use (hearth-feature-data): beside this Mantel, else Hearth OS's.
fn reader() -> PathBuf {
    let own = std::env::current_exe().ok().and_then(|p| p.parent().and_then(|b| b.parent()).map(|b| b.join("shell/hearth-feature-data"))).filter(|p| p.exists());
    own.unwrap_or_else(|| std::env::var_os("NIMBUS_SHARE").map(PathBuf::from).unwrap_or_else(|| "/usr/share/nimbus".into()).join("desktop/shell/hearth-feature-data"))
}

/// What it shows, from this PC's readings ({cpu}: "12%") and the days left ({days:12-25}).
pub fn pc_shown(m: &Made, read: &Value, today: chrono::NaiveDate) -> Value {
    let mut data = Map::new();
    for k in keys(m) {
        let v = match k.strip_prefix("days:") {
            Some(d) => days_to(d, today).map(|n| json!(n)).unwrap_or(Value::Null),
            None => read.get(&k).filter(|v| v.as_str() != Some("")).cloned().unwrap_or(Value::Null),
        };
        data.insert(k, v);
    }
    // (their names have no dots in them, so each is one step)
    let data = Value::Object(data);
    let one = |t: &str| match fill(t, &data, "") {
        // "1 days" and "0 days" as people say them
        s if s == "1 days" => "1 day".to_string(),
        s if s == "0 days" => "Today!".to_string(),
        s => s,
    };
    let progress = data.get(&m.shows.progress).and_then(Value::as_str).and_then(|s| s.split(|c: char| !(c.is_ascii_digit() || c == '.')).find(|x| !x.is_empty())).and_then(|x| x.parse::<f64>().ok()).map(|f| json!(f.min(100.0))).unwrap_or(Value::Null);
    json!({
        "ok": true, "name": m.name, "title": one(&m.shows.title),
        "lines": m.shows.lines.iter().map(|l| one(l)).collect::<Vec<_>>(),
        "progress": progress, "picture": Value::Null, "chip": m.shows.chip, "every": m.every,
    })
}

fn pc_look(m: &Made) -> Value {
    let want: Vec<String> = keys(m).into_iter().filter(|k| !k.starts_with("days:") && k != "time").collect();
    let read = if want.is_empty() {
        Value::Null
    } else {
        match Command::new("python3").arg(reader()).args(&want).output() {
            Ok(o) => serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
            Err(e) => return json!({ "ok": false, "error": format!("{}: this PC couldn't be read ({e}).", m.name) }),
        }
    };
    pc_shown(m, &read, chrono::Local::now().date_naive())
}

// ------------------------------------------------------------------ a printer block (docs/PRINTERS.md)

const PRINTERS_HELPER: &str = include_str!("../../linux/desktop/shell/hearth_printers.py");
const SETTINGS_IO: &str = include_str!("../../linux/desktop/shell/hearth_settings_io.py");

/// The printer helper, the same copy Hearth's apps write (~/.local/share/hearth/printers): written when it differs.
fn printers_helper() -> PathBuf {
    let d = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/share")).join("hearth/printers");
    let _ = std::fs::create_dir_all(&d);
    for (name, text) in [("hearth_printers.py", PRINTERS_HELPER), ("hearth_settings_io.py", SETTINGS_IO)] {
        let p = d.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(text) {
            let tmp = d.join(format!(".{name}.tmp"));
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
    d.join("hearth_printers.py")
}

fn temp_text(c: Option<f64>) -> String {
    c.map(|c| format!("{} °F ({} °C)", (c * 9.0 / 5.0 + 32.0).round() as i64, c.round() as i64)).unwrap_or_else(|| "—".into())
}

fn left_text(s: Option<i64>) -> String {
    match s {
        None => "—".into(),
        Some(s) if s < 60 => "less than a minute".into(),
        Some(s) => {
            let (h, m) = (s / 3600, (s % 3600 + 30) / 60);
            let (h, m) = if m == 60 { (h + 1, 0) } else { (h, m) };
            if h == 0 { format!("{m} min") } else if m == 0 { format!("{h} h") } else { format!("{h} h {m} min") }
        }
    }
}

/// What the printer says now, in the block's words: the helper's live state, plus its words in US units.
pub fn printer_values(mut v: Value) -> Value {
    let left = left_text(v.get("left").and_then(Value::as_i64));
    let nozzle = temp_text(v.get("nozzle").and_then(Value::as_f64));
    let bed = temp_text(v.get("bed").and_then(Value::as_f64));
    if let Some(o) = v.as_object_mut() {
        o.insert("leftText".into(), json!(left));
        o.insert("nozzleText".into(), json!(nozzle));
        o.insert("bedText".into(), json!(bed));
        if o.get("progress").map(Value::is_null).unwrap_or(true) {
            o.insert("progress".into(), json!(0));
        }
    }
    v
}

fn printer_look(m: &Made) -> Value {
    let want_camera = m.shows.picture == "camera";
    let mut c = Command::new("python3");
    c.arg(printers_helper()).arg("state").arg(&m.reach.value);
    if want_camera {
        c.arg("--camera");
    }
    let out = match c.output() {
        Ok(o) => o,
        Err(e) => return json!({ "ok": false, "error": format!("{}: Hearth's printer helper couldn't start ({e}).", m.name) }),
    };
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v = text.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).unwrap_or(Value::Null);
    if v.get("ok").and_then(Value::as_bool) != Some(true) {
        return json!({ "ok": false, "error": format!("{}: {}", m.name, v.get("error").and_then(Value::as_str).unwrap_or("the printer couldn't be read.")) });
    }
    let data = printer_values(v);
    let progress = data.get("progress").and_then(Value::as_f64).map(|f| json!(f.clamp(0.0, 100.0))).unwrap_or(Value::Null);
    let picture = data.get("cameraFile").and_then(Value::as_str).filter(|f| want_camera && !f.is_empty()).map(|f| json!(format!("file://{f}"))).unwrap_or(Value::Null);
    json!({
        "ok": true, "name": m.name,
        "title": fill(&m.shows.title, &data, ""),
        "lines": m.shows.lines.iter().map(|l| fill(l, &data, "")).collect::<Vec<_>>(),
        "progress": progress, "picture": picture, "chip": m.shows.chip, "every": m.every,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn printer() -> Value {
        json!({"format": 1, "id": "printer-camera", "name": "Printer camera", "asked": "Add my 3D printer's camera and how far the print is, in the corner",
               "reach": {"kind": "address", "value": "192.168.1.40", "what": "your printer"}, "path": "/api/job",
               "shows": {"title": "{job.file.display} · {progress.completion}%", "lines": ["{progress.printTimeLeft} s left"], "progress": "progress.completion",
                         "picture": "/webcam/?action=snapshot", "chip": "Live · Anycubic Chiron"}, "every": 10})
    }

    #[test]
    fn a_printer_block_is_good_and_asks_first() {
        let m = parse(&printer()).unwrap();
        assert_eq!(asks(&m)["title"], "It asks to reach your printer at 192.168.1.40");
        let d = json!({"job": {"file": {"display": "Quad Mech base plate"}}, "progress": {"completion": 62, "printTimeLeft": 6480}});
        assert_eq!(fill(&m.shows.title, &d, ""), "Quad Mech base plate · 62%");
    }

    // The owner's laptop, Dec 22: "a block that shows how much disk space is left" and "a countdown to Christmas" both
    // came back "A picture comes from the same home address", and nothing could read this PC at all.
    #[test]
    fn a_block_can_show_this_pc_and_a_countdown() {
        let v = json!({"format": 1, "id": "space", "name": "Space", "reach": {"kind": "pc"}, "shows": {"title": "{disk-free}", "lines": ["{cpu} busy"], "progress": "{cpu}", "picture": "disk.png"}});
        let m = parse(&v).unwrap();
        assert_eq!((m.shows.picture.as_str(), m.shows.progress.as_str()), ("", "cpu"), "a stray picture is left out");
        let day = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let s = pc_shown(&m, &json!({"disk-free": "20 GB free", "cpu": "12%"}), day(2026, 12, 22));
        assert_eq!((s["title"].as_str(), s["lines"][0].as_str(), s["progress"].as_f64()), (Some("20 GB free"), Some("12% busy"), Some(12.0)));
        let c = json!({"format": 1, "id": "xmas", "name": "Christmas", "reach": {"kind": "pc"}, "shows": {"title": "{days:12-25} days", "lines": ["until Christmas"]}});
        let c = parse(&c).unwrap();
        assert_eq!(pc_shown(&c, &Value::Null, day(2026, 12, 22))["title"], "3 days");
        assert_eq!(pc_shown(&c, &Value::Null, day(2026, 12, 24))["title"], "1 day");
        assert_eq!(pc_shown(&c, &Value::Null, day(2026, 12, 25))["title"], "Today!");
        assert_eq!(days_to("12-25", day(2026, 12, 26)), Some(364));
        assert_eq!(days_to("13-40", day(2026, 12, 26)), None);
        let bad = json!({"format": 1, "id": "x", "name": "X", "reach": {"kind": "pc"}, "shows": {"title": "{passwords}"}});
        assert!(parse(&bad).is_err(), "only Hearth's own readings");
    }

    #[test]
    fn it_only_reaches_what_it_says() {
        let mut v = printer();
        v["reach"]["value"] = json!("8.8.8.8");
        assert!(parse(&v).is_err(), "not a home address");
        let mut v = printer();
        v["reach"] = json!({"kind": "file", "value": "~/.ssh/id_ed25519"});
        assert!(parse(&v).is_err(), "never a key");
        let mut v = printer();
        v["reach"] = json!({"kind": "internet", "value": "http://example.com"});
        assert!(parse(&v).is_err(), "https only");
        let mut v = printer();
        v["reach"] = json!({"kind": "shell", "value": "rm -rf ~"});
        assert!(parse(&v).is_err());
        assert!(home_address("printer.local:8080") && home_address("10.0.0.5") && !home_address("172.40.1.1"));
    }

    fn five_m() -> Value {
        json!({"format": 1, "id": "printer-ff5m-snmomc9900123", "name": "Adventurer 5M camera", "asked": "My 3D printer's camera and how far the print is",
               "reach": {"kind": "printer", "value": "ff5m-snmomc9900123", "what": "your 3D printer"},
               "shows": {"title": "{file} · {progress}%", "lines": ["{stateText} · layer {layer} of {layers}", "{leftText} left"], "progress": "progress",
                         "picture": "camera", "chip": "Live · Adventurer 5M"}, "every": 10})
    }

    #[test]
    fn a_printer_block_names_the_printer_never_its_code() {
        let m = parse(&five_m()).unwrap();
        assert_eq!(asks(&m)["title"], "It asks to see your 3D printer (ff5m-snmomc9900123)");
        let mut v = five_m();
        v["path"] = json!("/detail");
        assert!(parse(&v).is_err(), "no path for a printer");
        let mut v = five_m();
        v["shows"]["picture"] = json!("/webcam");
        assert!(parse(&v).is_err(), "its picture is its camera");
        let mut v = five_m();
        v["reach"]["value"] = json!("../../etc");
        assert!(parse(&v).is_err());
        // the helper's live state in the block's words (seconds and °C from the printer, shown the US way)
        let d = printer_values(json!({"ok": true, "state": "printing", "stateText": "Printing", "progress": 62.0, "layer": 124, "layers": 200, "left": 6480, "file": "base.gcode", "nozzle": 220.0}));
        assert_eq!(fill(&m.shows.title, &d, ""), "base.gcode · 62%");
        assert_eq!(fill(&m.shows.lines[1], &d, ""), "1 h 48 min left");
        assert_eq!(d["nozzleText"], "428 °F (220 °C)");
    }

    #[test]
    fn it_asks_before_it_reaches_anything_and_remembers_allow() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_CONFIG_HOME", d.path());
        let m = parse(&printer()).unwrap();
        keep(&m).unwrap();
        let r = look("printer-camera", false);
        assert!(r.get("asks").is_some(), "{r}");
        allow("printer-camera", "no").unwrap();
        assert_eq!(look("printer-camera", false)["no"], true);
        set_on("printer-camera", false).unwrap();
        assert_eq!(look("printer-camera", false)["off"], true);
        assert_eq!(mine()[0]["allowed"], "no");
        std::env::remove_var("XDG_CONFIG_HOME");
        let mut mem: libc::rlimit = unsafe { std::mem::zeroed() };
        unsafe { libc::getrlimit(libc::RLIMIT_AS, &mut mem) };
        assert!(mem.rlim_cur > 256 << 20, "the tests' own program isn't boxed in");
    }
}
