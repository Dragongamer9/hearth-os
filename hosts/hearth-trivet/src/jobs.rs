//! A job: the owner's words, who leads, the plan's steps, the team room's feed, the hand-offs waiting their turn, and
//! the branch its code is saved to. Everything here decides; the window (main.rs) types and reads. Kept in
//! ~/.local/share/hearth-trivet/jobs.json (written whole, atomically, with a .bak).
//!
//! One thing at a time and at a person's pace (docs/TRIVET.md, "Fair use"): a hand-off waits `pause` seconds (shown in
//! the team room with Hold) before it's typed, never goes to a chat that's still answering or that the owner has
//! stepped into, and a job stops to ask after `maxHandOffs`.

use crate::protocol::{self, Attach, Block, Step};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Event {
    /// "you", "answer", "handoff", "note", "saved", "problem"
    pub kind: String,
    pub at: i64,
    pub from: String,
    pub to: String,
    pub text: String,
    /// an answer's whole text (Full answer), capped
    pub full: String,
    pub lines: usize,
    /// which answer in that chat it was (Show in chat)
    pub mid: i64,
    pub chat: String,
    pub files: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Next {
    pub from: String,
    pub to: String,
    pub task: String,
    /// the words to type as they are (the owner's own, or one kept from a hand-off that couldn't be typed)
    pub text: String,
    pub due: i64,
    pub held: bool,
    /// waits for the owner's Send it (Ask me before hand-offs, or the most hand-offs reached)
    pub ask: bool,
    pub why: String,
    /// counts as a hand-off (the owner's own messages don't)
    pub hand_off: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Problem {
    pub spot: String,
    /// "box" (can't find the message box), "read" (can't read the answer), "limit", "signed-out", "send"
    pub kind: String,
    pub what: String,
    pub message: String,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Branch {
    pub repo: String,
    pub base: String,
    pub branch: String,
    pub worktree: String,
    pub remote: String,
    pub who: String,
    pub commits: Vec<String>,
    pub pushed: bool,
    pub error: String,
    pub merged: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Busy {
    pub task: String,
    pub since: i64,
    pub lines: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Last {
    pub text: String,
    pub blocks: Vec<Block>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub text: String,
    pub started: i64,
    pub finished: i64,
    pub lead: String,
    /// "running", "paused", "waiting" (for the owner), "done" (ready for you), "stopped", "approved"
    pub state: String,
    pub why: String,
    pub steps: Vec<Step>,
    pub events: Vec<Event>,
    pub hand_offs: u32,
    pub next: Vec<Next>,
    pub busy: BTreeMap<String, Busy>,
    pub ruled: Vec<String>,
    pub chats: BTreeMap<String, String>,
    pub answers: BTreeMap<String, i64>,
    pub last: BTreeMap<String, Last>,
    pub branch: Option<Branch>,
    pub problem: Option<Problem>,
    pub summary: String,
    pub ais: Vec<String>,
}

/// Something to type into a chat now.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub to: String,
    pub text: String,
}

fn name(id: &str) -> &'static str {
    crate::sites::site(id).map(|s| s.name).unwrap_or("?")
}

impl Job {
    pub fn new(id: u64, text: &str, lead: &str, now: i64) -> Job {
        // the title: its first sentence ("Hearth Truck: add a Stock stereo card. Band, station…" → the part before ". ")
        let first = text.trim().lines().next().unwrap_or("");
        let first = first.find(". ").map(|i| &first[..i]).unwrap_or(first).trim_end_matches('.');
        let title = protocol::short(first, 90);
        Job {
            id,
            title,
            text: text.trim().to_string(),
            started: now,
            lead: lead.to_string(),
            state: "running".into(),
            steps: vec![Step { name: "Plan".into(), who: lead.into(), what: "plan the job".into(), state: "now".into(), at: now }],
            ais: vec![lead.to_string()],
            ..Default::default()
        }
    }

    /// The job's first message, to its lead.
    pub fn start(&mut self, owner: &str, team: &[&str], rules: &[String], now: i64) -> Outgoing {
        self.ruled.push(self.lead.clone());
        self.busy.insert(self.lead.clone(), Busy { task: "plan the job".into(), since: now, lines: 0 });
        self.events.push(Event { kind: "you".into(), at: now, from: "you".into(), to: self.lead.clone(), text: self.text.clone(), ..Default::default() });
        Outgoing { to: self.lead.clone(), text: protocol::first_message(self.id, owner, &self.text, name(&self.lead), team, rules) }
    }

    pub fn live(&self) -> bool {
        matches!(self.state.as_str(), "running" | "paused" | "waiting")
    }

    /// An answer came in from `from`: it goes in the feed, and what it asks for is queued.
    pub fn answered(&mut self, from: &str, text: &str, blocks: &[Block], settings: &Value, now: i64) {
        let a = protocol::read_answer(text, blocks);
        let mid = {
            let n = self.answers.entry(from.to_string()).or_insert(0);
            *n += 1;
            *n
        };
        self.busy.remove(from);
        self.last.insert(from.to_string(), Last { text: cap(text, 40_000), blocks: a.files.clone() });
        let sum = if a.summary.is_empty() { format!("{} answered ({} lines)", name(from), a.lines) } else { a.summary.clone() };
        self.events.push(Event {
            kind: "answer".into(), at: now, from: from.into(), text: sum, full: cap(text, 40_000), lines: a.lines, mid,
            chat: self.chats.get(from).cloned().unwrap_or_default(), files: a.files.len(), ..Default::default()
        });
        for s in self.steps.iter_mut().filter(|s| s.who == from && s.state == "now") {
            s.state = "done".into();
            s.at = now;
        }
        // The lead's plan: its STEP lines become the job's steps (after Plan).
        if from == self.lead && !a.steps.is_empty() && self.steps.len() == 1 {
            for s in a.steps.iter().filter(|s| !s.name.eq_ignore_ascii_case("plan")) {
                self.steps.push(Step { state: "todo".into(), ..s.clone() });
            }
        }
        if !self.live() {
            return;
        }
        if let Some(done) = a.done {
            self.summary = done;
            self.next.retain(|n| !n.hand_off);
            if self.busy.is_empty() {
                self.finish(now);
            }
            return;
        }
        let pause = settings["pause"].as_i64().unwrap_or(6).clamp(3, 60) * 1000;
        let mut asks: Vec<protocol::HandOff> = a.hand_offs.into_iter().filter(|h| h.to != from).collect();
        if asks.is_empty() && from != self.lead {
            asks.push(protocol::HandOff { to: self.lead.clone(), task: format!("review {}'s part", name(from)) });
        }
        if asks.is_empty() {
            self.state = "waiting".into();
            self.why = format!("{} answered with nothing to hand on. Tell the team what's next, or look at it on the job's page.", name(from));
            return;
        }
        for h in asks {
            let ask = ask_first(settings, &h.to);
            self.next.push(Next {
                from: from.into(), to: h.to.clone(), task: h.task, due: now + pause, ask: ask.is_some(), why: ask.unwrap_or_default(), hand_off: true, ..Default::default()
            });
        }
        self.limit(settings);
    }

    /// After the most hand-offs (Settings), the next one waits for the owner.
    fn limit(&mut self, settings: &Value) {
        let max = settings["maxHandOffs"].as_i64().unwrap_or(12).max(1) as u32;
        if self.hand_offs >= max {
            for n in self.next.iter_mut().filter(|n| n.hand_off) {
                n.ask = true;
                n.why = format!("Trivet stopped after {max} hand-offs, as Settings says. Send it on, or stop the job.");
            }
        }
    }

    /// The hand-off or message that's due now (the job running, not held, not waiting for the owner).
    pub fn due(&self, now: i64) -> Option<&Next> {
        if self.state != "running" || self.problem.is_some() {
            return None;
        }
        self.next.first().filter(|n| !n.held && !n.ask && n.due <= now)
    }

    /// Takes the first waiting message and makes the words to type.
    pub fn take_next(&mut self, rules: &[String], now: i64) -> Option<Outgoing> {
        if self.next.is_empty() {
            return None;
        }
        let n = self.next.remove(0);
        let text = if !n.text.is_empty() {
            n.text.clone()
        } else {
            let first_time = !self.ruled.contains(&n.to);
            let last = self.last.get(&n.from).cloned().unwrap_or_default();
            let at = Attach { files: last.blocks.clone(), text: if last.blocks.is_empty() { last.text.clone() } else { String::new() } };
            protocol::hand_off_message(self.id, name(&n.from), &n.task, &at, first_time, rules)
        };
        if !self.ruled.contains(&n.to) {
            self.ruled.push(n.to.clone());
        }
        if !self.ais.contains(&n.to) {
            self.ais.push(n.to.clone());
        }
        if n.hand_off {
            self.hand_offs += 1;
            self.events.push(Event { kind: "handoff".into(), at: now, from: n.from.clone(), to: n.to.clone(), text: n.task.clone(), ..Default::default() });
            // the step this hand-off is: one of its AI's that names what it's asked ("review" → Review), else its first
            let word = n.task.split_whitespace().next().unwrap_or("").to_lowercase();
            let pick = self.steps.iter().position(|s| s.who == n.to && s.state == "todo" && !word.is_empty() && (s.name.to_lowercase().contains(&word) || s.what.to_lowercase().starts_with(&word)))
                .or_else(|| self.steps.iter().position(|s| s.who == n.to && s.state == "todo"));
            match pick.map(|i| &mut self.steps[i]) {
                Some(s) => {
                    s.state = "now".into();
                    s.at = now;
                }
                None => self.steps.push(Step { name: step_name(&n.task), who: n.to.clone(), what: n.task.clone(), state: "now".into(), at: now }),
            }
        }
        self.busy.insert(n.to.clone(), Busy { task: if n.task.is_empty() { "answer you".into() } else { n.task.clone() }, since: now, lines: 0 });
        Some(Outgoing { to: n.to, text })
    }

    /// Typing it didn't work (the box wasn't found, the page was signed out…): the job pauses with the words kept.
    pub fn could_not_type(&mut self, out: &Outgoing, kind: &str, what: &str, now: i64) {
        self.busy.remove(&out.to);
        self.next.insert(0, Next { from: "trivet".into(), to: out.to.clone(), text: out.text.clone(), due: now, hand_off: false, task: String::new(), ..Default::default() });
        self.problem = Some(Problem { spot: out.to.clone(), kind: kind.into(), what: what.into(), message: out.text.clone(), at: now });
        self.state = "paused".into();
        self.events.push(Event { kind: "problem".into(), at: now, from: out.to.clone(), text: what.into(), ..Default::default() });
    }

    /// Reading stopped working or the AI hit its plan's limit while answering.
    pub fn trouble(&mut self, spot: &str, kind: &str, what: &str, now: i64) {
        self.busy.remove(spot);
        self.problem = Some(Problem { spot: spot.into(), kind: kind.into(), what: what.into(), message: String::new(), at: now });
        self.state = "paused".into();
        self.events.push(Event { kind: "problem".into(), at: now, from: spot.into(), text: what.into(), ..Default::default() });
    }

    /// Try again (after Show me the box, a sign-in, or the new page reader): the kept words go first.
    pub fn retry(&mut self, now: i64) {
        self.problem = None;
        if self.state == "paused" {
            self.state = "running".into();
        }
        if let Some(n) = self.next.first_mut() {
            n.due = now;
        }
    }

    pub fn hold(&mut self) {
        if let Some(n) = self.next.first_mut() {
            n.held = !n.held;
        }
    }

    /// Send it: the owner's yes for a hand-off that waits for him.
    pub fn send_now(&mut self, now: i64) {
        if let Some(n) = self.next.first_mut() {
            n.ask = false;
            n.held = false;
            n.due = now;
        }
        if self.state == "waiting" {
            self.state = "running".into();
        }
    }

    pub fn pause(&mut self) {
        if self.state == "running" || self.state == "waiting" {
            self.state = "paused".into();
        }
    }

    pub fn resume(&mut self, now: i64) {
        if self.state == "paused" {
            self.state = "running".into();
            if let Some(n) = self.next.first_mut() {
                n.due = n.due.max(now);
            }
        }
    }

    pub fn stop(&mut self, now: i64) {
        self.state = "stopped".into();
        self.finished = now;
        self.next.clear();
        self.busy.clear();
        self.events.push(Event { kind: "note".into(), at: now, from: "trivet".into(), text: "You stopped the job. Nothing more is typed for it.".into(), ..Default::default() });
    }

    fn finish(&mut self, now: i64) {
        self.state = "done".into();
        self.finished = now;
        // JOB DONE: the lead says the whole job is finished and checked
        for s in self.steps.iter_mut().filter(|s| s.state != "done") {
            s.state = "done".into();
        }
        self.events.push(Event { kind: "note".into(), at: now, from: self.lead.clone(), text: format!("{}: “{}”", name(&self.lead), self.summary), ..Default::default() });
    }

    /// The owner's own words to one or more AIs (the team room's box, Send to all three, Hand to…).
    pub fn say(&mut self, to: &[String], text: &str, owner: &str, hand: bool, now: i64) {
        for t in to {
            let words = if hand { format!("Job {} · from {owner}: {text}", self.id) } else { protocol::owner_note(Some(self.id), owner, text) };
            let first = !self.ruled.contains(t);
            let words = if first { format!("{words}\n\n(You're part of Trivet job {}: {}. Lines Trivet reads: HAND TO: <name> — <what>, JOB DONE: <one line>, File: <path> before a file's code block.)", self.id, self.title) } else { words };
            self.next.insert(0, Next { from: "you".into(), to: t.clone(), text: words, due: now, hand_off: false, task: protocol::short(text, 60), ..Default::default() });
        }
        self.events.push(Event { kind: "you".into(), at: now, from: "you".into(), to: to.join(","), text: text.into(), ..Default::default() });
        if self.state == "waiting" || self.state == "done" {
            self.state = "running".into();
            self.why.clear();
        }
    }

    /// Send back (the job's page): what should change, to one AI; the job runs again.
    pub fn send_back(&mut self, to: &str, text: &str, owner: &str, now: i64) {
        self.state = "running".into();
        self.finished = 0;
        self.summary.clear();
        self.next.insert(0, Next { from: "you".into(), to: to.into(), text: protocol::send_back_message(self.id, owner, text), due: now, hand_off: false, task: protocol::short(text, 60), ..Default::default() });
        self.events.push(Event { kind: "you".into(), at: now, from: "you".into(), to: to.into(), text: format!("Sent back: {text}"), ..Default::default() });
    }

    /// The step the job is on (its index), for "step 3 of 4".
    pub fn step_now(&self) -> usize {
        self.steps.iter().position(|s| s.state == "now").or_else(|| self.steps.iter().position(|s| s.state == "todo")).unwrap_or(self.steps.len().saturating_sub(1))
    }
}

/// Should this hand-off wait for the owner first? (Settings: Hand off by itself, Ask me before hand-offs to.)
fn ask_first(settings: &Value, to: &str) -> Option<String> {
    if settings["autoHandOff"] == false {
        return Some("Hand off by itself is off: Trivet waits for you.".into());
    }
    let who = settings["askBefore"].as_str().unwrap_or("nobody");
    if who == "everyone" || who == to {
        return Some(format!("You asked to see hand-offs to {} first.", if who == "everyone" { "everyone".to_string() } else { name(to).to_string() }));
    }
    None
}

/// "build StereoCard.kt in the Futuristic look" → "StereoCard.kt": a short step name, the first word that says what,
/// capitalised ("write the tests" → "Tests").
fn step_name(task: &str) -> String {
    let skip = ["build", "write", "make", "add", "do", "the", "a", "an", "please", "your", "for", "of", "to", "and"];
    let words: Vec<&str> = task.split_whitespace().filter(|w| !skip.contains(&w.to_lowercase().as_str())).take(1).collect();
    let s = if words.is_empty() { "Part".to_string() } else { words.join(" ") };
    let s = s.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let mut c = s.chars();
    match c.next() {
        Some(f) => protocol::short(&(f.to_uppercase().collect::<String>() + c.as_str()), 22),
        None => "Part".into(),
    }
}

fn cap(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_string();
    }
    let mut i = n;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    s[..i].to_string()
}

/// All of Trivet's jobs (jobs.json).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Book {
    pub next_id: u64,
    pub jobs: Vec<Job>,
}

pub fn path() -> std::path::PathBuf {
    crate::data_dir().join("jobs.json")
}

impl Book {
    pub fn load() -> Book {
        match crate::appfile::read_json(&path()) {
            Some(v) => serde_json::from_value(v).unwrap_or_default(),
            None => Book { next_id: 1, jobs: Vec::new() },
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        crate::appfile::write_json(&path(), &v).map_err(|e| format!("Couldn't save the jobs: {e}"))
    }

    pub fn new_job(&mut self, text: &str, lead: &str, now: i64) -> &mut Job {
        let id = self.next_id.max(self.jobs.iter().map(|j| j.id).max().unwrap_or(0) + 1).max(1);
        self.next_id = id + 1;
        self.jobs.push(Job::new(id, text, lead, now));
        if self.jobs.len() > 200 {
            let drop = self.jobs.len() - 200;
            self.jobs.drain(..drop);
        }
        self.jobs.last_mut().expect("just added")
    }

    pub fn get(&mut self, id: u64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    /// The job the spots are working on: the newest that's still going.
    pub fn current(&mut self) -> Option<&mut Job> {
        self.jobs.iter_mut().rev().find(|j| j.live())
    }

    /// Jobs finished and waiting for the owner's look (the Jobs tab's number).
    pub fn ready(&self) -> usize {
        self.jobs.iter().filter(|j| j.state == "done").count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn st() -> Value {
        crate::settings::merged(&json!({}))
    }

    #[test]
    fn a_job_goes_round_the_team_and_finishes() {
        let mut j = Job::new(14, "Hearth Truck: add a Stock stereo card", "claude", 0);
        let o = j.start("Dragongamer9", &["Claude", "ChatGPT", "Grok"], &["Rule".to_string()], 0);
        assert_eq!(o.to, "claude");
        assert!(j.due(0).is_none());
        j.answered("claude", "Here's the plan.\nSTEP: Card — ChatGPT — build it\nSTEP: Tests — Grok — test it\nHAND TO: ChatGPT — build StereoCard.kt", &[], &st(), 1000);
        assert_eq!(j.steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["Plan", "Card", "Tests"]);
        assert!(j.due(2000).is_none(), "a hand-off waits its pause");
        assert!(j.due(7000).is_some());
        let o = j.take_next(&["Rule".to_string()], 7000).unwrap();
        assert_eq!(o.to, "chatgpt");
        assert!(o.text.starts_with("Job 14 · from Claude: build StereoCard.kt"));
        assert!(o.text.contains("House rules (1)"), "first time ChatGPT hears of the job");
        assert_eq!(j.steps[1].state, "now");
        let blocks = vec![Block { file: "x/StereoCard.kt".into(), lang: "kotlin".into(), code: "a\nb\n".into() }];
        j.answered("chatgpt", "Here's the card.\nHAND TO: Grok — write the tests for StereoCard", &blocks, &st(), 8000);
        let o = j.take_next(&[], 20000).unwrap();
        assert_eq!(o.to, "grok");
        assert!(o.text.contains("File: x/StereoCard.kt"));
        j.answered("grok", "Wrote 31 tests.", &[], &st(), 30000);
        // nothing handed on: back to the lead to review
        assert_eq!(j.next[0].to, "claude");
        assert!(j.next[0].task.starts_with("review Grok"));
        j.take_next(&[], 40000).unwrap();
        j.answered("claude", "Looks right.\nJOB DONE: Looks right. Ready for Dragon.", &[], &st(), 50000);
        assert_eq!(j.state, "done");
        assert_eq!(j.summary, "Looks right. Ready for Dragon.");
        assert_eq!(j.hand_offs, 3);
        assert!(j.steps.iter().all(|s| s.state == "done"));
        assert_eq!(j.title, "Hearth Truck: add a Stock stereo card");
    }

    #[test]
    fn hand_offs_wait_for_the_owner_when_settings_say_so() {
        let mut j = Job::new(1, "x", "claude", 0);
        j.start("D", &["Claude"], &[], 0);
        let s = crate::settings::merged(&json!({"askBefore": "grok"}));
        j.answered("claude", "HAND TO: Grok — test", &[], &s, 0);
        assert!(j.next[0].ask && j.due(99999).is_none());
        j.send_now(5);
        assert!(j.due(5).is_some());
        let s = crate::settings::merged(&json!({"maxHandOffs": 1}));
        j.take_next(&[], 10);
        j.answered("grok", "HAND TO: Claude — review", &[], &s, 20);
        assert!(j.next[0].ask, "the most hand-offs stops it");
        let off = crate::settings::merged(&json!({"autoHandOff": false}));
        let mut k = Job::new(2, "y", "claude", 0);
        k.answered("claude", "HAND TO: ChatGPT — go", &[], &off, 0);
        assert!(k.next[0].ask);
    }

    #[test]
    fn hold_pause_and_a_box_that_cant_be_found() {
        let mut j = Job::new(1, "x", "claude", 0);
        j.answered("claude", "HAND TO: ChatGPT — go", &[], &st(), 0);
        j.hold();
        assert!(j.due(99999).is_none());
        j.hold();
        j.pause();
        assert!(j.due(99999).is_none());
        j.resume(10);
        let o = j.take_next(&[], 99999).unwrap();
        j.could_not_type(&o, "box", "Trivet can't find ChatGPT's message box.", 100);
        assert_eq!(j.state, "paused");
        assert_eq!(j.next[0].text, o.text, "the message is kept");
        assert!(j.due(200).is_none());
        j.retry(300);
        assert_eq!(j.due(300).map(|n| n.text.clone()), Some(o.text.clone()));
    }

    #[test]
    fn the_book_keeps_jobs() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_DATA_HOME", d.path());
        let mut b = Book::load();
        let id = b.new_job("first", "claude", 1).id;
        b.save().unwrap();
        let mut c = Book::load();
        assert_eq!(c.get(id).map(|j| j.text.clone()), Some("first".into()));
        assert_eq!(c.new_job("second", "grok", 2).id, id + 1);
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[test]
    fn step_names() {
        assert_eq!(step_name("build StereoCard.kt in the Futuristic look"), "StereoCard.kt");
        assert_eq!(step_name("review Grok's part"), "Review");
        assert_eq!(step_name("write the tests for StereoFeed"), "Tests");
        assert_eq!(step_name(""), "Part");
    }
}
