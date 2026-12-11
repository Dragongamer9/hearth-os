//! The connector: how an AI app on this PC (the Claude app, Claude Code) uses Hearth's tools. It speaks the Model
//! Context Protocol over the standard input and output, one JSON message a line: the app starts
//! `hearth-helper connector`, asks which tools there are, and calls them. Anthropic doesn't let other apps offer
//! claude.ai sign-in, so this is how Claude helps on the plan the person already has: Claude thinks in its own app,
//! Hearth's tools do the looking (and, from step 3, the changing, each change asked first in Hearth and written in
//! the journal).

use crate::tools;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// The protocol version answered when the app doesn't name one.
const PROTOCOL: &str = "2025-06-18";

fn result(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// What a tool found, as the protocol wants it: text the AI reads (the tool's JSON), and whether it went wrong.
fn tool_answer(text: String, wrong: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": wrong})
}

/// Plain base64 (for a picture in an answer).
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// What a tool found, as the app wants it: its answer as text, and the picture itself when the answer names one
/// ("picture_file": the screenshot), so the AI sees it and not only its path.
fn found_answer(v: &Value) -> Value {
    let mut content = vec![json!({"type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into())})];
    if let Some(p) = v.get("picture_file").and_then(Value::as_str) {
        if let Ok(bytes) = std::fs::read(p) {
            if !bytes.is_empty() && bytes.len() <= 6_000_000 {
                let kind = if p.ends_with(".png") { "image/png" } else { "image/jpeg" };
                content.push(json!({"type": "image", "data": base64(&bytes), "mimeType": kind}));
            }
        }
    }
    json!({"content": content, "isError": false})
}

/// Which AI is on the other end, for What the helper changed (the app that starts the connector can say:
/// HEARTH_HELPER_AI=Claude).
fn ai() -> String {
    std::env::var("HEARTH_HELPER_AI").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "an AI app on this PC".into())
}

/// The answer to one line from the app (None: it was a notice that wants no answer).
pub fn answer(line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v @ Value::Object(_)) => v,
        _ => return Some(error(&Value::Null, -32700, "that wasn't a JSON message")),
    };
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    // A message without an id is a notice (like notifications/initialized): nothing is answered.
    let id = msg.get("id")?;
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
    Some(match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL);
            result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "hearth-helper", "title": "Hearth", "version": "0"},
                    "instructions": "Hearth's tools for this PC. The looking tools change nothing. Say what you found in plain words. Before calling a tool that changes this PC, tell the person exactly what it will change and what it leaves alone, and pass what they asked for as \"why\". Every change is written in Hearth's What the helper changed and can be undone there.",
                }),
            )
        }
        "ping" => result(id, json!({})),
        "tools/list" => {
            // The protocol's own shape: name, description, inputSchema (ours also says whether it changes anything).
            let list: Vec<Value> = tools::listed()
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    json!({
                        "name": t["name"],
                        "description": t["description"],
                        "inputSchema": t["inputSchema"],
                        "annotations": {"readOnlyHint": !t["changes"].as_bool().unwrap_or(true), "destructiveHint": false, "openWorldHint": false},
                    })
                })
                .collect();
            result(id, json!({"tools": list}))
        }
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let given = match params.get("arguments") {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Some(result(id, tool_answer("what a tool is given must be a JSON object".into(), true))),
            };
            let answer = match tools::find(name) {
                None => tool_answer(format!("Hearth has no tool called \"{name}\""), true),
                // A change goes the safe way only: allowed by the person, written in the journal first, undoable
                // (tools::make_change). The AI app asks in its own window before it calls this.
                Some(t) if t.changes => match tools::make_change(name, &given, &ai()) {
                    Ok(v) => found_answer(&v),
                    Err(e) => tool_answer(e, true),
                },
                Some(t) => match (t.run)(&given) {
                    Ok(v) => found_answer(&v),
                    Err(e) => tool_answer(e, true),
                },
            };
            result(id, answer)
        }
        other => error(id, -32601, &format!("Hearth's connector doesn't know \"{other}\"")),
    })
}

/// Answers the app line by line until it closes the connection.
pub fn serve(input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(v: Value) -> Value {
        serde_json::from_str(&answer(&v.to_string()).expect("an answer")).unwrap()
    }

    #[test]
    fn it_introduces_itself_with_the_apps_own_protocol_version() {
        let r = ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "claude", "version": "1"}}}));
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(r["result"]["serverInfo"]["name"], "hearth-helper");
        assert!(r["result"]["capabilities"]["tools"].is_object());
        let r = ask(json!({"jsonrpc": "2.0", "id": "a", "method": "initialize"}));
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL);
        assert_eq!(r["id"], "a", "the id comes back as it was sent");
    }

    #[test]
    fn a_picture_in_an_answer_is_sent_as_a_picture() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xd8, 0xff]), "/9j/");
        let f = std::env::temp_dir().join(format!("hearth-helper-pic-{}.jpg", std::process::id()));
        std::fs::write(&f, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let a = found_answer(&json!({"pictured": true, "picture_file": f}));
        assert_eq!(a["content"][1]["type"], "image");
        assert_eq!(a["content"][1]["mimeType"], "image/jpeg");
        assert_eq!(a["content"][1]["data"], "/9j/4A==");
        assert!(a["content"][0]["text"].as_str().unwrap().contains("picture_file"));
        let none = found_answer(&json!({"pictured": false, "why": "no desktop"}));
        assert_eq!(none["content"].as_array().unwrap().len(), 1, "no picture: only the words");
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn a_notice_gets_no_answer() {
        assert_eq!(answer(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string()), None);
    }

    #[test]
    fn it_lists_every_tool_with_its_shape_and_marks_the_looking_ones() {
        let r = ask(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
        let list = r["result"]["tools"].as_array().unwrap();
        assert_eq!(list.len(), tools::all().len());
        for t in list {
            assert!(t["name"].is_string() && t["description"].is_string());
            assert_eq!(t["inputSchema"]["type"], "object");
            let changes = tools::find(t["name"].as_str().unwrap()).unwrap().changes;
            assert_eq!(t["annotations"]["readOnlyHint"], !changes, "{}", t["name"]);
        }
    }

    #[test]
    fn calling_a_looking_tool_gives_what_it_found_as_text() {
        let r = ask(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "pc_facts", "arguments": {}}}));
        assert_eq!(r["result"]["isError"], false);
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        let found: Value = serde_json::from_str(text).expect("the tool's answer is JSON");
        assert!(found.get("kernel").is_some());
        // no arguments at all is the same as none given
        let r = ask(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "free_space"}}));
        assert_eq!(r["result"]["isError"], false);
    }

    #[test]
    fn what_it_cant_do_is_said_not_guessed() {
        let r = ask(json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "format_the_disk", "arguments": {}}}));
        assert_eq!(r["result"]["isError"], true);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("no tool called"));
        let r = ask(json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "pc_facts", "arguments": [1, 2]}}));
        assert_eq!(r["result"]["isError"], true);
        let r = ask(json!({"jsonrpc": "2.0", "id": 7, "method": "resources/list"}));
        assert_eq!(r["error"]["code"], -32601);
        let r: Value = serde_json::from_str(&answer("this is not json").unwrap()).unwrap();
        assert_eq!(r["error"]["code"], -32700);
        assert!(r["id"].is_null());
    }

    #[test]
    fn it_answers_line_by_line_and_skips_empty_lines_and_notices() {
        let input = format!(
            "{}\n\n{}\n{}\n",
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "ping"})
        );
        let mut out = Vec::new();
        serve(input.as_bytes(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "two questions, two answers");
        assert_eq!(serde_json::from_str::<Value>(lines[1]).unwrap()["id"], 2);
    }
}
