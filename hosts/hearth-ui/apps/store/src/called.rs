//! The name people read. The Store's list is one signed file for Hearth OS on Debian and for the system that has its own name now, so the
//! words in it can't be changed there: they're changed here, as they're read. `HERE` is turned by os-bases/scratch/brand.py, like every
//! other word in the sources; without that nothing changes.

const HERE: &str = "This is Hearth";

/// What the system is called.
pub fn name() -> &'static str {
    HERE.rsplit(' ').next().unwrap_or(HERE)
}

/// A text from the list with the name in it. Addresses, files and "…-Organization" stay as they are.
pub fn said(text: String) -> String {
    renamed(&text, name()).unwrap_or(text)
}

fn renamed(text: &str, name: &str) -> Option<String> {
    let old = ["H", "earth"].concat();
    if name == old || !text.contains(&old) {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find(&old) {
        let (before, after) = (&rest[..i], &rest[i + old.len()..]);
        out.push_str(before);
        let part_of_a_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '/' | '\\');
        let joined = |c: char| part_of_a_word(c) || matches!(c, '.' | '-' | '@' | '#' | '$');
        let mut next = after.chars();
        let ends = match next.next() {
            None => true,
            Some('-' | '.') => !next.next().is_some_and(|c| c.is_alphanumeric()),
            Some(c) => !part_of_a_word(c),
        };
        let own = ends && !out.ends_with(joined) && !after.starts_with(" OS on Debian");
        rest = after;
        if !own {
            out.push_str(&old);
            continue;
        }
        out.push_str(name);
        if let Some(r) = rest.strip_prefix(" OS").filter(|r| !r.starts_with(|c: char| c.is_alphanumeric())) {
            rest = r;
        }
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_changed_where_its_read_and_nowhere_else() {
        let h = ["H", "earth"].concat();
        let r = |t: &str| {
            let t = t.replace('~', &h);
            renamed(&t, "Oak").unwrap_or(t).replace(&h, "~")
        };
        assert_eq!(r("~ AI Command Center"), "Oak AI Command Center");
        assert_eq!(r("It's part of ~ OS and gets quick updates here, between ~ OS updates."), "It's part of Oak and gets quick updates here, between Oak updates.");
        assert_eq!(r("~'s own desktop (~)"), "Oak's own desktop (Oak)");
        for same in ["~-Organization/~-AI", "~-AI.AppImage", "https://x/~", "~er", "~ OS on Debian", "Firefox"] {
            assert_eq!(r(same), same);
        }
        assert_eq!(renamed(&h, &h), None, "on the system that still has the old name nothing changes");
    }
}
