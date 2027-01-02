//! The name people read, by the system an app runs on: Hearth on Hearth OS (Debian), Brackhorn on Brackhorn OS. The Store has one file of each app for
//! both, built once, so it's decided here while the app runs. What's built for Brackhorn itself has the name put in before (os-bases/scratch/brand.py,
//! whose rules these are): then there's nothing left to change. Only words that are read: hearth-files, /usr/share/hearth and X-Hearth-Version stay.
//!
//! Each app includes this one file (std only, no crate): apptheme.rs for the web apps, hearth-ui/src/words.rs for the Rust ones.
#![allow(dead_code)]

use std::borrow::Cow;
use std::sync::OnceLock;

/// Whether this is Brackhorn. (HEARTH_SAYS=brackhorn or hearth: the tests' own word for it)
pub fn here() -> bool {
    static B: OnceLock<bool> = OnceLock::new();
    *B.get_or_init(|| match std::env::var("HEARTH_SAYS").as_deref() {
        Ok("brackhorn") => true,
        Ok("hearth") => false,
        _ => is_brackhorn(&std::fs::read_to_string("/etc/os-release").unwrap_or_default()),
    })
}

pub fn is_brackhorn(os_release: &str) -> bool {
    os_release.lines().any(|l| l.strip_prefix("PRETTY_NAME=").is_some_and(|n| n.trim_matches(['"', '\'']).starts_with("Brackhorn")))
}

/// What keeps the old name: the system from before is called that, and the service that takes logs only takes text that starts so.
const KEEP: [&str; 6] = ["Hearth OS on Debian", "Hearth OS (Debian)", "Hearth OS from before", "Hearth from before", "Hearth-Organization", "Hearth logs"];

fn letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// What comes before and after a word that's read, and not a piece of a path, an address or a name in code.
fn alone(before: &str, after: &str) -> bool {
    let (b, mut a) = (before.chars().next_back(), after.chars());
    let (one, two) = (a.next(), a.next());
    !b.is_some_and(|c| letter(c) || "/\\.-@#$".contains(c))
        && !match one {
            Some(c) if letter(c) || c == '/' => true,
            Some('\\') => two != Some('\''),
            Some('-' | '.') => two.is_some_and(letter),
            _ => false,
        }
}

/// Every "Hearth" and "Hearth OS" that's read, with the name of Brackhorn. `quoted`: also one that's alone in quotes (a page's own source: a label).
fn put(text: &str, quoted: bool) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut at = 0;
    while let Some(n) = text[at..].find(['H']).map(|n| at + n) {
        out.push_str(&text[at..n]);
        at = n;
        let rest = &text[n..];
        if let Some(k) = KEEP.iter().find(|k| rest.starts_with(**k)) {
            out.push_str(k);
            at += k.len();
            continue;
        }
        let word = ["Hearth OS", "HEARTH OS", "Hearth"].into_iter().find(|w| rest.starts_with(w) && alone(&text[..n], &rest[w.len()..]));
        let Some(w) = word else {
            out.push('H');
            at += 1;
            continue;
        };
        let after = &rest[w.len()..];
        let q = text[..n].chars().next_back().filter(|c| "\"'`".contains(*c));
        if !quoted && w == "Hearth" && q.is_some() && after.chars().next() == q {
            out.push_str(w);
        } else {
            // ("an Hearth" never was right, but a name that began with another letter may stand there)
            if out.ends_with(" an ") || out == "an " {
                out.truncate(out.len() - 2);
                out.push(' ');
            }
            out.push_str(if w == "HEARTH OS" { "BRACKHORN" } else { "Brackhorn" });
        }
        at += w.len();
    }
    out.push_str(&text[at..]);
    out
}

/// Words of our own, as this system calls itself. Never for what a person wrote or named.
pub fn word(text: &str) -> Cow<'_, str> {
    if here() && text.contains('H') { put(text, true).into() } else { text.into() }
}

/// A page's own source (HTML, its script), before it's shown.
pub fn page(source: &str) -> String {
    put(source, true)
}

/// A program's own name, in what it tells about itself: hearth-time is brackhorn-time (os-bases/scratch/names.list).
pub fn command(name: &str) -> Cow<'_, str> {
    match name.strip_prefix("hearth-").filter(|n| here() && !["calculator", "files", "recorder", "screenshot", "settings", "terminal"].contains(n)) {
        Some(n) => format!("brackhorn-{n}").into(),
        None => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_as_brand_py() {
        for (was, is) in [
            ("Welcome to Hearth OS!", "Welcome to Brackhorn!"),
            ("Hearth Files", "Brackhorn Files"),
            ("It's Hearth's own.", "It's Brackhorn's own."),
            ("on a Hearth, an Hearth app", "on a Brackhorn, a Brackhorn app"),
            ("HEARTH OS", "BRACKHORN"),
            ("Hearth", "Brackhorn"),
            ("Hearth.", "Brackhorn."),
        ] {
            assert_eq!(put(was, true), is);
        }
        for same in ["/usr/share/hearth", "X-Hearth-Version", "Hearth.call(1)", "HearthMark", "Pictures/Hearth", "Hearth/x", "Go back to Hearth OS on Debian", "the Hearth from before", "Hearth logs · 1", "HEARTH_SOUND", "#Hearth", "Hi, Hello", "Ähm H"] {
            assert_eq!(put(same, true), same);
        }
        assert_eq!(put("{ id: 'hearth', label: 'Hearth' }", false), "{ id: 'hearth', label: 'Hearth' }");
        assert_eq!(page("{ id: 'hearth', label: 'Hearth', t: 'Hearth\\'s' }"), "{ id: 'hearth', label: 'Brackhorn', t: 'Brackhorn\\'s' }");
    }

    #[test]
    fn which_system_this_is() {
        assert!(is_brackhorn("NAME=\"Hearth\"\nPRETTY_NAME=\"Brackhorn\"\n") && is_brackhorn("PRETTY_NAME='Brackhorn 1.1'"));
        assert!(!is_brackhorn("NAME=\"Brackhorn\"\nPRETTY_NAME=\"Hearth OS (Debian)\"\n") && !is_brackhorn(""));
    }
}
