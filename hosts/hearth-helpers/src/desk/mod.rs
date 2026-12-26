//! The small programs behind Hearth Settings' pages and the desktop: a module each, the same commands and answers as the
//! Python one of the same name (its description at the top of desktop/shell/<name> is the list of commands).
//! Wrong use is answered by the Python one: it prints that description.
pub mod menu;
pub mod notify;
pub mod phone;
pub mod printq;
pub mod saves;
pub mod services;

use crate::py::{self, json::{self, J}, run};

/// Words for the person when it didn't work.
pub struct No(pub String);
pub type Res<T = J> = Result<T, No>;
pub fn no<T>(s: impl Into<String>) -> Res<T> { Err(No(s.into())) }
impl From<std::io::Error> for No { fn from(e: std::io::Error) -> No { No(e.raw_os_error().map(py::strerror).unwrap_or_else(|| e.to_string())) } }

/// Prints the answer as one JSON line, or "error: …" and exit code 1. None: not a command of this program.
fn answer(r: Option<Res>) -> i32 {
    match r {
        Some(Ok(v)) => { py::say(&v.dumps()); 0 }
        Some(Err(No(w))) => { py::say(&format!("error: {w}")); 1 }
        None => { crate::switch::leave_to_python(); eprintln!("Hearth: that isn't one of this helper's commands"); 2 }
    }
}
/// What a page sent along: $HEARTH_INPUT, else what's typed in (never waited for at a keyboard).
fn input() -> String {
    if let Some(v) = std::env::var_os("HEARTH_INPUT") { return py::from_os(&v); }
    use std::io::{IsTerminal, Read};
    let mut b = Vec::new();
    if !std::io::stdin().is_terminal() { let _ = std::io::stdin().read_to_end(&mut b); }
    py::from_bytes(&b)
}
fn input_json() -> Res { let t = input(); if t.is_empty() { Ok(J::Obj(vec![])) } else { json::loads(&t).map_or_else(|| no("bad input"), Ok) } }
/// (exit code, what it printed, what it complained); 127 when it can't run or takes too long.
fn tell(cmd: &[&str], secs: f64) -> (i32, String, String) {
    let argv: Vec<_> = cmd.iter().map(|a| py::to_os(a)).collect();
    match crate::common::run::run_with(&argv, secs, None, &[("LC_ALL", "C")]) {
        Ok(d) => (d.code, d.out, d.err),
        Err(run::Failed::Start(e)) => { let n = e.raw_os_error().unwrap_or(0); (127, String::new(), format!("[Errno {n}] {}: '{}'", py::strerror(n), cmd[0])) }
        Err(run::Failed::TooLong) => (127, String::new(), "it took too long".into()),
    }
}
/// The last line of something, at most n letters.
fn last_line(t: &str, n: usize) -> Option<String> { t.trim().lines().last().map(|l| l.chars().take(n).collect()) }
/// "name.desktop" as an app's id may look.
fn app_id(s: &str) -> bool { s.strip_suffix(".desktop").is_some_and(|b| (1..=200).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.+-".contains(&c))) }
/// "My App!" → "my-app"
fn slug(s: &str, without: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() { o.push(c); } else if !o.ends_with('-') { o.push('-'); } }
    let o: String = o.trim_matches('-').chars().take(40).collect();
    if o.is_empty() { without.into() } else { o }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_for_new_files() {
        for (a, b) in [("My App!", "my-app"), ("--", "app"), ("Été 2", "t-2"), ("a  b", "a-b")] { assert_eq!(slug(a, "app"), b); }
        assert!(app_id("org.x_Y+1-2.desktop") && !app_id(".desktop") && !app_id("a/b.desktop") && !app_id("a.desktop\n"));
    }
}
