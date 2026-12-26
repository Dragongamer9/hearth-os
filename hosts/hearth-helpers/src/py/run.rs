//! Running other programs, on the shared common/run.rs, with arguments that may hold any file name.
use super::{path, to_os};
use crate::common::run as shared;
pub use shared::{Done, Failed};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

pub fn which(name: &str) -> Option<String> { if name.is_empty() { None } else { shared::which(name).map(|p| super::from_os(p.as_os_str())) } }
pub fn has(name: &str) -> bool { which(name).is_some() }
pub fn command<S: AsRef<str>>(argv: &[S]) -> Command {
    let mut c = Command::new(to_os(argv[0].as_ref()));
    c.args(argv[1..].iter().map(|a| to_os(a.as_ref())));
    c
}
/// Runs it to its end, at most `secs`, and gives what it printed.
pub fn run<S: AsRef<str>>(argv: &[S], secs: f64) -> Result<Done, Failed> { shared::run(&argv.iter().map(|a| to_os(a.as_ref())).collect::<Vec<_>>(), secs) }
/// What it said went wrong (`(r.stderr or r.stdout).strip()`).
pub fn why(d: &Done) -> &str { if d.err.is_empty() { d.out.trim() } else { d.err.trim() } }
/// One of Hearth's other helpers, beside this one: started as everyone starts it, so it picks its own Rust or Python.
pub fn helper(name: &str) -> String { path::join(&super::from_os(crate::common::files::shell_dir().as_os_str()), name) }

/// Starts a program that stays after us, in its own session, with nothing connected (`start_new_session=True`).
pub fn detached(mut c: Command) -> std::io::Result<Child> {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    session(&mut c);
    c.spawn()
}
pub fn session(c: &mut Command) {
    // SAFETY: setsid is async-signal-safe.
    unsafe { c.pre_exec(|| { libc::setsid(); Ok(()) }); }
}

static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "C" fn on_stop(_: i32) { STOP.store(true, std::sync::atomic::Ordering::SeqCst); }
/// From here SIGTERM and SIGINT (the Cancel button) only set a flag, looked at between steps: a stop never lands in the
/// middle of one.
pub fn catch_stop() {
    let h: extern "C" fn(i32) = on_stop;
    // SAFETY: the handler only stores to an atomic.
    unsafe { libc::signal(libc::SIGTERM, h as libc::sighandler_t); libc::signal(libc::SIGINT, h as libc::sighandler_t); }
}
pub fn stopped() -> bool { STOP.load(std::sync::atomic::Ordering::SeqCst) }
