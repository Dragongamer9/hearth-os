//! Restart, shut down, sign out, sleep: the owner asked for these (Dec 8, 2026: "Anything Chris can do at the PC,
//! Claude can do for him"). Each is a change like any other: only with changes allowed, written in What the helper
//! changed BEFORE it happens, and it happens a few seconds later so the AI gets its answer (and can tell the person)
//! first. They are the same commands the app menu's own buttons run.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// Seconds between the answer and it happening.
pub const DELAY: u64 = 5;

/// (what the journal says, the command) for what was asked.
pub fn asked(args: &Value) -> Result<(&'static str, &'static str, &'static str), String> {
    let what = args.get("do").and_then(Value::as_str).unwrap_or("").trim().to_lowercase().replace([' ', '-'], "_");
    Ok(match what.as_str() {
        "restart" | "reboot" => ("restart", "Restarted this PC", "systemctl reboot"),
        "shut_down" | "shutdown" | "turn_off" | "power_off" => ("shut_down", "Shut this PC down", "systemctl poweroff"),
        "sign_out" | "log_out" | "logout" | "signout" => ("sign_out", "Signed out of the desktop", "nimbus-mode logout"),
        "sleep" | "suspend" => ("sleep", "Put this PC to sleep", "systemctl suspend"),
        "" => return Err("\"do\" is missing: restart, shut_down, sign_out or sleep".into()),
        other => return Err(format!("\"{other}\" isn't one of: restart, shut_down, sign_out, sleep")),
    })
}

pub fn power_plan(args: &Value) -> Result<Plan, String> {
    let (_, words, _) = asked(args)?;
    Ok(Plan { what: format!("{words} (apps that were open were closed with it)"), undo: Undo::Nothing { why: "that can't be taken back; the PC is started or signed in to again by hand".into() } })
}

pub fn power(args: &Value) -> Result<Value, String> {
    let (name, _, command) = asked(args)?;
    let program = command.split(' ').next().unwrap_or("");
    let found = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into()).split(':').chain(["/usr/bin", "/usr/local/bin", "/bin"]).any(|d| std::path::Path::new(d).join(program).is_file());
    if !found {
        return Err(format!("{program} isn't on this PC, so that couldn't be done. Nothing was changed."));
    }
    if super::desk::there() && super::gate::asks("ask_power") {
        let words = match name { "restart" => "restart this PC", "shut_down" => "turn this PC off", "sign_out" => "sign you out", _ => "put this PC to sleep" };
        let yes = match name { "restart" => "Restart", "shut_down" => "Turn off", "sign_out" => "Sign out", _ => "Sleep" };
        let why = args.get("why").and_then(Value::as_str).unwrap_or("");
        if !super::desk::person(words, &format!("{why} Anything that isn't saved is lost.").trim().to_string(), yes)? {
            return Err("The person said not now, so nothing was done.".into());
        }
    }
    let mut c = Command::new("/bin/sh");
    c.arg("-c").arg(format!("sleep {DELAY}; exec {command}")).envs(super::session::env()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // its own group: it must outlive the AI's app, which the restart closes
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| format!("it couldn't be started: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(json!({"doing": name, "in_seconds": DELAY, "next": "Tell the person now: anything not saved in an open app is lost, and this conversation's connection to the PC ends until it's back."}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_power_action_runs_what_the_app_menu_runs() {
        for (given, name, command) in [("restart", "restart", "systemctl reboot"), ("Shut down", "shut_down", "systemctl poweroff"), ("log-out", "sign_out", "nimbus-mode logout"), ("sleep", "sleep", "systemctl suspend")] {
            let (n, _, c) = asked(&json!({"do": given})).unwrap();
            assert_eq!((n, c), (name, command), "{given}");
        }
        assert!(asked(&json!({})).unwrap_err().contains("missing"));
        assert!(asked(&json!({"do": "explode"})).unwrap_err().contains("isn't one of"));
        let p = power_plan(&json!({"do": "restart"})).unwrap();
        assert!(p.what.starts_with("Restarted this PC"));
        assert!(matches!(p.undo, Undo::Nothing { .. }));
    }
}
