//! Lets the Claude app and Claude Code on this PC use Hearth's tools: adds Hearth's connector to their own settings
//! (`hearth-helper setup-claude`), and takes it out again (`hearth-helper setup-claude off`). Only the one entry
//! named "hearth-helper" is ever added, changed or removed; everything else in those files stays as it is, a file
//! that can't be read is never written over (red flag 9), and "connected" is always read from the file, never
//! remembered (red flag 18).
//!
//! The entry asks the Hearth Store's own starter where the helper is each time (`hearth-part path`), never a version's
//! folder, so a Helper update never leaves Claude pointing at a folder that's gone (what broke PC Remote Play on
//! Dec 7). It asks for the path and starts the helper itself, not `hearth-part run`: that one counts a program that
//! ends quickly as a failed update, and an AI app may well start and stop a connector within a second.

use hearth_ui::settings_file as sf;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// The entry's name in an app's list of connectors.
pub const NAME: &str = "hearth-helper";
pub const STARTER: &str = "/usr/libexec/hearth/hearth-part";
pub const BUILT_IN: &str = "/usr/libexec/hearth/apps/hearth-helper";

/// An app of Claude's that can use connectors on this PC.
pub struct Place {
    /// Its name in plain words.
    pub name: &'static str,
    /// Its settings file.
    pub file: PathBuf,
    /// Is the app on this PC (for this person)?
    pub installed: bool,
}

pub fn places() -> Vec<Place> {
    let home = hearth_ui::paths::home();
    let app = home.join(".config/Claude");
    let code = home.join(".claude.json");
    vec![
        Place { name: "the Claude app", file: app.join("claude_desktop_config.json"), installed: app.is_dir() },
        Place { name: "Claude Code", installed: code.is_file() || home.join(".claude").is_dir(), file: code },
    ]
}

/// What Hearth writes: how the app starts the connector, and who it says is asking (for What the helper changed).
pub fn entry() -> Value {
    json!({
        "type": "stdio",
        "command": "/bin/sh",
        "args": ["-c", format!("exec \"$({STARTER} path {NAME} {BUILT_IN})\" connector")],
        "env": {"HEARTH_HELPER_AI": "Claude"},
    })
}

/// Where one app stands, read from its file now.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    NotInstalled,
    /// Its settings file can't be read, so Hearth won't touch it.
    Unreadable,
    NotConnected,
    /// Hearth's entry is there but isn't what this version writes (an older Hearth's, or edited by hand).
    Different,
    Connected,
}

pub fn standing(p: &Place) -> Standing {
    if !p.installed {
        return Standing::NotInstalled;
    }
    // Read plainly: this is another app's file, so a damaged one is only reported, never repaired or moved by Hearth.
    let m = match std::fs::read(&p.file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Standing::NotConnected,
        Err(_) => return Standing::Unreadable,
        Ok(raw) => match serde_json::from_slice::<Value>(&raw) {
            Ok(Value::Object(m)) => m,
            _ => return Standing::Unreadable,
        },
    };
    match m.get("mcpServers") {
        None => Standing::NotConnected,
        Some(Value::Object(s)) => match s.get(NAME) {
            None => Standing::NotConnected,
            Some(e) if *e == entry() => Standing::Connected,
            Some(_) => Standing::Different,
        },
        // "mcpServers" is there but isn't a list of connectors: not ours to rewrite
        Some(_) => Standing::Unreadable,
    }
}

/// Where an app stands, in plain words.
pub fn words(s: &Standing) -> &'static str {
    match s {
        Standing::NotInstalled => "not on this PC",
        Standing::Unreadable => "its settings file can't be read, so Hearth left it alone",
        Standing::NotConnected => "not connected",
        Standing::Different => "connected by an older Hearth (run setup-claude again to bring it up to date)",
        Standing::Connected => "connected",
    }
}

/// Every app and where it stands, as JSON.
pub fn status() -> Value {
    let list: Vec<Value> = places()
        .iter()
        .map(|p| {
            let s = standing(p);
            json!({"app": p.name, "installed": p.installed, "connected": s == Standing::Connected, "state": words(&s), "file": p.file.to_string_lossy()})
        })
        .collect();
    json!({"apps": list})
}

fn change(p: &Place, on: bool) -> Result<(), String> {
    if let Some(d) = p.file.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    sf::update_json(&p.file, |m| {
        let empty = {
            let servers = m.entry("mcpServers").or_insert_with(|| Value::Object(Map::new()));
            let Value::Object(s) = servers else { return };
            if on {
                s.insert(NAME.into(), entry());
            } else {
                s.remove(NAME);
            }
            s.is_empty()
        };
        // taking ours out of a list that only had ours leaves the file as it was before Hearth
        if !on && empty {
            m.remove("mcpServers");
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Connects (or disconnects) every app that's installed and whose file can be read; says what happened to each, and
/// what to do next. Never an error for an app that isn't there.
pub fn set(on: bool) -> Value {
    let mut out = Vec::new();
    let mut any = false;
    for p in places() {
        let before = standing(&p);
        let did = match (&before, on) {
            (Standing::NotInstalled, _) => "not on this PC".to_string(),
            (Standing::Unreadable, _) => words(&before).to_string(),
            (Standing::Connected, true) => "already connected".to_string(),
            (Standing::NotConnected, false) => "wasn't connected".to_string(),
            _ => match change(&p, on) {
                Err(e) => format!("couldn't be saved ({e}); nothing was changed"),
                Ok(()) => {
                    // read back, never assumed
                    let after = standing(&p);
                    let want = if on { Standing::Connected } else { Standing::NotConnected };
                    if after == want {
                        any = true;
                        if on { "connected".to_string() } else { "disconnected".to_string() }
                    } else {
                        format!("it was saved, but the file says: {}", words(&after))
                    }
                }
            },
        };
        out.push(json!({"app": p.name, "result": did, "connected": standing(&p) == Standing::Connected}));
    }
    let installed = places().iter().any(|p| p.installed);
    let next = if !installed {
        "Neither the Claude app nor Claude Code is on this PC. Install one, open it once, then run this again."
    } else if any && on {
        "Close and reopen Claude so it sees Hearth's tools. It can look right away; to let it change things: hearth-helper allow on"
    } else if any {
        "Close and reopen Claude so it lets go of Hearth's tools."
    } else {
        "Nothing needed changing."
    };
    json!({"apps": out, "next": next})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home folder of its own (the tests run one at a time: the home folder is the process's own).
    fn fake_home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("hearth-helper-claude-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        home
    }

    fn json_of(p: &std::path::Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn with_no_claude_on_the_pc_nothing_is_made_and_it_says_what_to_do() {
        let home = fake_home("none");
        let r = set(true);
        assert!(r["next"].as_str().unwrap().contains("Install one"), "{r}");
        assert!(!home.join(".config/Claude").exists() && !home.join(".claude.json").exists(), "no files made for apps that aren't there");
        assert_eq!(status()["apps"][0]["installed"], false);
    }

    #[test]
    fn it_adds_only_its_own_entry_and_takes_only_that_out_again() {
        let home = fake_home("both");
        std::fs::create_dir_all(home.join(".config/Claude")).unwrap();
        let app = home.join(".config/Claude/claude_desktop_config.json");
        std::fs::write(&app, r#"{"mcpServers": {"files": {"command": "npx", "args": ["x"]}}, "theme": "dark"}"#).unwrap();
        let code = home.join(".claude.json");
        std::fs::write(&code, r#"{"numStartups": 12, "projects": {"/home/x": {"allowedTools": []}}}"#).unwrap();

        let r = set(true);
        assert_eq!(r["apps"][0]["result"], "connected", "{r}");
        assert_eq!(r["apps"][1]["result"], "connected", "{r}");
        assert!(r["next"].as_str().unwrap().contains("reopen Claude"));
        let a = json_of(&app);
        assert_eq!(a["mcpServers"]["files"]["command"], "npx", "the person's own connector stays");
        assert_eq!(a["theme"], "dark");
        assert_eq!(a["mcpServers"][NAME], entry());
        assert_eq!(a["mcpServers"][NAME]["command"], "/bin/sh");
        assert_eq!(a["mcpServers"][NAME]["args"], json!(["-c", "exec \"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)\" connector"]), "found through the Store's starter each time, never a version's folder");
        let c = json_of(&code);
        assert_eq!(c["numStartups"], 12);
        assert_eq!(c["projects"]["/home/x"]["allowedTools"], json!([]));
        assert_eq!(c["mcpServers"][NAME]["env"]["HEARTH_HELPER_AI"], "Claude");
        assert_eq!(set(true)["apps"][0]["result"], "already connected");
        assert_eq!(status()["apps"][1]["connected"], true);

        let r = set(false);
        assert_eq!(r["apps"][0]["result"], "disconnected", "{r}");
        let a = json_of(&app);
        assert!(a["mcpServers"].get(NAME).is_none());
        assert_eq!(a["mcpServers"]["files"]["command"], "npx");
        assert_eq!(json_of(&code), serde_json::from_str::<Value>(r#"{"numStartups": 12, "projects": {"/home/x": {"allowedTools": []}}}"#).unwrap(), "Claude Code's file is what it was");
        assert_eq!(set(false)["apps"][0]["result"], "wasn't connected");
    }

    #[test]
    fn a_settings_file_it_cant_read_is_left_exactly_as_it_is() {
        let home = fake_home("broken");
        std::fs::create_dir_all(home.join(".config/Claude")).unwrap();
        let app = home.join(".config/Claude/claude_desktop_config.json");
        std::fs::write(&app, "{ this isn't json").unwrap();
        let code = home.join(".claude.json");
        std::fs::write(&code, r#"{"mcpServers": "not a list"}"#).unwrap();
        let r = set(true);
        assert!(r["apps"][0]["result"].as_str().unwrap().contains("can't be read"), "{r}");
        assert!(r["apps"][1]["result"].as_str().unwrap().contains("can't be read"), "{r}");
        assert_eq!(std::fs::read_to_string(&app).unwrap(), "{ this isn't json");
        assert_eq!(std::fs::read_to_string(&code).unwrap(), r#"{"mcpServers": "not a list"}"#);
        let left: Vec<String> = std::fs::read_dir(home.join(".config/Claude")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, vec!["claude_desktop_config.json".to_string()], "no copies or notes left beside Claude's file");
        assert_eq!(r["next"], "Nothing needed changing.");
    }

    #[test]
    fn an_older_hearths_entry_is_brought_up_to_date() {
        let home = fake_home("older");
        std::fs::create_dir_all(home.join(".config/Claude")).unwrap();
        let app = home.join(".config/Claude/claude_desktop_config.json");
        std::fs::write(&app, r#"{"mcpServers": {"hearth-helper": {"command": "/home/x/.local/share/hearth/parts/hearth-helper/1.18.1/hearth-helper", "args": ["connector"]}}}"#).unwrap();
        assert_eq!(standing(&places()[0]), Standing::Different);
        assert_eq!(set(true)["apps"][0]["result"], "connected");
        assert_eq!(json_of(&app)["mcpServers"][NAME], entry());
    }

    #[test]
    fn the_claude_app_with_no_settings_file_yet_gets_one() {
        let home = fake_home("fresh");
        std::fs::create_dir_all(home.join(".config/Claude")).unwrap();
        assert_eq!(set(true)["apps"][0]["result"], "connected");
        assert_eq!(json_of(&home.join(".config/Claude/claude_desktop_config.json"))["mcpServers"][NAME], entry());
    }
}
