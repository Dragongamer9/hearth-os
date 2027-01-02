//! The name a program has in the log. They're still started as hearth-… and nimbus-…, and hand that in; people know them as brackhorn-…, and that's
//! what a line says (../../names.list, the same list that gives the commands their names). Lines from before are read under the new name too, so
//! either name finds all of them.

use std::borrow::Cow;

const LIST: &str = include_str!("../../names.list");

fn listed<'a>(kind: &'a str) -> impl Iterator<Item = (&'static str, &'static str)> + 'a {
    LIST.lines().filter_map(move |l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(kind)).then(|| (w.next().unwrap_or(""), w.next().unwrap_or("")))
    })
}

/// The new name of a part; what isn't one of ours (sudo, kernel, wifi) as it is.
pub fn new(part: &str) -> Cow<'_, str> {
    if let Some((_, n)) = listed("name").find(|(old, _)| *old == part) {
        return n.into();
    }
    let Some(what) = part.strip_prefix("hearth-").or_else(|| part.strip_prefix("nimbus-")).filter(|w| !w.is_empty()) else { return part.into() };
    // (Brackhorn Desktop has a program of that name: the older one isn't it)
    if listed("theirs").any(|(w, _)| w == what) { part.into() } else { format!("brackhorn-{what}").into() }
}

/// A line of the log as it's shown: one from before gets its program's new name.
pub fn shown(line: &str) -> Cow<'_, str> {
    let Some(at) = line.match_indices(" | ").nth(2).map(|(n, _)| n + 3) else { return line.into() };
    let end = line[at..].find(['[', ' ']).map_or(line.len(), |n| at + n);
    match new(&line[at..end]) {
        Cow::Borrowed(n) if n == &line[at..end] => line.into(),
        n => format!("{}{n}{}", &line[..at], &line[end..]).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ours_have_their_new_name_and_nobody_else() {
        for (old, n) in [("hearth-sys", "brackhorn-sys"), ("nimbus-mode", "brackhorn-mode"), ("nimbus-session", "brackhorn-desktop-session"), ("hearth-session", "brackhorn-session"), ("hearthfetch", "brackhorn-fetch"),
            ("nimbus", "brackhorn-big-screen"), ("hearth-settings", "hearth-settings"), ("hearth-settings-app", "brackhorn-settings-app"), ("brackhorn-settings", "brackhorn-settings"), ("sudo", "sudo"), ("init", "init"), ("hearth-", "hearth-"), ("", "")]
        {
            assert_eq!(new(old), n);
            assert_eq!(new(&new(old)), n, "once is enough");
        }
    }

    #[test]
    fn a_line_from_before_is_shown_with_the_new_name() {
        let l = |p: &str| format!("2026-12-29 17:40:03.123 -0600 | 12.345 | ERROR | {p} | hearth-sys said | hearth-x did |");
        assert_eq!(shown(&l("hearth-sys[150/1000]")), l("brackhorn-sys[150/1000]"));
        assert_eq!(shown(&l("hearth-sleep")), l("brackhorn-sleep"));
        for same in [l("kernel"), l("brackhorn-sys[1]"), l("hearth-settings[1]"), "half a line".into(), "a | b | hearth-c".into(), "a | b | c | ".into()] {
            assert_eq!(shown(&same), same);
        }
    }
}
