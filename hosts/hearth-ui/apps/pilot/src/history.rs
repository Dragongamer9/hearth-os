//! What Hearth Pilot did (board "The app"): each job with its time, what was said, how many actions, how long, whether
//! any AI was used and what Claude cost, and what can be done again. ~/.local/share/hearth/pilot/history.json, written
//! whole and safely (hearth_ui::settings_file: atomic, with a .bak; a file that can't be read is never written over).

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Job {
    /// seconds since 1970
    pub at: i64,
    /// what you said
    pub asked: String,
    /// what it did, in one line ("Made December clips and moved 3 recordings in")
    pub did: String,
    pub actions: u32,
    pub plans: u32,
    pub pictures: u32,
    pub secs: f64,
    /// no AI at all (a quick command)
    pub no_ai: bool,
    pub cost: f64,
    /// finished, stopped, or why it couldn't
    pub outcome: String,
    /// you said yes to a risky step in it
    pub said_yes: bool,
    /// a game it played
    pub game: String,
    /// files it moved, kept so Undo puts each back exactly (files.rs)
    pub moved: crate::files::Moved,
    /// Undo has put the files back
    pub undone: bool,
}

pub fn file() -> std::path::PathBuf {
    crate::voice::home().join("history.json")
}

pub fn to_json(j: &Job) -> Value {
    json!({"at": j.at, "asked": j.asked, "did": j.did, "actions": j.actions, "plans": j.plans, "pictures": j.pictures, "secs": j.secs,
        "noAi": j.no_ai, "cost": j.cost, "outcome": j.outcome, "saidYes": j.said_yes, "game": j.game,
        "moved": j.moved.moves.iter().map(|(a, b)| json!([a.to_string_lossy(), b.to_string_lossy()])).collect::<Vec<_>>(),
        "made": j.moved.made.iter().map(|d| d.to_string_lossy()).collect::<Vec<_>>(), "undone": j.undone})
}

pub fn from_json(v: &Value) -> Job {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let n = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    Job {
        at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
        asked: s("asked"),
        did: s("did"),
        actions: n("actions") as u32,
        plans: n("plans") as u32,
        pictures: n("pictures") as u32,
        secs: n("secs"),
        no_ai: v.get("noAi").and_then(Value::as_bool).unwrap_or(false),
        cost: n("cost"),
        outcome: s("outcome"),
        said_yes: v.get("saidYes").and_then(Value::as_bool).unwrap_or(false),
        game: s("game"),
        moved: crate::files::Moved {
            moves: v.get("moved").and_then(Value::as_array).map(|a| a.iter().filter_map(|m| Some((m.get(0)?.as_str()?.into(), m.get(1)?.as_str()?.into()))).collect()).unwrap_or_default(),
            made: v.get("made").and_then(Value::as_array).map(|a| a.iter().filter_map(|m| m.as_str().map(Into::into)).collect()).unwrap_or_default(),
        },
        undone: v.get("undone").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// Puts back the files a job moved, exactly, and marks it undone (board "The app": Undo). Returns a plain line.
pub fn undo_files(at: i64) -> Result<String, String> {
    let jobs = load()?;
    let j = jobs.iter().find(|j| j.at == at).ok_or("That job isn't in the history any more.")?;
    if j.undone {
        return Ok("Already put back.".into());
    }
    let (back, not) = crate::files::undo(&j.moved);
    hearth_ui::settings_file::update_json(&file(), |m| {
        if let Some(Value::Array(list)) = m.get_mut("jobs") {
            for x in list.iter_mut().filter(|x| x.get("at").and_then(Value::as_i64) == Some(at)) {
                x["undone"] = json!(true);
            }
        }
    })
    .map_err(|e| format!("The history couldn't be saved: {e}"))?;
    Ok(match (back, not.len()) {
        (b, 0) => format!("Put {b} file{} back where {} were.", if b == 1 { "" } else { "s" }, if b == 1 { "it" } else { "they" }),
        (b, n) => format!("Put {b} back. {n} couldn't go back: {}.", not.join("; ")),
    })
}

/// Every job, newest first. Err when the file is there but can't be read (it's then left alone).
pub fn load() -> Result<Vec<Job>, String> {
    let f = file();
    let t = match std::fs::read_to_string(&f) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("The history couldn't be read: {e}")),
    };
    let v: Value = serde_json::from_str(&t).map_err(|_| "The history file is damaged, so it's left as it is.".to_string())?;
    let mut jobs: Vec<Job> = v.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(from_json).collect();
    jobs.sort_by(|a, b| b.at.cmp(&a.at));
    Ok(jobs)
}

/// Adds a job (kept: the newest 2000), read and written under the file's lock so nothing is lost.
pub fn add(j: Job) -> Result<(), String> {
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    hearth_ui::settings_file::update_json(&f, |m| {
        let mut jobs = m.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
        jobs.insert(0, to_json(&j));
        jobs.truncate(2000);
        m.insert("jobs".into(), Value::Array(jobs));
    })
    .map(|_| ())
    .map_err(|e| format!("The history couldn't be saved: {e}"))
}

/// This week's numbers: things done, the share done with no AI (0-100), and what Claude cost.
pub fn week(jobs: &[Job], now: i64) -> (u32, u32, f64) {
    let since = now - 7 * 86400;
    let w: Vec<&Job> = jobs.iter().filter(|j| j.at >= since).collect();
    let done: u32 = w.iter().map(|j| j.actions.max(1)).sum();
    let jobs_n = w.len() as f64;
    let no_ai = if w.is_empty() { 0 } else { ((w.iter().filter(|j| j.no_ai).count() as f64 / jobs_n) * 100.0).round() as u32 };
    (done, no_ai, w.iter().map(|j| j.cost).sum())
}

/// The jobs asked for more than once (to "Do it again"), most asked first.
pub fn again(jobs: &[Job]) -> Vec<String> {
    let mut seen: Vec<(String, u32)> = Vec::new();
    for j in jobs.iter().filter(|j| j.game.is_empty() && !j.no_ai && j.outcome == "finished") {
        let k = j.asked.trim().to_string();
        if k.is_empty() {
            continue;
        }
        match seen.iter_mut().find(|(a, _)| a.eq_ignore_ascii_case(&k)) {
            Some(s) => s.1 += 1,
            None => seen.push((k, 1)),
        }
    }
    seen.sort_by(|a, b| b.1.cmp(&a.1));
    seen.into_iter().take(3).map(|(a, _)| a).collect()
}

/// The small line under a job ("9 actions · 3.8 s", "1 action · 0.3 s · no AI").
pub fn detail(j: &Job) -> String {
    if !j.game.is_empty() {
        return format!("{} min", ((j.secs / 60.0).round() as u64).max(1));
    }
    let mut d = format!("{} action{} · {:.1} s", j.actions, if j.actions == 1 { "" } else { "s" }, j.secs);
    if j.no_ai {
        d.push_str(" · no AI");
    }
    if j.outcome != "finished" && !j.outcome.is_empty() {
        d.push_str(&format!(" · {}", j.outcome));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(at: i64, asked: &str, actions: u32, no_ai: bool, cost: f64) -> Job {
        Job { at, asked: asked.into(), did: asked.into(), actions, no_ai, cost, outcome: "finished".into(), secs: 1.0, ..Default::default() }
    }

    #[test]
    fn the_week_is_counted_like_the_mockup() {
        let now = 1_000_000;
        let jobs = vec![job(now - 10, "a", 9, false, 0.2), job(now - 20, "b", 1, true, 0.0), job(now - 9 * 86400, "c", 50, false, 9.0)];
        let (done, no_ai, cost) = week(&jobs, now);
        assert_eq!(done, 10);
        assert_eq!(no_ai, 50);
        assert!((cost - 0.2).abs() < 1e-9);
    }

    #[test]
    fn jobs_asked_twice_can_be_done_again() {
        let jobs = vec![job(3, "Tidy my Downloads by type", 4, false, 0.0), job(2, "tidy my downloads by type", 4, false, 0.0), job(1, "volume up", 1, true, 0.0)];
        assert_eq!(again(&jobs), vec!["Tidy my Downloads by type".to_string()]);
    }

    #[test]
    fn details_read_like_the_board() {
        assert_eq!(detail(&job(0, "x", 9, false, 0.0)), "9 actions · 1.0 s");
        assert_eq!(detail(&job(0, "x", 1, true, 0.0)), "1 action · 1.0 s · no AI");
        assert_eq!(from_json(&to_json(&job(5, "x", 2, false, 0.5))), job(5, "x", 2, false, 0.5));
        let mut j = job(6, "tidy", 2, false, 0.1);
        j.moved = crate::files::Moved { moves: vec![("/h/Downloads/a.png".into(), "/h/Pictures/a.png".into())], made: vec!["/h/Pictures".into()] };
        assert_eq!(from_json(&to_json(&j)), j);
    }
}
