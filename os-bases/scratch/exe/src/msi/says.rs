//! The two small languages in an installer's tables: texts with names in them ("[INSTALLDIR]app.exe"), and conditions ("NOT Installed AND VersionNT >= 601").
//! Written from Microsoft's pages "Formatted" and "Conditional Statement Syntax".

/// What a name between [ ] stands for, asked with what it begins with: a property, %NAME, #file, !file, $component. None: there's nothing of that name.
pub type Of<'a> = &'a dyn Fn(&str) -> Option<String>;

/// A text with everything in [ ] put in. A part in { } is left out when something in it is empty; "[\x]" is the letter x, "[~]" the end of one of several texts.
pub fn text(t: &str, of: Of) -> String { part(&t.chars().collect::<Vec<_>>(), of).0 }
/// The text, whether anything in it was asked for, and whether any of that was empty.
fn part(c: &[char], of: Of) -> (String, bool, bool) {
    let (mut o, mut i, mut any, mut none) = (String::new(), 0, false, false);
    while i < c.len() {
        let pair = match c[i] { '[' => ']', '{' => '}', x => { o.push(x); i += 1; continue } };
        // (a letter on its own, also one of these signs)
        if c[i] == '[' && c.get(i + 1) == Some(&'\\') && c.get(i + 3) == Some(&']') { o.push(c[i + 2]); i += 4; continue }
        // (the end that belongs to it: others can be inside)
        let (mut deep, mut end) = (0, None);
        for (k, x) in c.iter().enumerate().skip(i) { if k > i + 1 && c[k - 1] == '\\' && c[k - 2] == '[' { continue } if *x == c[i] { deep += 1; } else if *x == pair { deep -= 1; if deep == 0 { end = Some(k); break } } }
        let Some(end) = end else { o.push(c[i]); i += 1; continue };
        let inside = &c[i + 1..end];
        if c[i] == '{' {
            let (t, asked, empty) = part(inside, of);
            if !asked { o.push('{'); o.push_str(&t); o.push('}'); } else if !empty { o.push_str(&t); }
        } else if inside.first() == Some(&'\\') { if let Some(x) = inside.get(1) { o.push(*x); } }
        else if inside == ['~'] { o.push('\0'); }
        else {
            let name = part(inside, of).0;
            any = true;
            // (what isn't a name at all stays as it's written)
            if name.is_empty() || name.contains(char::is_whitespace) && !name.starts_with(['#', '!', '$', '%']) { o.push('['); o.push_str(&name); o.push(']'); } else { match of(&name).filter(|t| !t.is_empty()) { Some(t) => o.push_str(&t), None => none = true } }
        }
        i = end + 1;
    }
    (o, any, none)
}

// ---- conditions
#[derive(Clone, PartialEq, Debug)]
enum Word { Is(Known), Sign(String), Link(u8), Not, Open, Close }
#[derive(Clone, PartialEq, Debug)]
enum Known { Text(String), Num(i64), Name(String) }

fn words(t: &str) -> Option<Vec<Word>> {
    let c: Vec<char> = t.chars().collect();
    let (mut i, mut out) = (0, Vec::new());
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() { i += 1; continue }
        if x == '(' || x == ')' { out.push(if x == '(' { Word::Open } else { Word::Close }); i += 1; continue }
        if x == '"' { let end = (i + 1..c.len()).find(|k| c[*k] == '"')?; out.push(Word::Is(Known::Text(c[i + 1..end].iter().collect()))); i = end + 1; continue }
        if "~=<>".contains(x) { let mut s = String::new(); while i < c.len() && "~=<>".contains(c[i]) && s.trim_start_matches('~').len() < 2 { if c[i] == '~' && !s.is_empty() { break } s.push(c[i]); i += 1; } if !["=", "<>", "<", ">", "<=", ">=", "><", "<<", ">>"].contains(&s.trim_start_matches('~')) { return None } out.push(Word::Sign(s)); continue }
        if x.is_ascii_digit() || x == '-' && c.get(i + 1).is_some_and(char::is_ascii_digit) { let end = (i + 1..c.len()).find(|k| !c[*k].is_ascii_digit()).unwrap_or(c.len()); out.push(Word::Is(Known::Num(c[i..end].iter().collect::<String>().parse().ok()?))); i = end; continue }
        if x.is_alphabetic() || "_%$?&!".contains(x) {
            let end = (i + 1..c.len()).find(|k| !(c[*k].is_alphanumeric() || "_.".contains(c[*k]) || "$?&!".contains(x) && c[*k] == '-')).unwrap_or(c.len());
            let n: String = c[i..end].iter().collect();
            i = end;
            out.push(match n.to_ascii_uppercase().as_str() { "NOT" => Word::Not, "AND" => Word::Link(5), "OR" => Word::Link(4), "XOR" => Word::Link(3), "EQV" => Word::Link(2), "IMP" => Word::Link(1), _ => Word::Is(Known::Name(n)) });
            continue
        }
        return None;
    }
    Some(out)
}
/// Whether it's so; None when it isn't a condition at all. Nothing said is always so.
pub fn holds(t: &str, of: Of) -> Option<bool> {
    let w = words(t)?;
    if w.is_empty() { return Some(true) }
    let mut i = 0;
    let r = links(&w, &mut i, 1, of)?;
    (i == w.len()).then_some(r)
}
/// From the loosest word to the tightest: IMP, EQV, XOR, OR, AND.
fn links(w: &[Word], i: &mut usize, level: u8, of: Of) -> Option<bool> {
    if level > 5 { return one(w, i, of) }
    let mut a = links(w, i, level + 1, of)?;
    while w.get(*i) == Some(&Word::Link(level)) { *i += 1; let b = links(w, i, level + 1, of)?; a = match level { 5 => a && b, 4 => a || b, 3 => a != b, 2 => a == b, _ => !a || b }; }
    Some(a)
}
fn one(w: &[Word], i: &mut usize, of: Of) -> Option<bool> {
    match w.get(*i)? {
        Word::Not => { *i += 1; Some(!one(w, i, of)?) }
        Word::Open => { *i += 1; let r = links(w, i, 1, of)?; if w.get(*i) != Some(&Word::Close) { return None } *i += 1; Some(r) }
        Word::Is(a) => {
            *i += 1;
            let known = |k: &Known| match k { Known::Name(n) => { let v = of(n).unwrap_or_default(); if n.starts_with(['$', '?', '&', '!']) { Known::Num(v.parse().unwrap_or(-1)) } else { Known::Text(v) } } k => k.clone() };
            let Some(Word::Sign(s)) = w.get(*i) else { return Some(match known(a) { Known::Num(n) => n != 0, Known::Text(t) => !t.is_empty(), Known::Name(_) => false }) };
            *i += 1;
            let Some(Word::Is(b)) = w.get(*i) else { return None };
            *i += 1;
            Some(compare(&known(a), s, &known(b), matches!(a, Known::Text(_)) || matches!(b, Known::Text(_))))
        }
        _ => None,
    }
}
fn compare(a: &Known, s: &str, b: &Known, said: bool) -> bool {
    let num = |k: &Known| match k { Known::Num(n) => Some(*n), Known::Text(t) => t.trim().parse::<i64>().ok(), _ => None };
    let (any_case, s) = match s.strip_prefix('~') { Some(s) => (true, s), None => (false, s) };
    // (a text in quotes is never a number: then both are compared as texts)
    if !said { if let (Some(a), Some(b)) = (num(a), num(b)) { return match s { "=" => a == b, "<>" => a != b, "<" => a < b, ">" => a > b, "<=" => a <= b, ">=" => a >= b, "><" => a & b != 0, "<<" => a >> 16 & 0xffff == b & 0xffff, _ => a & 0xffff == b & 0xffff } } }
    let text = |k: &Known| { let t = match k { Known::Num(n) => n.to_string(), Known::Text(t) | Known::Name(t) => t.clone() }; if any_case { t.to_lowercase() } else { t } };
    // (a number and a text that isn't one: only "isn't the same" is so)
    if matches!(a, Known::Num(_)) != matches!(b, Known::Num(_)) { return s == "<>" }
    let (a, b) = (text(a), text(b));
    match s { "=" => a == b, "<>" => a != b, "<" => a < b, ">" => a > b, "<=" => a <= b, ">=" => a >= b, "><" => a.contains(&b), "<<" => a.starts_with(&b), _ => a.ends_with(&b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(n: &str) -> Option<String> { Some(match n { "INSTALLDIR" => "C:\\North\\", "#app.exe" => "C:\\North\\app.exe", "VersionNT" => "603", "Zero" => "0", "Which" => "INSTALLDIR", "Name" => "North Star", "%PATH" => "C:\\", "$one" => "3", "!two" => "2", "VER" => "4.5.1", _ => return None }.into()) }
    #[test]
    fn names_in_texts() {
        for (t, r) in [
            ("[INSTALLDIR]bin", "C:\\North\\bin"), ("\"[#app.exe]\" \"%1\"", "\"C:\\North\\app.exe\" \"%1\""), ("[Nothing]x", "x"), ("[[Which]]", "C:\\North\\"), ("a{ and [Nothing]}b", "ab"), ("a{ and [Name]}b", "a and North Starb"),
            ("{5490-77}", "{5490-77}"), ("[\\[]x[\\]]", "[x]"), ("[~];[INSTALLDIR]", "\0;C:\\North\\"), ("[%PATH]", "C:\\"), ("a [b", "a [b"), ("}", "}"), ("", ""), ("[ not a name ]", "[ not a name ]"),
        ] { assert_eq!(text(t, &of), r, "{t}"); }
    }
    #[test]
    fn conditions() {
        for (t, r) in [
            ("", true), ("Installed", false), ("NOT Installed", true), ("VersionNT >= 601", true), ("VersionNT=603 AND NOT Installed", true), ("VersionNT < 600 OR Name", true), ("(VersionNT < 600 OR Name) AND Installed", false), ("Zero", true), ("0", false),
            ("Nothing = \"#0\"", false), ("Nothing <> \"#0\"", true), ("Name ~= \"NORTH STAR\"", true), ("Name = \"NORTH STAR\"", false), ("Name >< \"th St\"", true), ("Name ~<< \"north\"", true), ("Name >> \"Star\"", true), ("$one = 3", true), ("!two=2", true), ("&none = 3", false),
            ("Name = 5", false), ("Name <> 5", true), ("1 IMP 0", false), ("1 XOR 1", false), ("1 EQV 1", true), ("not installed and versionnt", false), ("VER>=\"4.5\"", true), ("NOT (Installed) AND (1)", true), ("Nothing = \"\"", true), ("VersionNT=\"603\"", true),
        ] { assert_eq!(holds(t, &of), Some(r), "{t}"); }
        for t in ["AND", "(1", "1)", "VersionNT >=", "\"open", "a b", "1 === 1", "NOT"] { assert_eq!(holds(t, &of), None, "{t}"); }
    }
}
