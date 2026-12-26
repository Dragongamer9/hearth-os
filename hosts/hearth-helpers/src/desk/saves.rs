//! hearth-saves: every game's saves found, backed up into ~/Saved Games/Backups and put back, by Ludusavi.
use super::*;
use crate::obj;
use crate::py::path::*;

fn folder() -> String { joins(&expanduser("~"), &["Saved Games", "Backups"]) }
fn ludusavi() -> Option<String> { run::which("ludusavi").or_else(|| Some("/usr/libexec/hearth/ludusavi".to_string()).filter(|f| exists(f))) }
/// Said on stderr, as Python's SystemExit does.
fn stop(t: &str) -> ! { crate::common::out::fail(t) }
/// None: it said something that isn't an answer (`Err`: its words).
fn ask(args: &[&str], secs: f64) -> Result<J, String> {
    let Some(exe) = ludusavi() else { return Err("error: Ludusavi isn't on this Hearth".into()) };
    let argv: Vec<&str> = std::iter::once(exe.as_str()).chain(args.iter().copied()).collect();
    match run::run(&argv, secs) {
        Ok(d) => {
            let t = if d.out.is_empty() { "{}" } else { &d.out };
            json::loads(t).ok_or_else(|| { let w: Vec<char> = run::why(&d).chars().collect(); format!("error: Ludusavi said: {}", w[w.len().saturating_sub(300)..].iter().collect::<String>()) })
        }
        Err(run::Failed::TooLong) => { py::say("error: Ludusavi took too long"); crate::common::out::finish(1) }
        Err(run::Failed::Start(e)) => Err(format!("error: Ludusavi doesn't start: {}", py::strerror(e.raw_os_error().unwrap_or(0)))),
    }
}
fn games(api: &J) -> Vec<J> {
    let or = |v: &J| if v.is_null() { J::from("") } else { v.clone() };
    let mut out: Vec<J> = api.get("games").items().iter().map(|(n, g)| {
        let f = g.get("files").items();
        obj! {"name" => n, "bytes" => f.iter().map(|x| x.1.get("bytes").i().unwrap_or(0)).sum::<i64>(), "files" => f.len(), "decision" => or(g.get("decision")), "change" => or(g.get("change"))}
    }).collect();
    out.sort_by_key(|g| g.get("name").s().to_lowercase());
    out
}
fn status() -> J {
    let dir = folder();
    if ludusavi().is_none() { return obj! {"ludusavi" => false, "games" => J::Arr(vec![]), "folder" => dir}; }
    let found = games(&ask(&["backup", "--preview", "--api", "--force"], 1800.0).unwrap_or_else(|e| stop(&e)));
    let backed = if isdir(&dir) { ask(&["restore", "--preview", "--api", "--force", "--path", &dir], 1800.0).map(|r| games(&r)).unwrap_or_default() } else { vec![] };
    let has = |l: &[J], g: &J| l.iter().any(|x| x.get("name").s() == g.get("name").s());
    let only: Vec<J> = backed.iter().filter(|b| !has(&found, b)).map(|b| b.clone().with("backedUp", true).with("here", false)).collect();
    let all: Vec<J> = found.into_iter().map(|g| { let b = has(&backed, &g); g.with("backedUp", b) }).chain(only).collect();
    let last = { use std::os::unix::fs::MetadataExt; stat(&dir).map(|m| py::strftime_at("%Y-%m-%d %H:%M", m.mtime())).unwrap_or_default() };
    obj! {"ludusavi" => true, "games" => all, "folder" => dir, "last" => last}
}
fn run_all(what: &str, names: &[&str]) -> J {
    let dir = folder();
    let mut args = vec![what, "--api", "--force", "--path", &dir];
    args.extend(names);
    // Hours of copying are begun once: a crash here isn't answered by doing it all again.
    crate::switch::changing("Ludusavi may have finished, but its answer was lost: look at the list again");
    let r = ask(&args, 3600.0).unwrap_or_else(|e| stop(&e));
    let n = |k: &str| { let v = r.get("overall").get(k); if v.is_null() { J::from(0) } else { v.clone() } };
    obj! {"ok" => true, "games" => n("processedGames"), "bytes" => n("processedBytes")}
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let dir = folder();
    answer(match a[..] {
        ["status"] => Some(Ok(status())),
        ["backup", ref names @ ..] => { if let Err(e) = std::fs::create_dir_all(py::p(&dir)) { stop(&format!("error: {dir} can't be made: {}", py::strerror(e.raw_os_error().unwrap_or(0)))) } Some(Ok(run_all("backup", names).with("folder", dir))) }
        ["restore", ref names @ ..] => { if !isdir(&dir) { stop(&format!("error: there are no backups in {dir} yet")) } Some(Ok(run_all("restore", names))) }
        _ => None,
    })
}
