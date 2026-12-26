//! Reading KDE's INI files (kaccessrc: sticky, slow and mouse keys, which Firebox reads too) the way KConfig does. Changing them
//! is hearth-kwin-settings' job.

use std::collections::HashMap;
use std::path::PathBuf;

type Groups = HashMap<String, HashMap<String, String>>;

/// "[Group]" → "Group"; a nested group's name is what's between the first "[" and the last "]".
fn header(l: &str) -> Option<&str> { l.trim_matches([' ', '\t']).strip_prefix('[')?.strip_suffix(']') }

fn unescape(v: &str) -> String {
    let (mut o, mut c) = (String::new(), v.chars());
    while let Some(x) = c.next() {
        if x != '\\' { o.push(x); continue; }
        match c.next() {
            None => o.push('\\'),
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('r') => o.push('\r'),
            Some('s') => o.push(' '),
            Some(k @ ('\\' | ';' | ',')) => o.push(k),
            Some(k) => { o.push('\\'); o.push(k); }
        }
    }
    o
}

/// Its values, and which are locked ([$i]; "*": the whole group). None: it isn't an INI file KConfig could read.
fn parse(b: &[u8]) -> Option<(Groups, HashMap<String, Vec<String>>)> {
    let t = std::str::from_utf8(b).ok().filter(|t| !t.contains('\0'))?;
    if t.lines().any(|l| l.trim().starts_with('[') && header(l).is_none()) { return None; }
    let (mut g, mut locked, mut at) = (Groups::new(), HashMap::<String, Vec<String>>::new(), "<default>".to_string());
    for l in t.lines() {
        if let Some(h) = header(l) {
            at = h.strip_suffix("][$i").unwrap_or(h).to_string();
            if h.ends_with("][$i") { locked.entry(at.clone()).or_default().push("*".into()); }
            continue;
        }
        let s = l.trim();
        let Some((k, v)) = l.split_once('=').filter(|_| !s.starts_with(['#', ';'])) else { continue };
        let (mut k, mut lock) = (k.trim(), false);
        // Markers at the end of the name: [$i], [$e]
        while let Some(i) = k.rfind("[$").filter(|i| k.ends_with(']') && k.len() > i + 3 && k[i + 2..k.len() - 1].bytes().all(|b| b.is_ascii_lowercase())) {
            lock |= k[i..].contains("[$i]");
            k = k[..i].trim_end();
        }
        if k.contains('[') { continue; }   // a name in another language
        g.entry(at.clone()).or_default().insert(k.into(), unescape(v.trim_matches([' ', '\t'])));
        if lock { locked.entry(at.clone()).or_default().push(k.into()); }
    }
    Some((g, locked))
}

/// What programs see for a config: the system files (least important first), then the person's. None: theirs can't be read.
pub fn effective(name: &str) -> Option<Groups> {
    let (mut out, mut locked) = (Groups::new(), HashMap::<String, Vec<String>>::new());
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    for d in dirs.split(':').filter(|d| !d.is_empty()).rev() {
        let Some((g, l)) = std::fs::read(PathBuf::from(d).join(name)).ok().and_then(|b| parse(&b)) else { continue };
        for (k, v) in g { out.entry(k).or_default().extend(v); }
        for (k, v) in l { locked.entry(k).or_default().extend(v); }
    }
    let home = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| super::files::home().join(".config"));
    let (g, _) = parse(&std::fs::read(home.join(name)).unwrap_or_default())?;
    for (group, kv) in g {
        let l = locked.get(&group);
        let kv = kv.into_iter().filter(|(k, _)| !l.is_some_and(|l| l.iter().any(|x| x == k || x == "*")));
        out.entry(group).or_default().extend(kv);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_kconfig_writes() {
        let (g, l) = parse(b"a=1\n# x=1\n[Keyboard]\nStickyKeys = true\nName[de]=x\nSlow[$i]=\\stwo\\n\n[A][B][$i]\nk=v\n[Keyboard]\nStickyKeys=false\n").unwrap();
        assert_eq!((g["<default>"]["a"].as_str(), g["Keyboard"]["StickyKeys"].as_str(), g["Keyboard"]["Slow"].as_str(), g["A][B"]["k"].as_str()), ("1", "false", " two\n", "v"));
        assert!(!g["Keyboard"].contains_key("Name[de]"));
        assert_eq!((l["Keyboard"].as_slice(), l["A][B"].as_slice()), (&["Slow".to_string()][..], &["*".to_string()][..]));
        assert!(parse(b"[open\na=1").is_none() && parse(b"\xff").is_none() && parse(b"a\0").is_none());
    }
}
