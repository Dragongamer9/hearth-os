//! hearth-log: Hearth's one log (os-bases/scratch/LOGS.md).
//!
//!   hearth-log keep                          the service that writes it
//!   hearth-log say PART info|warn|error WHAT [HOW IT ENDED]     a line, from a script
//!   hearth-log show [PART] [--wrong] [-n LINES]                 the newest lines (PART by its new name or its old one)
//!   hearth-log clean                         what comes in, line by line, without what may never be written or sent
//!   hearth-log report [--note WORDS] [--most BYTES]             what Send logs puts first (hosts/hearth-core/src/lastlogs.rs)

use hearth_log::{keep, line, names, read, Event, Level};
use std::path::Path;

fn text(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// What this start is, on what PC: the first lines of each start.
fn first(fresh: bool) -> Vec<Event> {
    if !fresh {
        return vec![Event::new("log", Level::Warn, "the log's keeper was started again")];
    }
    let id = |f: &str| text(&format!("/sys/class/dmi/id/{f}"));
    let release = text("/etc/os-release");
    let os = |k: &str| release.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches('"').to_string();
    let cpu = text("/proc/cpuinfo").lines().find_map(|l| l.strip_prefix("model name")).map(|l| l.trim_start_matches([' ', '\t', ':']).to_string()).unwrap_or_default();
    let mem = text("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|l| l.trim().split(' ').next().and_then(|n| n.parse::<u64>().ok())).unwrap_or(0) >> 10;
    vec![
        Event::new("start", Level::Info, &format!("a new start: {} {}, kernel {}", os("PRETTY_NAME="), os("VERSION_ID="), text("/proc/sys/kernel/osrelease"))),
        Event::new("start", Level::Info, &format!("this PC: {} {}, firmware {} {}, {cpu}, {mem} MB of memory", id("sys_vendor"), id("product_name"), id("bios_vendor"), id("bios_version"))),
    ]
}

/// The PC's administrators may read it.
fn wheel() -> Option<u32> {
    text("/etc/group").lines().find_map(|l| l.strip_prefix("wheel:")?.split(':').nth(1)?.parse().ok())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let after = |k: &str| a.iter().position(|x| x == k).and_then(|n| a.get(n + 1)).cloned();
    let base = Path::new(hearth_log::BASE);
    match w.as_slice() {
        ["keep"] => {
            keep::trim_raw(Path::new("/data/system/log"), keep::MOST_RAW);
            if let Err(e) = keep::keep(keep::Place::real(wheel()), &first, &|| false) {
                println!("{e}");
                std::process::exit(1);
            }
        }
        ["say", part, level, what, more @ ..] => {
            let Some(level) = Level::read(level) else {
                eprintln!("info, warn, error or crash");
                std::process::exit(2);
            };
            hearth_log::event(Event { pid: 0, ..Event::new(part, level, what) }.ended(&more.join(" ")));
        }
        ["show", rest @ ..] => {
            let n: usize = after("-n").and_then(|n| n.parse().ok()).unwrap_or(200);
            let part = rest.first().filter(|p| !p.starts_with('-'));
            let all = read::newest(base, 16 << 20);
            let v: Vec<&str> = all.iter().flat_map(|x| x.1.lines()).filter(|l| {
                let r = line::read(l);
                part.is_none_or(|p| r.as_ref().is_some_and(|r| r.part == names::new(p))) && (!rest.contains(&"--wrong") || r.is_some_and(|r| r.level >= Level::Warn))
            }).collect();
            for l in &v[v.len().saturating_sub(n)..] {
                println!("{}", names::shown(l));
            }
        }
        ["clean"] => {
            use std::io::{Read, Write};
            // (all of it first: whoever asks may only listen once it has said everything)
            let mut all = Vec::new();
            let _ = std::io::stdin().lock().read_to_end(&mut all);
            let done: String = String::from_utf8_lossy(&all).lines().map(|l| hearth_log::clean(l) + "\n").collect();
            let _ = std::io::stdout().lock().write_all(done.as_bytes());
        }
        ["report", ..] => {
            let (now, clock) = read::now_here();
            let at = after("--note").and_then(|n| read::when(&n, now, clock));
            // (what's still in memory, when the drive can't be written, goes along)
            let held = Path::new(hearth_log::RUN).join("held");
            let most = after("--most").and_then(|n| n.parse().ok()).unwrap_or(300_000);
            if std::fs::read_dir(base).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) {
                println!("\n===== Hearth log: the system's part is missing =====\nThis account isn't an administrator's, and only this PC's administrators can read what the system wrote. What's below is this account's own.\nAn administrator can send the system's part too: signed in with their account, in Settings › Help & logs › Send logs.");
                return;
            }
            let mut r = read::report(base, at, most);
            r.extend(read::report(&held, None, most).into_iter().next_back().map(|(_, t)| ("Hearth log: what couldn't be written to the drive".to_string(), t)));
            for (title, body) in r {
                println!("\n===== {title} =====\n{}", body.trim_end());
            }
        }
        _ => {
            eprintln!("usage: hearth-log keep | say PART info|warn|error WHAT [HOW IT ENDED] | show [PART] [--wrong] [-n LINES] | clean | report [--note WORDS] [--most BYTES]");
            std::process::exit(2);
        }
    }
}
