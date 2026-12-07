//! Everything the helper can look at or change is one named tool, with plain words for what it does (an AI is shown
//! exactly these; so is the person, before a change). The reading tools change nothing, ever: `changes` is false and
//! a test holds them to it by name. The changing tools come next (docs/HELPER.md, step 3), behind "Ask me first".

pub mod look;

use serde_json::Value;

/// One thing the helper can do.
pub struct Tool {
    /// Its name for the AI (lowercase, underscores).
    pub name: &'static str,
    /// What it does, in plain words.
    pub words: &'static str,
    /// Does it change anything on the PC? Reading tools: false.
    pub changes: bool,
    /// What it's given: (name, what it is, must it be there).
    pub takes: &'static [(&'static str, &'static str, bool)],
    pub run: fn(&Value) -> Result<Value, String>,
}

/// Every tool there is.
pub fn all() -> Vec<Tool> {
    vec![
        Tool { name: "pc_facts", words: "What this PC is: its Linux, kernel, memory, processor and Hearth version.", changes: false, takes: &[], run: look::pc_facts },
        Tool { name: "graphics", words: "This PC's graphics cards and the driver each one uses.", changes: false, takes: &[], run: look::graphics },
        Tool { name: "free_space", words: "How much room is left on the disks Hearth and the games are on.", changes: false, takes: &[], run: look::free_space },
        Tool {
            name: "steam_games",
            words: "The Steam games on this PC: each one's id, name, the Proton it's set to and the Proton it last ran with. Give part of a name to narrow it.",
            changes: false,
            takes: &[("name", "part of the game's name (any case); leave out for every game", false)],
            run: look::steam_games,
        },
        Tool {
            name: "hearth_log",
            words: "The end of Hearth's own log, where its apps write what went wrong. Give a word to keep only the lines that have it.",
            changes: false,
            takes: &[("has", "only lines with this word (any case)", false), ("lines", "how many of the last lines, up to 400 (80 when left out)", false)],
            run: look::hearth_log,
        },
    ]
}

/// The tool with this name.
pub fn find(name: &str) -> Option<Tool> {
    all().into_iter().find(|t| t.name == name)
}

/// The list as an AI's connector wants it: name, description and the shape of what it takes (JSON Schema).
pub fn listed() -> Value {
    Value::Array(
        all()
            .iter()
            .map(|t| {
                let mut props = serde_json::Map::new();
                let mut must = Vec::new();
                for (name, what, required) in t.takes {
                    let kind = if *name == "lines" { "integer" } else { "string" };
                    props.insert(name.to_string(), serde_json::json!({"type": kind, "description": what}));
                    if *required {
                        must.push(Value::String(name.to_string()));
                    }
                }
                serde_json::json!({
                    "name": t.name,
                    "description": t.words,
                    "changes": t.changes,
                    "inputSchema": {"type": "object", "properties": props, "required": must},
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_own_name_and_says_what_it_does() {
        let tools = all();
        let mut names: Vec<&str> = tools.iter().map(|t| t.name).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "two tools share a name");
        for t in &tools {
            assert!(t.name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{}", t.name);
            assert!(t.words.len() > 20 && t.words.ends_with('.'), "{}: say what it does, as a sentence", t.name);
        }
    }

    #[test]
    fn the_looking_tools_change_nothing() {
        // These five only read. A tool that changes something must say so (and goes through Ask first and the journal).
        for name in ["pc_facts", "graphics", "free_space", "steam_games", "hearth_log"] {
            let t = find(name).unwrap_or_else(|| panic!("{name} is gone"));
            assert!(!t.changes, "{name} is a looking tool");
        }
        assert!(all().iter().all(|t| !t.changes), "no changing tool exists yet: add it to docs/HELPER.md's step 3 with Ask first and the journal");
    }

    #[test]
    fn the_list_for_a_connector_has_each_tools_shape() {
        let l = listed();
        let a = l.as_array().unwrap();
        assert_eq!(a.len(), all().len());
        let games = a.iter().find(|t| t["name"] == "steam_games").unwrap();
        assert_eq!(games["inputSchema"]["type"], "object");
        assert_eq!(games["inputSchema"]["properties"]["name"]["type"], "string");
        assert_eq!(games["inputSchema"]["required"].as_array().unwrap().len(), 0);
        let log = a.iter().find(|t| t["name"] == "hearth_log").unwrap();
        assert_eq!(log["inputSchema"]["properties"]["lines"]["type"], "integer");
    }

    #[test]
    fn the_looking_tools_answer_on_any_pc() {
        // No Steam, no log, no graphics card (a build machine): each still answers, saying what it found.
        for t in all() {
            let r = (t.run)(&serde_json::json!({}));
            assert!(r.is_ok(), "{} failed with nothing to look at: {:?}", t.name, r.err());
        }
    }
}
