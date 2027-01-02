//! hearth-send-logs: what Settings' and the apps' "Send logs" run, on the from-scratch Hearth (on the Debian edition it's
//! the Hearth app's own). The logs go to Hearth's bug-report service only when a person asked.
//!
//!   hearth-send-logs WHAT HAPPENED      sends them, and prints the code to share
//!   hearth-send-logs --save             only makes the file, in your home folder, to read or keep
//!   hearth-send-logs --stick            from the USB stick, as a service: writes this start's logs onto the stick, for another PC
//!   hearth-send-logs --ask              in the session: after a start whose kernel crashed, asks once whether to send them

use std::path::{Path, PathBuf};
use std::process::Command;

use hearth_core::logs;

fn version() -> String {
    number_of(&std::fs::read_to_string("/etc/os-release").unwrap_or_default()).unwrap_or_else(|| "unknown".into())
}

/// The version people know (1.0.3). /usr/share/nimbus/version only says which system this is, and a log said that instead.
fn number_of(os_release: &str) -> Option<String> {
    os_release.lines().find_map(|l| l.strip_prefix("VERSION_ID=")).map(|v| v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty())
}

fn notify(args: &[&str]) -> Option<String> {
    let o = Command::new("notify-send").args(["-a", "Hearth", "-i", "dialog-warning"]).args(args).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn send(note: &str) -> Result<String, String> {
    logs::send_report(&version(), "other", note).map(|r| r["code"].as_str().unwrap_or("?").to_string())
}

/// Which crash is asked about: the last start's, by its files' names and times. None when it didn't crash.
fn crash() -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/run/hearth/last-start.json").ok()?).ok()?;
    if v["ended"] != "crash" {
        return None;
    }
    let dir = PathBuf::from(v["logs"].as_str()?);
    let when = |n: &str| std::fs::metadata(dir.join(n)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Some(v["crash"].as_array()?.iter().filter_map(|n| n.as_str()).map(|n| format!("{n} {}", when(n))).collect::<Vec<_>>().join("\n"))
}

fn ask() -> i32 {
    let Some(what) = crash() else { return 0 };
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| Path::new(&std::env::var("HOME").unwrap_or_default()).join(".local/state"));
    let asked = state.join("hearth/crash-asked");
    if std::fs::read_to_string(&asked).is_ok_and(|t| t == what) {
        return 0;
    }
    // Mantel may still be starting: until something shows notifications.
    for _ in 0..60 {
        let Some(answer) = notify(&["-A", "send=Send logs", "Hearth stopped unexpectedly last time",
            "The system crashed and started again. Send the logs to Hearth's developer? Personal details are taken out first. Nothing is sent unless you press Send logs."]) else {
            std::thread::sleep(std::time::Duration::from_secs(2));
            continue;
        };
        // Asked once about each crash, whatever the answer.
        let _ = std::fs::create_dir_all(state.join("hearth")).and_then(|()| std::fs::write(&asked, &what));
        if answer == "send" {
            match send("Sent after a crash") {
                Ok(code) => notify(&["The logs were sent", &format!("Your code: {code}")]),
                Err(e) => notify(&["The logs weren't sent", &format!("{e} Settings › Help & logs can send them later.")]),
            };
        }
        return 0;
    }
    1
}

// ------------------------------------------------------------------ onto the stick

const STICK: &str = "/run/hearth/stick-logs";
/// How many starts' files stay on the stick.
const FILES: usize = 8;

const ABOUT: &str = "Hearth's logs from a start from the USB stick. Nothing was sent anywhere: this file is only here.\r\n\
To send it, open this stick on any PC and attach this file where you talk to Hearth's developer. Names of networks and\r\n\
hardware addresses, e-mail addresses and passwords are taken out.\r\n\r\n";

/// "Hearth log 12.txt": 12.
fn number(name: &str) -> Option<u32> {
    name.split_once(" log ").filter(|n| ["hearth", "brackhorn"].contains(&n.0.to_lowercase().as_str()))?.1.strip_suffix(".txt")?.parse().ok()
}

/// This start's file, after the newest there; the oldest ones go.
fn next_file(names: &[String]) -> (String, Vec<String>) {
    let mut have: Vec<(u32, &String)> = names.iter().filter_map(|n| Some((number(n)?, n))).collect();
    have.sort_unstable();
    let next = have.last().map_or(1, |n| n.0 + 1);
    let go = (have.len() + 1).saturating_sub(FILES);
    (format!("Hearth log {next}.txt"), have[..go].iter().map(|n| n.1.clone()).collect())
}

/// Everything as plain text any PC shows right.
fn stick_text(up: bool, pc: &str, sections: &[(&str, String)], early: &str) -> String {
    let mut t = format!("{ABOUT}This PC: {pc}\n{}\n\n", if up { "This start got to the screen." } else { "This start had not got to the screen when this was written." });
    for (title, body) in sections {
        t.push_str(&format!("===== {title}\n{}\n\n", body.trim_end()));
    }
    if sections.is_empty() {
        t.push_str(&format!("===== The first moments\n{early}\n"));
    }
    logs::redact(&t, "", "").replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Written anew every few seconds until Hearth is on the screen: whatever stops the PC, the last one is there.
fn stick() -> i32 {
    let dir = Path::new(STICK);
    let names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let (file, old) = next_file(&names);
    for n in old {
        let _ = std::fs::remove_file(dir.join(n));
    }
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    let pc = format!("{} {}", read("/sys/class/dmi/id/sys_vendor"), read("/sys/class/dmi/id/product_name"));
    let begun = std::time::Instant::now();
    loop {
        let up = Path::new("/run/hearth/started-ok").exists();
        let one = hearth_core::lastlogs::one_log("");
        let mut sections = hearth_core::lastlogs::sections(Path::new("/run/hearth"), Path::new("/data/system/log"));
        if !one.trim().is_empty() {
            sections.insert(0, ("Hearth's one log", one));
        }
        let text = stick_text(up, &pc, &sections, &read("/run/log/hearth-init.log"));
        let text = hearth_core::lastlogs::cleaned(&text).map_or(text, |t| t.lines().map(|l| l.trim_end_matches('\r').to_string() + "\r\n").collect());
        // Written over in place, never moved into place: on a stick's file system (FAT) a file that was just moved has no size until later,
        // and a power cut then leaves it empty (the test's find).
        let write = || -> std::io::Result<()> {
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(dir.join(&file))?;
            std::io::Write::write_all(&mut f, text.as_bytes())?;
            f.set_len(text.len() as u64)?;
            f.sync_all()?;
            std::fs::File::open(dir)?.sync_all()
        };
        let done = write();
        if let Err(e) = done {
            println!("the logs couldn't be put on the stick: {e}");
            return 1;
        }
        // (a start that hasn't got to the screen in a quarter of an hour won't)
        if up || begun.elapsed().as_secs() > 900 {
            println!("this start's logs are on the stick: {file}");
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_secs(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_says_the_version_people_know() {
        assert_eq!(number_of("NAME=\"Brackhorn\"\nVERSION=\"1.0.3\"\nVERSION_ID=\"1.0.3\"\n").as_deref(), Some("1.0.3"));
        assert_eq!(number_of("NAME=x\nVERSION_ID=\n"), None);
    }

    #[test]
    fn a_few_starts_stay_on_the_stick() {
        let names = |v: &[u32]| v.iter().map(|n| format!("Hearth log {n}.txt")).chain(["other.txt".to_string()]).collect::<Vec<_>>();
        assert_eq!(next_file(&[]), ("Hearth log 1.txt".to_string(), vec![]));
        assert_eq!(next_file(&names(&[2, 10])).0, "Hearth log 11.txt");
        let (file, gone) = next_file(&names(&[3, 4, 5, 6, 7, 8, 9, 10]));
        assert_eq!((file.as_str(), gone), ("Hearth log 11.txt", vec!["Hearth log 3.txt".to_string()]));
    }

    #[test]
    fn it_says_what_it_is_and_nothing_personal() {
        let t = stick_text(false, "CyberPowerPC GamingPC", &[("This start's logs", "psk=hunter22 for me@example.com\nkernel: fine".into())], "");
        assert!(t.contains("Nothing was sent") && t.contains("had not got to the screen") && t.contains("kernel: fine\r\n"), "{t}");
        assert!(!t.contains("hunter22") && !t.contains("me@example.com") && !t.contains("\r\r"), "{t}");
        assert!(stick_text(true, "x", &[], "Hearth is up").contains("Hearth is up"));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(match args.first().map(String::as_str) {
        Some("--ask") => ask(),
        Some("--stick") => stick(),
        Some("--save") => match logs::save(&version()) {
            Ok((file, _)) => {
                println!("{}", file.display());
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        _ => {
            println!("Sending Hearth's logs…");
            match send(&args.join(" ")) {
                Ok(code) => {
                    println!("Sent. Your code: {code}\n{}/v1/logs/{code}", logs::SERVICE);
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
    });
}
