//! What's written in a .bat file, taken apart into commands. Each line has had its %names% filled in before it comes here, a whole ( ) together:
//! that's why `set x=1` and `echo %x%` inside one pair of brackets say the old one, as people who write these files know.

#[derive(Debug, Clone, PartialEq)]
pub enum To { File(String), Same(i32) }
#[derive(Debug, Clone, PartialEq)]
pub struct Turn { pub fd: i32, pub read: bool, pub add: bool, pub to: To }
#[derive(Debug, Clone, PartialEq)]
pub enum Is { Level(String), Exist(String), Defined(String), Version(String), Same(String, String, String) }
#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Words, Folders, Tree(String), Count, Lines(String) }
#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    Nothing,
    Simple(String),
    Quiet(Box<Cmd>),
    Turned(Box<Cmd>, Vec<Turn>),
    Block(Vec<Cmd>),
    Then(Box<Cmd>, Box<Cmd>),
    And(Box<Cmd>, Box<Cmd>),
    Or(Box<Cmd>, Box<Cmd>),
    Pipe(Box<Cmd>, Box<Cmd>),
    If { not: bool, any_case: bool, is: Is, yes: Box<Cmd>, no: Option<Box<Cmd>> },
    For { kind: Kind, name: char, of: String, each: Box<Cmd> },
}

/// Where the next line comes from, when a ( or a ^ at the end asks for one.
pub type More<'a> = &'a mut dyn FnMut() -> Option<String>;
struct Reader<'a> { c: Vec<char>, i: usize, deep: u32, more: More<'a> }

pub fn gap(c: char) -> bool { matches!(c, ' ' | '\t' | ',' | ';' | '=' | '\u{b}' | '\u{c}' | '\u{a0}') }

/// One command, with as many lines as it takes. What's wrong is said the way Windows does.
pub fn command(line: &str, more: More) -> Result<Cmd, String> {
    let mut r = Reader { c: line.chars().collect(), i: 0, deep: 0, more };
    r.gaps();
    if r.at() == Some(':') || r.at().is_none() { return Ok(Cmd::Nothing) }
    if r.at() == Some(')') { return Ok(Cmd::Nothing) }
    let c = r.row()?;
    r.gaps();
    if r.at().is_some() { return Err(r.odd()) }
    Ok(c)
}

impl Reader<'_> {
    fn at(&self) -> Option<char> { self.c.get(self.i).copied() }
    fn after(&self, n: usize) -> Option<char> { self.c.get(self.i + n).copied() }
    fn gaps(&mut self) { while self.at().is_some_and(gap) { self.i += 1; } }
    fn another(&mut self) -> bool { match (self.more)() { Some(l) => { self.c.push('\n'); self.c.extend(l.chars()); true } None => false } }
    /// What stands where it can't.
    fn odd(&self) -> String {
        let mut w: String = self.c[self.i.min(self.c.len())..].iter().take_while(|c| !gap(**c) && **c != '\n').collect();
        if let Some(c) = w.chars().next().filter(|c| "()&|<>".contains(*c)) { w = c.to_string(); }
        if w.is_empty() { "The syntax of the command is incorrect.".into() } else { format!("{w} was unexpected at this time.") }
    }
    /// A word of the language (if, in, do, else): letters only, so that "do(" is one too.
    fn key(&self) -> String { let w: String = self.c[self.i.min(self.c.len())..].iter().take_while(|c| c.is_ascii_alphabetic()).collect(); if self.after(w.len()).is_some_and(|c| !gap(c) && !"(/\n)&|<>\"".contains(c)) { String::new() } else { w.to_lowercase() } }
    fn must(&mut self, k: &str) -> Result<(), String> { self.gaps(); if self.key() != k { return Err(self.odd()) } self.i += k.len(); Ok(()) }

    fn row(&mut self) -> Result<Cmd, String> {
        let mut a = self.or()?;
        loop {
            self.gaps();
            if self.at() != Some('&') || self.after(1) == Some('&') { return Ok(a) }
            self.i += 1;
            self.gaps();
            if matches!(self.at(), None | Some('\n')) || self.at() == Some(')') && self.deep > 0 { return Ok(a) }
            a = Cmd::Then(a.into(), self.or()?.into());
        }
    }
    fn or(&mut self) -> Result<Cmd, String> { let mut a = self.and()?; loop { self.gaps(); if self.at() != Some('|') || self.after(1) != Some('|') { return Ok(a) } self.i += 2; a = Cmd::Or(a.into(), self.and()?.into()); } }
    fn and(&mut self) -> Result<Cmd, String> { let mut a = self.pipe()?; loop { self.gaps(); if self.at() != Some('&') || self.after(1) != Some('&') { return Ok(a) } self.i += 2; a = Cmd::And(a.into(), self.pipe()?.into()); } }
    fn pipe(&mut self) -> Result<Cmd, String> { let a = self.one()?; self.gaps(); if self.at() != Some('|') || self.after(1) == Some('|') { return Ok(a) } self.i += 1; Ok(Cmd::Pipe(a.into(), self.pipe()?.into())) }

    fn one(&mut self) -> Result<Cmd, String> {
        let mut turns = Vec::new();
        loop {
            self.gaps();
            let digit = self.at().filter(|c| c.is_ascii_digit() && matches!(self.after(1), Some('<' | '>'))).map(|c| c as i32 - 48);
            if digit.is_some() { self.i += 1; }
            if !matches!(self.at(), Some('<' | '>')) { break }
            turns.push(self.turn(digit)?);
        }
        let c = match self.at() {
            None | Some('\n' | '&' | '|') => return Err(self.odd()),
            Some(')') if self.deep > 0 => return Err(self.odd()),
            Some('@') => { self.i += 1; self.gaps(); if matches!(self.at(), None | Some('\n')) { Cmd::Nothing } else { Cmd::Quiet(self.one()?.into()) } }
            Some('(') => self.block(&mut turns)?,
            _ => match self.key().as_str() {
                "rem" => { let from = self.i; while !matches!(self.at(), None | Some('\n')) { self.i += 1; } Cmd::Simple(self.c[from..self.i].iter().collect()) }
                "if" => self.if_()?,
                "for" => self.for_()?,
                _ => Cmd::Simple(self.text(&mut turns)?),
            },
        };
        Ok(if turns.is_empty() { c } else { Cmd::Turned(c.into(), turns) })
    }

    /// The rest of a command: up to what ends it, without the ^ that kept something as it is, and with the files it's turned to taken out.
    fn text(&mut self, turns: &mut Vec<Turn>) -> Result<String, String> {
        let (mut t, mut quoted) = (String::new(), false);
        loop {
            let Some(c) = self.at() else { break };
            match c {
                '\n' => break,
                '"' => { quoted = !quoted; t.push(c); self.i += 1; }
                _ if quoted => { t.push(c); self.i += 1; }
                '^' => { self.i += 1; self.kept(&mut t); }
                '&' | '|' => break,
                ')' if self.deep > 0 => break,
                '<' | '>' => {
                    let mut back = t.chars().rev();
                    let digit = back.next().filter(char::is_ascii_digit).filter(|_| back.next().is_none_or(gap)).map(|c| c as i32 - 48);
                    if digit.is_some() { t.pop(); }
                    turns.push(self.turn(digit)?);
                }
                _ => { t.push(c); self.i += 1; }
            }
        }
        Ok(t)
    }
    /// What comes after a ^: itself, or the next line's beginning.
    fn kept(&mut self, t: &mut String) {
        if matches!(self.at(), None | Some('\n')) { if self.at().is_none() && !self.another() { return } self.i += 1; }
        if let Some(c) = self.at().filter(|c| *c != '\n') { t.push(c); self.i += 1; }
    }
    fn turn(&mut self, fd: Option<i32>) -> Result<Turn, String> {
        let read = self.at() == Some('<');
        self.i += 1;
        let add = !read && self.at() == Some('>');
        if add { self.i += 1; }
        let fd = fd.unwrap_or(!read as i32);
        if self.at() == Some('&') {
            self.i += 1;
            let Some(n) = self.at().and_then(|c| c.to_digit(10)) else { return Err(self.odd()) };
            self.i += 1;
            return Ok(Turn { fd, read, add, to: To::Same(n as i32) })
        }
        let w = self.word(false);
        if w.is_empty() { return Err(self.odd()) }
        Ok(Turn { fd, read, add, to: To::File(w) })
    }
    /// A word, its quotes still on it.
    fn word(&mut self, up_to_same: bool) -> String {
        self.gaps();
        let (mut t, mut quoted) = (String::new(), false);
        while let Some(c) = self.at() {
            match c {
                '\n' => break,
                '"' => quoted = !quoted,
                _ if quoted => {}
                '^' => { self.i += 1; self.kept(&mut t); continue }
                '&' | '|' | '<' | '>' => break,
                ')' if self.deep > 0 => break,
                _ if gap(c) && (c != '=' || !up_to_same || self.after(1) == Some('=')) => break,
                _ => {}
            }
            t.push(c);
            self.i += 1;
        }
        t
    }

    fn block(&mut self, turns: &mut Vec<Turn>) -> Result<Cmd, String> {
        self.i += 1;
        self.deep += 1;
        let mut all = Vec::new();
        loop {
            while self.at().is_some_and(|c| gap(c) || c == '\n') { self.i += 1; }
            match self.at() {
                None => if !self.another() { return Err("The syntax of the command is incorrect.".into()) },
                Some(')') => { self.i += 1; break }
                Some(':') => while !matches!(self.at(), None | Some('\n')) { self.i += 1; },
                _ => all.push(self.row()?),
            }
        }
        self.deep -= 1;
        loop {
            self.gaps();
            let digit = self.at().filter(|c| c.is_ascii_digit() && matches!(self.after(1), Some('<' | '>'))).map(|c| c as i32 - 48);
            if digit.is_some() { self.i += 1; }
            if !matches!(self.at(), Some('<' | '>')) { return Ok(Cmd::Block(all)) }
            turns.push(self.turn(digit)?);
        }
    }

    fn if_(&mut self) -> Result<Cmd, String> {
        self.i += 2;
        let (mut not, mut any_case) = (false, false);
        let is = loop {
            let from = self.i;
            let w = self.word(true);
            match w.to_lowercase().as_str() {
                "" => return Err(self.odd()),
                "/i" => any_case = true,
                "not" => not = !not,
                "errorlevel" => break Is::Level(self.word(false)),
                "exist" => break Is::Exist(self.word(false)),
                "defined" => break Is::Defined(self.word(false)),
                "cmdextversion" => break Is::Version(self.word(false)),
                _ => {
                    self.gaps_but_same();
                    if self.at() == Some('=') && self.after(1) == Some('=') { self.i += 2; let b = self.word(false); if b.is_empty() { return Err(self.odd()) } break Is::Same(w, "==".into(), b) }
                    let how = self.word(true).to_lowercase();
                    if !matches!(how.as_str(), "equ" | "neq" | "lss" | "leq" | "gtr" | "geq") { self.i = from; self.gaps(); self.i += w.chars().count(); self.gaps(); return Err(self.odd()) }
                    break Is::Same(w, how, self.word(false))
                }
            }
        };
        let yes = self.row()?.into();
        self.gaps();
        let no = if self.key() == "else" { self.i += 4; Some(self.row()?.into()) } else { None };
        Ok(Cmd::If { not, any_case, is, yes, no })
    }
    fn gaps_but_same(&mut self) { while self.at().is_some_and(|c| gap(c) && (c != '=' || self.after(1) != Some('='))) { self.i += 1; } }

    fn for_(&mut self) -> Result<Cmd, String> {
        self.i += 3;
        let mut kind = Kind::Words;
        let name = loop {
            let from = self.i;
            let w = self.word(false);
            let mut c = w.chars();
            match w.to_lowercase().as_str() {
                "/d" => kind = Kind::Folders,
                "/l" => kind = Kind::Count,
                "/r" => kind = Kind::Tree(String::new()),
                "/f" => kind = Kind::Lines(String::new()),
                _ => match (c.next(), c.next(), c.next(), &mut kind) {
                    (Some('%'), Some(n), None, _) => break n,
                    (Some(_), _, _, Kind::Tree(t) | Kind::Lines(t)) if t.is_empty() => *t = w,
                    _ => { self.i = from; self.gaps(); return Err(self.odd()) }
                },
            }
        };
        self.must("in")?;
        self.gaps();
        if self.at() != Some('(') { return Err(self.odd()) }
        self.i += 1;
        let (mut of, mut quoted) = (String::new(), false);
        loop {
            match self.at() {
                None => if !self.another() { return Err("The syntax of the command is incorrect.".into()) },
                Some('\n') => { of.push(' '); quoted = false; self.i += 1; }
                Some('"') => { quoted = !quoted; of.push('"'); self.i += 1; }
                Some('^') if !quoted => { self.i += 1; self.kept(&mut of); }
                Some(')') if !quoted => { self.i += 1; break }
                Some(c) => { of.push(c); self.i += 1; }
            }
        }
        self.must("do")?;
        Ok(Cmd::For { kind, name, of, each: self.row()?.into() })
    }
}

/// How it's shown while `echo` is on.
pub fn shown(c: &Cmd) -> String {
    match c {
        Cmd::Nothing => String::new(),
        Cmd::Simple(t) => t.clone(),
        Cmd::Quiet(c) => format!("@{}", shown(c)),
        Cmd::Turned(c, t) => format!("{} {}", shown(c), t.iter().map(|t| format!("{}{}{}", t.fd, if t.read { "<" } else if t.add { ">>" } else { ">" }, match &t.to { To::File(f) => f.clone(), To::Same(n) => format!("&{n}") })).collect::<Vec<_>>().join(" ")),
        Cmd::Block(v) => format!("(\r\n{}) ", v.iter().map(|c| format!("{} \r\n", shown(c))).collect::<String>()),
        Cmd::Then(a, b) => format!("{} & {}", shown(a), shown(b)),
        Cmd::And(a, b) => format!("{} && {}", shown(a), shown(b)),
        Cmd::Or(a, b) => format!("{} || {}", shown(a), shown(b)),
        Cmd::Pipe(a, b) => format!("{} | {}", shown(a), shown(b)),
        Cmd::If { not, any_case, is, yes, no } => format!("if {}{}{} {}{}", if *any_case { "/I " } else { "" }, if *not { "not " } else { "" },
            match is { Is::Level(t) => format!("errorlevel {t}"), Is::Exist(t) => format!("exist {t}"), Is::Defined(t) => format!("defined {t}"), Is::Version(t) => format!("cmdextversion {t}"), Is::Same(a, h, b) => format!("{a} {h} {b}") }, shown(yes), no.as_ref().map_or(String::new(), |n| format!(" else {}", shown(n)))),
        Cmd::For { kind, name, of, each } => format!("for {}%{name} in ({of}) do {}", match kind { Kind::Words => String::new(), Kind::Folders => "/D ".into(), Kind::Count => "/L ".into(), Kind::Tree(t) => format!("/R {t} "), Kind::Lines(t) => format!("/F {t} ") }, shown(each)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(t: &str) -> Box<Cmd> { Cmd::Simple(t.into()).into() }
    fn read(t: &str) -> Result<Cmd, String> { let mut l = t.split('\n'); let first = l.next().unwrap(); command(first, &mut || l.next().map(String::from)) }

    #[test]
    fn commands_are_taken_apart() {
        assert_eq!(read("echo a^&b \"c&d\"&echo e").unwrap(), Cmd::Then(s("echo a&b \"c&d\""), s("echo e")));
        assert_eq!(read("a && b || c").unwrap(), Cmd::Or(Cmd::And(s("a "), s("b ")).into(), s("c")));
        assert_eq!(read("echo one^\n two").unwrap(), *s("echo one two"));
        assert_eq!(read("@x>nul 2>&1").unwrap(), Cmd::Quiet(Cmd::Turned(s("x "), vec![Turn { fd: 1, read: false, add: false, to: To::File("nul".into()) }, Turn { fd: 2, read: false, add: false, to: To::Same(1) }]).into()));
        assert_eq!(read("echo 12>x").unwrap(), Cmd::Turned(s("echo 12"), vec![Turn { fd: 1, read: false, add: false, to: To::File("x".into()) }]));
        assert_eq!(read("rem a & b | c").unwrap(), *s("rem a & b | c"));
        assert_eq!(read(":: nothing (").unwrap(), Cmd::Nothing);
        assert!(read("(echo a").is_err() && read("a |").is_err() && read("if a b c").is_err() && read("& a").is_err());
        assert_eq!(read("echo )").unwrap(), *s("echo )"));
    }

    #[test]
    fn if_and_for() {
        let Cmd::If { not, any_case, is, yes, no } = read("if /i not \"a b\"==\"c\" (\n echo x\n) else if exist y (z) else w").unwrap() else { panic!() };
        assert!(not && any_case && is == Is::Same("\"a b\"".into(), "==".into(), "\"c\"".into()) && *yes == Cmd::Block(vec![*s("echo x")]));
        assert!(matches!(*no.unwrap(), Cmd::If { is: Is::Exist(f), no: Some(w), .. } if f == "y" && w == s("w")));
        assert!(matches!(read("if 1 GEQ 2 echo a & echo b").unwrap(), Cmd::If { is: Is::Same(_, h, _), yes, .. } if h == "geq" && matches!(*yes, Cmd::Then(..))));
        assert!(matches!(read("for /f \"tokens=1,2 delims==\" %a in ('x ^| y \"(z)\"') do (\necho %a\n)").unwrap(), Cmd::For { kind: Kind::Lines(o), name: 'a', of, .. } if o == "\"tokens=1,2 delims==\"" && of == "'x | y \"(z)\"'"));
        assert!(matches!(read("for /r . %x in (*.c,*.h) do echo").unwrap(), Cmd::For { kind: Kind::Tree(r), of, .. } if r == "." && of == "*.c,*.h"));
    }
}
