//! `hunspell -a -d LANGUAGE`: is a word right, and what it might be instead, in Hunspell's own way of saying it. The dictionaries are
//! Hunspell's: English in the system, others where Settings › Language packs puts them.

use crate::{option, Bad, R};
use std::path::PathBuf;

fn folders() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    home.map(|h| h.join("hunspell")).into_iter().chain([PathBuf::from("/usr/share/hunspell")]).collect()
}

/// A dictionary's text, in the letters its first lines name (SET ISO8859-1).
fn text(b: &[u8], set: &str) -> String {
    let name = set.trim().to_ascii_lowercase().replace("iso8859", "iso-8859").replace("microsoft-cp", "windows-");
    encoding_rs::Encoding::for_label(name.as_bytes()).unwrap_or(encoding_rs::UTF_8).decode(b).0.into_owned()
}

fn dictionary(lang: &str) -> Option<spellbook::Dictionary> {
    if lang.contains('/') {
        return None;
    }
    folders().iter().find_map(|d| {
        let (aff, dic) = (std::fs::read(d.join(format!("{lang}.aff"))).ok()?, std::fs::read(d.join(format!("{lang}.dic"))).ok()?);
        let head = String::from_utf8_lossy(&aff);
        let set = head.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix("SET ")).unwrap_or("UTF-8").to_string();
        spellbook::Dictionary::new(&text(&aff, &set), &text(&dic, &set)).ok()
    })
}

/// A line of `hunspell -a`: "*", "& word 3 0: a, b" or "# word 0" for each word.
fn answer(d: &spellbook::Dictionary, line: &str) -> String {
    let mut out = String::new();
    for w in line.trim_start_matches('^').split_whitespace() {
        // Hunspell reads both kinds of apostrophe.
        if d.check(w) || d.check(&w.replace('’', "'")) {
            out += "*\n";
            continue;
        }
        let mut s = Vec::new();
        d.suggest(w, &mut s);
        out += &if s.is_empty() { format!("# {w} 0\n") } else { format!("& {w} {} 0: {}\n", s.len(), s.join(", ")) };
    }
    out
}

pub fn command(args: &[String]) -> R {
    if !args.iter().any(|a| a == "-a") {
        return Err("hunspell -a [-d LANGUAGE], a word a line".into());
    }
    let lang = option(args, &["-d"]).unwrap_or("en_US".into());
    let d = dictionary(&lang).ok_or(Bad(1, format!("Can't open affix or dictionary files for dictionary named \"{lang}\".")))?;
    println!("@(#) International Ispell Version 3.2.06 (but really Hearth's)");
    for l in std::io::stdin().lines() {
        println!("{}", answer(&d, &l.map_err(|e| e.to_string())?));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_word_right_and_wrong() {
        let d = spellbook::Dictionary::new("SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nREP 1\nREP ie ei\nSFX S Y 1\nSFX S 0 s .\n", "3\nreceive/S\nhearth/S\ndon't\n").unwrap();
        assert_eq!(answer(&d, "^hearths"), "*\n");
        assert_eq!(answer(&d, "^don’t"), "*\n");
        assert!(answer(&d, "^recieve").starts_with("& recieve ") && answer(&d, "^recieve").contains("receive"));
        assert_eq!(text(&[b'c', 0xE9], "ISO8859-1"), "cé");
        assert!(dictionary("../../etc/passwd").is_none());
    }
}
