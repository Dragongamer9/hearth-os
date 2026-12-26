//! Running other programs: always a list of arguments, never a shell, always with a time limit.

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// shutil.which
pub fn which(name: &str) -> Option<PathBuf> {
    let ok = |p: &PathBuf| p.is_file() && super::files::access(p, libc::X_OK);
    if name.contains('/') { return Some(PathBuf::from(name)).filter(ok); }
    let path = std::env::var_os("PATH").unwrap_or_else(|| "/bin:/usr/bin".into());
    std::env::split_paths(&path).map(|d| d.join(name)).find(ok)
}

pub struct Done { pub code: i32, pub out: String, pub err: String }
impl Done { pub fn ok(&self) -> bool { self.code == 0 } }

#[derive(Debug)]
pub enum Failed { Start(std::io::Error), TooLong }
impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { Failed::Start(e) => write!(f, "{e}"), Failed::TooLong => write!(f, "it took too long") }
    }
}

/// Runs it and gives back what it printed. `seconds`: it's ended after that.
pub fn run<S: AsRef<OsStr>>(cmd: &[S], seconds: f64) -> Result<Done, Failed> { run_with(cmd, seconds, None, &[]) }

/// `run`, with text for it to read and variables to add.
pub fn run_with<S: AsRef<OsStr>>(cmd: &[S], seconds: f64, input: Option<&[u8]>, env: &[(&str, &str)]) -> Result<Done, Failed> {
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).envs(env.iter().copied()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() { c.stdin(Stdio::piped()); }
    let mut p = c.spawn().map_err(Failed::Start)?;
    if let (Some(b), Some(mut w)) = (input.map(<[u8]>::to_vec), p.stdin.take()) { std::thread::spawn(move || { let _ = w.write_all(&b); }); }
    // The readers say when both are done. Something it left running can keep them open: the time limit covers that too.
    let (tx, rx) = std::sync::mpsc::channel::<(bool, Vec<u8>)>();
    let (mut o, mut e) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
    let tx2 = tx.clone();
    std::thread::spawn(move || { let mut b = Vec::new(); let _ = o.read_to_end(&mut b); let _ = tx.send((true, b)); });
    std::thread::spawn(move || { let mut b = Vec::new(); let _ = e.read_to_end(&mut b); let _ = tx2.send((false, b)); });
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok((true, b)) => out = b,
            Ok((false, b)) => err = b,
            Err(_) => { let _ = p.kill(); let _ = p.wait(); return Err(Failed::TooLong); }
        }
    }
    // Both closed: it's ending. (A program that closes them and runs on is ended at the limit.)
    let status = loop {
        match p.try_wait().map_err(Failed::Start)? {
            Some(s) => break s,
            None if Instant::now() >= end => { let _ = p.kill(); let _ = p.wait(); return Err(Failed::TooLong); }
            None => std::thread::sleep(Duration::from_millis(1)),
        }
    };
    use std::os::unix::process::ExitStatusExt;
    let code = status.code().unwrap_or_else(|| -status.signal().unwrap_or(1));
    Ok(Done { code, out: String::from_utf8_lossy(&out).into_owned(), err: String::from_utf8_lossy(&err).into_owned() })
}

/// Becomes the other program (the shell's exec). Comes back only when it can't be started.
pub fn exec<S: AsRef<OsStr>>(cmd: &[S], env: &[(&str, &str)], quiet: bool) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    super::out::release();
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).envs(env.iter().copied());
    if quiet { c.stdout(Stdio::null()).stderr(Stdio::null()); }
    c.exec()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runs_reads_and_ends_programs() {
        let d = run_with(&["sh", "-c", "cat; echo no >&2; exit 3"], 5.0, Some(b"hi"), &[]).unwrap();
        assert_eq!((d.code, d.out.as_str(), d.err.as_str()), (3, "hi", "no\n"));
        let t = Instant::now();
        assert!(matches!(run(&["sleep", "20"], 0.2), Err(Failed::TooLong)));
        assert!(t.elapsed() < Duration::from_secs(5));
        assert!(matches!(run(&["/no/such/program"], 1.0), Err(Failed::Start(_))));
        assert!(which("sh").is_some() && which("no-such-program-here").is_none());
    }
}
