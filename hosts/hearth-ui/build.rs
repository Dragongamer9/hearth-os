//! Every text in Hearth's Rust sources that says Hearth, for src/words.rs: what an app draws is given this system's own name only when it's one of these.
use std::fmt::Write;
use std::path::Path;

/// The texts of a Rust file, as they are while it runs, \x1f for what's put in ({}).
fn texts(src: &str, out: &mut std::collections::BTreeSet<String>) {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => while i < c.len() && c[i] != '\n' { i += 1 },
            '/' if c.get(i + 1) == Some(&'*') => { i += 2; while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') { i += 1 } i += 2 }
            // '"' and '\'' are letters, 'a a lifetime
            '\'' => i += if c.get(i + 1) == Some(&'\\') { let mut n = 3; while i + n < c.len() && c[i + n] != '\'' { n += 1 } n + 1 } else if c.get(i + 2) == Some(&'\'') { 3 } else { 1 },
            'r' if matches!(c.get(i + 1), Some('"' | '#')) && !(i > 0 && (c[i - 1].is_alphanumeric() || c[i - 1] == '_')) => {
                let mut n = 0;
                while c.get(i + 1 + n) == Some(&'#') { n += 1 }
                if c.get(i + 1 + n) != Some(&'"') { i += 1; continue }
                let from = i + n + 2;
                let mut to = from;
                while to < c.len() && !(c[to] == '"' && c[to + 1..].iter().take(n).filter(|x| **x == '#').count() == n) { to += 1 }
                keep(&c[from..to.min(c.len())].iter().collect::<String>(), out);
                i = to + n + 1;
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                while i < c.len() && c[i] != '"' {
                    if c[i] != '\\' { s.push(c[i]); i += 1; continue }
                    i += 1;
                    match c.get(i) {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('\n') => { while i + 1 < c.len() && c[i + 1].is_whitespace() { i += 1 } }
                        Some('u') => {
                            let hex: String = c[i + 1..].iter().skip(1).take_while(|x| **x != '}').collect();
                            s.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                            i += hex.len() + 2;
                        }
                        Some(x) => s.push(*x),
                        None => {}
                    }
                    i += 1;
                }
                i += 1;
                keep(&s, out);
            }
            _ => i += 1,
        }
    }
}

fn keep(s: &str, out: &mut std::collections::BTreeSet<String>) {
    // (long ones are whole files put in, not a text that's drawn)
    if !(s.contains("Hearth") || s.contains("HEARTH OS")) || s.len() > 2000 { return }
    let (mut t, mut c) = (String::new(), s.chars().peekable());
    while let Some(x) = c.next() {
        match x {
            '{' if c.peek() == Some(&'{') => { c.next(); t.push('{') }
            '}' if c.peek() == Some(&'}') => { c.next(); t.push('}') }
            '{' => { for y in c.by_ref() { if y == '}' { break } } t.push('\x1f') }
            '\n' => t.push('\x1e'),
            '\r' | '\x1e' | '\x1f' => {}
            x => t.push(x),
        }
    }
    out.insert(t);
}

fn walk(dir: &Path, out: &mut std::collections::BTreeSet<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if p.is_dir() {
            if !["target", "vendor", "tests", "ui", "node_modules"].contains(&n.as_str()) { walk(&p, out) }
        } else if n.ends_with(".rs") && n != "build.rs" && n != "words.rs" {
            texts(&std::fs::read_to_string(&p).unwrap_or_default(), out);
        }
    }
}

fn main() {
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut out = std::collections::BTreeSet::new();
    let hosts = Path::new(&here).join("..");
    let mut dirs: Vec<_> = std::fs::read_dir(&hosts).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("hearth-"))).collect();
    dirs.sort();
    for d in dirs {
        for sub in ["src", "apps"] {
            let d = d.join(sub);
            if d.is_dir() {
                println!("cargo:rerun-if-changed={}", d.display());
                walk(&d, &mut out);
            }
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    let mut text = String::new();
    for l in &out { writeln!(text, "{l}").unwrap() }
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("texts.txt"), text).unwrap();
}
