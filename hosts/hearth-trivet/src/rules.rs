//! The house rules sent with every job (Settings › Trivet, "House rules, sent with every job"): prefilled from
//! hearth-os's CLAUDE.md, editable, and read again from that file on "Read CLAUDE.md again".

/// The six the mockups show, from hearth-os CLAUDE.md (the owner's rules), until CLAUDE.md is read again.
pub const DEFAULT_RULES: &[&str] = &[
    "Commit only as Dragongamer9 <Dragongamer9@users.noreply.github.com>",
    "No Co-authored-by, Claude-Session, “Generated with” or other attribution lines",
    "Build and test in GitHub Actions only; don't run cargo, npm or dotnet locally",
    "Never release, tag or merge to main; Dragon says when",
    "Never pick or bump a version number; ask Dragon",
    "Settings never change by themselves; every bug found gets a test",
];

/// The rules in a CLAUDE.md: every top-level item (numbered or "- ") under a heading that names rules or red flags,
/// each cut to its first sentence (its bold part when it starts with one), without Markdown marks. Empty when the file
/// has none: then nothing is changed.
pub fn from_claude_md(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_rules = false;
    let mut cur: Option<String> = None;
    let flush = |cur: &mut Option<String>, out: &mut Vec<String>| {
        if let Some(c) = cur.take() {
            let r = first_sentence(&c);
            if r.len() >= 8 && !out.contains(&r) {
                out.push(r);
            }
        }
    };
    for line in text.lines() {
        let t = line.trim_end();
        if t.starts_with('#') {
            flush(&mut cur, &mut out);
            let h = t.trim_start_matches('#').trim().to_lowercase();
            in_rules = h.contains("rule") || h.contains("red flag");
            continue;
        }
        if !in_rules {
            continue;
        }
        let top = !t.starts_with(' ') && !t.starts_with('\t');
        let item = if top { list_item(t) } else { None };
        if let Some(body) = item {
            flush(&mut cur, &mut out);
            cur = Some(body.to_string());
        } else if let Some(c) = cur.as_mut() {
            if t.trim().is_empty() {
                flush(&mut cur, &mut out);
            } else {
                c.push(' ');
                c.push_str(t.trim());
            }
        }
    }
    flush(&mut cur, &mut out);
    out.truncate(40);
    out
}

fn list_item(t: &str) -> Option<&str> {
    if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        return Some(r.trim());
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 4 {
        let rest = &t[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r.trim());
        }
    }
    None
}

/// The bold opening ("**The owner picks every version number.**") or else the first sentence, without Markdown.
fn first_sentence(s: &str) -> String {
    let s = s.trim();
    let mut body = if let Some(r) = s.strip_prefix("**") {
        match r.find("**") {
            Some(e) => r[..e].to_string(),
            None => r.to_string(),
        }
    } else {
        s.to_string()
    };
    if let Some(r) = body.strip_prefix("RED FLAG:").or_else(|| body.strip_prefix("RED FLAG")) {
        body = r.trim_start_matches(':').trim().to_string();
    }
    let mut cut = body.len();
    for (i, c) in body.char_indices() {
        if (c == '.' || c == '!' || c == ';') && body[i + c.len_utf8()..].starts_with(' ') || (c == '.' && i + 1 == body.len()) {
            cut = i;
            break;
        }
    }
    let mut r: String = body[..cut].replace(['*', '`'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    if r.chars().count() > 160 {
        r = r.chars().take(157).collect::<String>() + "…";
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_from_a_claude_md() {
        let md = "# Working on X\n\nIntro - not a rule.\n\n## The owner's rules (always)\n\n1. **The owner picks every version number.** Never choose one; ask first.\n2. **An update must never leave a device unable to start.** Treat booting with care;\n   keep the previous version startable.\n3. Build and test in GitHub Actions only. Don't run cargo.\n\n## Where things are\n\n- `docs/ROADMAP.md`: what's planned.\n";
        let r = from_claude_md(md);
        assert_eq!(r, vec![
            "The owner picks every version number".to_string(),
            "An update must never leave a device unable to start".to_string(),
            "Build and test in GitHub Actions only".to_string(),
        ]);
    }

    #[test]
    fn red_flag_bullets() {
        let md = "## RED FLAGS (the owner's rules; never break them)\n\n- **In-app updates must always work, for AppImage and .deb installs.** Never break it.\n- **Commits only as the owner** (Dragongamer9): no AI author.\n";
        let r = from_claude_md(md);
        assert_eq!(r[0], "In-app updates must always work, for AppImage and .deb installs");
        assert_eq!(r[1], "Commits only as the owner");
    }

    #[test]
    fn nothing_found_changes_nothing() {
        assert!(from_claude_md("# Readme\n\nNo rules here.\n").is_empty());
        assert_eq!(DEFAULT_RULES.len(), 6);
    }
}
