//! hearth-helper: what the AIs' connectors and Hearth's own windows call (docs/HELPER.md).
//!
//!   hearth-helper                       opens its window (window.rs)
//!   hearth-helper tools                 every tool, as JSON (name, what it does, what it takes)
//!   hearth-helper run NAME [JSON]       runs one tool with its arguments and prints what it found
//!   hearth-helper changes               what the helper changed, newest first, as JSON
//!   hearth-helper connector             the connector an AI app on this PC starts (connector.rs)
//!   hearth-helper allow on|off          may the helper change this PC? (off until you turn it on)
//!   hearth-helper admin-without-asking on|off   admin commands with no window on the PC (turned on at the PC, once)
//!   hearth-helper undo ID               takes one change back (the id is in `changes`)
//!   hearth-helper setup-claude [off|status]   lets the Claude app and Claude Code here use these tools (or stops)
//!   hearth-helper setup-chatgpt | setup-grok [off|status]   the same for ChatGPT (its app and Codex) and Grok Build
//!   hearth-helper chatgpt-control [on|off|status|test]   Let ChatGPT control this PC: everything Claude has here, in one
//!
//! A changing tool only runs when changes are allowed, is written in the journal first, and can be undone.

mod ask;
mod window;

use hearth_helper::{ai_setup, chatgpt_control, claude_setup, connector, journal, tools};
use serde_json::{json, Value};

fn main() {
    // No HOME (an AI app can start the connector without one: the owner's Legion Go, Dec 9, 2026): it's the user's own
    // folder, so the helper's lists and the Hearth Store's copies of apps are found as usual.
    if std::env::var_os("HOME").map(|h| h.is_empty()).unwrap_or(true) {
        if let Some(h) = hearth_helper::tools::session::passwd_home() {
            std::env::set_var("HOME", h);
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.first().map(String::as_str) {
        None | Some("window") => {
            if let Err(e) = window::run() {
                eprintln!("hearth-helper: the window couldn't open: {e}");
                std::process::exit(1);
            }
            return;
        }
        // Hearth's own yes/no, opened by a tool that must ask the person first (tools::ask). Its exit code is the answer.
        Some("ask") => {
            let Some(file) = args.get(1) else { fail("hearth-helper ask is opened by the helper itself, with a question") };
            ask::run(std::path::Path::new(file));
        }
        Some("tools") => tools::listed(),
        Some("run") => {
            let Some(name) = args.get(1) else { fail("say which tool: hearth-helper run NAME [JSON]") };
            let Some(tool) = tools::find(name) else { fail(&format!("there's no tool called \"{name}\" (hearth-helper tools lists them)")) };
            let given: Value = match args.get(2) {
                None => json!({}),
                Some(text) => match serde_json::from_str(text) {
                    Ok(v @ Value::Object(_)) => v,
                    _ => fail("what the tool is given must be a JSON object, like {\"name\": \"elden\"}"),
                },
            };
            let done = if tool.changes { tools::make_change(name, &given, "you, from the command line") } else { (tool.run)(&given) };
            // a click's or scroll's pointer is let go before this one-off command ends
            tools::screen::finish();
            match done {
                Ok(v) => v,
                Err(e) => fail(&e),
            }
        }
        Some("connector") => {
            let stdin = std::io::stdin();
            // Nothing but the protocol's own messages may go to the standard output.
            if let Err(e) = connector::serve(stdin.lock(), std::io::stdout().lock()) {
                eprintln!("hearth-helper connector: {e}");
                std::process::exit(1);
            }
            return;
        }
        Some("allow") => match args.get(1).map(String::as_str) {
            Some(w @ ("on" | "off")) => match tools::gate::allow_changes(w == "on") {
                Ok(()) => json!({"changes_allowed": tools::gate::changes_allowed()}),
                Err(e) => fail(&format!("that couldn't be saved: {e}")),
            },
            _ => json!({"changes_allowed": tools::gate::changes_allowed(), "how": "hearth-helper allow on | off"}),
        },
        // What the person is asked on Brackhorn's screen first: changes, and restarting or turning off.
        Some("ask-first") => {
            let what = match args.get(1).map(String::as_str) {
                Some("changes") => "ask_changes",
                Some("power") => "ask_power",
                _ => fail("hearth-helper ask-first changes|power [on|off]"),
            };
            if let Some(w @ ("on" | "off")) = args.get(2).map(String::as_str) {
                if let Err(e) = tools::gate::set_asks(what, w == "on") {
                    fail(&format!("that couldn't be saved: {e}"));
                }
            }
            json!({what: tools::gate::asks(what)})
        }
        // Admin commands with no window on the PC (off until turned on here, at the PC, once).
        Some("admin-without-asking") => match args.get(1).map(String::as_str) {
            Some(w @ ("on" | "off")) => match tools::command::set_without_asking(w == "on") {
                Ok(v) => v,
                Err(e) => fail(&e),
            },
            _ => json!({"admin_without_asking": tools::command::without_asking(), "how": "hearth-helper admin-without-asking on | off"}),
        },
        Some("undo") => {
            let Some(id) = args.get(1) else { fail("say which change: hearth-helper undo ID (hearth-helper changes lists them)") };
            match tools::undo(id) {
                Ok(v) => v,
                Err(e) => fail(&e),
            }
        }
        Some("setup-claude") => match args.get(1).map(String::as_str) {
            None | Some("on") => claude_setup::set(true),
            Some("off") => claude_setup::set(false),
            Some("status") => claude_setup::status(),
            _ => fail("hearth-helper setup-claude | setup-claude off | setup-claude status"),
        },
        Some(w @ ("setup-chatgpt" | "setup-grok")) => {
            let ai = if w == "setup-chatgpt" { &ai_setup::CHATGPT } else { &ai_setup::GROK };
            match args.get(1).map(String::as_str) {
                None | Some("on") => ai_setup::set(ai, true),
                Some("off") => ai_setup::set(ai, false),
                Some("status") => ai_setup::status(ai),
                _ => fail("hearth-helper setup-chatgpt | setup-grok [off|status]"),
            }
        }
        Some("chatgpt-control") => match args.get(1).map(String::as_str) {
            None | Some("status") => chatgpt_control::status(),
            Some("on") => chatgpt_control::on(),
            Some("off") => chatgpt_control::off(),
            Some("test") => chatgpt_control::test(),
            _ => fail("hearth-helper chatgpt-control [status|on|off|test]"),
        },
        Some("changes") => match journal::list(&journal::file()) {
            journal::Listed::Changes(v) => json!({"readable": true, "changes": v}),
            journal::Listed::Unreadable => json!({"readable": false, "why": "the list of what the helper changed couldn't be read; nothing in it was changed"}),
        },
        _ => fail("hearth-helper tools | run NAME [JSON] | changes | undo ID | allow on|off | admin-without-asking on|off | setup-claude [off|status] | setup-chatgpt [off|status] | setup-grok [off|status] | chatgpt-control [status|on|off|test] | connector"),
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".into()));
}

/// Says what went wrong as JSON on the standard output too (a connector reads that), and ends with 2.
fn fail(why: &str) -> ! {
    println!("{}", json!({"error": why}));
    std::process::exit(2);
}
