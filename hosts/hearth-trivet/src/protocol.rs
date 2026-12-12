//! The words Trivet types into each chat, and how it reads the answers back (docs/TRIVET.md, "How a job runs").
//!
//! The lead gets the job with the house rules and four plain conventions, the others get them with their first part:
//!   STEP: <short name> — <who> — <what>        the plan, one line a step
//!   HAND TO: <ChatGPT|Grok|Claude> — <what>     give a part to another AI (the last lines of an answer)
//!   JOB DONE: <one line for the owner>          the whole job is finished and checked
//!   File: <path>                                the line before each code block that is a file of the job
//! Answers are read off the page as text plus their code blocks (the page's script finds each block's File: line).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HandOff {
    pub to: String,
    pub task: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub name: String,
    pub who: String,
    #[serde(default)]
    pub what: String,
    /// "todo", "now" or "done"
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub hand_offs: Vec<HandOff>,
    pub done: Option<String>,
    pub steps: Vec<Step>,
    pub files: Vec<Block>,
    pub summary: String,
    pub lines: usize,
}

const CONVENTIONS: &str = "How the team works (Trivet reads these lines, so please keep them as written):\n\
- STEP: <short name> — <who> — <what>   (the plan, one line a step)\n\
- HAND TO: <name> — <what they should do>   (to give a part to another AI; put it at the end of your answer)\n\
- JOB DONE: <one line for Dragongamer9>   (only when the whole job is finished and checked)\n\
- File: <path in the repo>   (on the line just before each code block that is a whole file)";

fn rules_text(rules: &[String]) -> String {
    let mut s = format!("House rules ({}):", rules.len());
    for (i, r) in rules.iter().enumerate() {
        s.push_str(&format!("\n{}. {}", i + 1, r));
    }
    s
}

/// The first message of a job, to its lead.
pub fn first_message(job: u64, owner: &str, text: &str, lead: &str, team: &[&str], rules: &[String]) -> String {
    let others: Vec<&str> = team.iter().copied().filter(|n| *n != lead).collect();
    format!(
        "Trivet job {job}, from {owner}: {text}\n\nYou're the lead on a team of AIs, each in its own chat: {lead} (you){}. Trivet, an app on {owner}'s PC, passes your messages on by typing them into the others' chats and reading their answers back. Plan the job, give parts to the others, review what they send back, and say when it's done.\n\n{CONVENTIONS}\n\n{}",
        if others.is_empty() { String::new() } else { format!(", {}", others.join(" and ")) },
        rules_text(rules)
    )
}

/// A hand-off: what the next AI is asked, with the files (or else the answer) it's about attached, and the house
/// rules and conventions the first time this AI hears about this job.
pub fn hand_off_message(job: u64, from: &str, task: &str, attach: &Attach, first_time: bool, rules: &[String]) -> String {
    let mut s = format!("Job {job} · from {from}: {task}");
    if !attach.files.is_empty() {
        s.push_str(&format!("\n\n{from}'s files ({} lines):", attach.lines()));
        for b in &attach.files {
            s.push_str(&format!("\n\nFile: {}\n```{}\n{}\n```", if b.file.is_empty() { "(no path)" } else { &b.file }, b.lang, b.code.trim_end()));
        }
    } else if !attach.text.trim().is_empty() {
        s.push_str(&format!("\n\n{from}'s answer:\n\"\"\"\n{}\n\"\"\"", cap(attach.text.trim(), 12000)));
    }
    if first_time {
        s.push_str(&format!("\n\n{CONVENTIONS}\nWhen your part is done, hand it on with HAND TO, or end with JOB DONE if nothing's left.\n\n{}", rules_text(rules)));
    } else {
        s.push_str("\n\n(When your part is done: HAND TO <name> — <what>, or JOB DONE: <one line>.)");
    }
    s
}

/// Something the owner says to one or more AIs while a job runs (the team room's box).
pub fn owner_note(job: Option<u64>, owner: &str, text: &str) -> String {
    match job {
        Some(j) => format!("From {owner} (Trivet job {j}): {text}"),
        None => format!("From {owner}: {text}"),
    }
}

/// Send back from the job's page.
pub fn send_back_message(job: u64, owner: &str, text: &str) -> String {
    format!("Job {job} · sent back by {owner}: {text}\n\n(When it's fixed: HAND TO <name> — <what>, or JOB DONE: <one line>.)")
}

#[derive(Debug, Clone, Default)]
pub struct Attach {
    pub files: Vec<Block>,
    pub text: String,
}
impl Attach {
    pub fn lines(&self) -> usize {
        self.files.iter().map(|b| b.code.lines().count()).sum()
    }
}

fn cap(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "\n…(cut here)" }
}

/// A line without Markdown around it: "**HAND TO:** ChatGPT — x" → "HAND TO: ChatGPT — x".
fn bare(line: &str) -> String {
    let t = line.trim().trim_start_matches(['>', '#', '-', '*', ' ']).trim();
    t.replace("**", "").replace('`', "").trim().to_string()
}

/// "KEY: rest" (any case, with the colon or a dash after the key) → rest.
fn after_key<'a>(line: &'a str, keys: &[&str]) -> Option<&'a str> {
    let low = line.to_lowercase();
    for k in keys {
        if low.starts_with(k) && line.len() >= k.len() && line.is_char_boundary(k.len()) {
            let rest = &line[k.len()..];
            let rest = rest.trim_start();
            let rest = rest.strip_prefix(':').or_else(|| rest.strip_prefix('—')).or_else(|| rest.strip_prefix('-')).unwrap_or(rest);
            return Some(rest.trim());
        }
    }
    None
}

/// "ChatGPT — build the card" → ("ChatGPT", "build the card"); separators: — – - : ,
fn split_who(s: &str) -> (String, String) {
    for sep in [" — ", " – ", " - ", ": ", " -- ", "—", "–", ", "] {
        if let Some(i) = s.find(sep) {
            return (s[..i].trim().to_string(), s[i + sep.len()..].trim().to_string());
        }
    }
    let mut w = s.splitn(2, ' ');
    (w.next().unwrap_or("").to_string(), w.next().unwrap_or("").trim().to_string())
}

/// Reads an answer: its hand-offs, JOB DONE, plan steps, files (from the page's code blocks), a one-line summary.
pub fn read_answer(text: &str, blocks: &[Block]) -> Answer {
    let mut a = Answer { lines: text.lines().count(), ..Default::default() };
    let mut summary = String::new();
    for raw in text.lines() {
        let l = bare(raw);
        if l.is_empty() {
            continue;
        }
        if let Some(r) = after_key(&l, &["hand to", "hand off to", "handoff to", "hand-off to", "hand it to"]) {
            let (who, task) = split_who(r);
            if let Some(s) = crate::sites::by_name(&who) {
                a.hand_offs.push(HandOff { to: s.id.to_string(), task: if task.is_empty() { "your part".into() } else { task } });
            }
            continue;
        }
        if let Some(r) = after_key(&l, &["job done", "job's done", "job is done"]) {
            a.done = Some(if r.is_empty() { "Done.".to_string() } else { r.to_string() });
            continue;
        }
        if let Some(r) = after_key(&l, &["step"]) {
            // "STEP: Card — ChatGPT — build it" (also "STEP 2: …")
            let r = r.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ':').trim();
            // the parts are split at spaced dashes only ("presets 1–6" keeps its own)
            let parts: Vec<&str> = [" — ", " – ", " - "].iter().map(|sep| r.split(sep).map(|x| x.trim()).collect::<Vec<&str>>()).find(|p| p.len() >= 2).unwrap_or_else(|| vec![r]);
            if parts.len() >= 2 {
                let who = crate::sites::by_name(parts[1]).map(|s| s.id.to_string()).unwrap_or_default();
                a.steps.push(Step { name: short(parts[0], 24), who, what: parts.get(2).map(|x| x.to_string()).unwrap_or_default(), state: "todo".into(), at: 0 });
            }
            continue;
        }
        if l.to_lowercase().starts_with("file:") || l.starts_with("```") {
            continue;
        }
        if summary.is_empty() && l.chars().any(|c| c.is_alphabetic()) {
            summary = l;
        }
    }
    a.summary = short(&summary, 160);
    a.files = blocks.iter().filter(|b| !b.code.trim().is_empty()).cloned().collect();
    a
}

pub fn short(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n.saturating_sub(1)).collect::<String>().trim_end().to_string() + "…" }
}

/// "write the tests for StereoCard" → "Writing the tests for StereoCard": what a spot's status line says it's doing.
pub fn doing(task: &str) -> String {
    let t = task.trim().trim_end_matches('.');
    let mut w = t.splitn(2, ' ');
    let verb = w.next().unwrap_or("").to_lowercase();
    let rest = w.next().unwrap_or("");
    let ing = match verb.as_str() {
        "write" => "Writing", "build" => "Building", "review" => "Reviewing", "fix" => "Fixing", "add" => "Adding",
        "make" => "Making", "test" => "Testing", "plan" => "Planning", "check" => "Checking", "update" => "Updating",
        "change" => "Changing", "read" => "Reading", "look" => "Looking", "find" => "Finding", "draw" => "Drawing",
        "create" => "Creating", "design" => "Designing", "refactor" => "Refactoring", "rename" => "Renaming", "remove" => "Removing",
        "port" => "Porting", "move" => "Moving", "explain" => "Explaining", "research" => "Researching", "do" => "Doing",
        "implement" => "Implementing", "finish" => "Finishing", "clean" => "Cleaning", "translate" => "Translating", "answer" => "Answering",
        _ => "",
    };
    // what it's doing, without the rest of the sentence ("the tests for StereoFeed and StereoCard" → "the tests")
    let mut rest = rest;
    for cut in [" for ", " in ", " to ", " with ", " of ", " so ", " and ", ", ", ": "] {
        if let Some(i) = rest.find(cut) {
            if rest[..i].split_whitespace().count() >= 1 {
                rest = &rest[..i];
            }
        }
    }
    let out = if ing.is_empty() { format!("Working: {t}") } else if rest.is_empty() { ing.to_string() } else { format!("{ing} {rest}") };
    short(&out, 40)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_offs_done_and_steps_are_read() {
        let t = "Here's the plan. I'll lead and review.\nSTEP: Plan — Claude — read the radio\nSTEP: Card — ChatGPT — build StereoCard.kt, presets 1–6\nSTEP 3: Tests — Grok — FM, AM\n\n**HAND TO:** ChatGPT — build StereoCard.kt in the Futuristic look, presets 1–6";
        let a = read_answer(t, &[]);
        assert_eq!(a.summary, "Here's the plan. I'll lead and review.");
        assert_eq!(a.hand_offs, vec![HandOff { to: "chatgpt".into(), task: "build StereoCard.kt in the Futuristic look, presets 1–6".into() }]);
        assert_eq!(a.steps.len(), 3);
        assert_eq!(a.steps[1].name, "Card");
        assert_eq!(a.steps[1].who, "chatgpt");
        assert_eq!(a.steps[1].what, "build StereoCard.kt, presets 1–6");
        assert_eq!(a.steps[2].who, "grok");
        assert!(a.done.is_none());
        let d = read_answer("Looks right.\nJOB DONE: Looks right. Ready for Dragon.", &[]);
        assert_eq!(d.done.as_deref(), Some("Looks right. Ready for Dragon."));
    }

    #[test]
    fn hand_offs_to_unknown_names_are_ignored() {
        let a = read_answer("HAND TO: Gemini — do it\nhand to grok: write the tests", &[]);
        assert_eq!(a.hand_offs.len(), 1);
        assert_eq!(a.hand_offs[0].to, "grok");
        assert_eq!(a.hand_offs[0].task, "write the tests");
    }

    #[test]
    fn the_messages_carry_the_rules_and_the_files() {
        let rules = vec!["Commit only as Dragongamer9".to_string()];
        let m = first_message(14, "Dragongamer9", "Hearth Truck: add a Stock stereo card", "Claude", &["Claude", "ChatGPT", "Grok"], &rules);
        assert!(m.starts_with("Trivet job 14, from Dragongamer9: Hearth Truck: add a Stock stereo card"));
        assert!(m.contains("Claude (you), ChatGPT and Grok"));
        assert!(m.contains("House rules (1):\n1. Commit only as Dragongamer9"));
        assert!(m.contains("HAND TO:") && m.contains("JOB DONE:") && m.contains("File:"));
        let at = Attach { files: vec![Block { file: "a/B.kt".into(), lang: "kotlin".into(), code: "x\ny\n".into() }], text: String::new() };
        let h = hand_off_message(14, "ChatGPT", "write the tests for StereoCard", &at, true, &rules);
        assert!(h.starts_with("Job 14 · from ChatGPT: write the tests for StereoCard"));
        assert!(h.contains("ChatGPT's files (2 lines):") && h.contains("File: a/B.kt\n```kotlin\nx\ny\n```"));
        assert!(h.contains("House rules (1)"));
        let h2 = hand_off_message(14, "Claude", "review", &Attach { files: vec![], text: "Fine.".into() }, false, &rules);
        assert!(!h2.contains("House rules") && h2.contains("Claude's answer:"));
    }

    #[test]
    fn status_words() {
        assert_eq!(doing("write the tests"), "Writing the tests");
        assert_eq!(doing("write the tests for StereoFeed and StereoCard"), "Writing the tests");
        assert_eq!(doing("build StereoCard.kt in the Futuristic look, presets 1–6"), "Building StereoCard.kt");
        assert_eq!(doing("review"), "Reviewing");
        assert_eq!(doing("StereoCard please"), "Working: StereoCard please");
    }
}
