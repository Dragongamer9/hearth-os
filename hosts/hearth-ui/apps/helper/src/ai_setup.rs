//! Lets ChatGPT (the ChatGPT desktop app and Codex share ~/.codex/config.toml) and Grok Build (~/.grok/config.toml) on
//! this PC use Hearth's tools, the same way Claude does (claude_setup.rs): `hearth-helper setup-chatgpt | setup-grok
//! [off|status]` (the owner, Dec 9, 2026: "Add Chat GPT and Grok Bot to the Hearth Helper the same way Claude is").
//! Only Hearth's own two tables ([mcp_servers.hearth-helper] and its .env) are ever added or removed; every other line
//! stays as it is, a file that can't be read is never written over, and "connected" is read from the file each time.
//! Grok Bot (the cloud agent) can't reach a program on this PC, so it isn't offered: only Grok Build, which runs here.

use hearth_ui::settings_file as sf;
use serde_json::{json, Value};
use std::path::PathBuf;

const HEAD: &str = "[mcp_servers.hearth-helper]";

pub struct Ai {
    pub id: &'static str,
    pub name: &'static str,
    /// Its folder (the app is on this PC when it's there) and its settings file in it.
    pub dir: &'static str,
}

pub const CHATGPT: Ai = Ai { id: "chatgpt", name: "ChatGPT", dir: ".codex" };
pub const GROK: Ai = Ai { id: "grok", name: "Grok", dir: ".grok" };

fn file(ai: &Ai) -> PathBuf {
    hearth_ui::paths::home().join(ai.dir).join("config.toml")
}

/// The lines Hearth writes: how the app starts the connector, and who it says is asking.
pub fn block(ai: &Ai) -> String {
    format!(
        "{HEAD}\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"exec \\\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)\\\" connector\"]\n\n[mcp_servers.hearth-helper.env]\nHEARTH_HELPER_AI = \"{}\"\n",
        ai.name
    )
}

fn ours(header: &str) -> bool {
    let h = header.trim().replace('"', "");
    h == HEAD || h.starts_with("[mcp_servers.hearth-helper.")
}

/// The text without Hearth's tables, and those tables' own lines (empty when there were none).
pub fn split(text: &str) -> (String, String) {
    let (mut rest, mut mine, mut inside) = (String::new(), String::new(), false);
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            inside = ours(line);
        }
        let to = if inside { &mut mine } else { &mut rest };
        to.push_str(line);
        to.push('\n');
    }
    (rest, mine)
}

fn squeezed(s: &str) -> String {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Where the app stands, read from its file now: "not on this PC", "unreadable", "not connected", "different",
/// "connected".
pub fn standing(ai: &Ai) -> &'static str {
    let f = file(ai);
    if !f.parent().map(|d| d.is_dir()).unwrap_or(false) {
        return "not on this PC";
    }
    let text = match std::fs::read(&f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return "not connected",
        Err(_) => return "unreadable",
        Ok(raw) => match String::from_utf8(raw) {
            Ok(t) => t,
            Err(_) => return "unreadable",
        },
    };
    let (rest, mine) = split(&text);
    // Hearth's name somewhere it didn't write it (an inline table, say): not Hearth's to rewrite
    if rest.contains("hearth-helper") {
        return "unreadable";
    }
    if mine.is_empty() {
        "not connected"
    } else if squeezed(&mine) == squeezed(&block(ai)) {
        "connected"
    } else {
        "different"
    }
}

pub fn status(ai: &Ai) -> Value {
    let s = standing(ai);
    json!({"apps": [{"app": ai.name, "installed": s != "not on this PC", "connected": s == "connected", "state": s, "file": file(ai).to_string_lossy()}]})
}

/// Connects or disconnects it; says what happened, read back from the file, and what to do next.
pub fn set(ai: &Ai, on: bool) -> Value {
    let before = standing(ai);
    let did = match (before, on) {
        ("not on this PC", _) => format!("{} isn't on this PC. Install it, open it once, then run this again.", ai.name),
        ("unreadable", _) => "its settings file can't be read, so Hearth left it alone".to_string(),
        ("connected", true) => "already connected".to_string(),
        ("not connected", false) => "wasn't connected".to_string(),
        _ => {
            let add = block(ai);
            let r = sf::update_text(&file(ai), |old| {
                let (rest, _) = split(old);
                let rest = rest.trim_end();
                match (on, rest.is_empty()) {
                    (true, true) => add.clone(),
                    (true, false) => format!("{rest}\n\n{add}"),
                    (false, true) => String::new(),
                    (false, false) => format!("{rest}\n"),
                }
            });
            match r {
                Err(e) => format!("couldn't be saved ({e}); nothing was changed"),
                Ok(_) => match (standing(ai), on) {
                    ("connected", true) => format!("connected. Close and reopen {} so it sees Hearth's tools. It can look right away; to let it change things: hearth-helper allow on", ai.name),
                    ("not connected", false) => format!("disconnected. Close and reopen {}.", ai.name),
                    (s, _) => format!("it was saved, but the file says: {s}"),
                },
            }
        }
    };
    json!({"apps": [{"app": ai.name, "result": did, "connected": standing(ai) == "connected"}]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_hearths_own_tables_are_added_and_taken_out() {
        let theirs = "model = \"gpt\"\n\n[mcp_servers.files]\ncommand = \"npx\"\n\n[other]\nx = 1\n";
        let (rest, mine) = split(theirs);
        assert_eq!(rest, theirs);
        assert!(mine.is_empty());
        let with = format!("{}\n\n{}", theirs.trim_end(), block(&CHATGPT));
        let (rest, mine) = split(&with);
        assert_eq!(rest.trim_end(), theirs.trim_end(), "the person's own lines stay");
        assert_eq!(squeezed(&mine), squeezed(&block(&CHATGPT)));
        assert!(block(&GROK).contains("HEARTH_HELPER_AI = \"Grok\""));
        // a table after Hearth's stays the person's
        let mid = format!("{}\n[after]\ny = 2\n", block(&CHATGPT));
        let (rest, _) = split(&mid);
        assert_eq!(rest, "[after]\ny = 2\n");
        // the quoted spelling of the same table is Hearth's too
        assert!(ours("[mcp_servers.\"hearth-helper\"]") && ours("[mcp_servers.hearth-helper.env]") && !ours("[mcp_servers.hearth-helper-two]"));
    }
}
