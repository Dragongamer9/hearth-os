//! Everything the helper can look at or change is one named tool, with plain words for what it does (an AI is shown
//! exactly these; so is the person, before a change). The reading tools change nothing, ever: `changes` is false and
//! a test holds them to it by name. A changing tool also has a plan (what it would do, in plain words with the old
//! value, and how to take it back), is only ever run through [`make_change`] (written in the journal BEFORE it's
//! made), and only when the person has allowed changes ([`gate`]).

pub mod ask;
pub mod change;
pub mod command;
pub mod desk;
pub mod files;
pub mod screen;
pub mod session;
pub mod gate;
pub mod look;
pub mod power;
pub mod report;

use crate::journal::{self, Change, Outcome, Undo};
use serde_json::{json, Value};

/// What a changing tool would do, worked out without doing it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// In plain words, with what's there now: "Elden Ring: Proton 8.0-5 → Proton 10".
    pub what: String,
    /// How to take it back.
    pub undo: Undo,
}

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
    /// A changing tool's plan (None for a looking tool).
    pub plan: Option<fn(&Value) -> Result<Plan, String>>,
}

/// Every tool there is.
pub fn all() -> Vec<Tool> {
    vec![
        Tool { name: "pc_facts", words: "What this PC is: its Linux, kernel, memory, processor and Hearth version.", changes: false, takes: &[], run: look::pc_facts, plan: None },
        Tool { name: "graphics", words: "This PC's graphics cards and the driver each one uses.", changes: false, takes: &[], run: look::graphics, plan: None },
        Tool { name: "free_space", words: "How much room is left on the disks Hearth and the games are on.", changes: false, takes: &[], run: look::free_space, plan: None },
        Tool {
            name: "steam_games",
            words: "The Steam games on this PC: each one's id, name, the Proton it's set to, the Proton it last ran with and its launch options. Give part of a name to narrow it.",
            changes: false,
            takes: &[("name", "part of the game's name (any case); leave out for every game", false)],
            run: look::steam_games,
            plan: None,
        },
        Tool {
            name: "hearth_log",
            words: "The end of Hearth's own log, where its apps write what went wrong. Give a word to keep only the lines that have it.",
            changes: false,
            takes: &[("has", "only lines with this word (any case)", false), ("lines", "how many of the last lines, up to 400 (80 when left out)", false)],
            run: look::hearth_log,
            plan: None,
        },
        Tool {
            name: "list_dir",
            words: "What's in a folder on this PC: each name, whether it's a file, a folder or a link, its size and when it changed. Never the folders where passwords, keys or sign-ins are kept.",
            changes: false,
            takes: &[("path", "the folder's full path (/… or ~/…)", true)],
            run: files::list_dir,
            plan: None,
        },
        Tool {
            name: "read_file",
            words: "The text of a file on this PC (the first 200,000 characters, or the last with part = end). Never a file where passwords, keys or sign-ins are kept, and not a file that isn't text.",
            changes: false,
            takes: &[("path", "the file's full path (/… or ~/…)", true), ("part", "\"end\" for the end of a long file; left out: the start", false)],
            run: files::read_file,
            plan: None,
        },
        Tool {
            name: "job_status",
            words: "How a background job started by run_command is going: running, finished or stopped, its exit code, and the end of what it printed.",
            changes: false,
            takes: &[("job", "the job id run_command gave", true)],
            run: command::job_status,
            plan: None,
        },
        Tool {
            name: "screenshot",
            words: "A picture of the whole screen as it is now (Desktop Mode), so an AI can see what the person sees. Click and scroll take places in this picture.",
            changes: false,
            takes: &[],
            run: screen::screenshot,
            plan: None,
        },
        Tool {
            name: "list_windows",
            words: "The windows that are open on the desktop: each one's title and app, which is in front, which are minimized.",
            changes: false,
            takes: &[],
            run: screen::list_windows,
            plan: None,
        },
        Tool {
            name: "screens",
            words: "The screens on this PC as Hearth sees them: each one's size, refresh rate, scale and place, which is the main screen, which is a cooler's little screen, and what's saved for each. Use this, never kscreen-doctor or xrandr.",
            changes: false,
            takes: &[],
            run: screen::screens,
            plan: None,
        },
        Tool {
            name: "steam_set_proton",
            words: "Sets which Proton one Steam game runs with (only that game). Steam must be closed. Changes this PC: it's written in What the helper changed and can be undone.",
            changes: true,
            takes: &[
                ("app", "the game's Steam id (from steam_games)", true),
                ("tool", "Steam's name for the Proton, like proton_10 or proton_experimental; \"default\" for Steam's own pick", true),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: change::steam_set_proton,
            plan: Some(change::steam_set_proton_plan),
        },
        Tool {
            name: "steam_set_launch_options",
            words: "Sets one Steam game's launch options (only that game, for the person who used Steam last). Steam must be closed. Changes this PC: it's written in What the helper changed and can be undone.",
            changes: true,
            takes: &[
                ("app", "the game's Steam id (from steam_games)", true),
                ("options", "the whole line as typed in Steam, like PROTON_LOG=1 %command%; \"\" for none", true),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: change::steam_set_launch_options,
            plan: Some(change::steam_set_launch_options_plan),
        },
        Tool {
            name: "run_command",
            words: "Runs one shell command on this PC as the person, in their home folder, and gives back what it printed. For what has no tool of its own. Admin goes through admin_command and restarting through power; what touches how the PC starts or a disk's partitions is asked about first: this tool says what to ask the person in the chat, and runs only after their yes. Changes this PC: it's written in What the helper changed, and a command can't be undone.",
            changes: true,
            takes: &[
                ("command", "the command, as typed in a terminal", true),
                ("seconds", "how long it may run before it's stopped, 1 to 3600 (30 when left out)", false),
                ("background", "true for what takes longer: it starts, gives a job id at once and keeps running (job_status, job_stop)", false),
                ("confirm", "only after this tool asked for the person's yes: the code it gave, once they have said yes in the chat", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: command::run_command,
            plan: Some(command::run_command_plan),
        },
        Tool {
            name: "admin_command",
            words: "Runs one shell command on this PC as admin (root): installing a system package, a system service, a file outside the home folder. Unless the person turned on Admin work without asking on this PC, Hearth's own password window asks them at the PC; the AI never sees a password and must never ask for one. What touches how the PC starts or a disk's partitions is also asked about first in the chat. Changes this PC: it's written in What the helper changed, and a command can't be undone.",
            changes: true,
            takes: &[
                ("command", "the command, as typed in a root terminal (no sudo in front)", true),
                ("seconds", "how long it may run, password typing included, 1 to 3600 (120 when left out)", false),
                ("confirm", "only after this tool asked for the person's yes: the code it gave, once they have said yes in the chat", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: command::admin_command,
            plan: Some(command::admin_command_plan),
        },
        Tool {
            name: "power",
            words: "Restarts this PC, shuts it down, signs out of the desktop or puts it to sleep, five seconds after answering. Say so to the person first: what isn't saved in open apps is lost. Changes this PC: it's written in What the helper changed, and it can't be undone.",
            changes: true,
            takes: &[("do", "restart, shut_down, sign_out or sleep", true), ("why", "what the person asked for, in their own words", true)],
            run: power::power,
            plan: Some(power::power_plan),
        },
        Tool {
            name: "report_bug",
            words: "Sends a bug report to Hearth's developer, with Hearth's logs (personal details taken out, the same as Send logs), and gives back a code to tell the person. For a bug in Hearth itself that should be fixed for everyone, once it's understood. Changes this PC: it's written in What the helper changed, and a sent report can't be undone.",
            changes: true,
            takes: &[
                ("app", "the app or part of Hearth the bug is in (Mod Manager, Hearth Store, Mantel...)", true),
                ("happened", "what went wrong, with the exact error line and where it was seen", true),
                ("steps", "how to make it happen again", false),
                ("tried", "what was tried and what that did", false),
                ("fix", "what would fix it, if known", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: report::report_bug,
            plan: Some(report::report_bug_plan),
        },
        Tool {
            name: "job_stop",
            words: "Stops a background job started by run_command, with everything it started. Changes this PC: it's written in What the helper changed, and a stopped job can't be undone.",
            changes: true,
            takes: &[("job", "the job id run_command gave", true), ("why", "what the person asked for, in their own words", true)],
            run: command::job_stop,
            plan: Some(command::job_stop_plan),
        },
        Tool {
            name: "click",
            words: "Clicks at a place on the screen, as the person's mouse would: x and y are in the last screenshot's own pixels. Changes this PC: it's written in What the helper changed, and a click can't be undone.",
            changes: true,
            takes: &[
                ("x", "how far from the left of the last screenshot, in its pixels", true),
                ("y", "how far from the top of the last screenshot, in its pixels", true),
                ("button", "left (when left out), right or middle", false),
                ("double", "true for a double click", false),
                ("on", "what is being clicked, in a few words (for the list of what was done)", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: screen::click,
            plan: Some(screen::click_plan),
        },
        Tool {
            name: "scroll",
            words: "Turns the mouse wheel at a place on the screen (x and y in the last screenshot's pixels). Changes this PC: it's written in What the helper changed, and scrolling can't be undone.",
            changes: true,
            takes: &[
                ("x", "how far from the left of the last screenshot, in its pixels", true),
                ("y", "how far from the top of the last screenshot, in its pixels", true),
                ("direction", "up, down, left or right", true),
                ("amount", "how many notches, 1 to 50 (3 when left out)", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: screen::scroll,
            plan: Some(screen::scroll_plan),
        },
        Tool {
            name: "type_text",
            words: "Types text into whatever has the keyboard, as the person's keyboard would. Never a password or a card number. Changes this PC: it's written in What the helper changed, and typed text can't be undone.",
            changes: true,
            takes: &[("text", "the text to type", true), ("why", "what the person asked for, in their own words", true)],
            run: screen::type_text,
            plan: Some(screen::type_text_plan),
        },
        Tool {
            name: "press_keys",
            words: "Presses a key or a combination, like Enter, Esc, ctrl+s or alt+F4. Changes this PC: it's written in What the helper changed, and a key press can't be undone.",
            changes: true,
            takes: &[("keys", "the key, with any held keys before it joined by +: Enter, ctrl+s, ctrl+shift+t, alt+F4", true), ("why", "what the person asked for, in their own words", true)],
            run: screen::press_keys,
            plan: Some(screen::press_keys_plan),
        },
        Tool {
            name: "window_do",
            words: "Brings a window to the front, closes it, minimizes it, maximizes it or restores it, by its exact title from list_windows. Changes this PC: it's written in What the helper changed; a window is put back by hand.",
            changes: true,
            takes: &[("title", "the window's title, exactly as list_windows gives it", true), ("do", "front, close, minimize, maximize or restore", true), ("why", "what the person asked for, in their own words", true)],
            run: screen::window_do,
            plan: Some(screen::window_do_plan),
        },
        Tool {
            name: "open_app",
            words: "Opens an app on the person's desktop, the way the app menu would: by the name people see (Mod Manager), its menu entry (hearth-mods) or a program's name. Changes this PC: it's written in What the helper changed; an opened app is closed by hand.",
            changes: true,
            takes: &[
                ("app", "the app's name, like Mod Manager, hearth-mods or org.mozilla.firefox", true),
                ("args", "anything to add after it, as typed in a terminal (like --game 377160 --page conversions)", false),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: session::open_app,
            plan: Some(session::open_app_plan),
        },
        Tool {
            name: "write_file",
            words: "Writes a whole text file on this PC as the person (a new file, or over an old one). Never where passwords, keys or sign-ins are kept. Changes this PC: it's written in What the helper changed, the file as it was is kept, and Undo puts it back exactly.",
            changes: true,
            takes: &[
                ("path", "the file's full path (/… or ~/…)", true),
                ("content", "the whole file's new text", true),
                ("why", "what the person asked for, in their own words", true),
            ],
            run: files::write_file,
            plan: Some(files::write_file_plan),
        },
    ]
}

/// The tool with this name.
pub fn find(name: &str) -> Option<Tool> {
    all().into_iter().find(|t| t.name == name)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Makes a change the safe way: works out the plan, writes it in the journal, then does it. If it doesn't happen the
/// journal says so (and there's nothing to undo). `ai` is who did the thinking, for the list in Settings.
pub fn make_change(name: &str, args: &Value, ai: &str) -> Result<Value, String> {
    let tool = find(name).ok_or_else(|| format!("Hearth has no tool called \"{name}\""))?;
    let plan = tool.plan.ok_or_else(|| format!("\"{name}\" only looks; it has nothing to change"))?;
    if !gate::changes_allowed() {
        return Err(gate::HOW_TO_ALLOW.to_string());
    }
    // a yes/no of Hearth's own or the admin password window is up: only the person answers it
    if matches!(name, "click" | "scroll" | "type_text" | "press_keys" | "window_do") && ask::open() {
        return Err(ask::ONLY_THE_PERSON.to_string());
    }
    let plan = plan(args)?;
    // on Brackhorn the person sees who is at it and what it does, and their Pause or Stop is a no
    desk::begins(ai, &plan.what)?;
    if desk::there() && gate::asks("ask_changes") && !matches!(name, "click" | "scroll" | "type_text" | "press_keys" | "window_do" | "open_app" | "power") && !desk::person("change something", &plan.what, "Go ahead")? {
        return Err("The person said not now, so nothing was changed.".into());
    }
    let asked = args.get("why").and_then(Value::as_str).unwrap_or("").to_string();
    let path = journal::file();
    let written = journal::record(
        &path,
        Change { id: String::new(), at: now(), what: plan.what.clone(), asked, ai: ai.to_string(), tool: name.to_string(), args: args.clone(), undo: plan.undo, outcome: Outcome::NotKnown, undone_at: 0 },
    )
    .map_err(|e| format!("it couldn't be written in What the helper changed ({e}), so nothing was changed"))?;
    match (tool.run)(args) {
        Ok(mut v) => {
            if let Some(m) = v.as_object_mut() {
                m.insert("changed".into(), json!(plan.what));
                m.insert("undo_id".into(), json!(written.id));
            }
            Ok(v)
        }
        Err(e) => {
            let why = e.clone();
            let _ = journal::amend(&path, &written.id, |c| {
                c.what = format!("{} (didn't happen: {why})", c.what);
                c.undo = Undo::Nothing { why: "it didn't happen".into() };
            });
            Err(e)
        }
    }
}

/// Takes one change back, exactly: runs what the journal kept for it, and marks it taken back.
pub fn undo(id: &str) -> Result<Value, String> {
    let path = journal::file();
    let journal::Listed::Changes(all) = journal::list(&path) else {
        return Err("the list of what the helper changed couldn't be read, so nothing was taken back".into());
    };
    let c = all.into_iter().find(|c| c.id == id).ok_or_else(|| "that change isn't in the list any more".to_string())?;
    if c.undone_at != 0 {
        return Err("that change was already taken back".into());
    }
    let Undo::Tool { tool, args } = &c.undo else {
        let Undo::Nothing { why } = &c.undo else { unreachable!() };
        return Err(format!("there's nothing to take back: {why}"));
    };
    let t = find(tool).ok_or_else(|| format!("the tool that would take it back (\"{tool}\") isn't in this version"))?;
    let v = (t.run)(args)?;
    journal::amend(&path, id, |c| c.undone_at = now()).map_err(|e| format!("it was taken back, but that couldn't be written down: {e}"))?;
    Ok(json!({"taken_back": c.what, "result": v}))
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
                    let kind = if matches!(*name, "lines" | "seconds" | "x" | "y" | "amount") { "integer" } else if matches!(*name, "background" | "double") { "boolean" } else { "string" };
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
        // These only read. A tool that changes something must say so (and goes through Ask first and the journal).
        for name in ["pc_facts", "graphics", "free_space", "steam_games", "hearth_log", "list_dir", "read_file", "job_status", "screenshot", "list_windows", "screens"] {
            let t = find(name).unwrap_or_else(|| panic!("{name} is gone"));
            assert!(!t.changes, "{name} is a looking tool");
        }
        // and every changing tool can say what it would do before doing it, and asks why
        for t in all().iter().filter(|t| t.changes) {
            assert!(t.plan.is_some(), "{} changes this PC: it needs a plan (what, and how to take it back)", t.name);
            assert!(t.takes.iter().any(|(n, _, must)| *n == "why" && *must), "{} must be told what the person asked", t.name);
            assert!(t.words.contains("Changes this PC"), "{} must say it changes this PC", t.name);
        }
        for t in all().iter().filter(|t| !t.changes) {
            assert!(t.plan.is_none(), "{} only looks", t.name);
        }
    }

    #[test]
    fn while_the_person_is_being_asked_the_helper_keeps_its_hands_off_the_screen() {
        let home = std::env::temp_dir().join(format!("hearth-helper-hands-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        gate::allow_changes(true).unwrap();
        let waiting = ask::mark(std::process::id());
        for (name, args) in [
            ("click", json!({"x": 10, "y": 10, "why": "press Yes"})),
            ("type_text", json!({"text": "hunter2", "why": "x"})),
            ("press_keys", json!({"keys": "Enter", "why": "x"})),
            ("scroll", json!({"x": 1, "y": 1, "direction": "down", "why": "x"})),
            ("window_do", json!({"title": "Hearth Helper is asking", "do": "close", "why": "x"})),
        ] {
            assert_eq!(make_change(name, &args, "Claude").unwrap_err(), ask::ONLY_THE_PERSON, "{name}");
        }
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "nothing was pressed, so nothing is in the list");
        std::fs::remove_file(waiting).unwrap();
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
        // (the ones that need to be told what to look at, like a folder's path, have their own tests)
        for t in all().into_iter().filter(|t| !t.changes && !t.takes.iter().any(|(_, _, must)| *must)) {
            let r = (t.run)(&serde_json::json!({}));
            assert!(r.is_ok(), "{} failed with nothing to look at: {:?}", t.name, r.err());
        }
    }
}
