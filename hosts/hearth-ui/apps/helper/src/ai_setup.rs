//! Lets ChatGPT (the ChatGPT desktop app and Codex share ~/.codex/config.toml) and Grok Build (~/.grok/config.toml) on
//! this PC use Hearth's tools, the same way Claude does (claude_setup.rs): `hearth-helper setup-chatgpt | setup-grok
//! [off|status]` (the owner, Dec 9, 2026: "Add Chat GPT and Grok Bot to the Hearth Helper the same way Claude is";
//! Dec 18: "ANYthing that you can do with the helper GPT can do it as well").
//!
//! Where an app stands is read from its file by what the file MEANS, not by how it's written (red flag 18): the ChatGPT
//! app rewrites config.toml in its own style (on the owner's PC, Dec 18, 2026, it turned Hearth's lines into a
//! single-quoted string and a one-item-a-line `args = [ ... ]`), and that is still connected. An entry that works but
//! says it's another AI (HEARTH_HELPER_AI = "Claude" in ChatGPT's file, found the same day), or that would let ChatGPT
//! give up on a tool after its 60 seconds, is reported in plain words and put right by Connect.
//!
//! Writing (red flag 9): only Hearth's own two tables ([mcp_servers.hearth-helper] and its .env) are ever added or
//! removed; every other line stays byte for byte, a file that can't be read or isn't valid TOML is never written
//! over, Hearth's entry written somewhere Hearth didn't put it (inside another table) is left for the person, the
//! file is checked to mean exactly the same apart from Hearth's entry before it's saved, and the save is atomic with
//! a .bak (settings_file). Grok Bot (the cloud agent) can't reach a program on this PC, so it isn't offered: only Grok
//! Build, which runs here.

use crate::claude_setup::{BUILT_IN, NAME, STARTER};
use hearth_ui::settings_file as sf;
use serde_json::{json, Value};
use std::path::PathBuf;

const HEAD: &str = "[mcp_servers.hearth-helper]";

/// How long the app may wait for one tool, in seconds. ChatGPT (Codex) gives a tool 60 seconds unless told, and the
/// helper's own waits are longer: a command 80, the admin password window 120, a yes on the PC 180.
pub const TOOL_SECONDS: u64 = 300;
/// Below this an app gives up on a tool before the helper's own longest wait is over.
pub const TOOL_SECONDS_LEAST: f64 = 200.0;
/// How long the app may wait for the connector to start.
pub const START_SECONDS: u64 = 30;

pub struct Ai {
    pub id: &'static str,
    /// Who it says is asking (HEARTH_HELPER_AI), as What the helper changed lists it.
    pub name: &'static str,
    /// The app, as the person sees it on a button: "Connect ChatGPT", "Connect Grok Build".
    pub app: &'static str,
    /// Its folder (the app is on this PC when it's there); its settings file is config.toml in it.
    pub dir: &'static str,
    /// Without tool_timeout_sec the app waits this long for a tool.
    pub default_tool_seconds: f64,
}

pub const CHATGPT: Ai = Ai { id: "chatgpt", name: "ChatGPT", app: "ChatGPT", dir: ".codex", default_tool_seconds: 60.0 };
pub const GROK: Ai = Ai { id: "grok", name: "Grok", app: "Grok Build", dir: ".grok", default_tool_seconds: 6000.0 };
pub const ALL: [&Ai; 2] = [&CHATGPT, &GROK];

pub fn file(ai: &Ai) -> PathBuf {
    hearth_ui::paths::home().join(ai.dir).join("config.toml")
}

/// What the app runs: the Hearth Store's copy of the helper, found by the Store's own starter each time.
pub fn command_line() -> String {
    format!("exec \"$({STARTER} path {NAME} {BUILT_IN})\" connector")
}

pub fn toml_str(s: &str) -> String {
    let mut o = String::from('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The lines Hearth writes: how the app starts the connector, how long it waits, and who it says is asking.
pub fn block(ai: &Ai) -> String {
    format!(
        "{HEAD}\ncommand = \"/bin/sh\"\nargs = [\"-c\", {}]\nstartup_timeout_sec = {START_SECONDS}\ntool_timeout_sec = {TOOL_SECONDS}\n\n[mcp_servers.hearth-helper.env]\nHEARTH_HELPER_AI = {}\n",
        toml_str(&command_line()),
        toml_str(ai.name)
    )
}

// ------------------------------------------------------------------ reading the file's lines

/// A table header's dotted name ("[mcp_servers . 'hearth-helper' ] # x" → ["mcp_servers", "hearth-helper"]), or
/// None when the line isn't one.
pub fn header(line: &str) -> Option<Vec<String>> {
    let t = line.trim_start();
    let b = t.as_bytes();
    let mut i = if t.starts_with("[[") { 2 } else if t.starts_with('[') { 1 } else { return None };
    let mut parts = Vec::new();
    loop {
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        let mut part = String::new();
        match *b.get(i)? {
            b'"' => {
                i += 1;
                loop {
                    match *b.get(i)? {
                        b'"' => break,
                        b'\\' => {
                            match *b.get(i + 1)? {
                                b'"' => part.push('"'),
                                b'\\' => part.push('\\'),
                                c => {
                                    part.push('\\');
                                    part.push(c as char)
                                }
                            }
                            i += 2;
                            continue;
                        }
                        _ => {}
                    }
                    let c = t[i..].chars().next()?;
                    part.push(c);
                    i += c.len_utf8();
                }
                i += 1;
            }
            b'\'' => {
                i += 1;
                let end = t[i..].find('\'')?;
                part.push_str(&t[i..i + end]);
                i += end + 1;
            }
            _ => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
                    i += 1;
                }
                if s == i {
                    return None;
                }
                part.push_str(&t[s..i]);
            }
        }
        parts.push(part);
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        match *b.get(i)? {
            b'.' => i += 1,
            b']' => return Some(parts),
            _ => return None,
        }
    }
}

fn ours(parts: &[String]) -> bool {
    parts.len() >= 2 && parts[0] == "mcp_servers" && parts[1] == NAME
}

/// Where a line leaves the reader: inside a multi-line string or a value that goes on to the next lines (an array or
/// inline table written over several lines), where a line starting with "[" is not a table's header.
#[derive(Default)]
struct Scan {
    long: Option<&'static [u8]>,
    depth: i32,
}

impl Scan {
    fn inside(&self) -> bool {
        self.long.is_some() || self.depth > 0
    }

    fn read(&mut self, line: &str) {
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if let Some(close) = self.long {
                if b[i..].starts_with(close) {
                    i += 3;
                    // a closing ''' or """ may carry up to two more quotes of the string's own
                    let mut extra = 0;
                    while extra < 2 && i < b.len() && b[i] == close[0] {
                        i += 1;
                        extra += 1;
                    }
                    self.long = None;
                } else if close == b"\"\"\"" && b[i] == b'\\' {
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            match b[i] {
                b'#' => return,
                b'"' | b'\'' => {
                    let q = b[i];
                    if b[i..].starts_with(b"\"\"\"") {
                        self.long = Some(&b"\"\"\""[..]);
                        i += 3;
                        continue;
                    }
                    if b[i..].starts_with(b"'''") {
                        self.long = Some(&b"'''"[..]);
                        i += 3;
                        continue;
                    }
                    i += 1;
                    while i < b.len() && b[i] != q {
                        i += if q == b'"' && b[i] == b'\\' { 2 } else { 1 };
                    }
                    i += 1;
                    continue;
                }
                b'[' | b'{' => self.depth += 1,
                b']' | b'}' => self.depth = (self.depth - 1).max(0),
                _ => {}
            }
            i += 1;
        }
    }
}

/// The text without Hearth's tables, and those tables' own lines (empty when there were none). Every line keeps its
/// bytes; only which side it goes to is decided.
pub fn split(text: &str) -> (String, String) {
    split_by(text, ours)
}

/// The same for any tables: those whose header `mine` says are the ones taken apart (chatgpt_control.rs uses it for the
/// connectors it copies from Claude and for Codex's own network setting).
pub fn split_by(text: &str, mine_of: impl Fn(&[String]) -> bool) -> (String, String) {
    let (mut rest, mut mine, mut inside) = (String::new(), String::new(), false);
    let mut scan = Scan::default();
    for line in text.split_inclusive('\n') {
        let head = if scan.inside() { None } else { header(line) };
        match head {
            Some(parts) => inside = mine_of(&parts),
            None => scan.read(line),
        }
        let to = if inside { &mut mine } else { &mut rest };
        to.push_str(line);
    }
    (rest, mine)
}

// ------------------------------------------------------------------ what the file means

pub fn parse(text: &str) -> Option<toml::Table> {
    text.parse::<toml::Table>().ok()
}

fn entry(t: &toml::Table) -> Option<&toml::Value> {
    t.get("mcp_servers")?.as_table()?.get(NAME)
}

/// The file's meaning with Hearth's entry taken out (and an [mcp_servers] that only held it).
fn without_ours(mut t: toml::Table) -> toml::Table {
    let empty = match t.get_mut("mcp_servers").and_then(|v| v.as_table_mut()) {
        Some(s) => {
            s.remove(NAME);
            s.is_empty()
        }
        None => false,
    };
    if empty {
        t.remove("mcp_servers");
    }
    t
}

/// Where an app stands, read from its file now.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// "not on this PC", "unreadable", "not connected", "turned off", "different", "connected"
    pub state: &'static str,
    /// Who Hearth's entry says is asking (HEARTH_HELPER_AI), when it says.
    pub named: Option<String>,
    /// Connected, but something should be put right (it says it's another AI, or the app would give up on a tool too
    /// soon): what, in plain words. Connect puts it right.
    pub fix: Option<String>,
    /// Hearth's entry is written somewhere Hearth won't rewrite (inside another table): the person's to change.
    pub by_hand: bool,
}

impl Look {
    fn bare(state: &'static str) -> Look {
        Look { state, named: None, fix: None, by_hand: false }
    }
    pub fn connected(&self) -> bool {
        self.state == "connected"
    }
}

fn seconds(v: Option<&toml::Value>) -> Option<f64> {
    match v? {
        toml::Value::Integer(n) => Some(*n as f64),
        toml::Value::Float(f) => Some(*f),
        _ => None,
    }
}

/// What a file's text means for this AI (the file's own folder being there is checked by [`look`]).
pub fn look_at(ai: &Ai, text: &str) -> Look {
    let Some(t) = parse(text) else { return Look::bare("unreadable") };
    let Some(e) = entry(&t) else { return Look::bare("not connected") };
    let Some(e) = e.as_table() else { return Look { by_hand: true, ..Look::bare("different") } };
    // can Hearth rewrite it? only when all of it is in Hearth's own tables
    let (rest, _) = split(text);
    let by_hand = parse(&rest).map(|r| entry(&r).is_some()).unwrap_or(true);
    let named = e.get("env").and_then(|v| v.as_table()).and_then(|env| env.get("HEARTH_HELPER_AI")).and_then(|v| v.as_str()).map(str::to_string);
    let runs = e.get("command").and_then(|v| v.as_str()) == Some("/bin/sh")
        && e.get("args").and_then(|v| v.as_array()).map(|a| a.len() == 2 && a[0].as_str() == Some("-c") && a[1].as_str() == Some(command_line().as_str())).unwrap_or(false);
    if !runs {
        return Look { state: "different", named, fix: None, by_hand };
    }
    if e.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
        return Look { state: "turned off", named, fix: None, by_hand };
    }
    let mut fix = Vec::new();
    match &named {
        Some(n) if n == ai.name => {}
        Some(n) => fix.push(format!("It works, but it tells Hearth it's {n}, so What the helper changed would say {n} did what {} did.", ai.name)),
        None => fix.push(format!("It works, but it doesn't tell Hearth it's {}, so What the helper changed can't say who did what.", ai.name)),
    }
    let wait = seconds(e.get("tool_timeout_sec")).unwrap_or(ai.default_tool_seconds);
    if wait < TOOL_SECONDS_LEAST {
        fix.push(format!("{} gives up on a tool after {} seconds, so a long command or a yes asked on the PC could be cut off.", ai.app, wait.round() as i64));
    }
    let fix = (!fix.is_empty()).then(|| format!("{} Connect again to put it right.", fix.join(" ")));
    Look { state: "connected", named, fix, by_hand }
}

/// Where the app stands, read from its file now.
pub fn look(ai: &Ai) -> Look {
    let f = file(ai);
    if !f.parent().map(|d| d.is_dir()).unwrap_or(false) {
        return Look::bare("not on this PC");
    }
    match std::fs::read(&f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Look::bare("not connected"),
        Err(_) => Look::bare("unreadable"),
        Ok(raw) => match String::from_utf8(raw) {
            Ok(t) => look_at(ai, &t),
            Err(_) => Look::bare("unreadable"),
        },
    }
}

/// The state in one word or a few, as before this was read by meaning (Settings and older callers).
pub fn standing(ai: &Ai) -> &'static str {
    look(ai).state
}

/// Where it stands, in plain words for a person.
pub fn words(ai: &Ai, l: &Look) -> String {
    match l.state {
        "not on this PC" => format!("{} isn't on this PC", ai.app),
        "unreadable" => format!("{}'s settings file can't be read, so Hearth left it alone", ai.app),
        "not connected" => "Not connected".into(),
        "turned off" => format!("Turned off in {}'s own settings", ai.app),
        "different" if l.by_hand => format!("Hearth's entry in {}'s settings was changed by hand; Hearth leaves it to you", ai.app),
        "different" => "Set up differently from how Hearth sets it up. Connect again to use Hearth's".into(),
        _ => match &l.fix {
            Some(f) => format!("Connected. {f}"),
            None => "Connected".into(),
        },
    }
}

pub fn status(ai: &Ai) -> Value {
    let l = look(ai);
    json!({"apps": [{
        "app": ai.app,
        "ai": ai.name,
        "installed": l.state != "not on this PC",
        "connected": l.connected(),
        "state": l.state,
        "words": words(ai, &l),
        "named": l.named,
        "fix": l.fix,
        "file": file(ai).to_string_lossy(),
    }]})
}

/// The file's new text with Hearth's entry put in (`on`) or taken out, or why it can't be: everything but Hearth's
/// own tables keeps its bytes, and the new text must mean exactly what the old one did apart from Hearth's entry.
pub fn rewrite(ai: &Ai, old: &str, on: bool) -> Result<String, String> {
    let before = parse(old).ok_or_else(|| format!("{}'s settings file isn't valid TOML, so Hearth left it alone", ai.app))?;
    let (rest, _) = split(old);
    let others = parse(&rest).ok_or_else(|| format!("{}'s settings file couldn't be taken apart safely, so Hearth left it alone", ai.app))?;
    if entry(&others).is_some() {
        return Err(format!("Hearth's entry in {}'s settings is written inside another table, so Hearth left it for you to change by hand", ai.app));
    }
    let rest = rest.trim_end();
    let new = match (on, rest.is_empty()) {
        (true, true) => block(ai),
        (true, false) => format!("{rest}\n\n{}", block(ai)),
        (false, true) => String::new(),
        (false, false) => format!("{rest}\n"),
    };
    let after = parse(&new).ok_or_else(|| "the new file wouldn't read back, so nothing was changed".to_string())?;
    if without_ours(after.clone()) != without_ours(before) {
        return Err(format!("saving would have changed more of {}'s settings than Hearth's entry, so nothing was changed", ai.app));
    }
    let l = look_at(ai, &new);
    if (on && !(l.connected() && l.fix.is_none())) || (!on && entry(&after).is_some()) {
        return Err("the new file wouldn't say what Hearth meant, so nothing was changed".into());
    }
    Ok(new)
}

fn write(ai: &Ai, on: bool) -> Result<(), String> {
    let path = file(ai);
    let old = match std::fs::read(&path) {
        Ok(raw) => String::from_utf8(raw).map_err(|_| format!("{}'s settings file isn't text, so Hearth left it alone", ai.app))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}'s settings file can't be read ({e}), so Hearth left it alone", ai.app)),
    };
    let new = rewrite(ai, &old, on)?;
    // under the settings lock: if the app changed its file meanwhile, nothing is written over it
    let saved = sf::update_text(&path, |cur| if cur == old { new.clone() } else { cur.to_string() }).map_err(|e| format!("couldn't be saved ({e}); nothing was changed"))?;
    if saved != new {
        return Err(format!("{} changed its settings while Hearth was saving, so nothing was changed. Try again", ai.app));
    }
    Ok(())
}

/// Connects (or puts right) or disconnects it; says what happened, read back from the file, and what to do next.
pub fn set(ai: &Ai, on: bool) -> Value {
    let before = look(ai);
    let did = match (before.state, on) {
        ("not on this PC", _) => format!("{} isn't on this PC. Install it, open it once, then try again.", ai.app),
        ("unreadable", _) => words(ai, &before),
        ("connected", true) if before.fix.is_none() => "Already connected.".to_string(),
        ("not connected", false) => "It wasn't connected.".to_string(),
        _ if before.by_hand => format!("Hearth's entry in {}'s settings is written inside another table, so Hearth left it for you to change by hand.", ai.app),
        _ => match write(ai, on) {
            Err(e) => e,
            Ok(()) => {
                let after = look(ai);
                match (after.state, on) {
                    ("connected", true) if after.fix.is_none() => {
                        let fixed = if before.connected() { "Put right" } else { "Connected" };
                        format!("{fixed}. Close and reopen {} so it sees Hearth's tools. It can look right away; to let it change things, turn on Let the helper change this PC.", ai.app)
                    }
                    ("not connected", false) => format!("Disconnected. Close and reopen {}.", ai.app),
                    _ => format!("It was saved, but the file now says: {}", words(ai, &after)),
                }
            }
        },
    };
    let after = look(ai);
    json!({"apps": [{"app": ai.app, "ai": ai.name, "result": did, "connected": after.connected(), "state": after.state, "fix": after.fix}], "next": did})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hearth's block as the ChatGPT app rewrote it on the owner's PC (Dec 18, 2026): a single-quoted string, args one
    /// to a line with a trailing comma, and the env still saying Claude.
    const REFORMATTED: &str = "model = \"gpt-5.2-codex\"\n\n[mcp_servers.hearth-helper]\ncommand = \"/bin/sh\"\nargs = [\n    \"-c\",\n    'exec \"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)\" connector',\n]\n\n[mcp_servers.hearth-helper.env]\nHEARTH_HELPER_AI = \"Claude\"\n\n[projects.\"/home/chris/hearth-os\"]\ntrust_level = \"trusted\"\n";

    fn home(name: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("hearth-helper-ai-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(h.join(".codex")).unwrap();
        std::env::set_var("HOME", &h);
        h
    }

    #[test]
    fn only_hearths_own_tables_are_added_and_taken_out() {
        let theirs = "model = \"gpt\"\n\n[mcp_servers.files]\ncommand = \"npx\"\n\n[other]\nx = 1\n";
        let (rest, mine) = split(theirs);
        assert_eq!(rest, theirs);
        assert!(mine.is_empty());
        let with = format!("{}\n\n{}", theirs.trim_end(), block(&CHATGPT));
        let (rest, mine) = split(&with);
        assert_eq!(rest.trim_end(), theirs.trim_end(), "the person's own lines stay");
        assert_eq!(mine, block(&CHATGPT));
        assert!(block(&GROK).contains("HEARTH_HELPER_AI = \"Grok\""));
        // a table after Hearth's stays the person's
        let mid = format!("{}\n[after]\ny = 2\n", block(&CHATGPT));
        let (rest, _) = split(&mid);
        assert_eq!(rest, "[after]\ny = 2\n");
        // every spelling of the same table is Hearth's; a look-alike isn't
        for h in ["[mcp_servers.\"hearth-helper\"]", "[ mcp_servers . 'hearth-helper' ] # ours", "[mcp_servers.hearth-helper.env]", "[[mcp_servers.hearth-helper.x]]"] {
            assert!(header(h).map(|p| ours(&p)).unwrap_or(false), "{h}");
        }
        for h in ["[mcp_servers.hearth-helper-two]", "[mcp_servers]", "x = [1, 2]", "  \"-c\","] {
            assert!(!header(h).map(|p| ours(&p)).unwrap_or(false), "{h}");
        }
    }

    #[test]
    fn a_line_inside_a_long_value_is_never_taken_for_a_header() {
        // a multi-line array and a multi-line string of the person's, each with a line that starts with "["
        let theirs = "notes = \"\"\"\n[mcp_servers.hearth-helper]\nnot a table\n\"\"\"\nlist = [\n  [1, 2],\n  ['a]'],\n]\n[keep]\nz = 1\n";
        assert!(parse(theirs).is_some());
        let (rest, mine) = split(theirs);
        assert_eq!(rest, theirs, "all of it is the person's");
        assert!(mine.is_empty());
        let new = rewrite(&CHATGPT, theirs, true).unwrap();
        assert!(new.starts_with(theirs.trim_end()));
        assert_eq!(rewrite(&CHATGPT, &new, false).unwrap(), theirs);
    }

    #[test]
    fn the_chatgpt_apps_own_formatting_still_reads_as_connected() {
        // the owner's PC, Dec 18, 2026: status said "different" while the entry worked (red flags 18, 23)
        let l = look_at(&CHATGPT, REFORMATTED);
        assert_eq!(l.state, "connected");
        assert!(l.connected());
        assert_eq!(l.named.as_deref(), Some("Claude"));
        let fix = l.fix.clone().unwrap();
        assert!(fix.contains("tells Hearth it's Claude"), "{fix}");
        assert!(fix.contains("60 seconds"), "{fix}");
        assert!(words(&CHATGPT, &l).starts_with("Connected. "));
        // the same, any way it's written: inline env, literal strings, comments, keys in another order
        let inline = format!("[mcp_servers.hearth-helper]\nenv = {{ HEARTH_HELPER_AI = 'ChatGPT' }} # who\ntool_timeout_sec = 300.0\nargs = ['-c', {}]\ncommand = '/bin/sh'\n", toml_str(&command_line()));
        let l = look_at(&CHATGPT, &inline);
        assert_eq!((l.state, l.fix.clone()), ("connected", None), "{l:?}");
        // Hearth's own block, as written
        assert_eq!(look_at(&CHATGPT, &block(&CHATGPT)), Look { state: "connected", named: Some("ChatGPT".into()), fix: None, by_hand: false });
        // Grok Build waits 6000 seconds unless told, so no timeout line is fine there
        let old_grok = "[mcp_servers.hearth-helper]\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"exec \\\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)\\\" connector\"]\n\n[mcp_servers.hearth-helper.env]\nHEARTH_HELPER_AI = \"Grok\"\n";
        assert_eq!(look_at(&GROK, old_grok).fix, None);
        assert!(look_at(&CHATGPT, &old_grok.replace("Grok", "ChatGPT")).fix.unwrap().contains("60 seconds"), "ChatGPT gives up after 60");
    }

    #[test]
    fn what_isnt_hearths_entry_or_cant_be_read_is_said_plainly() {
        assert_eq!(look_at(&CHATGPT, "model = \"gpt\"\n").state, "not connected");
        assert_eq!(look_at(&CHATGPT, "").state, "not connected");
        assert_eq!(look_at(&CHATGPT, "model = \n[[[").state, "unreadable");
        let other = "[mcp_servers.hearth-helper]\ncommand = \"/opt/somewhere/else\"\n";
        assert_eq!(look_at(&CHATGPT, other).state, "different");
        let off = block(&CHATGPT).replace("tool_timeout_sec = 300\n", "tool_timeout_sec = 300\nenabled = false\n");
        assert_eq!(look_at(&CHATGPT, &off).state, "turned off");
        // written inside [mcp_servers] as an inline table: connected if it works, but the person's to change
        let inline = format!("[mcp_servers]\nhearth-helper = {{ command = \"/bin/sh\", args = [\"-c\", {}], env = {{ HEARTH_HELPER_AI = \"ChatGPT\" }} }}\n", toml_str(&command_line()));
        let l = look_at(&CHATGPT, &inline);
        assert_eq!(l.state, "connected");
        assert!(l.by_hand);
        assert!(rewrite(&CHATGPT, &inline, true).unwrap_err().contains("by hand"));
        assert!(rewrite(&CHATGPT, "x = [", true).unwrap_err().contains("isn't valid TOML"));
    }

    #[test]
    fn connecting_puts_the_name_and_the_wait_right_and_keeps_every_other_byte() {
        let h = home("fix");
        let f = h.join(".codex/config.toml");
        std::fs::write(&f, REFORMATTED).unwrap();
        let s = status(&CHATGPT);
        assert_eq!(s["apps"][0]["connected"], true, "it works, so it says so");
        assert_eq!(s["apps"][0]["named"], "Claude");
        assert!(s["apps"][0]["fix"].as_str().unwrap().contains("Claude"));
        let r = set(&CHATGPT, true);
        assert!(r["next"].as_str().unwrap().starts_with("Put right"), "{r}");
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with("model = \"gpt-5.2-codex\"\n\n[projects.\"/home/chris/hearth-os\"]\ntrust_level = \"trusted\"\n"), "the person's lines, byte for byte: {text}");
        assert!(text.ends_with(&block(&CHATGPT)));
        assert_eq!(look(&CHATGPT), Look { state: "connected", named: Some("ChatGPT".into()), fix: None, by_hand: false });
        // the file as it was is kept beside it (red flag 9)
        assert_eq!(std::fs::read_to_string(sf::bak_path(&f)).unwrap(), REFORMATTED);
        // once right, connecting again changes nothing
        assert_eq!(set(&CHATGPT, true)["next"], "Already connected.");
        // and off takes out only Hearth's tables
        assert!(set(&CHATGPT, false)["next"].as_str().unwrap().starts_with("Disconnected"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "model = \"gpt-5.2-codex\"\n\n[projects.\"/home/chris/hearth-os\"]\ntrust_level = \"trusted\"\n");
        assert_eq!(set(&CHATGPT, false)["next"], "It wasn't connected.");
    }

    #[test]
    fn a_file_that_cant_be_read_is_never_written_over() {
        let h = home("bad");
        let f = h.join(".codex/config.toml");
        let bad = "model = \"gpt\"\n[mcp_servers.hearth-helper\ncommand = 1\n";
        std::fs::write(&f, bad).unwrap();
        assert_eq!(status(&CHATGPT)["apps"][0]["state"], "unreadable");
        assert_eq!(set(&CHATGPT, true)["apps"][0]["connected"], false);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), bad, "left exactly as it was");
        std::fs::write(&f, [0xff, 0xfe, 0x00]).unwrap();
        set(&CHATGPT, true);
        assert_eq!(std::fs::read(&f).unwrap(), vec![0xff, 0xfe, 0x00]);
        // an app that isn't here: said, nothing made
        std::fs::remove_dir_all(h.join(".codex")).unwrap();
        assert_eq!(status(&GROK)["apps"][0]["installed"], false);
        assert!(set(&GROK, true)["next"].as_str().unwrap().contains("Grok Build isn't on this PC"));
        assert!(!h.join(".grok").exists());
    }
}
