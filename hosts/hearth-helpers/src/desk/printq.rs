//! hearth-printq: what's waiting to print and what printed (CUPS), and the scanners SANE finds.
use super::*;
use crate::obj;
use crate::py::path::*;

fn job_id(s: &str) -> bool {
    s.rsplit_once('-').is_some_and(|(p, n)| (1..=127).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.@-".contains(&c)) && (1..=9).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()))
}
fn device(s: &str) -> bool { (1..=200).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.:@/=,+%() -".contains(&c)) }
fn me() -> String { ["LOGNAME", "USER", "LNAME", "USERNAME"].iter().find_map(|k| py::env(k)).unwrap_or_else(user) }
fn need(p: &str) -> Res<()> { if run::has(p) { Ok(()) } else { no(format!("{p} isn't on this system (the printing service's tools)")) } }

/// The first n words, then what's left.
fn words(l: &str, n: usize) -> (Vec<&str>, &str) {
    let (mut v, mut r) = (Vec::new(), l.trim_start());
    while v.len() < n && !r.is_empty() { let i = r.find(char::is_whitespace).unwrap_or(r.len()); v.push(&r[..i]); r = r[i..].trim_start(); }
    (v, r)
}
fn jobs_of(t: &str, state: &str) -> Vec<J> {
    t.lines().filter_map(|l| {
        let (f, when) = words(l, 3);
        if f.len() < 3 || !job_id(f[0]) { return None; }
        let (p, n) = f[0].rsplit_once('-')?;
        Some(obj! {"id" => f[0], "num" => n.parse::<i64>().ok()?, "printer" => p, "user" => f[1], "size" => f[2].parse::<i64>().unwrap_or(0), "when" => when.trim(), "state" => state, "title" => ""})
    }).collect()
}
/// `lpq -a`: (job number, "active"…, the file's name)
fn title(l: &str) -> Option<(i64, &str, &str)> {
    let (f, rest) = words(l.trim(), 3);
    let (name, size) = rest.strip_suffix(" bytes")?.rsplit_once(char::is_whitespace)?;
    if name.trim().is_empty() || size.is_empty() || !size.bytes().all(|c| c.is_ascii_digit()) { return None; }
    Some((f.get(2)?.parse().ok()?, f[0], name.trim_end()))
}
fn printers(t: &str) -> Vec<J> {
    let lines: Vec<&str> = t.lines().collect();
    lines.iter().enumerate().filter_map(|(i, l)| {
        let (name, r) = l.strip_prefix("printer ")?.split_once(' ')?;
        let r = r.strip_prefix("is ").unwrap_or(r);
        let state = if r.starts_with("idle") { "idle" } else if r.strip_prefix("now printing ").is_some_and(|x| !x.is_empty() && !x.starts_with(' ')) { "printing" } else if r.starts_with("disabled") { "disabled" } else { return None };
        Some(obj! {"name" => name, "state" => state, "reason" => lines.get(i + 1).and_then(|n| n.strip_prefix('\t')).unwrap_or("").trim()})
    }).collect()
}
fn jobs() -> Res {
    need("lpstat")?;
    let pr = tell(&["lpstat", "-p"], 20.0).1;
    let mut waiting = jobs_of(&tell(&["lpstat", "-W", "not-completed", "-o"], 20.0).1, "waiting");
    let mut done = jobs_of(&tell(&["lpstat", "-W", "completed", "-o"], 20.0).1, "done");
    done.drain(..done.len().saturating_sub(15));
    if run::has("lpq") {
        let q = tell(&["lpq", "-a"], 20.0).1;
        for j in &mut waiting {
            if let Some((_, rank, name)) = q.lines().filter_map(title).filter(|t| Some(t.0) == j.get("num").i()).last() { j.set("title", name); j.set("state", if rank == "active" { "printing" } else { "waiting" }); }
        }
    }
    let mut cur = String::new();
    for l in tell(&["lpstat", "-W", "not-completed", "-l", "-o"], 20.0).1.lines() {
        let first = l.split(char::is_whitespace).next().unwrap_or("");
        if first.len() < l.len() && first.rsplit_once('-').is_some_and(|(a, n)| !a.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) { cur = first.into(); continue; }
        let held = l.contains("job-hold-until") || l.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "held");
        if held { if let Some(j) = waiting.iter_mut().find(|j| j.get("id").s() == cur) { j.set("state", "held"); } }
    }
    let me = me();
    for j in waiting.iter_mut().chain(done.iter_mut()) { let mine = j.get("user").s() == me; j.set("mine", mine); }
    done.reverse();
    Ok(obj! {"printers" => printers(&pr), "jobs" => waiting, "done" => done})
}
fn job(what: &str, id: &str) -> Res {
    let me = me();
    if what != "cancel-all" && !job_id(id) { return no("not a print job"); }
    let cmd: Vec<&str> = match what { "cancel-all" => vec!["cancel", "-u", &me], "cancel" => vec!["cancel", id], w => vec!["lp", "-i", id, "-H", w] };
    need(cmd[0])?;
    let (code, out, err) = tell(&cmd, 20.0);
    let t: String = if err.is_empty() { &out } else { &err }.trim().chars().take(200).collect();
    if code != 0 { return no(if t.is_empty() { "the printing service said no".into() } else { t }); }
    Ok(obj! {"ok" => true})
}
fn scanners() -> Res {
    need("scanimage")?;
    let t = tell(&["scanimage", "-L"], 60.0).1;
    let found: Vec<J> = t.lines().filter_map(|l| {
        let (d, n) = l.strip_prefix("device `")?.split_once("' is ")?;
        device(d).then(|| obj! {"device" => d, "name" => n.strip_prefix("a ").unwrap_or(n).trim()})
    }).collect();
    Ok(obj! {"scanners" => found})
}
fn scan_test(d: &str) -> Res {
    need("scanimage")?;
    if !device(d) { return no("not a scanner"); }
    let f = join(&py::env("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()), "hearth-scan-test.png");
    let _ = std::fs::remove_file(py::p(&f));
    let (code, out, err) = tell(&["scanimage", "-d", d, "--format=png", "--resolution", "75", "-o", &f], 180.0);
    if code != 0 || !isfile(&f) { return no(format!("the scanner didn't scan: {}", last_line(if err.is_empty() { &out } else { &err }, 160).unwrap_or_else(|| "no answer".into()))); }
    Ok(obj! {"ok" => true, "file" => f})
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    answer(match a[..] {
        ["jobs", ..] => Some(jobs()),
        ["cancel-all", ..] => Some(job("cancel-all", "")),
        [w @ ("cancel" | "hold" | "resume"), j] => Some(job(w, j)),
        ["scanners", ..] => Some(scanners()),
        ["scan-test", d] => Some(scan_test(d)),
        _ => None,
    })
}
