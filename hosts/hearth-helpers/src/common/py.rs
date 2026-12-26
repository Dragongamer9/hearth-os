//! What Python's standard library did for these programs, with the same results: truthiness, paths, accounts,
//! and an error in plain words.

use serde_json::{Map, Value};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub use super::json::dumps;
pub use super::run::{run_with, which, Done, Failed};

pub type Obj = Map<String, Value>;

/// A failure in plain words, printed as "error: ...".
#[derive(Debug, Clone, PartialEq)]
pub struct Fail(pub String);
pub type Res<T> = Result<T, Fail>;
pub fn fail<T>(m: impl Into<String>) -> Res<T> { Err(Fail(m.into())) }
impl From<std::io::Error> for Fail { fn from(e: std::io::Error) -> Self { Fail(e.to_string()) } }

/// Python's `bool(v)`; a missing value is false.
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}
/// Python's `==` for JSON values (true == 1, 5 == 5.0).
pub fn py_eq(a: &Value, b: &Value) -> bool {
    let num = |v: &Value| match v { Value::Bool(x) => Some(*x as u8 as f64), Value::Number(n) => n.as_f64(), _ => None };
    match (num(a), num(b)) { (Some(x), Some(y)) => x == y, (None, None) => a == b, _ => false }
}
pub fn s_of<'a>(v: Option<&'a Value>) -> &'a str { v.and_then(Value::as_str).unwrap_or("") }
pub fn num(v: Option<&Value>) -> f64 { match v { Some(Value::Bool(b)) => *b as u8 as f64, Some(v) => v.as_f64().unwrap_or(0.0), None => 0.0 } }
pub fn obj_or_empty(v: Option<&Value>) -> Obj { v.and_then(Value::as_object).cloned().unwrap_or_default() }
pub fn list(v: Option<&Value>) -> &[Value] { v.and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) }
/// `v.get(k, default)`: the value that's there (null too), or the default.
pub fn get_or(m: &Obj, k: &str, d: impl Into<Value>) -> Value { m.get(k).cloned().unwrap_or_else(|| d.into()) }

pub fn now_f() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
pub fn now_ms() -> i64 { (now_f() * 1000.0) as i64 }
/// First letter in capitals, the rest as it is.
pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
pub fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }
pub fn cut_end(s: &str, n: usize) -> String { let c = s.chars().count(); s.chars().skip(c.saturating_sub(n)).collect() }
pub fn hex_token(bytes: usize) -> Res<String> { Ok(random(bytes)?.iter().map(|b| format!("{b:02x}")).collect()) }
pub fn random(n: usize) -> Res<Vec<u8>> {
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

// ---- running programs: an argument list, never a shell

/// (exit code, output and errors together); 127 when it couldn't run or took too long.
pub fn cmd(args: &[&str], secs: f64) -> (i32, String) {
    match run_with(args, secs, Some(b""), &[]) { Ok(o) => (o.code, o.out + &o.err), Err(e) => (127, e.to_string()) }
}
/// Nothing on its stdin; None when it couldn't run or took too long.
pub fn ask(args: &[&str], secs: f64) -> Option<Done> { run_with(args, secs, Some(b""), &[]).ok() }
/// Starts a program on its own (its own session, nothing on its stdin, stdout or stderr) and doesn't wait for it.
pub fn detach(args: &[String]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(&args[0]);
    c.args(&args[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe and touches nothing of ours.
    unsafe { c.pre_exec(|| { libc::setsid(); Ok(()) }); }
    c.spawn().map(|_| ())
}
pub fn euid() -> u32 { unsafe { libc::geteuid() } }
pub fn uid() -> u32 { unsafe { libc::getuid() } }

// ---- paths

pub fn env_or(k: &str, d: impl FnOnce() -> PathBuf) -> PathBuf { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(d) }
pub fn home() -> String {
    match std::env::var("HOME") { Ok(h) => { let t = h.trim_end_matches('/'); if t.is_empty() { "/".into() } else { t.into() } }, Err(_) => account_by_uid(uid()).map(|a| a.home).unwrap_or_else(|| "/".into()) }
}
pub fn text(p: &Path) -> String { p.to_string_lossy().into_owned() }

/// os.path.realpath: every link followed; what isn't there is kept as it's written.
pub fn realpath(p: &str) -> String {
    let start = if p.starts_with('/') { PathBuf::from(p) } else { std::env::current_dir().unwrap_or_else(|_| "/".into()).join(p) };
    let mut left: Vec<std::ffi::OsString> = Vec::new();
    let push = |left: &mut Vec<std::ffi::OsString>, p: &Path| for c in p.components().rev() {
        match c { Component::Normal(n) => left.push(n.into()), Component::ParentDir => left.push("..".into()), _ => {} }
    };
    push(&mut left, &start);
    let (mut out, mut links) = (PathBuf::from("/"), 0);
    while let Some(n) = left.pop() {
        if n == ".." { out.pop(); continue; }
        let next = out.join(&n);
        match std::fs::read_link(&next) {
            Ok(t) if links < 40 => { links += 1; if t.is_absolute() { out = "/".into(); } push(&mut left, &t); }
            _ => out = next,
        }
    }
    text(&out)
}
pub fn basename(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
pub fn dirname(p: &str) -> String {
    let i = p.rfind('/').map(|i| i + 1).unwrap_or(0);
    let head = &p[..i];
    let t = head.trim_end_matches('/');
    if t.is_empty() { head.into() } else { t.into() }
}
/// `real` is `base` or in it; the path from base to it (".": base itself).
pub fn inside(real: &str, base: &str) -> Option<String> {
    if real == base { return Some(".".into()); }
    real.strip_prefix(&(base.trim_end_matches('/').to_string() + "/")).map(String::from)
}
pub fn join(a: &str, b: &str) -> String { if b.starts_with('/') { b.into() } else { format!("{}/{b}", a.trim_end_matches('/')) } }
pub fn is_dir(p: &str) -> bool { !p.is_empty() && Path::new(p).is_dir() }
pub fn exists(p: &str) -> bool { !p.is_empty() && Path::new(p).exists() }
/// A folder's names in order; None when it can't be read.
pub fn names(p: &str) -> Option<Vec<String>> {
    let mut v: Vec<String> = std::fs::read_dir(p).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    Some(v)
}

// ---- accounts

pub struct Account { pub name: String, pub gecos: String, pub home: String }
fn account(f: impl Fn(*mut libc::passwd, *mut libc::c_char, usize, *mut *mut libc::passwd) -> i32) -> Option<Account> {
    let mut buf = vec![0 as libc::c_char; 16384];
    let mut res = std::ptr::null_mut();
    // SAFETY: a zeroed passwd is a valid place for the C library to fill in; the strings live in `buf` while we copy them.
    unsafe {
        let mut pw: libc::passwd = std::mem::zeroed();
        if f(&mut pw, buf.as_mut_ptr(), buf.len(), &mut res) != 0 || res.is_null() { return None; }
        let s = |p: *const libc::c_char| if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned() };
        Some(Account { name: s(pw.pw_name), gecos: s(pw.pw_gecos), home: s(pw.pw_dir) })
    }
}
pub fn account_by_name(n: &str) -> Option<Account> {
    let c = std::ffi::CString::new(n).ok()?;
    // SAFETY: pointers come from `account` and stay valid for the call.
    account(|pw, b, l, r| unsafe { libc::getpwnam_r(c.as_ptr(), pw, b, l, r) })
}
pub fn account_by_uid(u: u32) -> Option<Account> {
    // SAFETY: as above.
    account(|pw, b, l, r| unsafe { libc::getpwuid_r(u, pw, b, l, r) })
}
/// getpass.getuser(): the environment's name first, then the account's.
pub fn user() -> String {
    for k in ["LOGNAME", "USER", "LNAME", "USERNAME"] { if let Ok(v) = std::env::var(k) { if !v.is_empty() { return v; } } }
    account_by_uid(uid()).map(|a| a.name).unwrap_or_default()
}
pub fn hostname() -> String { std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().split('.').next().unwrap_or("").to_string() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_links_and_keep_what_isnt_there() {
        let d = tempfile::tempdir().unwrap();
        let base = realpath(&text(d.path()));
        std::fs::create_dir(d.path().join("real")).unwrap();
        std::os::unix::fs::symlink("real", d.path().join("link")).unwrap();
        assert_eq!(realpath(&format!("{base}/link/gone/x")), format!("{base}/real/gone/x"));
        assert_eq!(realpath(&format!("{base}/link/../real/.")), format!("{base}/real"));
        assert_eq!(inside("/a/b/c", "/a/b"), Some("c".into()));
        assert_eq!(inside("/a/bc", "/a/b"), None);
        assert_eq!((dirname("/a"), dirname("/a/b/"), basename("/a/b")), ("/".into(), "/a/b".into(), "b"));
    }
}
