//! Bug reports: what the helper found goes to Hearth's developer the same way Send logs does (the owner, Dec 8,
//! 2026: "It's also going to be our bug hunter"). `hearth-send-logs <note>` gathers Hearth's logs with the personal
//! details taken out (hearth-core logs.rs), sends them with the note, and gives back a code; the report lands as an
//! issue the developer reads, found by that code. The helper adds nothing of its own to what is sent beyond the
//! note: which app, what happened, what was tried, what would fix it. It goes through `make_change` like every
//! change: only with changes allowed, and written in What the helper changed with the code.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The note's parts, in the order they're written.
/// (Send logs carries a note of 1,000 characters at most: the parts' lengths add up to less.)
const PARTS: &[(&str, &str, usize)] = &[("app", "App", 50), ("happened", "What happened", 380), ("steps", "How to make it happen", 140), ("tried", "What was tried", 140), ("fix", "What would fix it", 140)];

fn field(args: &Value, key: &str, max: usize) -> String {
    let t: String = args.get(key).and_then(Value::as_str).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().take(max).collect()
}

/// The note that goes with the logs: one line, each part named, short enough for Send logs' note.
pub fn note(args: &Value, ai: &str) -> Result<String, String> {
    if field(args, "app", 50).is_empty() {
        return Err("\"app\" is missing: which app or part of Hearth the bug is in".into());
    }
    if field(args, "happened", 380).len() < 15 {
        return Err("\"happened\" is missing or too short: say what went wrong, with the exact error line if there is one".into());
    }
    let mut out = format!("[Hearth Helper bug report, written by {ai}]");
    for (key, name, max) in PARTS {
        let v = field(args, key, *max);
        if !v.is_empty() {
            out.push_str(&format!(" {name}: {v}."));
        }
    }
    Ok(out)
}

fn ai() -> String {
    std::env::var("HEARTH_HELPER_AI").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "an AI".into())
}

pub fn report_bug_plan(args: &Value) -> Result<Plan, String> {
    note(args, &ai())?;
    let happened = field(args, "happened", 120);
    Ok(Plan {
        what: format!("Sent a bug report to Hearth's developer, with Hearth's logs: {} — {happened}", field(args, "app", 50)),
        undo: Undo::Nothing { why: "a sent report can't be taken back".into() },
    })
}

/// The code Send logs printed ("Sent. Your code: ABCD-EFGH-IJ").
pub fn code_in(text: &str) -> Option<String> {
    let after = text.split("Your code:").nth(1)?;
    let code: String = after.trim().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    (code.len() >= 4).then_some(code)
}

pub fn report_bug(args: &Value) -> Result<Value, String> {
    let note = note(args, &ai())?;
    let sender = ["/usr/bin/hearth-send-logs", "/usr/local/bin/hearth-send-logs"].into_iter().find(|p| std::path::Path::new(p).is_file()).ok_or_else(|| "Send logs isn't on this PC (hearth-send-logs), so the report wasn't sent. Nothing left this PC.".to_string())?;
    let mut child = Command::new(sender).arg(&note).envs(super::session::env()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Send logs couldn't be started ({e}). Nothing left this PC."))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > Duration::from_secs(120) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Send logs didn't finish in 2 minutes, so it was stopped. The report may not have arrived; check the internet connection and try again.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("Send logs couldn't be waited for: {e}")),
        }
    }
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    let (out, err) = (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string());
    match code_in(&out) {
        Some(code) if o.status.success() => Ok(json!({"sent": true, "code": code, "note": note, "next": "Tell the person the code: it's how the developer finds this report."})),
        _ => Err(format!("The report wasn't sent: {}", if err.trim().is_empty() { out.trim().lines().last().unwrap_or("Send logs gave no reason").to_string() } else { err.trim().lines().last().unwrap_or("").to_string() })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_the_app_and_what_happened_and_fits_one_line() {
        let args = json!({"app": "Mod Manager", "happened": "3437 shaders failed to compile:\n  E5000: syntax error, unexpected KW_NAMESPACE", "tried": "copied the list's d3dcompiler_47.dll next to SkyrimSE.exe: 0 failures", "fix": "put Microsoft's compiler next to the game before the first start", "why": "x"});
        let n = note(&args, "Claude").unwrap();
        assert!(n.starts_with("[Hearth Helper bug report, written by Claude] App: Mod Manager. What happened: 3437 shaders failed to compile: E5000"), "{n}");
        assert!(n.contains("What was tried: copied") && n.contains("What would fix it: put Microsoft's"));
        assert!(!n.contains('\n'), "one line: it travels as Send logs' note");
        assert!(n.len() <= 1000, "inside Send logs' note limit: {}", n.len());
        // a long report is cut, never refused
        let long = json!({"app": "x", "happened": "y".repeat(5000), "steps": "s".repeat(5000), "tried": "t".repeat(5000), "fix": "f".repeat(5000)});
        assert!(note(&long, "Claude").unwrap().len() <= 1000);
        // not enough to act on: said, nothing sent
        assert!(note(&json!({"happened": "it broke badly today"}), "Claude").unwrap_err().contains("\"app\" is missing"));
        assert!(note(&json!({"app": "Files", "happened": "broke"}), "Claude").unwrap_err().contains("too short"));
        let p = report_bug_plan(&args).unwrap();
        assert!(p.what.starts_with("Sent a bug report to Hearth's developer, with Hearth's logs: Mod Manager"));
    }

    #[test]
    fn the_code_is_read_from_send_logs_own_words() {
        assert_eq!(code_in("Sending Hearth's logs…\nSent. Your code: AW43-ANUP-G8\nhttps://x/v1/logs/AW43-ANUP-G8\n").as_deref(), Some("AW43-ANUP-G8"));
        assert_eq!(code_in("Sending Hearth's logs…\n"), None);
    }
}
