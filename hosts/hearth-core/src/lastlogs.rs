//! Send logs on the from-scratch Hearth: how the last start ended (turned off, the kernel crashed, or it stopped: a hang
//! or a power cut), what the kernel said last, which graphics driver is used and why, and the logs of this start and
//! the one before. hearth-init keeps them (os-bases/scratch/init/src/crash.rs); on every other edition there's nothing
//! here and nothing is added. Read only: nothing is sent unless a person presses Send logs.

use serde_json::Value;
use std::path::Path;

/// The end of a log, in whole lines, at most `max` bytes.
fn end(text: &str, max: usize) -> String {
    if text.len() <= max { return text.trim_end().to_string(); }
    let mut from = text.len() - max;
    while !text.is_char_boundary(from) { from += 1; }
    let from = text[from..].find('\n').map(|i| from + i + 1).unwrap_or(from);
    format!("[… {} KB of older lines left out …]\n{}", from / 1024, text[from..].trim_end())
}

fn read(p: &Path) -> String { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() }

/// The names of your networks and Bluetooth things, which the network's and Bluetooth's logs are full of.
fn without_names(text: &str) -> String {
    let mut t = text.to_string();
    for (re, to) in [(r#"(connection|access point|network|SSID|ssid|Added|device)(\s*[:=]?\s*)(['"])[^'"\n]*['"]"#, "$1$2$3[name]$3"),
                     (r"\b(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}\b", "[hardware address]")] {
        if let Ok(r) = regex::Regex::new(re) { t = r.replace_all(&t, to).into_owned(); }
    }
    t
}

/// Every log in a start's folder: the ones that say why something went wrong first and longer.
fn folder(dir: &Path, crash_only: bool) -> String {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| if n.starts_with("crash-") { crash_only } else { !crash_only && (n.ends_with(".log") || n == "start-times") }).collect();
    let rank = |n: &str| ["kernel.log", "hearth-init.log", "login.log", "firebox.log", "start-times"].iter().position(|x| *x == n).unwrap_or(9);
    names.sort_by_key(|n| (rank(n), n.clone()));
    let mut out = String::new();
    for n in names {
        let mut t = read(&dir.join(&n));
        // Samba's list of what changed on the shares is people's own files, by name.
        if t.contains("smbd_audit") { t = t.lines().filter(|l| !l.contains("smbd_audit")).map(|l| format!("{l}\n")).collect(); }
        if t.trim().is_empty() { continue; }
        out.push_str(&format!("--- {n}\n{}\n\n", end(&t, if crash_only { 40_000 } else if rank(&n) < 9 { 24_000 } else { 6_000 })));
    }
    without_names(&out)
}

/// The kernel's lines about programs that crashed or were stopped for want of memory, and its own faults.
fn faults(kernel: &str) -> String {
    let bad = ["segfault at", "general protection", "trap invalid opcode", "Out of memory", "oom-kill", "BUG:", "Oops", "WARNING: CPU", "Kernel panic", "blocked for more than", "watchdog:", "NVRM: Xid", "GPU HANG", "ring gfx", "soft lockup"];
    let v: Vec<&str> = kernel.lines().filter(|l| bad.iter().any(|b| l.contains(b))).collect();
    v[v.len().saturating_sub(120)..].join("\n")
}

/// What happened, in words.
fn how(last: &Value) -> &'static str {
    match last["ended"].as_str() {
        Some("clean") => "The last start was turned off properly.",
        Some("crash") => "The last start ended because the kernel crashed.",
        Some("stopped") => "The last start stopped without turning off: a hang, a power cut, or the power button held.",
        _ => "How the last start ended isn't known (the first start, or nothing is kept on this disk).",
    }
}

/// The one log of Hearth from scratch, ready to put in a report ("" on every other edition): what went wrong, the last minutes or the ones around
/// the time in `note`, and everything. hearth-log (os-bases/scratch/log) finds them, and has cleaned them.
pub fn one_log(note: &str) -> String {
    if !Path::new("/bin/hearth-log").exists() { return String::new(); }
    match crate::system::run_timeout("/bin/hearth-log", &["report", "--note", note], std::time::Duration::from_secs(20)) {
        Ok(t) => t,
        Err(e) => format!("\n===== Hearth log =====\n(it couldn't be read: {e})\n"),
    }
}

/// A report as it may be sent from Hearth from scratch: through the one log's own cleaner too, which knows more than logs.rs's (web addresses, your own
/// files' names). None on every other edition, or when it couldn't be cleaned.
pub fn cleaned(report: &str) -> Option<String> {
    if !Path::new("/bin/hearth-log").exists() { return None; }
    crate::system::run_input("/bin/hearth-log", &["clean"], Some(report), std::time::Duration::from_secs(60)).ok()
}

/// The sections, in order; none on an edition without hearth-init. `run`: /run/hearth. `logs`: /data/system/log.
pub fn sections(run: &Path, logs: &Path) -> Vec<(&'static str, String)> {
    if !run.join("drivers-loaded").exists() && !run.join("last-start.json").exists() { return Vec::new(); }
    let last: Value = serde_json::from_str(&read(&run.join("last-start.json"))).unwrap_or_default();
    let mut first = format!("{}\n", how(&last));
    for (f, name) in [("problems", "What went wrong at this start"), ("graphics.json", "The graphics driver"), ("start.json", "The system that started")] {
        let t = read(&run.join(f));
        if !t.trim().is_empty() { first.push_str(&format!("\n{name}:\n{}\n", t.trim_end())); }
    }
    let mut out = vec![("How the last start ended", first)];
    let mut add = |title, body: String| if !body.trim().is_empty() { out.push((title, body)); };
    let (now, before) = (logs.join("0"), logs.join("1"));
    add("The kernel's last words before it crashed", folder(&before, true));
    let (a, b) = (faults(&read(&before.join("kernel.log"))), faults(&read(&now.join("kernel.log"))));
    add("Crashed programs and hangs (the kernel's lines)", format!("{}{}", if b.is_empty() { String::new() } else { format!("This start:\n{b}\n") }, if a.is_empty() { String::new() } else { format!("The start before:\n{a}\n") }));
    add("The start before this one: its logs", folder(&before, false));
    add("This start's logs", folder(&now, false));
    add("This PC's parts", read(&now.join("parts.txt")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_told_with_the_kernels_last_words() {
        let d = tempfile::tempdir().unwrap();
        let (run, logs) = (d.path().join("run"), d.path().join("log"));
        assert!(sections(&run, &logs).is_empty(), "nothing on other editions");
        for p in [&run, &logs.join("0"), &logs.join("1")] { std::fs::create_dir_all(p).unwrap(); }
        std::fs::write(run.join("last-start.json"), r#"{"ended": "crash", "logs": "x", "crash": ["crash-dmesg-1.txt"]}"#).unwrap();
        std::fs::write(run.join("graphics.json"), r#"{"driver":"nouveau","why":"its driver found no card"}"#).unwrap();
        std::fs::write(logs.join("1/crash-dmesg-1.txt"), "Kernel panic - not syncing: sysrq").unwrap();
        std::fs::write(logs.join("1/kernel.log"), format!("{}[ 9.1] game[88]: segfault at 0 ip 1\n", "[ 1.0] fine\n".repeat(9000))).unwrap();
        std::fs::write(logs.join("1/network.log"), "wifi: connection 'Smith Family' of aa:bb:cc:dd:ee:ff\n").unwrap();
        std::fs::write(logs.join("0/hearth-init.log"), "Hearth is up\n").unwrap();
        std::fs::write(logs.join("0/secret.txt"), "not a log").unwrap();
        let s = sections(&run, &logs);
        let all = s.iter().map(|(t, b)| format!("== {t}\n{b}")).collect::<Vec<_>>().join("\n");
        assert_eq!(s[0].0, "How the last start ended");
        assert!(s[0].1.contains("the kernel crashed") && s[0].1.contains("nouveau"));
        for want in ["Kernel panic - not syncing", "The start before:\n[ 9.1] game[88]: segfault", "Hearth is up", "older lines left out"] { assert!(all.contains(want), "{want}"); }
        for not in ["Smith", "aa:bb", "not a log"] { assert!(!all.contains(not), "{not}"); }
        assert!(all.len() < 80_000, "{}", all.len());
    }

    #[test]
    fn every_ending_has_its_words() {
        let w = |s: &str| how(&serde_json::json!({"ended": s}));
        assert!(w("clean").contains("properly") && w("stopped").contains("hang") && w("").contains("isn't known"));
    }
}
