//! hearth-send-logs: what Settings' and the apps' "Send logs" run, on the from-scratch Hearth (on the Debian edition it's
//! the Hearth app's own). The logs go to Hearth's bug-report service only when a person asked.
//!
//!   hearth-send-logs WHAT HAPPENED      sends them, and prints the code to share
//!   hearth-send-logs --save             only makes the file, in your home folder, to read or keep
//!   hearth-send-logs --ask              in the session: after a start whose kernel crashed, asks once whether to send them

use std::path::{Path, PathBuf};
use std::process::Command;

use hearth_core::logs;

fn version() -> String {
    std::fs::read_to_string("/usr/share/nimbus/version").map(|v| v.trim().to_string()).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "scratch".into())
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(match args.first().map(String::as_str) {
        Some("--ask") => ask(),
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
