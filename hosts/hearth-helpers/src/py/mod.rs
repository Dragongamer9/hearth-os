//! What the moved Python programs leaned on, done the same way in Rust, so the answers (names, JSON, paths) stay the
//! same byte for byte.
//!
//! Strings: a file's name on Linux is any bytes, not always UTF-8. Python keeps such a byte as a lone surrogate
//! (`surrogateescape`, "\udcff" in JSON). A Rust String can't hold one, so here each surrogate U+D800+n is kept as the
//! private character U+10F800+n: `from_os` and `to_os` go both ways without losing anything, whatever the name is.
#![allow(dead_code)]
#[macro_use]
pub mod json;
pub mod mimes;
pub mod path;
pub mod run;

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

const SUR: u32 = 0x10_F800;

/// The character that stands for surrogate `s` (0xD800..=0xDFFF).
pub fn surrogate(s: u32) -> char { char::from_u32(s - 0xD800 + SUR).unwrap_or('\u{FFFD}') }
/// The surrogate a character stands for, if it does.
pub fn as_surrogate(c: char) -> Option<u32> { let c = c as u32; (SUR..SUR + 0x800).contains(&c).then(|| c - SUR + 0xD800) }

/// Bytes as text, the way Python's `os.fsdecode` does it (nothing is lost).
pub fn from_bytes(mut b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    let push = |out: &mut String, s: &str| for c in s.chars() {
        // A real character from the range we borrow is kept as its bytes, so it can't be mistaken for a surrogate.
        if as_surrogate(c).is_some() { let mut buf = [0u8; 4]; for x in c.encode_utf8(&mut buf).bytes() { out.push(surrogate(0xDC00 + x as u32)); } } else { out.push(c); }
    };
    loop {
        match std::str::from_utf8(b) {
            Ok(s) => { push(&mut out, s); return out; }
            Err(e) => {
                let (good, rest) = b.split_at(e.valid_up_to());
                push(&mut out, std::str::from_utf8(good).unwrap_or(""));
                let n = e.error_len().unwrap_or(rest.len());
                for x in &rest[..n] { out.push(surrogate(0xDC00 + *x as u32)); }
                b = &rest[n..];
            }
        }
    }
}
/// Text back as the bytes it came from (`os.fsencode`).
pub fn to_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut buf = [0u8; 4];
    for c in s.chars() {
        match as_surrogate(c) {
            Some(u) if (0xDC80..=0xDCFF).contains(&u) => out.push((u - 0xDC00) as u8),
            Some(u) => out.extend([0xED, 0x80 | ((u >> 6) & 0x3F) as u8, 0x80 | (u & 0x3F) as u8]),
            None => out.extend(c.encode_utf8(&mut buf).bytes()),
        }
    }
    out
}
pub fn from_os(s: &OsStr) -> String { from_bytes(s.as_bytes()) }
pub fn to_os(s: &str) -> OsString { OsString::from_vec(to_bytes(s)) }
/// A path for a system call.
pub fn p(s: &str) -> std::path::PathBuf { std::path::PathBuf::from(to_os(s)) }
pub fn cstr(s: &str) -> std::io::Result<std::ffi::CString> {
    std::ffi::CString::new(to_bytes(s)).map_err(|_| std::io::Error::from_raw_os_error(libc::EINVAL))
}
/// Bytes as text with U+FFFD for what isn't UTF-8 (`errors='replace'`).
pub fn lossy(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    if s.chars().any(|c| as_surrogate(c).is_some()) { from_bytes(s.as_bytes()) } else { s.into_owned() }
}
pub fn env(k: &str) -> Option<String> { std::env::var_os(k).map(|v| from_os(&v)).filter(|v| !v.is_empty()) }
/// The program's own arguments with every byte of a file's name (main's are the readable copies).
pub fn args(readable: &[String]) -> Vec<String> { let all: Vec<_> = std::env::args_os().collect(); all[all.len() - readable.len()..].iter().map(|a| from_os(a)).collect() }

/// `print(…)`, any name in it as its own bytes.
pub fn say(line: &str) { let mut b = to_bytes(line); b.push(b'\n'); crate::common::out::write(&b); }

/// The system's words for an error number.
pub fn strerror(code: i32) -> String {
    // SAFETY: strerror gives a pointer to a NUL-terminated string, copied at once.
    unsafe { std::ffi::CStr::from_ptr(libc::strerror(code)).to_string_lossy().into_owned() }
}

/// Python's `urllib.parse.quote(s, safe=...)`: letters, digits, `_.-~` and `safe` stay.
pub fn quote(s: &str, safe: &str) -> String {
    let mut o = String::new();
    for b in to_bytes(s) {
        if b.is_ascii_alphanumeric() || b"_.-~".contains(&b) || safe.as_bytes().contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{b:02X}")); }
    }
    o
}
/// `urllib.parse.unquote(s, errors='surrogateescape')`.
pub fn unquote(s: &str) -> String {
    let b = to_bytes(s);
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    let hex = |x: u8| (x as char).to_digit(16);
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) { o.push((h * 16 + l) as u8); i += 3; continue; }
        }
        o.push(b[i]);
        i += 1;
    }
    from_bytes(&o)
}
pub fn file_uri(p: &str) -> String { format!("file://{}", quote(p, "/!$&'()*+,;=:@~-._")) }
/// The path in a file:// address (`unquote(urlparse(uri).path)`): what follows ; ? or # isn't part of it.
pub fn uri_path(u: &str) -> String {
    let rest = u.split_once("://").map(|x| x.1).unwrap_or(u);
    let at = rest.find('/').unwrap_or(rest.len());
    let end = |s: &str| s.find(['?', '#']).unwrap_or(s.len());
    let path = &rest[at..];
    unquote(&path[..end(path)])
}

/// `shlex.split`. None: a quote that isn't closed.
pub fn shlex(s: &str) -> Option<Vec<String>> {
    let (mut out, mut cur, mut on) = (Vec::new(), String::new(), false);
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            ' ' | '\t' | '\r' | '\n' => if on { out.push(std::mem::take(&mut cur)); on = false; },
            '\\' => { cur.push(it.next()?); on = true; }
            '\'' => { on = true; loop { match it.next()? { '\'' => break, c => cur.push(c) } } }
            '"' => {
                on = true;
                loop {
                    match it.next()? {
                        '"' => break,
                        '\\' => match it.next()? { c @ ('"' | '\\') => cur.push(c), c => { cur.push('\\'); cur.push(c); } },
                        c => cur.push(c),
                    }
                }
            }
            c => { cur.push(c); on = true; }
        }
    }
    if on { out.push(cur); }
    Some(out)
}

/// `fnmatch.fnmatch` for a lower-cased name and pattern: * ? [abc] [!abc] [a-z].
pub fn fnmatch(name: &str, pat: &str) -> bool {
    fn class(p: &[char], c: char) -> Option<(bool, usize)> {
        // p[0] is '['. (does it match, how long it is); None: no closing ], so it's a plain '['.
        let mut j = 1;
        if p.get(j) == Some(&'!') { j += 1; }
        if p.get(j) == Some(&']') { j += 1; }
        while *p.get(j)? != ']' { j += 1; }
        let neg = p[1] == '!';
        let set = &p[if neg { 2 } else { 1 }..j];
        let (mut i, mut hit) = (0, false);
        while i < set.len() {
            if i + 2 < set.len() && set[i + 1] == '-' { hit |= set[i] <= c && c <= set[i + 2]; i += 3; } else { hit |= set[i] == c; i += 1; }
        }
        Some((hit != neg, j + 1))
    }
    let (n, p): (Vec<char>, Vec<char>) = (name.chars().collect(), pat.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None::<(usize, usize)>);
    while i < n.len() {
        let step = match p.get(j) {
            Some('*') => { star = Some((i, j)); j += 1; continue; }
            Some('?') => Some(1),
            Some('[') => match class(&p[j..], n[i]) { Some((true, l)) => Some(l), Some((false, _)) => None, None => (n[i] == '[').then_some(1) },
            Some(c) => (*c == n[i]).then_some(1),
            None => None,
        };
        match (step, star) {
            (Some(l), _) => { i += 1; j += l; }
            (None, Some((si, sj))) => { star = Some((si + 1, sj)); i = si + 1; j = sj + 1; }
            (None, None) => return false,
        }
    }
    p[j..].iter().all(|c| *c == '*')
}

pub fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
/// `time.strftime(fmt)`, in the PC's own time zone.
pub fn strftime(fmt: &str) -> String { strftime_at(fmt, now() as i64) }
/// The same for a moment (seconds since 1970).
pub fn strftime_at(fmt: &str, secs: i64) -> String {
    let Ok(f) = std::ffi::CString::new(fmt) else { return String::new() };
    let mut buf = [0u8; 128];
    // SAFETY: localtime_r fills `tm`, strftime writes at most buf.len() bytes into buf.
    let n = unsafe {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        libc::strftime(buf.as_mut_ptr().cast(), buf.len(), f.as_ptr(), &tm)
    };
    from_bytes(&buf[..n])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_name_comes_back_as_the_same_bytes() {
        for b in [&b"plain"[..], b"caf\xc3\xa9", b"\xff\xfe", b"a\xe9b", b"\xed\xa0\x80", b"\xf4\x8f\xbf\xbf", b"\xf4\x8f\xa0\x80x", b"\xf0\x9f\x98", "日本😀".as_bytes()] {
            assert_eq!(to_bytes(&from_bytes(b)), b, "{b:?}");
        }
        let all: Vec<u8> = (1..=255).collect();
        assert_eq!(to_bytes(&from_bytes(&all)), all);
    }

    #[test]
    fn quoting_and_unquoting() {
        assert_eq!(file_uri("/a b/é#?%"), "file:///a%20b/%C3%A9%23%3F%25");
        assert_eq!(unquote("%41%zz%"), "A%zz%");
        assert_eq!(unquote("a%20"), "a ");
        let odd = from_bytes(b"/x/\xff y");
        assert_eq!(uri_path(&file_uri(&odd)), odd);
    }

    #[test]
    fn words_and_patterns() {
        assert_eq!(shlex(r#"a "b c" 'd "e' f\ g "h\"i\n" """#).unwrap(), ["a", "b c", "d \"e", "f g", "h\"i\\n", ""]);
        assert!(shlex("a 'b").is_none());
        for (n, p, want) in [("photo.jpg", "*.jpg", true), ("photo.jpeg", "*.jp?g", true), ("a1", "a[0-9]", true), ("ab", "a[!b]", false), ("a[b", "a[b", true), ("", "*", true), ("abcabd", "*abd", true)] {
            assert_eq!(fnmatch(n, p), want, "{n} {p}");
        }
    }
}
