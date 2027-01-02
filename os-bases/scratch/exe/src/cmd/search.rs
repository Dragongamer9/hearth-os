//! findstr and find: lines that have a text in them.
use std::{io::{BufRead, BufReader, Read}, path::{Path, PathBuf}};

use super::{files, pieces, tools::Out, wrong};
use crate::path;

// ---- findstr's own kind of pattern: . * ^ $ [a-z] [^a-z] \x \< \>
#[derive(Debug, PartialEq)]
enum One { Any, Is(char), In(Vec<(char, char)>, bool), Begin, End, WordBegin, WordEnd }
#[derive(Debug)]
struct Pattern(Vec<(One, bool)>);
fn in_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
impl Pattern {
    fn of(t: &str) -> Pattern {
        let c: Vec<char> = t.chars().collect();
        let (mut v, mut i) = (Vec::new(), 0);
        while i < c.len() {
            let one = match c[i] {
                '.' => One::Any,
                '^' if i == 0 => One::Begin,
                '$' if i + 1 == c.len() => One::End,
                '\\' if i + 1 < c.len() => { i += 1; match c[i] { '<' => One::WordBegin, '>' => One::WordEnd, x => One::Is(x) } }
                '[' if c[i + 1..].contains(&']') => {
                    i += 1;
                    let not = c[i] == '^';
                    if not { i += 1; }
                    let (mut set, from) = (Vec::new(), i);
                    // (a ] right at the beginning is one of them)
                    while i < c.len() && (c[i] != ']' || i == from) { if c[i] == '\\' && i + 1 < c.len() { i += 1; } if c.get(i + 1) == Some(&'-') && c.get(i + 2).is_some_and(|x| *x != ']') { set.push((c[i], c[i + 2])); i += 3; } else { set.push((c[i], c[i])); i += 1; } }
                    One::In(set, not)
                }
                x => One::Is(x),
            };
            i += 1;
            let many = c.get(i) == Some(&'*') && !matches!(one, One::Begin | One::End | One::WordBegin | One::WordEnd);
            if many { i += 1; }
            v.push((one, many));
        }
        Pattern(v)
    }
    /// All the places it can have got to are followed at once: a long line can't make it take for ever.
    fn fits(&self, t: &[char]) -> bool {
        let n = self.0.len();
        let mut now = vec![false; n + 1];
        for at in 0..=t.len() {
            now[0] = true;
            for i in 0..n {
                if !now[i] { continue }
                let (one, many) = &self.0[i];
                let before = at > 0 && in_word(t[at - 1]);
                let after = at < t.len() && in_word(t[at]);
                if *many || match one { One::Begin => at == 0, One::End => at == t.len(), One::WordBegin => !before && after, One::WordEnd => before && !after, _ => false } { now[i + 1] = true; }
            }
            if now[n] { return true }
            let Some(c) = t.get(at) else { break };
            let mut next = vec![false; n + 1];
            for i in 0..n {
                let (one, many) = &self.0[i];
                if now[i] && match one { One::Any => true, One::Is(x) => x == c, One::In(s, not) => s.iter().any(|r| r.0 <= *c && *c <= r.1) != *not, _ => false } { next[if *many { i } else { i + 1 }] = true; }
            }
            now = next;
        }
        false
    }
}

enum What { Text(Vec<u8>), Pattern(Pattern) }
#[derive(Default)]
struct Want { what: Vec<What>, begin: bool, end: bool, any_case: bool, not: bool, numbers: bool, places: bool, only_names: bool, count: bool, skip_odd: bool, brackets: bool }
fn letters(b: &[u8]) -> String { match std::str::from_utf8(b) { Ok(t) => t.into(), Err(_) => b.iter().map(|b| *b as char).collect() } }
impl Want {
    fn has(&self, line: &[u8]) -> bool {
        let low;
        let line = if self.any_case { low = letters(line).to_lowercase().into_bytes(); &low[..] } else { line };
        let mut chars = None;
        self.what.iter().any(|w| match w {
            What::Text(t) => match (self.begin, self.end) { (true, true) => line == &t[..], (true, _) => line.starts_with(t), (_, true) => line.ends_with(t), _ => t.is_empty() || line.windows(t.len()).any(|x| x == &t[..]) },
            What::Pattern(p) => p.fits(chars.get_or_insert_with(|| letters(line).chars().collect::<Vec<_>>())),
        }) != self.not
    }
    /// Goes through one of them, and says how many lines it was. `name`: what stands before each.
    fn through(&self, r: impl Read, name: &str, out: &mut Out) -> usize {
        let mut r = BufReader::with_capacity(65536, r);
        let (mut b, mut n, mut at, mut found) = (Vec::new(), 0u64, 0u64, 0);
        loop {
            b.clear();
            match r.read_until(b'\n', &mut b) { Ok(0) | Err(_) => break, Ok(_) => {} }
            n += 1;
            let from = at;
            at += b.len() as u64;
            let line = b.strip_suffix(b"\n").unwrap_or(&b);
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if self.has(line) {
                found += 1;
                if self.only_names { break }
                if !self.count {
                    out.put(name.as_bytes());
                    if self.numbers { out.put(if self.brackets { format!("[{n}]") } else { format!("{n}:") }.as_bytes()); }
                    if self.places { out.put(format!("{from}:").as_bytes()); }
                    out.put(line);
                    out.put(b"\r\n");
                }
            }
            // (somebody may wait for what's found while more is still to come)
            if r.buffer().is_empty() { out.now(); }
            if out.gone { break }
        }
        found
    }
}

/// Without being told, it's a pattern when something in it has a meaning of its own there.
fn is_pattern(t: &str) -> bool { let c: Vec<char> = t.chars().collect(); c.iter().enumerate().any(|(i, x)| ".*[$^".contains(*x) || *x == '\\' && c.get(i + 1).is_some_and(|n| ".*[]$^<>".contains(*n))) }
/// The files a name stands for, each with how it's said.
fn named(w: &str, deep: bool) -> Vec<(String, PathBuf)> {
    if !deep { return if w.contains(['*', '?']) { files::named(w, false, "").into_iter().map(|n| { let p = path::real(&n); (n, p) }).collect() } else { vec![(w.into(), path::real(w))] } }
    let cut = w.rfind(['\\', '/', ':']).map_or(0, |i| i + 1);
    let (d, n) = w.split_at(cut);
    let top = path::real(if d.is_empty() { "." } else { d });
    files::tree(&top).iter().flat_map(|f| { let under = f.strip_prefix(&top).map_or(String::new(), |r| r.to_string_lossy().replace('/', "\\")); let under = if under.is_empty() { String::new() } else { format!("{under}\\") }; files::all_in(f).into_iter().filter(|e| crate::file::fits(&e.0, n) && !e.1.is_dir()).map(move |e| (format!("{d}{under}{}", e.0), e.1)) }).collect()
}

pub fn findstr(rest: &str) -> u32 {
    let (mut w, mut texts, mut given, mut from, mut deep, mut literal, mut pattern) = (Want::default(), Vec::<String>::new(), false, Vec::<String>::new(), false, false, false);
    let mut words = pieces(rest).into_iter().peekable();
    let bad = |t: &str| { wrong(&format!("FINDSTR: {t}")); 2 };
    while let Some(a) = words.next_if(|a| a.len() > 1 && a.starts_with(['/', '-'])) {
        let (mut r, low) = (&a[1..], a[1..].to_lowercase());
        if low.starts_with("off") { continue }
        while let Some(c) = r.chars().next() {
            r = &r[c.len_utf8()..];
            let c = c.to_ascii_lowercase();
            if "cgfda".contains(c) && r.starts_with(':') {
                let v = &r[1..];
                let all = |v: &str| if v == "/" { let mut b = Vec::new(); let _ = std::io::stdin().read_to_end(&mut b); Some(b) } else { std::fs::read(path::real(v)).ok() };
                match c {
                    'c' => { texts.push(v.into()); given = true; literal |= !pattern; }
                    'g' => { let Some(b) = all(v) else { return bad(&format!("Cannot open {v}")) }; texts.extend(super::lines_of(&super::text_of(&b)).into_iter().filter(|l| !l.is_empty())); given = true; }
                    'f' => { let Some(b) = all(v) else { return bad(&format!("Cannot open {v}")) }; from.extend(super::lines_of(&super::text_of(&b)).into_iter().filter(|l| !l.is_empty())); }
                    'a' => {}
                    _ => return bad("/D isn't here yet: go to each folder first."),
                }
                break
            }
            match c { 'b' => w.begin = true, 'e' => w.end = true, 'x' => (w.begin, w.end) = (true, true), 'l' => literal = true, 'r' => { pattern = true; literal = false; } 's' => deep = true, 'i' => w.any_case = true, 'v' => w.not = true, 'n' => w.numbers = true, 'm' => w.only_names = true, 'o' => w.places = true, 'p' => w.skip_odd = true, '/' | '-' => {} c => return bad(&format!("/{c} ignored")) }
        }
    }
    if !given { let Some(t) = words.next() else { return bad("Bad command line") }; texts = t.split(' ').filter(|x| !x.is_empty()).map(String::from).collect(); }
    if texts.is_empty() { return 1 }
    // (what the first one looks like goes for all)
    let pattern = pattern || !literal && is_pattern(&texts[0]);
    w.what = texts.iter().map(|t| {
        let t = if w.any_case { t.to_lowercase() } else { t.clone() };
        if !pattern { return What::Text(t.replace("\\\\", "\\").into_bytes()) }
        let mut p = Pattern::of(&t);
        if w.begin && p.0.first().is_none_or(|o| o.0 != One::Begin) { p.0.insert(0, (One::Begin, false)); }
        if w.end && p.0.last().is_none_or(|o| o.0 != One::End) { p.0.push((One::End, false)); }
        What::Pattern(p)
    }).collect();
    let files: Vec<String> = words.collect();
    let mut out = Out::default();
    let mut found = 0;
    if files.is_empty() && from.is_empty() { found = w.through(std::io::stdin(), "", &mut out); if found > 0 && w.only_names { out.put(b"(standard input)\r\n"); } } else {
        let many = deep || files.len() + from.len() > 1 || files.iter().any(|f| f.contains(['*', '?']));
        for (said, p) in files.iter().flat_map(|f| named(f, deep)).chain(from.iter().flat_map(|f| named(f, false))) {
            let f = match std::fs::File::open(&p) { Ok(f) if !p.is_dir() => f, _ => { out.now(); wrong(&format!("FINDSTR: Cannot open {said}")); continue } };
            if w.skip_odd && odd(&p) { continue }
            let k = w.through(f, &if many { format!("{said}:") } else { String::new() }, &mut out);
            if k > 0 && w.only_names { out.put(format!("{said}\r\n").as_bytes()); }
            found += k;
        }
    }
    out.now();
    (found == 0) as u32
}
fn odd(p: &Path) -> bool { let mut b = vec![0; 1 << 20]; std::fs::File::open(p).and_then(|mut f| f.read(&mut b)).is_ok_and(|n| b[..n].iter().any(|c| *c < 32 && !b"\t\r\n\x0c\x08\x1b".contains(c))) }

pub fn find(rest: &str) -> u32 {
    let (mut w, mut text, mut files) = (Want { brackets: true, ..Want::default() }, None, Vec::new());
    let bad = || { wrong("FIND: Parameter format not correct"); 2 };
    let mut r = rest.trim_start();
    while !r.is_empty() {
        // (the text has to stand between "s; two of them in it are one)
        if let Some(q) = r.strip_prefix('"') {
            let (mut t, mut c, mut end) = (String::new(), q.char_indices().peekable(), q.len());
            while let Some((i, x)) = c.next() { if x == '"' { if c.peek().is_some_and(|n| n.1 == '"') { c.next(); } else { end = i + 1; break } } t.push(x); }
            r = q[end..].trim_start();
            if text.is_none() { text = Some(t); } else { files.push(t); }
            continue
        }
        let n = r.find([' ', '\t']).unwrap_or(r.len());
        let a = &r[..n];
        r = r[n..].trim_start();
        if let Some(h) = a.strip_prefix('/') { for h in h.split('/') { match h.to_lowercase().as_str() { "v" => w.not = true, "c" => w.count = true, "n" => w.numbers = true, "i" => w.any_case = true, h if h.starts_with("off") => {} _ => { wrong("FIND: Invalid switch"); return 2 } } } } else if text.is_none() { return bad() } else { files.push(a.replace('"', "")); }
    }
    let Some(t) = text else { return bad() };
    // (an empty one is in no line)
    w.what = if t.is_empty() { Vec::new() } else { vec![What::Text(if w.any_case { t.to_lowercase() } else { t }.into_bytes())] };
    let (mut out, mut found, mut all) = (Out::default(), 0, 0);
    if files.is_empty() { found = w.through(std::io::stdin(), "", &mut out); if w.count { out.put(format!("{found}\r\n").as_bytes()); } }
    for (said, p) in files.iter().flat_map(|f| { let v = named(f, false); if v.is_empty() { vec![(f.clone(), PathBuf::from("/nonexistent"))] } else { v } }) {
        let up = said.to_uppercase();
        let f = match std::fs::File::open(&p) { Ok(f) if !p.is_dir() => f, _ => { out.now(); wrong(&format!("File not found - {up}")); continue } };
        all += 1;
        out.put(format!("\r\n---------- {up}").as_bytes());
        if !w.count { out.put(b"\r\n"); }
        let k = w.through(f, "", &mut out);
        if w.count { out.put(format!(": {k}\r\n").as_bytes()); }
        found += k;
    }
    out.now();
    if !files.is_empty() && all == 0 { 2 } else { (found == 0) as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patterns() {
        let f = |p: &str, t: &str| Pattern::of(p).fits(&t.chars().collect::<Vec<_>>());
        for (p, t) in [("a.c", "xabcx"), ("^ab*c$", "abbbc"), ("^ab*c$", "ac"), ("[0-9][0-9]*\\.[0-9]", "version 12.3"), ("[^a-z]", "abcD"), ("\\<word\\>", "a word."), ("x.*y", "x123y"), ("\\$5", "a$5"), ("é", "café"), ("[]a]", "]"), ("a\\.b", "a.b"), ("$", "")] { assert!(f(p, t), "{p} in {t}"); }
        for (p, t) in [("^b", "ab"), ("a$", "ab"), ("\\<or", "word"), ("[^0-9]", "123"), ("a.c", "ac"), ("a\\.b", "axb")] { assert!(!f(p, t), "{p} not in {t}"); }
        // (the kind that takes some others for ever)
        assert!(!f("a*a*a*a*a*a*a*a*a*a*a*a*b", &"a".repeat(3000)));
        assert!(is_pattern("a.b") && is_pattern("^x") && !is_pattern("c:\\dir") && !is_pattern("a b"));
    }
}
