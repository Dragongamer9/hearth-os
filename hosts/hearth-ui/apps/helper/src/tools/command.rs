//! Running a command on this PC: as the person (run_command) or as admin (admin_command, through Hearth's own
//! password window: the person types the password there and neither the helper nor the AI ever sees it). How an AI
//! does what has no tool of its own. It goes through `tools::make_change` like every change: only when changes are
//! allowed, written in What the helper changed BEFORE it runs, with the command exactly as run. A command can't be
//! taken back by Hearth, and the list says so. One guard is kept ([`guard`]; the owner, Dec 8, 2026): what touches
//! how the PC starts, a disk's partitions, or would delete the whole home folder or the system is shown to the
//! person on the PC itself first, yes or no (tools::ask; red flag 2). The AI app's own "allow this?" is the asking
//! for everything else.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most of each of a command's outputs handed back (its end, where the error is).
const KEEP: usize = 8000;

fn given(args: &Value, usual: u64) -> Result<(&str, u64), String> {
    let command = args.get("command").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| "\"command\" is missing".to_string())?;
    if command.len() > 4000 {
        return Err("that command is longer than 4,000 characters".into());
    }
    if command.contains('\0') {
        return Err("that isn't a command".into());
    }
    let seconds = match args.get("seconds") {
        None | Some(Value::Null) => usual,
        Some(v) => v.as_u64().filter(|s| (1..=3600).contains(s)).ok_or_else(|| "\"seconds\" is how long it may run: 1 to 3600 (an hour); for longer, background = true".to_string())?,
    };
    Ok((command, seconds))
}

/// The command's words, lowercase, split where a shell splits them (roughly: this is a guard rail, not a wall).
fn words(command: &str) -> Vec<String> {
    command.to_lowercase().split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '`' | '$' | '<' | '>' | '"' | '\'' | '=')).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// What stands between a command and running it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Guard {
    /// Nothing: it runs (the AI app's own "allow this?" is the asking).
    Free,
    /// It isn't run this way; the words say which tool does it.
    Other(&'static str),
    /// The person is asked yes or no on the PC itself first (tools::ask); the words say why.
    AskFirst(&'static str),
}

/// The one guard kept (the owner, Dec 8, 2026): what touches how this PC starts, can wipe a disk, or would delete
/// the whole home folder or the system is shown to the person on the PC first. `admin`: the command is for
/// admin_command (so sudo inside it is pointless but harmless).
pub fn guard(command: &str, admin: bool) -> Guard {
    let w = words(command);
    let has = |names: &[&str]| w.iter().any(|x| names.iter().any(|n| x == n || x.ends_with(&format!("/{n}"))));
    if !admin && has(&["sudo", "su", "pkexec", "doas", "run0"]) {
        return Guard::Other("That needs admin rights, and this tool runs as the person. Use admin_command for it: Hearth's own password window asks the person, and the AI never sees the password. Nothing was run.");
    }
    if has(&["reboot", "poweroff", "shutdown", "halt", "kexec"]) || (has(&["systemctl", "loginctl"]) && has(&["reboot", "poweroff", "halt", "suspend", "hibernate", "kexec", "terminate-user", "kill-user", "terminate-session"])) {
        return Guard::Other("Restarting, shutting down, signing out and sleep have their own tool: power. It writes it down and gives the person a few seconds first. Nothing was run.");
    }
    let low = command.to_lowercase();
    if has(&["bootc", "grub-install", "update-grub", "grub-mkconfig", "efibootmgr", "bootctl", "mkinitramfs", "update-initramfs", "dracut", "mokutil", "ostree", "rpm-ostree", "kernel-install", "dkms", "grub2-mkconfig", "grub-editenv", "grub2-editenv"]) || low.contains("/boot") || low.contains("/efi") || low.contains("linux-image") || low.contains("/etc/fstab") || low.contains("/etc/default/grub") || (has(&["systemctl"]) && has(&["set-default", "mask", "isolate"])) {
        return Guard::AskFirst("This changes how the PC starts.");
    }
    if has(&["mkfs", "wipefs", "fdisk", "sfdisk", "cfdisk", "parted", "sgdisk", "gdisk", "blkdiscard", "cryptsetup", "pvcreate", "vgremove", "lvremove", "mkswap", "partprobe", "resize2fs", "btrfs"]) || w.iter().any(|x| x.starts_with("mkfs.")) || low.contains("of=/dev/") || low.contains("> /dev/sd") || low.contains("> /dev/nvme") || low.contains(">/dev/sd") || low.contains(">/dev/nvme") {
        return Guard::AskFirst("This changes a disk's partitions or can wipe a disk.");
    }
    // deleting the home folder, the root, or everything in either
    if has(&["rm"]) {
        let targets = ["/", "/*", "~", "~/", "~/*", "$home", "$home/", "$home/*", "/home", "/home/", "/home/*", "/usr", "/etc", "/var", "/root"];
        if low.split_whitespace().any(|t| targets.contains(&t.trim_matches(|c| c == '"' || c == '\''))) {
            return Guard::AskFirst("This would delete your whole home folder or the system.");
        }
    }
    Guard::Free
}

fn asked_for(command: &str, admin: bool) -> String {
    format!("{}:{command}", if admin { "admin" } else { "user" })
}

fn confirm_of(args: &Value) -> String {
    match args.get("confirm") {
        Some(Value::String(c)) => c.trim().to_string(),
        Some(Value::Number(n)) => format!("{:06}", n.as_u64().unwrap_or(0)),
        _ => String::new(),
    }
}

/// The asking, when the guard says so. Ok(()) to go on. In the chat (the default): the person's yes comes back as
/// the code this tool handed out for exactly this command, used up here. On the PC: Hearth's own window.
fn pass(command: &str, admin: bool, args: &Value) -> Result<(), String> {
    match guard(command, admin) {
        Guard::Free => Ok(()),
        Guard::Other(why) => Err(why.to_string()),
        Guard::AskFirst(why) if super::ask::on_pc() => match super::ask::person(why, command, &std::env::var("HEARTH_HELPER_AI").unwrap_or_else(|_| "An AI".into()))? {
            true => Ok(()),
            false => Err("The person said No on the PC, so nothing was run.".into()),
        },
        Guard::AskFirst(why) => {
            if super::ask::code_ok(&asked_for(command, admin), &confirm_of(args), true) { Ok(()) } else { Err(super::ask::ask_in_chat(why, &asked_for(command, admin), command)) }
        }
    }
}

/// What the list will say, worked out before anything runs. A command that must be asked about in the chat and
/// hasn't been yet stops here with what to ask, so nothing is written down for a command that never ran.
fn plan_words(command: &str, admin: bool, args: &Value) -> Result<String, String> {
    let lead = if admin { "Ran a command as admin" } else { "Ran a command" };
    match guard(command, admin) {
        Guard::Free => Ok(format!("{lead}: {command}")),
        Guard::Other(why) => Err(why.to_string()),
        Guard::AskFirst(why) if super::ask::on_pc() => Ok(format!("{lead}, after asking you on the PC ({}): {command}", why.trim_end_matches('.'))),
        Guard::AskFirst(why) => {
            if !super::ask::code_ok(&asked_for(command, admin), &confirm_of(args), false) {
                return Err(super::ask::ask_in_chat(why, &asked_for(command, admin), command));
            }
            Ok(format!("{lead}, after you said yes in the chat ({}): {command}", why.trim_end_matches('.')))
        }
    }
}

pub fn run_command_plan(args: &Value) -> Result<Plan, String> {
    let (command, _) = given(args, 30)?;
    Ok(Plan { what: plan_words(command, false, args)?, undo: Undo::Nothing { why: "a command can't be taken back by Hearth; what it ran is written here".into() } })
}

pub fn admin_command_plan(args: &Value) -> Result<Plan, String> {
    let (command, _) = given(args, 120)?;
    Ok(Plan { what: plan_words(command, true, args)?, undo: Undo::Nothing { why: "a command can't be taken back by Hearth; what it ran is written here".into() } })
}

fn end_of(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    let from = bytes.len().saturating_sub(KEEP);
    let text = String::from_utf8_lossy(&bytes[from..]).to_string();
    if from > 0 { format!("(the last {KEEP} characters)\n{text}") } else { text }
}

/// Runs it and waits, at most `seconds`; everything it started ends with it. (the exit status, was it stopped for
/// time, what it printed, its errors)
fn run_and_wait(mut c: Command, seconds: u64, waiting_on_person: bool) -> Result<(Option<std::process::ExitStatus>, bool, String, String), String> {
    let dir = std::env::temp_dir().join(format!("hearth-helper-run-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't make room for its output: {e}"))?;
    let out = dir.join("out");
    let err = dir.join("err");
    let made = (|| -> std::io::Result<std::process::Child> {
        c.stdin(Stdio::null()).stdout(std::fs::File::create(&out)?).stderr(std::fs::File::create(&err)?);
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
    // while the admin password window may be up, the helper's own clicking and typing stay off (tools::ask)
    let waiting = waiting_on_person.then(|| super::ask::mark(child.id()));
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
    if let Some(f) = waiting {
        let _ = std::fs::remove_file(f);
    }
    let got = (status, timed_out, end_of(&out), end_of(&err));
    let _ = std::fs::remove_dir_all(&dir);
    Ok(got)
}

pub fn run_command(args: &Value) -> Result<Value, String> {
    let (command, seconds) = given(args, 30)?;
    pass(command, false, args)?;
    if in_background(args) {
        return start_job(command);
    }
    // Longer than an AI app waits for an answer: it runs as a job instead, and the answer comes at once.
    if seconds > WAIT_MAX {
        let mut v = start_job(command)?;
        v["why_a_job"] = json!(format!("It may take up to {seconds} seconds, longer than the AI app waits for an answer (about 100), so it runs in the background; job_status shows how it's going"));
        return Ok(v);
    }
    let mut c = Command::new("/bin/sh");
    c.arg("-c").arg(command).current_dir(hearth_ui::paths::home()).envs(super::session::env());
    let (status, timed_out, output, errors) = run_and_wait(c, seconds, false)?;
    Ok(json!({
        "command": command,
        "exit_code": status.and_then(|s| s.code()),
        "worked": status.map(|s| s.success()).unwrap_or(false),
        "stopped_after_seconds": if timed_out { json!(seconds) } else { Value::Null },
        "output": output,
        "errors": errors,
    }))
}

/// What pkexec said when the person didn't give the password (or couldn't be asked), in plain words. None: it ran.
pub fn not_let_in(exit: Option<i32>, errors: &str) -> Option<&'static str> {
    let low = errors.to_lowercase();
    if exit == Some(126) && (low.contains("dismissed") || low.contains("not authorized") || low.contains("cancel")) {
        return Some("The admin password window was closed without the password, so nothing was run.");
    }
    if exit == Some(127) && (low.contains("not authorized") || low.contains("no authentication agent") || low.contains("authentication agent") || low.contains("polkit")) {
        return Some("The person couldn't be asked for the admin password (no password window in this session, or this person isn't an admin here), so nothing was run. In Desktop Mode, Hearth's own password window asks.");
    }
    None
}

// ------------------------------------------------------------------ admin without asking on the PC

/// The owner, Dec 9, 2026: "Everything it ask for permission for needs to be in the Claude app, my PCs don't use
/// passwords so I can do admin work". So a PC can be set, once and at the PC itself, to let the helper's admin
/// commands run with no window on the PC: the AI app's own "allow this?" is then the only asking. Off on every PC
/// until its owner turns it on, because with it on anything running as that person can run commands as admin
/// through this one program, not only an AI. Two root-owned files make it: a tiny program that runs one command,
/// and a rule that lets an administrator signed in at this PC use that program (and only it) without being asked.
pub const ROOT_RUN: &str = "/usr/local/libexec/hearth-helper-root";
pub const ROOT_RULE: &str = "/etc/polkit-1/rules.d/48-hearth-helper-admin.rules";

pub fn root_run_text() -> &'static str {
    "#!/bin/sh\n# Hearth Helper: runs one command as admin. Used only when \"Admin work without asking on this PC\" is on\n# (hearth-helper admin-without-asking off takes it away). The rule beside it: 48-hearth-helper-admin.rules.\n[ \"$#\" -eq 1 ] || exit 64\nexec /bin/sh -c \"$1\"\n"
}

pub fn root_rule_text() -> String {
    format!("// Hearth Helper: \"Admin work without asking on this PC\". An administrator signed in at this PC itself may run\n// {ROOT_RUN} (and only it) without a password window. Turned on by the person, once, at the PC;\n// hearth-helper admin-without-asking off removes it.\npolkit.addRule(function (action, subject) {{\n    if (action.id == \"org.freedesktop.policykit.exec\" &&\n        action.lookup(\"program\") == \"{ROOT_RUN}\" &&\n        subject.local && subject.active &&\n        (subject.isInGroup(\"sudo\") || subject.isInGroup(\"wheel\"))) {{\n        return polkit.Result.YES;\n    }}\n}});\n")
}

/// What root runs to turn it on (both files written from inside the script itself, owned by root) or off.
pub fn without_asking_script(on: bool) -> String {
    if !on {
        return format!("rm -f {ROOT_RULE} {ROOT_RUN}");
    }
    format!(
        "set -e\ninstall -d -m 755 /usr/local/libexec /etc/polkit-1/rules.d\ncat > {ROOT_RUN}.new <<'HEARTH_EOF'\n{}HEARTH_EOF\nchown root:root {ROOT_RUN}.new\nchmod 755 {ROOT_RUN}.new\nmv -f {ROOT_RUN}.new {ROOT_RUN}\ncat > {ROOT_RULE}.new <<'HEARTH_EOF'\n{}HEARTH_EOF\nchown root:root {ROOT_RULE}.new\nchmod 644 {ROOT_RULE}.new\nmv -f {ROOT_RULE}.new {ROOT_RULE}\n",
        root_run_text(),
        root_rule_text()
    )
}

/// Is it on, as the files stand now: both there, both root's, neither writable by anyone else?
pub fn without_asking() -> bool {
    use std::os::unix::fs::MetadataExt;
    [ROOT_RUN, ROOT_RULE].iter().all(|f| std::fs::metadata(f).map(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o022 == 0).unwrap_or(false))
}

/// Turns it on or off. Turning it on always asks at the PC, once (Hearth's password window; an account with no
/// password just presses Allow). Turning it off uses itself, so it never needs the PC.
pub fn set_without_asking(on: bool) -> Result<Value, String> {
    if on == without_asking() {
        return Ok(json!({"admin_without_asking": on, "changed": false}));
    }
    let pkexec = ["/usr/bin/pkexec", "/bin/pkexec"].into_iter().find(|p| std::path::Path::new(p).is_file()).ok_or_else(|| "pkexec isn't on this PC, so this can't be set. Nothing was changed.".to_string())?;
    let mut c = Command::new(pkexec);
    if !on && without_asking() {
        c.arg(ROOT_RUN).arg(without_asking_script(false));
    } else {
        c.arg("/bin/sh").arg("-c").arg(without_asking_script(on));
    }
    c.current_dir("/").envs(super::session::env());
    let (status, _, _, errors) = run_and_wait(c, 180, true)?;
    let code = status.and_then(|s| s.code());
    if let Some(why) = not_let_in(code, &errors) {
        return Err(why.replace("so nothing was run", "so nothing was changed"));
    }
    if without_asking() != on {
        return Err(format!("That didn't take ({}). Nothing else was changed.", errors.trim().lines().last().unwrap_or("no reason given")));
    }
    Ok(json!({"admin_without_asking": on, "changed": true}))
}

/// One command as admin (root). The password is asked by Hearth's own password window (Mantel's, through pkexec):
/// the person types it there, and neither the helper nor the AI ever sees it.
pub fn admin_command(args: &Value) -> Result<Value, String> {
    let (command, seconds) = given(args, 120)?;
    pass(command, true, args)?;
    let pkexec = ["/usr/bin/pkexec", "/bin/pkexec"].into_iter().find(|p| std::path::Path::new(p).is_file()).ok_or_else(|| "pkexec isn't on this PC, so the admin password can't be asked for. Nothing was run.".to_string())?;
    let mut c = Command::new(pkexec);
    // "Admin work without asking on this PC": no window on the PC, the AI app's own "allow this?" is the asking.
    let quiet = without_asking();
    if quiet { c.arg(ROOT_RUN).arg(command); } else { c.arg("/bin/sh").arg("-c").arg(command); }
    c.current_dir("/").envs(super::session::env());
    let (status, timed_out, output, errors) = run_and_wait(c, seconds, !quiet)?;
    let code = status.and_then(|s| s.code());
    if let Some(why) = not_let_in(code, &errors) {
        return Err(why.to_string());
    }
    Ok(json!({
        "command": command,
        "as": "admin",
        "exit_code": code,
        "worked": status.map(|s| s.success()).unwrap_or(false),
        "stopped_after_seconds": if timed_out { json!(seconds) } else { Value::Null },
        "output": output,
        "errors": errors,
    }))
}

// ------------------------------------------------------------------ long jobs, in the background

/// How long run_command waits for an answer itself. AI apps drop the link to a tool that hasn't answered in about
/// 100 seconds (the owner's Legion Go, Dec 9, 2026: the Claude app's link dropped three times, each while a command
/// ran longer), so anything allowed longer runs as a job.
pub const WAIT_MAX: u64 = 80;

fn in_background(args: &Value) -> bool {
    match args.get("background") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(t)) => matches!(t.trim().to_lowercase().as_str(), "yes" | "true" | "on" | "1"),
        _ => false,
    }
}

/// Where a background job keeps what it printed and how it ended.
pub fn jobs_dir() -> std::path::PathBuf {
    hearth_ui::paths::home().join(".local/state/nimbus/helper/jobs")
}

fn job_dir(id: &str) -> Result<std::path::PathBuf, String> {
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("that isn't a job's id (run_command gives one when it starts a job in the background)".into());
    }
    let d = jobs_dir().join(id);
    if d.is_dir() { Ok(d) } else { Err(format!("There's no job {id} (jobs are forgotten when their folder is cleared).")) }
}

/// Starts the command and comes straight back with a job id: for what takes longer than a call can wait (a big
/// download, a conversion). It keeps running after the AI's app closes. job_status shows how it's going.
fn start_job(command: &str) -> Result<Value, String> {
    let id = format!("job-{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), std::process::id());
    let dir = jobs_dir().join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't make room for the job: {e}"))?;
    std::fs::write(dir.join("command"), command).map_err(|e| e.to_string())?;
    let made = (|| -> std::io::Result<std::process::Child> {
        let mut c = Command::new("/bin/sh");
        // its exit code is written when it ends, so it is known even after the helper itself has closed
        c.arg("-c").arg("sh -c \"$HEARTH_JOB\"; echo $? > \"$HEARTH_JOB_DIR/code\"").env("HEARTH_JOB", command).env("HEARTH_JOB_DIR", &dir);
        c.current_dir(hearth_ui::paths::home()).envs(super::session::env()).stdin(Stdio::null()).stdout(std::fs::File::create(dir.join("out"))?).stderr(std::fs::File::create(dir.join("err"))?);
        c.process_group(0);
        c.spawn()
    })();
    let mut child = made.map_err(|e| format!("it couldn't be started: {e}"))?;
    let _ = std::fs::write(dir.join("pid"), child.id().to_string());
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(json!({"command": command, "job": id, "running": true, "next": "job_status with this job shows how it's going and what it printed; job_stop stops it"}))
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    pid > 1 && unsafe { libc::kill(pid, 0) } == 0
}

pub fn job_status(args: &Value) -> Result<Value, String> {
    let id = args.get("job").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let dir = job_dir(&id)?;
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap_or_default();
    let code = read("code").trim().to_string();
    let pid: i32 = read("pid").trim().parse().unwrap_or(0);
    let state = if code == "stopped" { "stopped" } else if !code.is_empty() { "finished" } else if alive(pid) { "running" } else { "ended without saying how (the PC may have restarted)" };
    Ok(json!({
        "job": id,
        "command": read("command"),
        "state": state,
        "exit_code": code.parse::<i32>().ok(),
        "worked": code.parse::<i32>().ok().map(|c| c == 0),
        "output": end_of(&dir.join("out")),
        "errors": end_of(&dir.join("err")),
    }))
}

pub fn job_stop_plan(args: &Value) -> Result<Plan, String> {
    let id = args.get("job").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let dir = job_dir(&id)?;
    if !std::fs::read_to_string(dir.join("code")).unwrap_or_default().trim().is_empty() {
        return Err(format!("{id} has already ended: nothing to stop"));
    }
    let what = std::fs::read_to_string(dir.join("command")).unwrap_or_default();
    Ok(Plan { what: format!("Stopped a job: {what}"), undo: Undo::Nothing { why: "a stopped job isn't started again by Hearth; run it again if you want it".into() } })
}

pub fn job_stop(args: &Value) -> Result<Value, String> {
    let id = args.get("job").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let dir = job_dir(&id)?;
    let pid: i32 = std::fs::read_to_string(dir.join("pid")).unwrap_or_default().trim().parse().unwrap_or(0);
    if pid <= 1 {
        return Err("the job's own number wasn't kept, so it can't be stopped from here".into());
    }
    // SAFETY: plain signals to the group the job was started in.
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    for _ in 0..25 {
        if !alive(pid) {
            break;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    if alive(pid) {
        // SAFETY: as above.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let _ = std::fs::write(dir.join("code"), "stopped");
    Ok(json!({"job": id, "state": "stopped", "output": end_of(&dir.join("out")), "errors": end_of(&dir.join("err"))}))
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
    fn a_command_allowed_longer_than_an_ai_app_waits_runs_as_a_job() {
        let home = std::env::temp_dir().join(format!("hearth-helper-wait-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        let r = run_command(&json!({"command": "echo hi", "seconds": WAIT_MAX + 1, "why": "x"})).unwrap();
        assert!(r["job"].as_str().is_some(), "{r}");
        assert!(r["why_a_job"].as_str().unwrap().contains("about 100"));
        let r = run_command(&json!({"command": "echo hi", "seconds": 5, "why": "x"})).unwrap();
        assert!(r["job"].is_null() && r["output"].as_str().unwrap().contains("hi"), "{r}");
    }

    #[test]
    fn a_long_job_runs_in_the_background_and_can_be_watched_and_stopped() {
        let home = fake_home("jobs");
        gate::allow_changes(true).unwrap();
        // one that finishes: its output and exit code are there afterwards
        let r = tools::make_change("run_command", &json!({"command": "echo working; echo made > made.txt; exit 4", "background": true, "why": "x"}), "Claude").unwrap();
        assert_eq!(r["running"], true);
        let id = r["job"].as_str().unwrap().to_string();
        let mut st = json!({});
        for _ in 0..60 {
            st = job_status(&json!({"job": id})).unwrap();
            if st["state"] == "finished" {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(st["state"], "finished", "{st}");
        assert_eq!(st["exit_code"], 4);
        assert_eq!(st["worked"], false);
        assert_eq!(st["output"], "working\n");
        assert!(home.join("made.txt").exists());
        assert!(tools::make_change("job_stop", &json!({"job": id, "why": "x"}), "Claude").unwrap_err().contains("already ended"));
        // one that never ends: seen running, then stopped with everything it started
        std::thread::sleep(Duration::from_millis(1100));   // (job ids are by the second)
        let r = tools::make_change("run_command", &json!({"command": "echo begun; sleep 60 & sleep 60", "background": "yes", "why": "x"}), "Claude").unwrap();
        let id = r["job"].as_str().unwrap().to_string();
        std::thread::sleep(Duration::from_millis(300));
        let st = job_status(&json!({"job": id})).unwrap();
        assert_eq!(st["state"], "running", "{st}");
        assert_eq!(st["output"], "begun\n");
        let r = tools::make_change("job_stop", &json!({"job": id, "why": "enough"}), "Claude").unwrap();
        assert_eq!(r["state"], "stopped");
        assert_eq!(job_status(&json!({"job": id})).unwrap()["state"], "stopped");
        assert!(job_status(&json!({"job": "job-0-0"})).unwrap_err().contains("no job"));
        assert!(job_status(&json!({"job": "../x"})).unwrap_err().contains("isn't a job's id"));
    }

    #[test]
    fn what_could_stop_the_pc_starting_or_wipe_it_is_asked_on_the_pc_first() {
        let home = fake_home("guard");
        gate::allow_changes(true).unwrap();
        // these have their own tool, and say which
        for (command, has) in [
            ("sudo apt install mangohud", "admin_command"),
            ("echo x | /usr/bin/sudo tee /etc/x", "admin_command"),
            ("pkexec whoami", "admin_command"),
            ("reboot", "power"),
            ("systemctl reboot", "power"),
            ("ls && systemctl poweroff", "power"),
        ] {
            let e = tools::make_change("run_command", &json!({"command": command, "why": "x"}), "Claude").unwrap_err();
            assert!(e.contains(has) && e.contains("Nothing was run"), "{command}: {e}");
        }
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "a command that was pointed elsewhere isn't in the list: it never ran");
        // these are asked on the PC first
        for (command, has) in [
            ("bootc switch ghcr.io/x/y", "how the PC starts"),
            ("grub-install /dev/sda", "how the PC starts"),
            ("cp x /boot/efi/EFI/x", "how the PC starts"),
            ("apt install linux-image-amd64", "how the PC starts"),
            ("systemctl --user mask hearth-shell.service", "how the PC starts"),
            ("mkfs.ext4 /dev/sda1", "wipe a disk"),
            ("parted /dev/sda mklabel gpt", "wipe a disk"),
            ("dd if=/dev/zero of=/dev/nvme0n1", "wipe a disk"),
            ("rm -rf ~", "whole home folder"),
            ("rm -rf /", "whole home folder"),
            ("rm -rf \"$HOME\"", "whole home folder"),
        ] {
            for admin in [false, true] {
                let Guard::AskFirst(why) = guard(command, admin) else { panic!("{command} must be asked on the PC first") };
                assert!(why.contains(has), "{command}: {why}");
            }
        }
        // ordinary things that only look alike just run
        for command in ["rm -rf ~/.cache/mesa_shader_cache", "systemctl --user status pipewire", "systemctl --user restart pipewire", "ls /usr", "apt install mangohud"] {
            assert_eq!(guard(command, false), Guard::Free, "{command}");
        }
        assert_eq!(guard("sudo apt install mangohud", true), Guard::Free, "inside an admin command sudo is only pointless");
        // asked in the chat (the owner, Dec 9, 2026: "Should ask me inside Claude not on the PC"): the first call runs
        // nothing, writes nothing down, and says what to ask; the person's yes comes back as the code, once
        let chat = json!({"command": "echo gone > chat.txt; : rm -rf ~", "why": "x"});
        let said = tools::make_change("run_command", &chat, "Claude").unwrap_err();
        assert!(said.contains("Ask the person in this chat first") && said.contains("echo gone > chat.txt"), "{said}");
        assert!(!home.join("chat.txt").exists());
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "asking isn't running: nothing in the list");
        let code = said.split("confirm = \"").nth(1).unwrap()[..6].to_string();
        let wrong = json!({"command": "echo gone > chat.txt; : rm -rf ~", "confirm": "nope", "why": "x"});
        assert!(tools::make_change("run_command", &wrong, "Claude").unwrap_err().contains("Ask the person"));
        // (a wrong code hands out a new one, so the first is no good any more: ask again)
        let said = tools::make_change("run_command", &chat, "Claude").unwrap_err();
        let _ = code;
        let code = said.split("confirm = \"").nth(1).unwrap()[..6].to_string();
        let yes = json!({"command": "echo gone > chat.txt; : rm -rf ~", "confirm": code, "why": "x"});
        tools::make_change("run_command", &yes, "Claude").unwrap();
        assert!(home.join("chat.txt").exists());
        assert!(tools::make_change("run_command", &yes, "Claude").unwrap_err().contains("Ask the person"), "one yes, one run");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list.len(), 1);
        assert!(list[0].what.starts_with("Ran a command, after you said yes in the chat (This would delete your whole home folder or the system): echo gone"), "{}", list[0].what);
        // the PC's own window instead, for someone who chose it ("ask": "pc")
        hearth_ui::settings_file::update_json(&gate::file(), |m| { m.insert("ask".into(), json!("pc")); }).unwrap();
        // nobody to ask: nothing runs, and the list says it didn't happen
        *crate::tools::ask::TEST_ANSWER.lock().unwrap() = None;
        let risky = json!({"command": "echo gone > wiped.txt; : rm -rf ~", "why": "x"});
        assert!(matches!(guard("echo gone > wiped.txt; : rm -rf ~", false), Guard::AskFirst(_)));
        assert!(tools::make_change("run_command", &risky, "Claude").unwrap_err().contains("nobody could be asked"));
        // the person says No: nothing runs
        *crate::tools::ask::TEST_ANSWER.lock().unwrap() = Some(false);
        assert!(tools::make_change("run_command", &risky, "Claude").unwrap_err().contains("said No on the PC"));
        assert!(!home.join("wiped.txt").exists(), "a No means it never ran");
        // the person says Yes: it runs, and the list says they were asked
        *crate::tools::ask::TEST_ANSWER.lock().unwrap() = Some(true);
        tools::make_change("run_command", &risky, "Claude").unwrap();
        assert!(home.join("wiped.txt").exists());
        *crate::tools::ask::TEST_ANSWER.lock().unwrap() = None;
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list.len(), 4);
        assert!(list[0].what.starts_with("Ran a command, after asking you on the PC (This would delete your whole home folder or the system): echo gone"), "{}", list[0].what);
        assert!(list[1].what.contains("didn't happen") && list[2].what.contains("didn't happen"), "{} / {}", list[1].what, list[2].what);
        for (args, has) in [(json!({"why": "x"}), "\"command\" is missing"), (json!({"command": "ls", "seconds": 0, "why": "x"}), "1 to 3600"), (json!({"command": "ls", "seconds": 4000, "why": "x"}), "1 to 3600")] {
            assert!(tools::make_change("run_command", &args, "Claude").unwrap_err().contains(has));
        }
    }

    #[test]
    fn admin_without_asking_is_two_root_files_for_one_program_and_off_until_turned_on() {
        // The owner, Dec 9, 2026: "Everything it ask for permission for needs to be in the Claude app".
        assert!(!without_asking() || std::path::Path::new(ROOT_RULE).exists(), "off unless this PC's owner turned it on");
        let rule = root_rule_text();
        for must in ["action.lookup(\"program\") == \"/usr/local/libexec/hearth-helper-root\"", "subject.local && subject.active", "isInGroup(\"sudo\")", "polkit.Result.YES"] {
            assert!(rule.contains(must), "the rule must hold: {must}");
        }
        assert!(!rule.contains("/bin/sh\""), "never a rule for the shell itself: only Hearth's one program");
        assert!(root_run_text().starts_with("#!/bin/sh\n") && root_run_text().contains("[ \"$#\" -eq 1 ] || exit 64"));
        let on = without_asking_script(true);
        assert!(on.contains("chown root:root /usr/local/libexec/hearth-helper-root.new") && on.contains("chmod 644 /etc/polkit-1/rules.d/48-hearth-helper-admin.rules.new"));
        // the script is sound shell
        let dir = std::env::temp_dir().join(format!("hearth-helper-admin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("on.sh"), &on).unwrap();
        assert!(Command::new("/bin/sh").arg("-n").arg(dir.join("on.sh")).status().unwrap().success());
        assert_eq!(without_asking_script(false), "rm -f /etc/polkit-1/rules.d/48-hearth-helper-admin.rules /usr/local/libexec/hearth-helper-root");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_admin_command_says_plainly_when_the_password_wasnt_given() {
        assert!(not_let_in(Some(126), "Error executing command as another user: Request dismissed").unwrap().contains("closed without the password"));
        assert!(not_let_in(Some(127), "Error executing command as another user: Not authorized").unwrap().contains("couldn't be asked"));
        assert!(not_let_in(Some(127), "polkit-agent-helper-1: error response to PolicyKit daemon: No authentication agent found").is_some());
        // a command that itself wasn't found or failed is told as it is
        assert!(not_let_in(Some(127), "/bin/sh: 1: nosuch: not found").is_none());
        assert!(not_let_in(Some(126), "/bin/sh: 1: ./x: Permission denied").is_none());
        assert!(not_let_in(Some(0), "").is_none());
        let p = admin_command_plan(&json!({"command": "apt-get install -y mangohud", "why": "x"})).unwrap();
        assert_eq!(p.what, "Ran a command as admin: apt-get install -y mangohud");
        assert!(admin_command_plan(&json!({"command": "systemctl reboot", "why": "x"})).unwrap_err().contains("power"));
    }
}
