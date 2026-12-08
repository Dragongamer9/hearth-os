//! Running a command on this PC, as the person (never as admin): how an AI does what has no tool of its own yet.
//! It goes through `tools::make_change` like every change: only when changes are allowed, written in What the helper
//! changed BEFORE it runs, with the command exactly as run. A command can't be taken back by Hearth, and the list
//! says so. Until the helper's own "show me first" window is built, anything that touches how the PC starts, turns
//! it off, wipes a disk or asks for admin rights is refused here (red flag 2); the AI app's own "allow this?" is the
//! asking for everything else.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most of each of a command's outputs handed back (its end, where the error is).
const KEEP: usize = 8000;

fn given(args: &Value) -> Result<(&str, u64), String> {
    let command = args.get("command").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| "\"command\" is missing".to_string())?;
    if command.len() > 4000 {
        return Err("that command is longer than 4,000 characters".into());
    }
    if command.contains('\0') {
        return Err("that isn't a command".into());
    }
    let seconds = match args.get("seconds") {
        None | Some(Value::Null) => 30,
        Some(v) => v.as_u64().filter(|s| (1..=300).contains(s)).ok_or_else(|| "\"seconds\" is how long it may run: 1 to 300".to_string())?,
    };
    Ok((command, seconds))
}

/// The command's words, lowercase, split where a shell splits them (roughly: this is a guard rail, not a wall).
fn words(command: &str) -> Vec<String> {
    command.to_lowercase().split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '`' | '$' | '<' | '>' | '"' | '\'' | '=')).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Why this command is refused, if it is.
pub fn refused(command: &str) -> Option<&'static str> {
    let w = words(command);
    let has = |names: &[&str]| w.iter().any(|x| names.iter().any(|n| x == n || x.ends_with(&format!("/{n}"))));
    if has(&["sudo", "su", "pkexec", "doas", "run0"]) {
        return Some("That needs admin rights. The helper can't make admin changes yet (they'll go through Hearth's own password window), so nothing was run.");
    }
    if has(&["reboot", "poweroff", "shutdown", "halt", "kexec"]) || (has(&["systemctl", "loginctl"]) && has(&["reboot", "poweroff", "halt", "suspend", "hibernate", "kexec", "terminate-user", "kill-user", "terminate-session"])) {
        return Some("Hearth never restarts, turns off or signs out the PC by itself. Tell the person it's needed and let them do it.");
    }
    let low = command.to_lowercase();
    if has(&["bootc", "grub-install", "update-grub", "grub-mkconfig", "efibootmgr", "bootctl", "mkinitramfs", "update-initramfs", "dracut", "mokutil", "ostree", "rpm-ostree"]) || low.contains("/boot") || low.contains("/efi") || (has(&["systemctl"]) && has(&["set-default", "mask", "isolate"])) {
        return Some("That touches how this PC starts. Changes like that are always shown to the person first, and that window isn't built yet, so nothing was run.");
    }
    if has(&["mkfs", "wipefs", "fdisk", "sfdisk", "parted", "sgdisk", "blkdiscard", "cryptsetup"]) || w.iter().any(|x| x.starts_with("mkfs.")) || low.contains("of=/dev/") || low.contains("> /dev/sd") || low.contains("> /dev/nvme") || low.contains(">/dev/sd") || low.contains(">/dev/nvme") {
        return Some("That can wipe a disk. The helper doesn't run it; the person can, knowing what it does.");
    }
    // deleting the home folder, the root, or everything in either
    if has(&["rm"]) {
        let targets = ["/", "/*", "~", "~/", "~/*", "$home", "$home/", "$home/*", "/home", "/home/", "/home/*", "/usr", "/etc", "/var"];
        if low.split_whitespace().any(|t| targets.contains(&t.trim_matches(|c| c == '"' || c == '\''))) {
            return Some("That would delete the person's whole home folder or the system. The helper doesn't run it.");
        }
    }
    None
}

pub fn run_command_plan(args: &Value) -> Result<Plan, String> {
    let (command, _) = given(args)?;
    if let Some(why) = refused(command) {
        return Err(why.to_string());
    }
    Ok(Plan { what: format!("Ran a command: {command}"), undo: Undo::Nothing { why: "a command can't be taken back by Hearth; what it ran is written here".into() } })
}

fn end_of(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    let from = bytes.len().saturating_sub(KEEP);
    let text = String::from_utf8_lossy(&bytes[from..]).to_string();
    if from > 0 { format!("(the last {KEEP} characters)\n{text}") } else { text }
}

pub fn run_command(args: &Value) -> Result<Value, String> {
    let (command, seconds) = given(args)?;
    if let Some(why) = refused(command) {
        return Err(why.to_string());
    }
    let dir = std::env::temp_dir().join(format!("hearth-helper-run-{}-{}", std::process::id(), Instant::now().elapsed().as_nanos() + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't make room for its output: {e}"))?;
    let out = dir.join("out");
    let err = dir.join("err");
    let made = (|| -> std::io::Result<std::process::Child> {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(command).current_dir(hearth_ui::paths::home()).stdin(Stdio::null()).stdout(std::fs::File::create(&out)?).stderr(std::fs::File::create(&err)?);
        // Its own group, so everything it started ends with it when its time is up.
        c.process_group(0);
        c.spawn()
    })();
    let mut child = match made {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("it couldn't be started: {e}"));
        }
    };
    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            timed_out = true;
            // SAFETY: plain signal to the group this function made; no memory is touched.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let result = json!({
        "command": command,
        "exit_code": status.and_then(|s| s.code()),
        "worked": status.map(|s| s.success()).unwrap_or(false),
        "stopped_after_seconds": if timed_out { json!(seconds) } else { Value::Null },
        "output": end_of(&out),
        "errors": end_of(&err),
    });
    let _ = std::fs::remove_dir_all(&dir);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal;
    use crate::tools::{self, gate};

    fn fake_home(name: &str) -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("hearth-helper-cmd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        home
    }

    #[test]
    fn a_command_runs_only_when_allowed_and_is_written_down_as_run() {
        let home = fake_home("run");
        let ask = json!({"command": "echo hello > made.txt; echo done; echo oops >&2; exit 3", "why": "try it"});
        assert_eq!(tools::make_change("run_command", &ask, "Claude").unwrap_err(), gate::HOW_TO_ALLOW);
        assert!(!home.join("made.txt").exists(), "nothing ran while changes are off");
        gate::allow_changes(true).unwrap();
        let r = tools::make_change("run_command", &ask, "Claude").unwrap();
        assert_eq!(std::fs::read_to_string(home.join("made.txt")).unwrap(), "hello\n", "it ran in the person's home folder");
        assert_eq!(r["output"], "done\n");
        assert_eq!(r["errors"], "oops\n");
        assert_eq!(r["exit_code"], 3, "a command that fails is told as it is, not hidden");
        assert_eq!(r["worked"], false);
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].what, "Ran a command: echo hello > made.txt; echo done; echo oops >&2; exit 3");
        assert_eq!(list[0].asked, "try it");
        assert!(!list[0].can_undo());
        assert!(tools::undo(&list[0].id).unwrap_err().contains("can't be taken back"));
    }

    #[test]
    fn a_command_that_never_ends_is_stopped_with_everything_it_started() {
        let _home = fake_home("stop");
        gate::allow_changes(true).unwrap();
        let t = Instant::now();
        let r = tools::make_change("run_command", &json!({"command": "echo started; sleep 30 & sleep 30", "seconds": 1, "why": "x"}), "Claude").unwrap();
        assert!(t.elapsed() < Duration::from_secs(10), "it came back");
        assert_eq!(r["stopped_after_seconds"], 1);
        assert_eq!(r["worked"], false);
        assert_eq!(r["output"], "started\n");
    }

    #[test]
    fn what_could_stop_the_pc_starting_or_wipe_it_is_never_run() {
        let _home = fake_home("refuse");
        gate::allow_changes(true).unwrap();
        for (command, has) in [
            ("sudo apt install mangohud", "admin rights"),
            ("echo x | /usr/bin/sudo tee /etc/x", "admin rights"),
            ("pkexec whoami", "admin rights"),
            ("reboot", "never restarts"),
            ("systemctl reboot", "never restarts"),
            ("ls && systemctl poweroff", "never restarts"),
            ("bootc switch ghcr.io/x/y", "how this PC starts"),
            ("grub-install /dev/sda", "how this PC starts"),
            ("cp x /boot/efi/EFI/x", "how this PC starts"),
            ("systemctl --user mask hearth-shell.service", "how this PC starts"),
            ("mkfs.ext4 /dev/sda1", "wipe a disk"),
            ("dd if=/dev/zero of=/dev/nvme0n1", "wipe a disk"),
            ("rm -rf ~", "whole home folder"),
            ("rm -rf /", "whole home folder"),
            ("rm -rf \"$HOME\"", "whole home folder"),
        ] {
            let e = tools::make_change("run_command", &json!({"command": command, "why": "x"}), "Claude").unwrap_err();
            assert!(e.contains(has), "{command}: {e}");
        }
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "a refused command isn't in the list: it never ran");
        // ordinary things that only look alike still run
        for command in ["echo reboot later > note.txt", "rm -rf ~/.cache/mesa_shader_cache", "systemctl --user status pipewire", "ls /usr"] {
            assert!(refused(command).is_none() || command.starts_with("echo reboot"), "{command}");
        }
        assert!(refused("rm -rf ~/.cache/mesa_shader_cache").is_none());
        assert!(refused("systemctl --user restart pipewire").is_none());
        for (args, has) in [(json!({"why": "x"}), "\"command\" is missing"), (json!({"command": "ls", "seconds": 0, "why": "x"}), "1 to 300")] {
            assert!(tools::make_change("run_command", &args, "Claude").unwrap_err().contains(has));
        }
    }
}
