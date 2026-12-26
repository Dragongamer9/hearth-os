//! Between the Rust program and its Python one (the other half is desktop/shell/hearth_rust.py).
//!
//! * A program that does one thing and crashes: the Python one is started in its place, in the same process, with the
//!   same arguments. Nothing was printed before (common/out.rs), so whoever asked just gets its answer.
//! * A program that stays (a watcher, the controller helper) runs as a child of a small keeper. However it dies
//!   (a crash, a kill, stuck for STUCK_S: common/busy.rs), the kernel closes its devices, which lets go of every key,
//!   button and held controller, and the keeper becomes the Python one straight away.
//! * After either, this copy of the file isn't used for that program again until you sign in again or a new copy comes
//!   (a note in $XDG_RUNTIME_DIR/hearth/helpers-rust, read by hearth_rust.py).
//!
//! Started by hand, without a Python one to go back to, a crash is just a crash (exit code 101).

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::OnceLock;

/// How the Python one was started ("python3", "-B", "/…/hearth-pad"), joined with this, in HEARTH_PY_FALLBACK.
const SEP: char = '\u{1f}';
pub const CRASHED: i32 = 101;

struct Back {
    name: &'static str,
    /// The whole command that starts the Python one; empty when there is none.
    cmd: Vec<CString>,
}
static BACK: OnceLock<Back> = OnceLock::new();
static CHILD: AtomicI32 = AtomicI32::new(0);
static KEPT: AtomicBool = AtomicBool::new(false);
static ONCE: AtomicBool = AtomicBool::new(false);

/// Something was done (or may have been) that mustn't be done twice, like formatting a drive or adding a person: from
/// now on a crash says so in plain words instead of having the Python one do it all again.
pub fn done_once() { ONCE.store(true, Ordering::SeqCst); }

/// This program doesn't do this command yet: the Python one does it, as if it had been started. Only before anything was
/// printed or changed. Started by hand, the Python one beside this file is looked for.
pub fn python_has_it(name: &str) -> i32 {
    match BACK.get().filter(|b| !b.cmd.is_empty()) {
        Some(b) => become_python(b.name, &b.cmd),
        None => {
            let own = crate::common::files::shell_dir().join(name);
            let raw: Vec<_> = std::env::args_os().collect();
            let skip = if raw.first().is_some_and(|a| a.to_string_lossy().rsplit('/').next() == Some(name)) { 1 } else { 2 };
            let mut cmd = vec![c"python3".to_owned()];
            cmd.extend(CString::new(own.as_os_str().as_bytes()));
            cmd.extend(raw.iter().skip(skip).filter_map(|a| CString::new(a.as_bytes()).ok()));
            if own.is_file() { become_python(name, &cmd); }
        }
    }
    crate::out!("error: This part of Hearth isn't on this PC (get it again from the Hearth Store)");
    1
}

pub fn begin(name: &'static str, args: &[String], stays: bool) {
    let mut cmd = Vec::new();
    if let Some(f) = std::env::var_os("HEARTH_PY_FALLBACK") {
        let f = f.to_string_lossy().into_owned();
        // The arguments as they came (not the readable copies): a file name needn't be UTF-8.
        let raw: Vec<_> = std::env::args_os().collect();
        let own = &raw[raw.len() - args.len()..];
        cmd = f.split(SEP).filter(|s| !s.is_empty()).filter_map(|s| CString::new(s).ok()).collect();
        if !cmd.is_empty() { cmd.extend(own.iter().filter_map(|a| CString::new(a.as_bytes()).ok())); }
    }
    // Only for this program: what it starts makes its own choice.
    std::env::remove_var("HEARTH_PY_FALLBACK");
    let _ = BACK.set(Back { name, cmd });

    std::panic::set_hook(Box::new(|info| {
        eprintln!("hearth-helpers: {} stopped: {info}", BACK.get().map(|b| b.name).unwrap_or("?"));
        // Kept: end, and the keeper starts the Python one (its devices are closed by then).
        if !KEPT.load(Ordering::SeqCst) { python_instead(); }
        // SAFETY: ends the process, whichever thread it was.
        unsafe { libc::_exit(CRASHED) }
    }));

    if stays && BACK.get().is_some_and(|b| !b.cmd.is_empty()) { keep(); }
    if !stays { crate::common::out::hold(); }
}

/// Where the notes about this file are: this person's (gone when they sign out), or root's own. Never a folder someone else
/// could have made.
fn notes_dir() -> Option<PathBuf> {
    // SAFETY: only asks who we are.
    if unsafe { libc::geteuid() } == 0 { return Some(PathBuf::from("/run/hearth-helpers-rust")); }
    std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("hearth/helpers-rust"))
}

/// This copy of the file, as hearth_rust.py writes it: "size mtime_ns".
fn stamp() -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata("/proc/self/exe").ok()?;
    Some(format!("{} {}", m.size(), m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128))
}

/// Notes that this copy failed, then becomes the Python program. Comes back only when it can't.
fn python_instead() {
    let Some(b) = BACK.get().filter(|b| !b.cmd.is_empty()) else { return };
    if let (Some(d), Some(s)) = (notes_dir(), stamp()) {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join(format!("{}.failed", b.name)), s);
    }
    if ONCE.load(Ordering::SeqCst) {
        let t = b"error: That stopped before it finished. Look at the page again to see what was done before you try again\n";
        // SAFETY: writes plain bytes to this process's own output.
        unsafe { libc::write(1, t.as_ptr().cast(), t.len()); }
        return;
    }
    eprintln!("hearth-helpers: the Python {} takes over", b.name);
    become_python(b.name, &b.cmd);
}

/// Becomes the Python program. Comes back only when it can't.
fn become_python(name: &str, cmd: &[CString]) {
    let Ok(skip) = CString::new(format!("HEARTH_HELPERS_SKIP={name}")) else { return };
    let mut argv: Vec<*const libc::c_char> = cmd.iter().map(|c| c.as_ptr()).collect();
    argv.push(std::ptr::null());
    // SAFETY: argv and the variable live until execvp replaces the process (or fails); signals are put back as a
    // new program expects them.
    unsafe {
        libc::putenv(skip.into_raw());
        let mut none: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut none);
        libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
        for s in PASSED_ON { libc::signal(s, libc::SIG_DFL); }
        libc::alarm(0);
        libc::execvp(argv[0], argv.as_ptr());
    }
    eprintln!("hearth-helpers: couldn't start it: {}", std::io::Error::last_os_error());
}

const PASSED_ON: [libc::c_int; 5] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGUSR1, libc::SIGUSR2];

extern "C" fn pass_on(sig: libc::c_int) {
    let c = CHILD.load(Ordering::SeqCst);
    // SAFETY: kill is safe in a signal handler.
    if c > 0 { unsafe { libc::kill(c, sig); } }
}

/// Splits in two: comes back only in the child, which is the program. The parent waits for it.
fn keep() {
    // SAFETY: called before any thread is started, so the child is a whole copy. Signals are held until CHILD is set,
    // so none is lost in between.
    unsafe {
        let mut held: libc::sigset_t = std::mem::zeroed();
        let mut before: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut held);
        for s in PASSED_ON { libc::sigaddset(&mut held, s); }
        libc::sigprocmask(libc::SIG_BLOCK, &held, &mut before);
        let parent = libc::getpid();
        let pid = libc::fork();
        if pid < 0 {   // no room for another process: run without a keeper
            libc::sigprocmask(libc::SIG_SETMASK, &before, std::ptr::null_mut());
            return;
        }
        if pid == 0 {
            KEPT.store(true, Ordering::SeqCst);
            // The keeper killed: the program stops too (its own clean way), instead of running on beside a new one.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            if libc::getppid() != parent { libc::_exit(1); }
            libc::sigprocmask(libc::SIG_SETMASK, &before, std::ptr::null_mut());
            return;
        }
        CHILD.store(pid, Ordering::SeqCst);
        for s in PASSED_ON {
            let mut a: libc::sigaction = std::mem::zeroed();
            a.sa_sigaction = pass_on as *const () as usize;
            a.sa_flags = libc::SA_RESTART;
            let mut was: libc::sigaction = std::mem::zeroed();
            libc::sigaction(s, &a, &mut was);
            if was.sa_sigaction == libc::SIG_IGN { libc::sigaction(s, &was, std::ptr::null_mut()); }   // nohup
        }
        libc::sigprocmask(libc::SIG_SETMASK, &before, std::ptr::null_mut());
        let mut st: libc::c_int = 0;
        while libc::waitpid(pid, &mut st, 0) < 0 {
            if *libc::__errno_location() != libc::EINTR { libc::_exit(1); }
        }
        CHILD.store(0, Ordering::SeqCst);
        if libc::WIFEXITED(st) && libc::WEXITSTATUS(st) != CRASHED { libc::_exit(libc::WEXITSTATUS(st)); }
        if libc::WIFSIGNALED(st) {
            let sig = libc::WTERMSIG(st);
            if [libc::SIGTERM, libc::SIGINT, libc::SIGHUP].contains(&sig) {   // asked to stop: stop the same way
                libc::signal(sig, libc::SIG_DFL);
                libc::raise(sig);
                libc::_exit(128 + sig);
            }
            eprintln!("hearth-helpers: {} ended by signal {sig}{}", BACK.get().map(|b| b.name).unwrap_or("?"),
                      if sig == libc::SIGALRM { " (it was stuck)" } else { "" });
        }
        python_instead();
        libc::_exit(CRASHED);
    }
}

/// CI's own build only: HEARTH_HELPERS_CRASH=answer breaks it when the root helper has just answered.
#[cfg(feature = "test-crash")]
pub fn crash_after_answer() { if std::env::var("HEARTH_HELPERS_CRASH").as_deref() == Ok("answer") { panic!("asked to, after the answer"); } }

/// CI's own build only: HEARTH_HELPERS_CRASH=panic|abort|stuck breaks the program right where it starts.
#[cfg(feature = "test-crash")]
pub fn crash_when_asked() {
    match std::env::var("HEARTH_HELPERS_CRASH").as_deref() {
        Ok("panic") => panic!("asked to"),
        // SAFETY: ends the process.
        Ok("abort") => unsafe { libc::abort() },
        Ok("stuck") => { crate::common::busy::busy(); loop { std::thread::sleep(std::time::Duration::from_secs(60)); } }
        _ => {}
    }
}
