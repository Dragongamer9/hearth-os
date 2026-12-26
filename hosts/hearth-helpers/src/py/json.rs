//! JSON as Python's json module reads and writes it. Not serde_json, because these must hold for a person's settings
//! file that Python wrote or will read: the keys keep their order (hearth-files keeps the newest 400 folder views by
//! it), a big or odd number stays the number it was, NaN and Infinity (Python writes them) don't make the file
//! "damaged", and a file name that isn't UTF-8 comes out as Python's "\udcff".
use super::{as_surrogate, surrogate};

#[derive(Clone, Debug)]
pub enum J { Null, Bool(bool), Int(String), Float(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }

macro_rules! from_int { ($($t:ty),*) => { $(impl From<$t> for J { fn from(v: $t) -> J { J::Int(v.to_string()) } })* } }
from_int!(i32, i64, u32, u64, usize);
impl From<bool> for J { fn from(v: bool) -> J { J::Bool(v) } }
impl From<f64> for J { fn from(v: f64) -> J { J::Float(v) } }
impl From<&str> for J { fn from(v: &str) -> J { J::Str(v.to_string()) } }
impl From<String> for J { fn from(v: String) -> J { J::Str(v) } }
impl From<&String> for J { fn from(v: &String) -> J { J::Str(v.clone()) } }
impl<T: Into<J>> From<Option<T>> for J { fn from(v: Option<T>) -> J { v.map(Into::into).unwrap_or(J::Null) } }
impl<T: Into<J>> From<Vec<T>> for J { fn from(v: Vec<T>) -> J { J::Arr(v.into_iter().map(Into::into).collect()) } }

/// `obj!{"ok" => true, "path" => p}`
#[macro_export]
macro_rules! obj { ($($k:expr => $v:expr),* $(,)?) => { $crate::py::json::J::Obj(vec![$(($k.to_string(), $crate::py::json::J::from($v))),*]) } }

/// The same value (as Python's ==, for what settings hold: key order doesn't matter, 1 and 1.0 are told apart).
impl PartialEq for J {
    fn eq(&self, o: &J) -> bool {
        match (self, o) {
            (J::Null, J::Null) => true,
            (J::Bool(a), J::Bool(b)) => a == b,
            (J::Int(a), J::Int(b)) | (J::Str(a), J::Str(b)) => a == b,
            (J::Float(a), J::Float(b)) => a == b || (a.is_nan() && b.is_nan()),
            (J::Arr(a), J::Arr(b)) => a == b,
            (J::Obj(a), J::Obj(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2)),
            _ => false,
        }
    }
}

static NULL: J = J::Null;
impl J {
    pub fn get(&self, k: &str) -> &J { match self { J::Obj(m) => m.iter().find(|x| x.0 == k).map(|x| &x.1).unwrap_or(&NULL), _ => &NULL } }
    pub fn has(&self, k: &str) -> bool { matches!(self, J::Obj(m) if m.iter().any(|x| x.0 == k)) }
    /// Sets a key where it is, or adds it at the end (a Python dict).
    pub fn set(&mut self, k: &str, v: impl Into<J>) {
        if let J::Obj(m) = self { match m.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 = v.into(), None => m.push((k.to_string(), v.into())) } }
    }
    pub fn with(mut self, k: &str, v: impl Into<J>) -> J { self.set(k, v); self }
    pub fn pop(&mut self, k: &str) -> Option<J> { match self { J::Obj(m) => m.iter().position(|x| x.0 == k).map(|i| m.remove(i).1), _ => None } }
    pub fn str(&self) -> Option<&str> { if let J::Str(s) = self { Some(s) } else { None } }
    /// The text, "" for anything else (`x.get(k) or ''`).
    pub fn s(&self) -> &str { self.str().unwrap_or("") }
    pub fn i(&self) -> Option<i64> { match self { J::Int(s) => s.parse().ok(), J::Float(f) => Some(*f as i64), J::Bool(b) => Some(*b as i64), _ => None } }
    pub fn f(&self) -> Option<f64> { match self { J::Int(s) => s.parse().ok(), J::Float(f) => Some(*f), J::Bool(b) => Some(*b as i64 as f64), _ => None } }
    pub fn arr(&self) -> &[J] { if let J::Arr(a) = self { a } else { &[] } }
    pub fn items(&self) -> &[(String, J)] { if let J::Obj(m) = self { m } else { &[] } }
    pub fn is_obj(&self) -> bool { matches!(self, J::Obj(_)) }
    pub fn is_null(&self) -> bool { matches!(self, J::Null) }
    /// Python's bool(x).
    pub fn truthy(&self) -> bool {
        match self { J::Null => false, J::Bool(b) => *b, J::Int(s) => s != "0", J::Float(f) => *f != 0.0, J::Str(s) => !s.is_empty(), J::Arr(a) => !a.is_empty(), J::Obj(m) => !m.is_empty() }
    }
    /// `json.dumps(x)`: what the programs print.
    pub fn dumps(&self) -> String { let mut o = String::new(); write(self, &mut o, None, 0, true); o }
    /// `json.dumps(x, indent=indent, ensure_ascii=False)`: what settings files hold.
    pub fn text(&self, indent: Option<usize>) -> String { let mut o = String::new(); write(self, &mut o, indent, 0, false); o }
}

use crate::common::json::float;

fn string(s: &str, o: &mut String, ascii: bool) {
    use std::fmt::Write;
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\u{8}' => o.push_str("\\b"),
            '\u{c}' => o.push_str("\\f"),
            c if (c as u32) < 0x20 => { let _ = write!(o, "\\u{:04x}", c as u32); }
            c => match as_surrogate(c) {
                Some(u) => { let _ = write!(o, "\\u{u:04x}"); }
                None if ascii && c as u32 > 0x7e => { let mut b = [0u16; 2]; for u in c.encode_utf16(&mut b) { let _ = write!(o, "\\u{u:04x}"); } }
                None => o.push(c),
            },
        }
    }
    o.push('"');
}

fn write(v: &J, o: &mut String, indent: Option<usize>, depth: usize, ascii: bool) {
    let nl = |o: &mut String, d: usize| if let Some(n) = indent { o.push('\n'); o.extend(std::iter::repeat_n(' ', n * d)); };
    let sep = if indent.is_some() { "," } else { ", " };
    match v {
        J::Null => o.push_str("null"),
        J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
        J::Int(s) => o.push_str(s),
        J::Float(f) => o.push_str(&float(*f)),
        J::Str(s) => string(s, o, ascii),
        J::Arr(a) if a.is_empty() => o.push_str("[]"),
        J::Obj(m) if m.is_empty() => o.push_str("{}"),
        J::Arr(a) => {
            o.push('[');
            for (i, x) in a.iter().enumerate() { if i > 0 { o.push_str(sep); } nl(o, depth + 1); write(x, o, indent, depth + 1, ascii); }
            nl(o, depth);
            o.push(']');
        }
        J::Obj(m) => {
            o.push('{');
            for (i, (k, x)) in m.iter().enumerate() { if i > 0 { o.push_str(sep); } nl(o, depth + 1); string(k, o, ascii); o.push_str(": "); write(x, o, indent, depth + 1, ascii); }
            nl(o, depth);
            o.push('}');
        }
    }
}

/// `json.loads`; None when it isn't JSON.
pub fn loads(s: &str) -> Option<J> {
    let mut r = R { b: s.as_bytes(), s, i: 0 };
    let v = r.value(0)?;
    r.ws();
    (r.i == r.b.len()).then_some(v)
}
/// `json.loads(raw.decode('utf-8'))`; None when it isn't UTF-8 or isn't JSON.
pub fn loads_bytes(b: &[u8]) -> Option<J> { std::str::from_utf8(b).ok().and_then(loads) }

struct R<'a> { b: &'a [u8], s: &'a str, i: usize }
impl R<'_> {
    fn ws(&mut self) { while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) { self.i += 1; } }
    fn word(&mut self, w: &str, v: J) -> Option<J> { self.b[self.i..].starts_with(w.as_bytes()).then(|| { self.i += w.len(); v }) }
    fn value(&mut self, depth: usize) -> Option<J> {
        if depth > 900 { return None; }
        self.ws();
        match *self.b.get(self.i)? {
            b'n' => self.word("null", J::Null),
            b't' => self.word("true", J::Bool(true)),
            b'f' => self.word("false", J::Bool(false)),
            b'N' => self.word("NaN", J::Float(f64::NAN)),
            b'I' => self.word("Infinity", J::Float(f64::INFINITY)),
            b'-' if self.b[self.i..].starts_with(b"-Infinity") => self.word("-Infinity", J::Float(f64::NEG_INFINITY)),
            b'"' => self.string().map(J::Str),
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') { self.i += 1; return Some(J::Arr(a)); }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    match self.b.get(self.i)? { b',' => self.i += 1, b']' => { self.i += 1; return Some(J::Arr(a)); } _ => return None }
                }
            }
            b'{' => {
                self.i += 1;
                let mut m: Vec<(String, J)> = Vec::new();
                let mut at = std::collections::HashMap::<String, usize>::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Some(J::Obj(m)); }
                loop {
                    self.ws();
                    if self.b.get(self.i) != Some(&b'"') { return None; }
                    let k = self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') { return None; }
                    self.i += 1;
                    let v = self.value(depth + 1)?;
                    // The same key twice: the last one counts, where the first one was (a Python dict).
                    match at.get(&k) { Some(i) => m[*i].1 = v, None => { at.insert(k.clone(), m.len()); m.push((k, v)); } }
                    self.ws();
                    match self.b.get(self.i)? { b',' => self.i += 1, b'}' => { self.i += 1; return Some(J::Obj(m)); } _ => return None }
                }
            }
            _ => self.number(),
        }
    }
    fn digits(&mut self) -> usize { let a = self.i; while matches!(self.b.get(self.i), Some(b'0'..=b'9')) { self.i += 1; } self.i - a }
    fn number(&mut self) -> Option<J> {
        let a = self.i;
        if self.b[self.i] == b'-' { self.i += 1; }
        if self.b.get(self.i) == Some(&b'0') { self.i += 1; } else if self.digits() == 0 { return None; }
        let int = self.i;
        if self.b.get(self.i) == Some(&b'.') { self.i += 1; if self.digits() == 0 { self.i = int; } }
        let frac = self.i;
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) { self.i += 1; }
            if self.digits() == 0 { self.i = frac; }
        }
        let t = &self.s[a..self.i];
        if self.i == int { return Some(J::Int(if t == "-0" { "0".into() } else { t.into() })); }
        t.parse().ok().map(J::Float)
    }
    fn hex4(&mut self) -> Option<u32> {
        let h = self.b.get(self.i..self.i + 4)?;
        if !h.iter().all(u8::is_ascii_hexdigit) { return None; }
        self.i += 4;
        u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        self.i += 1;
        let mut o = String::new();
        loop {
            let a = self.i;
            while !matches!(self.b.get(self.i)?, b'"' | b'\\' | 0..=0x1f) { self.i += 1; }
            o.push_str(&self.s[a..self.i]);
            match self.b[self.i] {
                b'"' => { self.i += 1; return Some(o); }
                b'\\' => {
                    self.i += 1;
                    let c = *self.b.get(self.i)?;
                    self.i += 1;
                    match c {
                        b'"' | b'\\' | b'/' => o.push(c as char),
                        b'b' => o.push('\u{8}'),
                        b'f' => o.push('\u{c}'),
                        b'n' => o.push('\n'),
                        b'r' => o.push('\r'),
                        b't' => o.push('\t'),
                        b'u' => {
                            let u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) && self.b[self.i..].starts_with(b"\\u") {
                                let back = self.i;
                                self.i += 2;
                                let l = self.hex4()?;
                                if (0xDC00..0xE000).contains(&l) { o.push(char::from_u32(0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00))?); continue; }
                                self.i = back;
                            }
                            o.push(if (0xD800..0xE000).contains(&u) { surrogate(u) } else { char::from_u32(u)? });
                        }
                        _ => return None,
                    }
                }
                _ => return None,        // a bare control character
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_python_wrote_comes_out_the_same() {
        for t in [r#"{"b": 1, "a": [1.0, -0.5, 1e+16, 1e-05, 123456789012345678901234567890], "z": {}, "e": []}"#, r#"[NaN, Infinity, -Infinity, null, true, false, 0.1, 100000.0]"#,
                  r#""\udcff \ud83d\ude00 \u00e9 \n\t\\\" \u0001 \u007f""#, r#"[-0.0, 0, 1.5e+300, 2.5e-10, 0.0001]"#] {
            assert_eq!(loads(t).unwrap().dumps(), t);
        }
        assert_eq!(loads("{\"é\":[1,{\"a\":2}],\"n\":{}}").unwrap().text(Some(2)), "{\n  \"é\": [\n    1,\n    {\n      \"a\": 2\n    }\n  ],\n  \"n\": {}\n}");
        assert_eq!(loads(r#"{"a":1,"b":2,"a":3}"#).unwrap().dumps(), r#"{"a": 3, "b": 2}"#);
    }

    #[test]
    fn what_python_refuses_is_refused() {
        for t in ["", "{", "{\"a\":1,}", "[1,]", "01", "1 2", "'a'", "{a:1}", "\"a\nb\"", "\"\\x\"", "nul", "-", ".5", "+1", "\"\\u12g4\""] { assert!(loads(t).is_none(), "{t:?}"); }
        assert!(loads(&"[".repeat(100_000)).is_none());
    }
}
