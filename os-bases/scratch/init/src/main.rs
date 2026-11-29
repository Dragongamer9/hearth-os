//! hearth-init: the first program the kernel starts (PID 1) in the from-scratch Hearth base, on Asterinas (a kernel
//! written in Rust that runs Linux programs).
//!
//! It mounts the system folders, names the computer, says it's up, then either runs the start-up checks and turns
//! the machine off (`hearth.test=1` on the kernel's command line, for the build machines) or gives a simple prompt.
//! It reaps finished programs, as PID 1 must. If anything it needs is missing it says what and keeps going: PID 1
//! must never exit, or the kernel stops.

use std::ffi::CString;
use std::io::{BufRead, Write};
use std::process::Command;

fn say(text: &str) {
    // The console (the kernel gives PID 1 the console as stdout).
    println!("[hearth-init] {text}");
    let _ = std::io::stdout().flush();
}

fn mount(source: &str, target: &str, kind: &str, flags: libc::c_ulong) {
    let _ = std::fs::create_dir_all(target);
    let (s, t, k) = (CString::new(source).unwrap(), CString::new(target).unwrap(), CString::new(kind).unwrap());
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), k.as_ptr(), flags, std::ptr::null()) };
    if r != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EBUSY) {
            say(&format!("couldn't mount {kind} on {target}: {e}"));
        }
    }
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// Runs a program and shows what it printed.
fn run(program: &str, args: &[&str]) -> bool {
    match Command::new(program).args(args).output() {
        Ok(out) => {
            for line in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
                say(&format!("  {line}"));
            }
            out.status.success()
        }
        Err(e) => {
            say(&format!("couldn't run {program}: {e}"));
            false
        }
    }
}

/// Collects finished programs so they don't pile up (PID 1's job).
fn reap() {
    loop {
        let mut status = 0;
        let pid = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
        if pid <= 0 {
            break;
        }
    }
}

fn power_off() -> ! {
    say("turning off");
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_POWER_OFF);
    }
    // reboot() only returns if it failed; PID 1 must not exit.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

fn checks() -> bool {
    let mut ok = true;
    say("start-up checks:");
    say(&format!("kernel {}", read("/proc/sys/kernel/osrelease")));
    say(&format!("this computer is called {}", read("/proc/sys/kernel/hostname")));
    let mem = read("/proc/meminfo").lines().next().unwrap_or("").to_string();
    say(&format!("memory: {mem}"));
    // The basic commands are uutils (Rust): one program, many names.
    for (prog, args) in [("/bin/ls", vec!["/"]), ("/bin/uname", vec!["-a"]), ("/bin/echo", vec!["the basic commands are Rust (uutils)"]), ("/bin/df", vec!["-h", "/"])] {
        say(&format!("$ {} {}", prog, args.join(" ")));
        ok &= run(prog, &args);
    }
    // Writing and reading a file in memory.
    ok &= std::fs::write("/tmp/hello", "hearth").is_ok() && read("/tmp/hello") == "hearth";
    ok
}

fn prompt() -> ! {
    say("type a command (help for a few to try)");
    let stdin = std::io::stdin();
    loop {
        reap();
        print!("hearth# ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            ["help"] => say("ls, cat, uname -a, df -h, free, poweroff"),
            ["poweroff"] | ["exit"] => power_off(),
            [cmd, rest @ ..] => {
                let path = if cmd.starts_with('/') { cmd.to_string() } else { format!("/bin/{cmd}") };
                match Command::new(&path).args(rest).status() {
                    Ok(_) => {}
                    Err(e) => say(&format!("{cmd}: {e}")),
                }
            }
        }
    }
}

fn main() {
    if std::process::id() != 1 {
        say("not started by the kernel (I'm not PID 1): running the checks only");
    }
    mount("proc", "/proc", "proc", 0);
    mount("sysfs", "/sys", "sysfs", 0);
    mount("devtmpfs", "/dev", "devtmpfs", 0);
    mount("tmpfs", "/run", "tmpfs", 0);
    mount("tmpfs", "/tmp", "tmpfs", 0);
    let name = CString::new("hearth").unwrap();
    unsafe {
        libc::sethostname(name.as_ptr(), 6);
    }
    std::env::set_var("PATH", "/bin");
    std::env::set_var("HOME", "/root");
    say("Hearth (from scratch) is up");
    // Test mode: HEARTH_TEST=1 on the kernel's command line (the kernel hands it over as a setting), --test, or
    // hearth.test=1 in /proc/cmdline.
    let cmdline = read("/proc/cmdline");
    let test = std::env::var("HEARTH_TEST").is_ok_and(|v| v == "1")
        || std::env::args().any(|a| a == "--test")
        || cmdline.split_whitespace().any(|w| w == "hearth.test=1");
    if test {
        if checks() {
            say("HEARTH-BOOT-OK");
        } else {
            say("HEARTH-BOOT-FAILED");
        }
        power_off();
    }
    prompt();
}
