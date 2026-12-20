//! Let ChatGPT control this PC (Settings › Hearth › AI › ChatGPT; `hearth-helper chatgpt-control [on|off|status|test]`).
//! The owner, Dec 20, 2026: "get Hearth OS setup to were GPT can Control and do everything you can do as well". One
//! switch gives the ChatGPT desktop app and the Codex CLI (they share ~/.codex/config.toml) everything Claude has here:
//!
//! 1. Hearth Helper's connector, every tool, the same way Claude gets it (ai_setup.rs does the writing).
//! 2. Every other connector Claude has on this PC (the o3de-bridge, Hearth Engine's hearth-mcp, anything the person
//!    added to Claude Code or the Claude app), copied as ChatGPT runs it: a program on this PC with its arguments.
//!    A connector that needs a key or a sign-in, or lives on the web, is never copied (Hearth never handles keys): it
//!    says to add it in ChatGPT's own settings.
//! 3. Network for Codex's own commands (`[sandbox_workspace_write] network_access = true`), so `gh`, `git push` and
//!    downloads work in its sandbox the way they do for Claude Code. The sandbox itself stays (Codex never gets
//!    danger-full-access from Hearth): inside it nothing can become admin, so admin work still goes through the
//!    helper's admin_command, which asks (in the chat with a code, or Hearth's password window) like it does for Claude.
//! 4. "Let the helper change this PC" on, since that's what controlling the PC means (each change still asks first).
//!
//! Red flag 9: only Hearth's own tables are added or taken out, every other byte of ChatGPT's file stays, a file that
//! can't be read is never written over, each save is checked to mean exactly the same apart from Hearth's part, and
//! it's atomic with a .bak. What Hearth added (besides the helper) is written in ~/.config/nimbus/helper-chatgpt.json,
//! so Turn off takes out exactly that and never a table the person wrote or changed since. Red flag 18: where each
//! part stands is read from the files now, and Test starts the connector exactly as ChatGPT does and asks it pc_facts.

use crate::ai_setup::{self, parse, split_by, toml_str, CHATGPT};
use crate::claude_setup;
use crate::tools;
use hearth_ui::settings_file as sf;
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Codex's own table for its sandbox's network.
pub const NET: &str = "sandbox_workspace_write";
pub const NET_BLOCK: &str = "[sandbox_workspace_write]\nnetwork_access = true\n";

fn codex_file() -> PathBuf {
    ai_setup::file(&CHATGPT)
}

/// What Hearth added to ChatGPT's settings besides the helper: {"copied": {name: entry}, "network": true}.
pub fn record_file() -> PathBuf {
    hearth_ui::paths::home().join(".config/nimbus/helper-chatgpt.json")
}

fn record() -> Map<String, Value> {
    sf::read(&record_file()).map().unwrap_or_default()
}

fn remember(change: impl FnOnce(&mut Map<String, Value>)) {
    let p = record_file();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = sf::update_json(&p, change);
}

// ------------------------------------------------------------------ Claude's other connectors

/// A connector as ChatGPT runs it: a program on this PC.
#[derive(Debug, Clone, PartialEq)]
pub struct Prog {
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Prog {
    fn json(&self) -> Value {
        let env: Map<String, Value> = self.env.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        json!({"command": self.command, "args": self.args, "env": env})
    }
}

/// One of Claude's connectors: its name, which Claude app has it, and how ChatGPT would run it (or why it can't be
/// copied).
#[derive(Debug, Clone, PartialEq)]
pub struct Other {
    pub name: String,
    pub from: &'static str,
    pub copy: Result<Prog, String>,
}

/// A setting's name that looks like a key, a password or a sign-in (never copied).
pub fn secret_name(k: &str) -> bool {
    let k = k.to_uppercase();
    ["TOKEN", "KEY", "SECRET", "PASSWORD", "PASSWD", "AUTH", "CREDENTIAL", "COOKIE", "SESSION", "BEARER"].iter().any(|w| k.contains(w))
}

fn plain_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// How ChatGPT would run one of Claude's connectors (its entry in Claude's own settings), or why Hearth won't copy it.
pub fn as_prog(name: &str, e: &Value) -> Result<Prog, String> {
    if !plain_name(name) {
        return Err("Its name has characters ChatGPT doesn't take: add it in ChatGPT's own settings".into());
    }
    let Some(o) = e.as_object() else { return Err("Claude's entry for it isn't one Hearth can read".into()) };
    if o.get("url").is_some() || matches!(o.get("type").and_then(Value::as_str), Some("http" | "sse" | "streamable-http")) {
        return Err("It's a web connector with its own sign-in: add it in ChatGPT's own settings".into());
    }
    let command = o.get("command").and_then(Value::as_str).filter(|c| !c.trim().is_empty()).ok_or("Claude's entry for it doesn't say what to run")?.to_string();
    let args = match o.get("args") {
        None => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().ok_or("Its arguments in Claude's settings aren't all text")?,
        Some(_) => return Err("Its arguments in Claude's settings aren't a list".into()),
    };
    let mut env = Vec::new();
    if let Some(m) = o.get("env") {
        let m = m.as_object().ok_or("Its settings in Claude's file aren't a list")?;
        for (k, v) in m {
            if secret_name(k) {
                return Err(format!("It uses a key or a sign-in ({k}), and Hearth never copies those: add it in ChatGPT's own settings"));
            }
            env.push((k.clone(), v.as_str().ok_or("Its settings in Claude's file aren't all text")?.to_string()));
        }
    }
    Ok(Prog { command, args, env })
}

/// Every connector the Claude app and Claude Code have on this PC, apart from Hearth Helper's own (read now).
pub fn claude_connectors() -> Vec<Other> {
    let mut out: Vec<Other> = Vec::new();
    for p in claude_setup::places() {
        let Ok(raw) = std::fs::read(&p.file) else { continue };
        let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(&raw) else { continue };
        let Some(Value::Object(servers)) = m.get("mcpServers") else { continue };
        for (name, e) in servers {
            if name == claude_setup::NAME || out.iter().any(|o| &o.name == name) {
                continue;
            }
            out.push(Other { name: name.clone(), from: p.name, copy: as_prog(name, e) });
        }
    }
    out
}

/// A TOML key, bare when it can be.
pub fn key(k: &str) -> String {
    if plain_name(k) {
        k.to_string()
    } else {
        toml_str(k)
    }
}

/// The lines Hearth writes for a copied connector.
pub fn server_block(name: &str, p: &Prog) -> String {
    let mut b = format!("[mcp_servers.{}]\ncommand = {}\nargs = [{}]\n", key(name), toml_str(&p.command), p.args.iter().map(|a| toml_str(a)).collect::<Vec<_>>().join(", "));
    if !p.env.is_empty() {
        b.push_str(&format!("\n[mcp_servers.{}.env]\n", key(name)));
        for (k, v) in &p.env {
            b.push_str(&format!("{} = {}\n", key(k), toml_str(v)));
        }
    }
    b
}

/// A connector in ChatGPT's file, read by what it means.
pub fn prog_of(v: &toml::Value) -> Option<Prog> {
    let t = v.as_table()?;
    let command = t.get("command")?.as_str()?.to_string();
    let args = match t.get("args") {
        None => Vec::new(),
        Some(a) => a.as_array()?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?,
    };
    let mut env = match t.get("env") {
        None => Vec::new(),
        Some(e) => e.as_table()?.iter().map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect::<Option<Vec<_>>>()?,
    };
    env.sort();
    Some(Prog { command, args, env })
}

fn sorted(mut p: Prog) -> Prog {
    p.env.sort();
    p
}

fn prog_of_record(v: &Value) -> Option<Prog> {
    let command = v.get("command")?.as_str()?.to_string();
    let args = v.get("args")?.as_array()?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?;
    let env = v.get("env")?.as_object()?.iter().map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect::<Option<Vec<_>>>()?;
    Some(sorted(Prog { command, args, env }))
}

// ------------------------------------------------------------------ ChatGPT's file, one table at a time

pub fn at<'a>(t: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Value> {
    let mut cur = t.get(path[0])?;
    for k in &path[1..] {
        cur = cur.as_table()?.get(*k)?;
    }
    Some(cur)
}

fn without(mut t: toml::Table, path: &[&str]) -> toml::Table {
    if path.len() == 1 {
        t.remove(path[0]);
        return t;
    }
    let empty = match t.get_mut(path[0]).and_then(|v| v.as_table_mut()) {
        Some(s) => {
            s.remove(path[1]);
            s.is_empty()
        }
        None => false,
    };
    if empty {
        t.remove(path[0]);
    }
    t
}

/// The file's new text with one of Hearth's tables put in (`block`) or taken out (None): every other line keeps its
/// bytes, and the new text must mean exactly what the old one did apart from that table.
pub fn put(old: &str, path: &[&str], block: Option<&str>) -> Result<String, String> {
    let before = parse(old).ok_or("ChatGPT's settings file isn't valid TOML, so Hearth left it alone")?;
    let (rest, _) = split_by(old, |parts: &[String]| parts.len() >= path.len() && path.iter().zip(parts.iter()).all(|(a, b)| *a == b.as_str()));
    let others = parse(&rest).ok_or("ChatGPT's settings file couldn't be taken apart safely, so Hearth left it alone")?;
    if at(&others, path).is_some() {
        return Err(format!("{} is written inside another table in ChatGPT's settings, so Hearth left it for you", path.join(".")));
    }
    let rest = rest.trim_end();
    let new = match (block, rest.is_empty()) {
        (Some(b), true) => b.to_string(),
        (Some(b), false) => format!("{rest}\n\n{b}"),
        (None, true) => String::new(),
        (None, false) => format!("{rest}\n"),
    };
    let after = parse(&new).ok_or("the new file wouldn't read back, so nothing was changed")?;
    if without(after.clone(), path) != without(before, path) {
        return Err("saving would have changed more of ChatGPT's settings than Hearth's part, so nothing was changed".into());
    }
    let meant = match block {
        Some(b) => {
            let want = parse(b).ok_or("Hearth's own lines didn't read back, so nothing was changed")?;
            at(&after, path) == at(&want, path) && at(&want, path).is_some()
        }
        None => at(&after, path).is_none(),
    };
    if !meant {
        return Err("the new file wouldn't say what Hearth meant, so nothing was changed".into());
    }
    Ok(new)
}

fn read_codex() -> Result<String, String> {
    match std::fs::read(codex_file()) {
        Ok(raw) => String::from_utf8(raw).map_err(|_| "ChatGPT's settings file isn't text, so Hearth left it alone".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("ChatGPT's settings file can't be read ({e}), so Hearth left it alone")),
    }
}

fn codex_meaning() -> Option<toml::Table> {
    read_codex().ok().and_then(|t| parse(&t))
}

/// Changes ChatGPT's file under the settings lock; if ChatGPT changed it meanwhile, nothing is written over it.
fn edit(change: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let path = codex_file();
    let old = read_codex()?;
    let new = change(&old)?;
    if new == old {
        return Ok(());
    }
    let saved = sf::update_text(&path, |cur| if cur == old { new.clone() } else { cur.to_string() }).map_err(|e| format!("couldn't be saved ({e}); nothing was changed"))?;
    if saved != new {
        return Err("ChatGPT changed its settings while Hearth was saving, so nothing was changed. Try again".into());
    }
    Ok(())
}

// ------------------------------------------------------------------ where it stands

/// Where one of Claude's connectors stands in ChatGPT: (state, words).
pub fn other_state(o: &Other, codex: Option<&toml::Table>, rec: &Map<String, Value>) -> (&'static str, String) {
    let copied = rec.get("copied").and_then(|c| c.get(&o.name)).and_then(prog_of_record);
    let there = codex.and_then(|t| at(t, &["mcp_servers", o.name.as_str()]));
    match (&o.copy, there) {
        (_, Some(v)) if copied.is_some() && prog_of(v) == copied => ("copied", format!("ChatGPT has it too, copied from {}", o.from)),
        (_, Some(_)) if copied.is_some() => ("changed", "Changed in ChatGPT's settings since Hearth copied it, so Hearth leaves it to you".into()),
        (_, Some(_)) => ("already", "ChatGPT has its own entry for it. Hearth leaves it as it is".into()),
        (Err(why), None) => ("can't copy", why.clone()),
        (Ok(_), None) => ("not copied", format!("{} has it; ChatGPT doesn't yet", o.from)),
    }
}

/// Network for Codex's own commands: (state, words).
pub fn network_state(codex: Option<&toml::Table>, rec: &Map<String, Value>) -> (&'static str, String) {
    let Some(t) = codex else { return ("unknown", "ChatGPT's settings can't be read, so Hearth can't say".into()) };
    let ours = rec.get("network").and_then(Value::as_bool) == Some(true);
    match at(t, &[NET]) {
        None => ("off", "Off: Codex's own commands can't reach the internet (gh, git push and downloads fail there)".into()),
        Some(v) if ours && is_our_net(v) => ("on", "On: Codex's own commands can reach the internet, like Claude Code's. They still can't become admin".into()),
        Some(v) if v.get("network_access").and_then(|x| x.as_bool()) == Some(true) => ("yours", "On, set in ChatGPT's own settings".into()),
        Some(_) => ("yours-off", "Off, set in ChatGPT's own settings. Hearth leaves it to you".into()),
    }
}

fn is_our_net(v: &toml::Value) -> bool {
    parse(NET_BLOCK).and_then(|t| at(&t, &[NET]).cloned()).as_ref() == Some(v)
}

/// The Codex CLI on this PC, if it's there (PATH, then the places its installers use).
pub fn codex_cli() -> Option<PathBuf> {
    let home = hearth_ui::paths::home();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend([home.join(".local/bin"), home.join(".npm-global/bin"), home.join(".bun/bin"), PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin")]);
    dirs.into_iter().map(|d| d.join("codex")).find(|p| p.is_file())
}

pub fn status() -> Value {
    let look = ai_setup::look(&CHATGPT);
    let codex = codex_meaning();
    let rec = record();
    let others: Vec<Value> = claude_connectors()
        .iter()
        .map(|o| {
            let (state, words) = other_state(o, codex.as_ref(), &rec);
            json!({"name": o.name, "from": o.from, "state": state, "words": words})
        })
        .collect();
    let (net, net_words) = network_state(codex.as_ref(), &rec);
    let installed = look.state != "not on this PC";
    let on = look.connected() && look.fix.is_none();
    let words = if !installed {
        "ChatGPT isn't on this PC. Install the ChatGPT app or Codex and open it once, then come back here".to_string()
    } else if on {
        "On: ChatGPT can use every one of Hearth Helper's tools, the same as Claude".to_string()
    } else {
        format!("Off: {}", ai_setup::words(&CHATGPT, &look))
    };
    json!({
        "installed": installed,
        "codex": codex_cli().is_some(),
        "on": on,
        "words": words,
        "helper": {"state": look.state, "words": ai_setup::words(&CHATGPT, &look), "fix": look.fix},
        "changes_allowed": tools::gate::changes_allowed(),
        "admin_without_asking": tools::command::without_asking(),
        "network": {"state": net, "words": net_words},
        "others": others,
        "file": codex_file().to_string_lossy(),
    })
}

// ------------------------------------------------------------------ on and off

pub fn on() -> Value {
    let mut did: Vec<String> = Vec::new();
    let r = ai_setup::set(&CHATGPT, true);
    did.push(r["next"].as_str().unwrap_or("").to_string());
    let look = ai_setup::look(&CHATGPT);
    if !(look.connected() && look.fix.is_none()) {
        return json!({"ok": false, "did": did, "status": status()});
    }
    match tools::gate::allow_changes(true) {
        Ok(()) => did.push("Let the helper change this PC is on. ChatGPT still asks you before each change, and admin commands still ask".into()),
        Err(e) => did.push(format!("Let the helper change this PC couldn't be turned on ({e}); ChatGPT can only look for now")),
    }
    let codex = codex_meaning();
    for o in claude_connectors() {
        let Ok(p) = &o.copy else { continue };
        if codex.as_ref().and_then(|t| at(t, &["mcp_servers", o.name.as_str()])).is_some() {
            continue;
        }
        let name = o.name.clone();
        let block = server_block(&name, p);
        match edit(|old| put(old, &["mcp_servers", name.as_str()], Some(&block))) {
            Ok(()) => {
                let entry = p.json();
                remember(|m| {
                    let c = m.entry("copied").or_insert_with(|| json!({}));
                    if let Some(c) = c.as_object_mut() {
                        c.insert(name.clone(), entry);
                    }
                });
                did.push(format!("Gave ChatGPT {name} too (from {})", o.from));
            }
            Err(e) => did.push(format!("{name}: {e}")),
        }
    }
    if codex.as_ref().map(|t| at(t, &[NET]).is_none()).unwrap_or(false) {
        match edit(|old| put(old, &[NET], Some(NET_BLOCK))) {
            Ok(()) => {
                remember(|m| {
                    m.insert("network".into(), json!(true));
                });
                did.push("Codex's own commands can reach the internet now (gh, git push, downloads), still in its sandbox".into());
            }
            Err(e) => did.push(format!("Network for Codex's commands: {e}")),
        }
    }
    did.push("Close and reopen ChatGPT (and any Codex window) so it sees all of this".into());
    json!({"ok": true, "did": did, "status": status()})
}

pub fn off() -> Value {
    let mut did: Vec<String> = Vec::new();
    let r = ai_setup::set(&CHATGPT, false);
    did.push(r["next"].as_str().unwrap_or("").to_string());
    let rec = record();
    let codex = codex_meaning();
    if let Some(Value::Object(copied)) = rec.get("copied") {
        for (name, entry) in copied {
            let now = codex.as_ref().and_then(|t| at(t, &["mcp_servers", name.as_str()])).and_then(prog_of);
            if now.is_some() && now == prog_of_record(entry) {
                match edit(|old| put(old, &["mcp_servers", name.as_str()], None)) {
                    Ok(()) => did.push(format!("Took {name} out of ChatGPT's settings")),
                    Err(e) => {
                        did.push(format!("{name}: {e}"));
                        continue;
                    }
                }
            } else if now.is_some() {
                did.push(format!("{name} was changed in ChatGPT's settings since Hearth copied it, so it stays"));
            }
            let n = name.clone();
            remember(|m| {
                if let Some(c) = m.get_mut("copied").and_then(|c| c.as_object_mut()) {
                    c.remove(&n);
                }
            });
        }
    }
    if rec.get("network").and_then(Value::as_bool) == Some(true) {
        let ours = codex.as_ref().and_then(|t| at(t, &[NET])).map(is_our_net).unwrap_or(false);
        let gone = if ours { edit(|old| put(old, &[NET], None)).map(|_| true) } else { Ok(false) };
        match gone {
            Ok(true) => did.push("Codex's own commands are back to no internet".into()),
            Ok(false) => {}
            Err(e) => did.push(format!("Network for Codex's commands: {e}")),
        }
        remember(|m| {
            m.remove("network");
        });
    }
    did.push("Let the helper change this PC stays as it is, since Claude uses it too: it's in Settings › Hearth Helper".into());
    json!({"ok": true, "did": did, "status": status()})
}

// ------------------------------------------------------------------ test

/// Starts the connector exactly as ChatGPT's settings say (its command, arguments and settings), introduces itself
/// the way Codex does, and asks for the tools and pc_facts. What ChatGPT would see, read now (red flag 18).
pub fn test() -> Value {
    let Some(t) = codex_meaning() else {
        return json!({"ok": false, "words": "ChatGPT's settings can't be read, so there's nothing to test. Turn it on first"});
    };
    let Some(p) = at(&t, &["mcp_servers", claude_setup::NAME]).and_then(prog_of) else {
        return json!({"ok": false, "words": "ChatGPT isn't connected to Hearth Helper yet. Turn on Let ChatGPT control this PC first"});
    };
    match handshake(&p, Duration::from_secs(60)) {
        Ok((tools, facts)) => json!({
            "ok": true,
            "tools": tools,
            "facts": facts,
            "words": format!("It works: Hearth Helper started the way ChatGPT starts it, offered {tools} tools and read this PC's facts"),
        }),
        Err(e) => json!({"ok": false, "words": format!("The test didn't work: {e}")}),
    }
}

/// The messages a test sends, one a line (what Codex sends first, then tools/list and pc_facts).
pub fn test_messages() -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex-mcp-client", "version": "hearth-test"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "pc_facts", "arguments": {}}}),
    ]
}

/// From the answers: how many tools, and pc_facts' text, or what went wrong.
pub fn read_answers(lines: &[Value]) -> Result<(usize, String), String> {
    let by = |id: i64| lines.iter().find(|v| v.get("id").and_then(Value::as_i64) == Some(id));
    let init = by(1).ok_or("the helper didn't answer ChatGPT's hello")?;
    if init.get("error").is_some() {
        return Err("the helper refused ChatGPT's hello".into());
    }
    let n = by(2).and_then(|v| v.pointer("/result/tools")).and_then(Value::as_array).map(|a| a.len()).ok_or("the helper didn't list its tools")?;
    let call = by(3).ok_or("pc_facts didn't answer")?;
    if call.pointer("/result/isError").and_then(Value::as_bool) == Some(true) || call.get("error").is_some() {
        return Err("pc_facts answered with an error".into());
    }
    let text = call.pointer("/result/content/0/text").and_then(Value::as_str).unwrap_or("").chars().take(600).collect();
    Ok((n, text))
}

fn handshake(p: &Prog, limit: Duration) -> Result<(usize, String), String> {
    let mut child = Command::new(&p.command)
        .args(&p.args)
        .envs(p.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("the helper couldn't be started ({e})"))?;
    let out = child.stdout.take().ok_or("the helper couldn't be started")?;
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });
    if let Some(mut stdin) = child.stdin.take() {
        for m in test_messages() {
            let _ = writeln!(stdin, "{m}");
        }
        let _ = stdin.flush();
        // kept open until the answers are in: the connector ends when its input does
        let end = Instant::now() + limit;
        let mut got: Vec<Value> = Vec::new();
        while !got.iter().any(|v| v.get("id").and_then(Value::as_i64) == Some(3)) {
            let left = end.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(v) => got.push(v),
                Err(_) => break,
            }
        }
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        return read_answers(&got);
    }
    let _ = child.kill();
    let _ = child.wait();
    Err("the helper couldn't be started".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("hearth-helper-gptctl-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(h.join(".codex")).unwrap();
        std::env::set_var("HOME", &h);
        h
    }

    #[test]
    fn claudes_program_connectors_are_copied_but_never_a_key_or_a_web_one() {
        let p = as_prog("o3de-bridge", &json!({"command": "python3", "args": ["/home/me/o3de-bridge/server.py"], "env": {"O3DE_PROJECT": "/home/me/Noclip"}})).unwrap();
        assert_eq!(p.args, vec!["/home/me/o3de-bridge/server.py".to_string()]);
        let b = server_block("o3de-bridge", &p);
        assert!(b.starts_with("[mcp_servers.o3de-bridge]\ncommand = \"python3\"\n"), "{b}");
        assert!(b.contains("[mcp_servers.o3de-bridge.env]\nO3DE_PROJECT = \"/home/me/Noclip\"\n"));
        assert_eq!(prog_of(at(&parse(&b).unwrap(), &["mcp_servers", "o3de-bridge"]).unwrap()), Some(p));
        // keys and sign-ins are never copied (Hearth never handles secrets)
        for k in ["GITHUB_TOKEN", "OPENAI_API_KEY", "client_secret", "Password", "AUTH_HEADER"] {
            let e = as_prog("x", &json!({"command": "x", "env": {k: "v"}})).unwrap_err();
            assert!(e.contains("never copies"), "{k}: {e}");
        }
        assert!(as_prog("web", &json!({"type": "http", "url": "https://example.com/mcp"})).unwrap_err().contains("web connector"));
        assert!(as_prog("bad name", &json!({"command": "x"})).is_err());
        assert!(as_prog("x", &json!({"args": ["a"]})).is_err());
        assert!(as_prog("x", &json!({"command": "x", "args": "a b"})).is_err());
    }

    #[test]
    fn a_table_is_put_in_and_taken_out_and_nothing_else_moves() {
        let theirs = "model = \"gpt-5.2-codex\"\n# mine\n[projects.\"/home/me/hearth-os\"]\ntrust_level = \"trusted\"\n";
        let with = put(theirs, &[NET], Some(NET_BLOCK)).unwrap();
        assert!(with.starts_with(theirs.trim_end()), "{with}");
        assert!(with.ends_with(NET_BLOCK));
        assert_eq!(put(&with, &[NET], None).unwrap(), theirs);
        let p = Prog { command: "hearth-mcp".into(), args: vec!["--project".into(), "/home/me/Noclip".into()], env: vec![] };
        let with = put(theirs, &["mcp_servers", "hearth-engine"], Some(&server_block("hearth-engine", &p))).unwrap();
        assert_eq!(put(&with, &["mcp_servers", "hearth-engine"], None).unwrap(), theirs);
        // the person's own sandbox settings written inline elsewhere are theirs
        let inline = "sandbox_workspace_write = { network_access = false }\n";
        assert!(put(inline, &[NET], Some(NET_BLOCK)).is_err());
        // a file that isn't TOML is never written over
        assert!(put("x = [", &[NET], Some(NET_BLOCK)).unwrap_err().contains("isn't valid TOML"));
    }

    #[test]
    fn where_each_part_stands_is_read_from_the_files() {
        let rec: Map<String, Value> = serde_json::from_value(json!({"copied": {"o3de-bridge": {"command": "python3", "args": ["s.py"], "env": {}}}, "network": true})).unwrap();
        let o = Other { name: "o3de-bridge".into(), from: "Claude Code", copy: as_prog("o3de-bridge", &json!({"command": "python3", "args": ["s.py"]})) };
        let p = o.copy.clone().unwrap();
        let file = format!("{}\n{}", server_block("o3de-bridge", &p), NET_BLOCK);
        let t = parse(&file).unwrap();
        assert_eq!(other_state(&o, Some(&t), &rec).0, "copied");
        assert_eq!(network_state(Some(&t), &rec).0, "on");
        // changed by hand since: the person's now
        let changed = parse(&server_block("o3de-bridge", &Prog { args: vec!["other.py".into()], ..p.clone() })).unwrap();
        assert_eq!(other_state(&o, Some(&changed), &rec).0, "changed");
        // the person's own entry, never recorded as Hearth's
        assert_eq!(other_state(&o, Some(&t), &Map::new()).0, "already");
        assert_eq!(other_state(&o, Some(&toml::Table::new()), &rec).0, "not copied");
        let keyed = Other { name: "gh".into(), from: "Claude Code", copy: Err("It uses a key".into()) };
        assert_eq!(other_state(&keyed, Some(&toml::Table::new()), &rec).0, "can't copy");
        assert_eq!(network_state(Some(&toml::Table::new()), &rec).0, "off");
        assert_eq!(network_state(Some(&t), &Map::new()).0, "yours");
        assert_eq!(network_state(Some(&parse("[sandbox_workspace_write]\nnetwork_access = false\n").unwrap()), &rec).0, "yours-off");
        assert_eq!(network_state(None, &rec).0, "unknown");
    }

    #[test]
    fn turning_it_on_and_off_gives_chatgpt_what_claude_has_and_takes_back_only_hearths_part() {
        let h = home("onoff");
        // Claude Code with the helper, an o3de bridge and a GitHub connector that needs a key
        std::fs::write(
            h.join(".claude.json"),
            r#"{"mcpServers": {"hearth-helper": {"command": "/bin/sh"}, "o3de-bridge": {"command": "python3", "args": ["/home/me/o3de-bridge/server.py"]}, "github": {"command": "gh-mcp", "env": {"GITHUB_TOKEN": "x"}}}}"#,
        )
        .unwrap();
        let f = h.join(".codex/config.toml");
        let theirs = "model = \"gpt-5.2-codex\"\n\n[mcp_servers.mine]\ncommand = \"npx\"\n";
        std::fs::write(&f, theirs).unwrap();
        let r = on();
        assert_eq!(r["ok"], true, "{r}");
        let s = &r["status"];
        assert_eq!(s["on"], true, "{s}");
        assert_eq!(s["changes_allowed"], true);
        assert_eq!(s["network"]["state"], "on");
        let state = |n: &str| s["others"].as_array().unwrap().iter().find(|o| o["name"] == n).unwrap()["state"].clone();
        assert_eq!(state("o3de-bridge"), "copied");
        assert_eq!(state("github"), "can't copy");
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with(theirs.trim_end()), "the person's lines stay first, byte for byte: {text}");
        assert!(!text.contains("GITHUB_TOKEN") && !text.contains("danger-full-access"));
        // turning it on again changes nothing
        on();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
        let r = off();
        assert_eq!(r["status"]["on"], false, "{r}");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), theirs, "only Hearth's part was taken out");
        assert_eq!(r["status"]["changes_allowed"], true, "Claude uses the same switch: off leaves it");
        // nothing to test while off
        assert_eq!(test()["ok"], false);
    }

    #[test]
    fn the_test_reads_what_chatgpt_would_see() {
        let lines = vec![
            json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "id": 2, "result": {"tools": [{"name": "pc_facts"}, {"name": "screenshot"}]}}),
            json!({"jsonrpc": "2.0", "id": 3, "result": {"content": [{"type": "text", "text": "{\"hearth\": \"1.18\"}"}], "isError": false}}),
        ];
        assert_eq!(read_answers(&lines).unwrap(), (2, "{\"hearth\": \"1.18\"}".to_string()));
        assert!(read_answers(&lines[..2]).unwrap_err().contains("pc_facts"));
        assert!(read_answers(&[]).is_err());
        // the test introduces itself as Codex does, so the helper writes ChatGPT's name (connector::ai_of_client)
        let hello = &test_messages()[0];
        assert_eq!(crate::connector::ai_of_client(hello.pointer("/params/clientInfo/name").unwrap().as_str().unwrap()), Some("ChatGPT"));
        // and against the real connector, in this process: every tool is offered and pc_facts answers
        let answers: Vec<Value> = test_messages().iter().filter_map(|m| crate::connector::answer(&m.to_string())).map(|a| serde_json::from_str(&a).unwrap()).collect();
        let (n, _) = read_answers(&answers).unwrap();
        assert!(n >= 20, "{n}");
    }
}
