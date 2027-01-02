//! What's in an .msi: a file with small files in it ([MS-CFB], read by the crate `cfb`), and in those the tables of a database. Each table is a list of columns,
//! all rows' first column first; texts are numbers that count into one pile of texts. What an installed program needs to be taken off again is kept as a
//! folder with the same tables and small files, without the big ones.
//! Also the part of SQL that programs use on it: the .dlls that come with an installer ask that way.

use std::{collections::BTreeMap, fs, io::Read, path::{Path, PathBuf}};

use crate::k32;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Val { #[default] None, Int(i32), Text(String), /// a small file, by its name
    Bin(String) }
impl Val {
    pub fn text(&self) -> String { match self { Val::None => String::new(), Val::Int(n) => n.to_string(), Val::Text(t) | Val::Bin(t) => t.clone() } }
    pub fn int(&self) -> Option<i32> { match self { Val::Int(n) => Some(*n), Val::Text(t) => t.trim().parse().ok(), _ => None } }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Col { pub name: String, /// as the file has it: the last 8 bits how long, 0x800 a text, 0x900 with no length a small file, 0x1000 may be empty, 0x2000 part of what makes a row the one
    pub kind: u16 }
impl Col {
    fn bin(&self) -> bool { self.kind & 0xfff == 0x900 }
    pub fn key(&self) -> bool { self.kind & 0x2000 != 0 }
    /// As MsiViewGetColumnInfo says it: s72, S0, i2, I4, v0.
    pub fn said(&self) -> String { let c = if self.bin() { 'v' } else if self.kind & 0x800 == 0 { 'i' } else if self.kind & 0x200 != 0 { 'l' } else { 's' }; format!("{}{}", if self.kind & 0x1000 != 0 { c.to_ascii_uppercase() } else { c }, self.kind & 0xff) }
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Table { pub cols: Vec<Col>, pub rows: Vec<Vec<Val>> }
impl Table { pub fn at(&self, name: &str) -> Option<usize> { self.cols.iter().position(|c| c.name.eq_ignore_ascii_case(name)) } }

/// One row, asked by its columns' names. A column that isn't there is empty.
#[derive(Clone, Copy)]
pub struct Row<'a> { t: &'a Table, v: &'a [Val] }
impl Row<'_> {
    pub fn val(&self, c: &str) -> Val { self.t.at(c).and_then(|i| self.v.get(i)).cloned().unwrap_or_default() }
    pub fn t(&self, c: &str) -> String { self.val(c).text() }
    pub fn int(&self, c: &str) -> Option<i32> { self.val(c).int() }
    pub fn n(&self, c: &str) -> i32 { self.int(c).unwrap_or(0) }
}

enum Source { Msi(Box<cfb::CompoundFile<fs::File>>, BTreeMap<String, PathBuf>), Folder(PathBuf) }
pub struct Db { pub tables: BTreeMap<String, Table>, pub about: About, from: Source }
/// The summary every such file has: the kind of PC and the languages it's for, the package's own id, and what's so about its files.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct About { pub title: String, pub subject: String, pub maker: String, pub template: String, pub id: String, pub words: i32 }
impl About { pub fn wide(&self) -> bool { let t = self.template.to_lowercase(); t.contains("x64") || t.contains("intel64") || t.contains("arm64") } }

/// The small files' names are packed: two letters in one, and what's a table begins with a sign of its own.
fn unpacked(n: &str) -> String {
    const L: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz._";
    let mut o = String::new();
    for c in n.chars() {
        let v = c as u32;
        match v { 0x3800..=0x47ff => { let v = v - 0x3800; o.push(L[(v & 63) as usize] as char); o.push(L[(v >> 6) as usize] as char); } 0x4800..=0x483f => o.push(L[(v - 0x4800) as usize] as char), 0x4840 => o.push('!'), _ => o.push(c) }
    }
    o
}
fn two(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn four(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn damaged<T>(_: T) -> String { "this installer is damaged: what it says about itself can't be read".into() }

/// Every text there is, by its number, and whether numbers of texts take three bytes.
fn texts(pool: &[u8], data: &[u8]) -> Option<(Vec<String>, usize)> {
    let head = four(pool, 0)?;
    let (page, wide) = (head & 0xffff, if head >> 31 == 1 { 3 } else { 2 });
    let (mut out, mut i, mut at) = (vec![String::new()], 4, 0usize);
    while i + 4 <= pool.len() {
        let (mut n, used) = (two(pool, i)? as usize, two(pool, i + 2)?);
        i += 4;
        // (one longer than 64 KB has how long it is in the next place)
        if n == 0 && used != 0 { n = four(pool, i)? as usize; i += 4; }
        let b = data.get(at..at.checked_add(n)?)?;
        at += n;
        // (many say no code page, and have UTF-8 or Western letters in them all the same)
        out.push(match std::str::from_utf8(b) { Ok(t) => t.into(), Err(_) if page == 65001 => String::from_utf8_lossy(b).into_owned(), Err(_) => String::from_utf16_lossy(&k32::to_wide(1252, b)) });
    }
    Some((out, wide))
}
/// The rows of a table: `w` says how many bytes each column has.
fn rows(b: &[u8], w: &[usize]) -> Vec<Vec<u32>> {
    let one: usize = w.iter().sum();
    if one == 0 { return Vec::new() }
    let n = b.len() / one;
    (0..n).map(|k| { let mut p = 0; w.iter().map(|x| { let at = p + k * x; p += x * n; b[at..at + x].iter().rev().fold(0u32, |a, b| a << 8 | *b as u32) }).collect() }).collect()
}

fn summary(b: &[u8]) -> Option<About> {
    let at = four(b, 44)? as usize;
    let mut a = About::default();
    for i in 0..four(b, at + 4)?.min(64) as usize {
        let (id, p) = (four(b, at + 8 + i * 8)?, at + four(b, at + 12 + i * 8)? as usize);
        let text = || { let n = four(b, p + 4)? as usize; let t = b.get(p + 8..p + 8 + n)?; let t = &t[..t.iter().position(|c| *c == 0).unwrap_or(n)]; Some(match std::str::from_utf8(t) { Ok(t) => t.to_string(), Err(_) => String::from_utf16_lossy(&k32::to_wide(1252, t)) }) };
        match (id, four(b, p)?) { (2, 30) => a.title = text()?, (3, 30) => a.subject = text()?, (4, 30) => a.maker = text()?, (7, 30) => a.template = text()?, (9, 30) => a.id = text()?, (15, 3) => a.words = four(b, p + 4)? as i32, _ => {} }
    }
    Some(a)
}

impl Db {
    /// Nothing in it, for a step that may not look.
    pub fn none() -> Db { Db { tables: BTreeMap::new(), about: About::default(), from: Source::Folder(PathBuf::from("/nonexistent")) } }
    pub fn open(f: &Path) -> Result<Db, String> {
        if f.is_dir() { return Db::kept(f).ok_or_else(|| damaged(())) }
        let mut c = cfb::open(f).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "this installer isn't there".into() } else { damaged(e) })?;
        let names: BTreeMap<String, PathBuf> = c.read_root_storage().filter(|e| e.is_stream()).map(|e| (unpacked(e.name()), e.path().to_path_buf())).collect();
        let mut get = |n: &str| -> Option<Vec<u8>> { let mut v = Vec::new(); c.open_stream(names.get(n)?).ok()?.read_to_end(&mut v).ok()?; Some(v) };
        let about = get("\u{5}SummaryInformation").and_then(|b| summary(&b)).unwrap_or_default();
        let (texts, long) = texts(&get("!_StringPool").ok_or_else(|| damaged(()))?, &get("!_StringData").unwrap_or_default()).ok_or_else(|| damaged(()))?;
        let text = |n: u32| texts.get(n as usize).cloned().unwrap_or_default();
        let mut tables: BTreeMap<String, Table> = BTreeMap::new();
        for r in rows(&get("!_Tables").unwrap_or_default(), &[long]) { tables.insert(text(r[0]), Table::default()); }
        let mut cols: BTreeMap<String, Vec<(u32, Col)>> = BTreeMap::new();
        for r in rows(&get("!_Columns").ok_or_else(|| damaged(()))?, &[long, 2, long, 2]) { cols.entry(text(r[0])).or_default().push((r[1] & 0x7fff, Col { name: text(r[2]), kind: (r[3] as u16) ^ 0x8000 })); }
        for (n, mut cs) in cols {
            cs.sort_by_key(|c| c.0);
            let cols: Vec<Col> = cs.into_iter().map(|c| c.1).collect();
            let w: Vec<usize> = cols.iter().map(|c| if c.bin() { 2 } else if c.kind & 0x800 != 0 { long } else if c.kind & 0xff <= 2 { 2 } else { 4 }).collect();
            let mut all = Vec::new();
            for r in rows(&get(&format!("!{n}")).unwrap_or_default(), &w) {
                let mut row: Vec<Val> = Vec::with_capacity(r.len());
                for ((v, c), w) in r.iter().zip(&cols).zip(&w) {
                    row.push(if *v == 0 { Val::None } else if c.bin() { Val::Bin(std::iter::once(n.clone()).chain(cols.iter().zip(&row).filter(|c| c.0.key()).map(|c| c.1.text())).collect::<Vec<_>>().join(".")) } else if c.kind & 0x800 != 0 { Val::Text(text(*v)) } else if *w == 2 { Val::Int(*v as i32 - 0x8000) } else { Val::Int((*v ^ 0x8000_0000) as i32) });
                }
                all.push(row);
            }
            tables.insert(n, Table { cols, rows: all });
        }
        if !tables.contains_key("Property") { return Err(damaged(())) }
        Ok(Db { tables, about, from: Source::Msi(Box::new(c), names) })
    }

    pub fn rows<'a>(&'a self, table: &str) -> Vec<Row<'a>> { self.tables.get(table).map(|t| t.rows.iter().map(|v| Row { t, v }).collect()).unwrap_or_default() }
    pub fn row<'a>(&'a self, table: &str, col: &str, is: &str) -> Option<Row<'a>> { let t = self.tables.get(table)?; let i = t.at(col)?; t.rows.iter().find(|r| matches!(&r[i], Val::Text(x) if x == is)).map(|v| Row { t, v }) }
    pub fn property(&self, n: &str) -> String { self.row("Property", "Property", n).map(|r| r.t("Value")).unwrap_or_default() }

    /// A small file's content: an icon, a .dll, files packed together.
    pub fn small(&mut self, n: &str) -> Option<Box<dyn Read + '_>> {
        match &mut self.from { Source::Msi(c, names) => Some(Box::new(std::io::BufReader::with_capacity(1 << 18, c.open_stream(names.get(n)?).ok()?))), Source::Folder(d) => Some(Box::new(fs::File::open(d.join("small").join(plain(n)?)).ok()?)) }
    }
    pub fn small_all(&mut self, n: &str) -> Option<Vec<u8>> { let mut v = Vec::new(); self.small(n)?.read_to_end(&mut v).ok()?; Some(v) }

    /// What's needed to take it off again, without the files it brought.
    pub fn keep(&mut self, d: &Path) -> std::io::Result<()> {
        use serde_json::{json, Value};
        fs::create_dir_all(d.join("small"))?;
        let mut needed = Vec::new();
        let mut all = serde_json::Map::new();
        for (n, t) in &self.tables {
            // (what the maker's own windows look like isn't needed again)
            if matches!(n.as_str(), "_Validation" | "Control" | "Dialog" | "ControlEvent" | "ControlCondition" | "EventMapping" | "RadioButton" | "CheckBox" | "ListBox" | "ComboBox" | "UIText" | "TextStyle" | "MsiFileHash" | "InstallUISequence" | "AdminUISequence" | "AdminExecuteSequence" | "AdvtExecuteSequence") { continue }
            let rows: Vec<Value> = t.rows.iter().map(|r| r.iter().map(|v| match v { Val::None => Value::Null, Val::Int(n) => json!(n), Val::Text(t) => json!(t), Val::Bin(t) => { if n == "Binary" || n == "Icon" { needed.push(t.clone()); } json!([t]) } }).collect()).collect();
            all.insert(n.clone(), json!({ "cols": t.cols.iter().map(|c| json!([c.name, c.kind])).collect::<Vec<_>>(), "rows": rows }));
        }
        for n in needed {
            // (only what some step of taking it off uses: the pictures of its windows are large)
            let (kind, key) = n.split_once('.').unwrap_or(("", ""));
            if kind == "Binary" && !self.rows("CustomAction").iter().any(|c| c.t("Source") == key && matches!(c.n("Type") & 0x3f, 1 | 2 | 5 | 6)) { continue }
            let (Some(p), Some(b)) = (plain(&n), self.small_all(&n)) else { continue };
            fs::write(d.join("small").join(p), b)?;
        }
        let a = &self.about;
        let v = json!({ "about": [a.title, a.subject, a.maker, a.template, a.id], "words": a.words, "tables": all });
        whole(&d.join("tables.json"), v.to_string().as_bytes())
    }
    fn kept(d: &Path) -> Option<Db> {
        use serde_json::Value;
        let v: Value = serde_json::from_slice(&fs::read(d.join("tables.json")).ok()?).ok()?;
        let t = |v: &Value| v.as_str().unwrap_or("").to_string();
        let mut tables = BTreeMap::new();
        for (n, x) in v["tables"].as_object()? {
            let cols = x["cols"].as_array()?.iter().map(|c| Some(Col { name: t(&c[0]), kind: c[1].as_u64()? as u16 })).collect::<Option<Vec<_>>>()?;
            let rows = x["rows"].as_array()?.iter().map(|r| Some(r.as_array()?.iter().map(|v| match v { Value::Number(n) => Val::Int(n.as_i64().unwrap_or(0) as i32), Value::String(t) => Val::Text(t.clone()), Value::Array(a) => Val::Bin(a.first().and_then(|v| v.as_str()).unwrap_or("").into()), _ => Val::None }).collect())).collect::<Option<Vec<Vec<Val>>>>()?;
            tables.insert(n.clone(), Table { cols, rows });
        }
        let a = &v["about"];
        Some(Db { tables, about: About { title: t(&a[0]), subject: t(&a[1]), maker: t(&a[2]), template: t(&a[3]), id: t(&a[4]), words: v["words"].as_i64()? as i32 }, from: Source::Folder(d.into()) })
    }
}
/// A small file's name as a file of Linux'; one that would lead somewhere else is none.
fn plain(n: &str) -> Option<&str> { (!n.is_empty() && !n.contains(['/', '\0']) && n != "." && n != "..").then_some(n) }
/// A file put down whole, or not at all.
pub fn whole(f: &Path, b: &[u8]) -> std::io::Result<()> { let p = f.with_extension(format!("part{}", std::process::id())); fs::write(&p, b)?; fs::File::open(&p)?.sync_all()?; fs::rename(&p, f) }

// ---- SQL, as far as installers use it
#[derive(Clone, PartialEq, Debug)]
enum Word { Name(String), Said(String), Num(i32), Sign(String), Ask }
fn words(t: &str) -> Option<Vec<Word>> {
    let c: Vec<char> = t.chars().collect();
    let (mut i, mut out) = (0, Vec::new());
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() { i += 1; }
        else if x == '`' || x == '\'' || x == '"' { let end = (i + 1..c.len()).find(|k| c[*k] == x)?; let t: String = c[i + 1..end].iter().collect(); out.push(if x == '`' { Word::Name(t) } else { Word::Said(t) }); i = end + 1; }
        else if x == '?' { out.push(Word::Ask); i += 1; }
        else if x.is_ascii_digit() || x == '-' && c.get(i + 1).is_some_and(char::is_ascii_digit) { let end = (i + 1..c.len()).find(|k| !c[*k].is_ascii_digit()).unwrap_or(c.len()); out.push(Word::Num(c[i..end].iter().collect::<String>().parse().ok()?)); i = end; }
        else if x.is_alphabetic() || x == '_' { let end = (i + 1..c.len()).find(|k| !(c[*k].is_alphanumeric() || c[*k] == '_')).unwrap_or(c.len()); out.push(Word::Name(c[i..end].iter().collect())); i = end; }
        else { let pair: String = c[i..(i + 2).min(c.len())].iter().collect(); if matches!(pair.as_str(), "<>" | "<=" | ">=") { out.push(Word::Sign(pair)); i += 2; } else if ",.()=<>*;".contains(x) { out.push(Word::Sign(x.into())); i += 1; } else { return None } }
    }
    Some(out)
}
/// A column as it's asked for: its table, when that's said, and its name.
type Named = (Option<String>, String);
#[derive(Clone, PartialEq, Debug)]
enum Part { Col(Named), Is(Val), Ask, Null }
#[derive(Clone, PartialEq, Debug)]
enum Where { Is(Part, String, Part), And(Box<Where>, Box<Where>), Or(Box<Where>, Box<Where>), All }
#[derive(Clone, PartialEq, Debug)]
enum What { Select { once: bool, cols: Vec<Named>, from: Vec<String>, when: Where, by: Vec<Named> }, Insert { to: String, cols: Vec<Named>, vals: Vec<Part> }, Update { at: String, set: Vec<(Named, Part)>, when: Where }, Delete { from: String, when: Where } }
#[derive(Clone, PartialEq, Debug)]
pub struct Sql(What);

struct Read2 { w: Vec<Word>, i: usize }
impl Read2 {
    fn is(&mut self, t: &str) -> bool { let yes = match self.w.get(self.i) { Some(Word::Name(n)) => n.eq_ignore_ascii_case(t), Some(Word::Sign(s)) => s == t, _ => false }; if yes { self.i += 1; } yes }
    fn must(&mut self, t: &str) -> Option<()> { self.is(t).then_some(()) }
    fn name(&mut self) -> Option<String> { match self.w.get(self.i) { Some(Word::Name(n)) => { self.i += 1; Some(n.clone()) } _ => None } }
    fn col(&mut self) -> Option<Named> { let a = self.name()?; if self.is(".") { Some((Some(a), self.name()?)) } else { Some((None, a)) } }
    fn cols(&mut self) -> Option<Vec<Named>> { let mut v = Vec::new(); if self.is("*") { return Some(v) } loop { v.push(self.col()?); if !self.is(",") { return Some(v) } } }
    fn part(&mut self) -> Option<Part> {
        let p = match self.w.get(self.i)? { Word::Said(t) => Part::Is(if t.is_empty() { Val::None } else { Val::Text(t.clone()) }), Word::Num(n) => Part::Is(Val::Int(*n)), Word::Ask => Part::Ask, Word::Name(n) if n.eq_ignore_ascii_case("null") => Part::Null, _ => return Some(Part::Col(self.col()?)) };
        self.i += 1;
        Some(p)
    }
    fn when(&mut self) -> Option<Where> { if self.is("where") { self.or() } else { Some(Where::All) } }
    fn or(&mut self) -> Option<Where> { let mut a = self.and()?; while self.is("or") { a = Where::Or(a.into(), self.and()?.into()); } Some(a) }
    fn and(&mut self) -> Option<Where> { let mut a = self.one()?; while self.is("and") { a = Where::And(a.into(), self.one()?.into()); } Some(a) }
    fn one(&mut self) -> Option<Where> {
        if self.is("(") { let a = self.or()?; self.must(")")?; return Some(a) }
        let a = self.part()?;
        if self.is("is") { let not = self.is("not"); self.must("null")?; return Some(Where::Is(a, if not { "<>" } else { "=" }.into(), Part::Null)) }
        let Some(Word::Sign(s)) = self.w.get(self.i).cloned() else { return None };
        if !["=", "<>", "<", ">", "<=", ">="].contains(&s.as_str()) { return None }
        self.i += 1;
        Some(Where::Is(a, s, self.part()?))
    }
}
impl Sql {
    /// The table it changes, and the one it reads when that's only one.
    pub fn writes(&self) -> Option<&str> { match &self.0 { What::Insert { to, .. } => Some(to), What::Update { at, .. } => Some(at), What::Delete { from, .. } => Some(from), _ => None } }
    pub fn one(&self) -> Option<&str> { match &self.0 { What::Select { from, .. } if from.len() == 1 => Some(&from[0]), _ => None } }
    pub fn read(t: &str) -> Option<Sql> {
        let mut r = Read2 { w: words(t)?, i: 0 };
        let what = if r.is("select") {
            let once = r.is("distinct");
            let cols = r.cols()?;
            r.must("from")?;
            let mut from = vec![r.name()?];
            while r.is(",") { from.push(r.name()?); }
            let when = r.when()?;
            let by = if r.is("order") { r.must("by")?; r.cols()? } else { Vec::new() };
            What::Select { once, cols, from, when, by }
        } else if r.is("insert") {
            r.must("into")?;
            let to = r.name()?;
            r.must("(")?;
            let cols = r.cols()?;
            r.must(")")?; r.must("values")?; r.must("(")?;
            let mut vals = vec![r.part()?];
            while r.is(",") { vals.push(r.part()?); }
            r.must(")")?;
            r.is("temporary");
            if vals.len() != cols.len() { return None }
            What::Insert { to, cols, vals }
        } else if r.is("update") {
            let at = r.name()?;
            r.must("set")?;
            let mut set = Vec::new();
            loop { let c = r.col()?; r.must("=")?; set.push((c, r.part()?)); if !r.is(",") { break } }
            What::Update { at, set, when: r.when()? }
        } else if r.is("delete") { r.must("from")?; What::Delete { from: r.name()?, when: r.when()? } } else { return None };
        r.is(";");
        (r.i == r.w.len()).then_some(Sql(what))
    }
    /// What it finds: the columns, and each row. `asked`: what stands for each ? in it, in order. An Err is Windows' number for what's wrong.
    pub fn run(&self, all: &mut BTreeMap<String, Table>, asked: &[Val]) -> Result<Table, u32> {
        const SYNTAX: u32 = 1615; const FAILED: u32 = 1627;
        let asked = std::cell::RefCell::new(asked.iter());
        // (each ? is the next one given, in the order they're written)
        fn fixed<'a>(p: &Part, asked: &std::cell::RefCell<impl Iterator<Item = &'a Val>>) -> Part { if *p == Part::Ask { Part::Is(asked.borrow_mut().next().cloned().unwrap_or_default()) } else { p.clone() } }
        fn settle<'a>(w: &Where, asked: &std::cell::RefCell<impl Iterator<Item = &'a Val>>) -> Where { match w { Where::Is(a, s, b) => { let a = fixed(a, asked); Where::Is(a, s.clone(), fixed(b, asked)) } Where::And(a, b) => { let a = settle(a, asked); Where::And(a.into(), settle(b, asked).into()) } Where::Or(a, b) => { let a = settle(a, asked); Where::Or(a.into(), settle(b, asked).into()) } Where::All => Where::All } }
        let called = |all: &BTreeMap<String, Table>, n: &str| all.keys().find(|k| k.eq_ignore_ascii_case(n)).cloned();
        match &self.0 {
            What::Select { once, cols, from, when, by } => {
                let when = settle(when, &asked);
                let mut ts = Vec::new();
                for n in from { let n = called(all, n).ok_or(SYNTAX)?; ts.push((n.clone(), all[&n].clone())); }
                let find = |c: &Named| -> Result<(usize, usize), u32> { ts.iter().enumerate().find_map(|(i, t)| (c.0.as_ref().is_none_or(|n| n.eq_ignore_ascii_case(&t.0))).then(|| t.1.at(&c.1)).flatten().map(|k| (i, k))).ok_or(SYNTAX) };
                let wanted: Vec<(usize, usize)> = if cols.is_empty() { ts.iter().enumerate().flat_map(|(i, t)| (0..t.1.cols.len()).map(move |k| (i, k))).collect() } else { cols.iter().map(find).collect::<Result<_, _>>()? };
                let by = by.iter().map(find).collect::<Result<Vec<_>, _>>()?;
                check(&when, &find)?;
                // Table after table: what can be told of the ones so far leaves out the rest early.
                let mut found: Vec<Vec<usize>> = vec![Vec::new()];
                for (k, t) in ts.iter().enumerate() {
                    let mut next = Vec::new();
                    for f in &found { for r in 0..t.1.rows.len() { let mut g = f.clone(); g.push(r); if holds(&when, &|c| { let (i, k2) = find(c).ok()?; (i <= k).then(|| ts[i].1.rows[g[i]][k2].clone()) }) != Some(false) { next.push(g); } } }
                    found = next;
                }
                let of = |g: &Vec<usize>, at: &(usize, usize)| ts[at.0].1.rows[g[at.0]][at.1].clone();
                let key = |v: Val| match v { Val::None => (0, 0, String::new()), Val::Int(n) => (1, n, String::new()), v => (2, 0, v.text()) };
                if !by.is_empty() { found.sort_by_key(|g| by.iter().map(|a| key(of(g, a))).collect::<Vec<_>>()); }
                let mut rows: Vec<Vec<Val>> = found.iter().map(|g| wanted.iter().map(|a| of(g, a)).collect()).collect();
                if *once { let mut seen: Vec<Vec<Val>> = Vec::new(); rows.retain(|r| { let new = !seen.contains(r); if new { seen.push(r.clone()); } new }); }
                Ok(Table { cols: wanted.iter().map(|a| ts[a.0].1.cols[a.1].clone()).collect(), rows })
            }
            What::Insert { to, cols, vals } => {
                let n = called(all, to).ok_or(SYNTAX)?;
                let t = all.get_mut(&n).unwrap();
                let mut row = vec![Val::None; t.cols.len()];
                for (c, v) in cols.iter().zip(vals) { let i = t.at(&c.1).ok_or(SYNTAX)?; row[i] = match fixed(v, &asked) { Part::Is(v) => v, _ => Val::None }; }
                let keys: Vec<usize> = (0..t.cols.len()).filter(|i| t.cols[*i].key()).collect();
                if t.rows.iter().any(|r| keys.iter().all(|k| r[*k] == row[*k])) { return Err(FAILED) }
                t.rows.push(row);
                Ok(Table::default())
            }
            What::Update { at, set, when } => {
                let set: Vec<(Named, Part)> = set.iter().map(|(c, p)| (c.clone(), fixed(p, &asked))).collect();
                let when = settle(when, &asked);
                let n = called(all, at).ok_or(SYNTAX)?;
                let t = all.get_mut(&n).unwrap();
                let set = set.into_iter().map(|(c, p)| Ok((t.at(&c.1).ok_or(SYNTAX)?, if let Part::Is(v) = p { v } else { Val::None }))).collect::<Result<Vec<_>, u32>>()?;
                let names = t.cols.clone();
                for r in &mut t.rows { if holds(&when, &|c| names.iter().position(|n| n.name.eq_ignore_ascii_case(&c.1)).map(|i| r[i].clone())) == Some(true) { for (i, v) in &set { r[*i] = v.clone(); } } }
                Ok(Table::default())
            }
            What::Delete { from, when } => {
                let when = settle(when, &asked);
                let n = called(all, from).ok_or(SYNTAX)?;
                let t = all.get_mut(&n).unwrap();
                let names = t.cols.clone();
                t.rows.retain(|r| holds(&when, &|c| names.iter().position(|n| n.name.eq_ignore_ascii_case(&c.1)).map(|i| r[i].clone())) != Some(true));
                Ok(Table::default())
            }
        }
    }
}
fn check(w: &Where, find: &dyn Fn(&Named) -> Result<(usize, usize), u32>) -> Result<(), u32> { match w { Where::Is(a, _, b) => { for p in [a, b] { if let Part::Col(c) = p { find(c)?; } } Ok(()) } Where::And(a, b) | Where::Or(a, b) => check(a, find).and_then(|_| check(b, find)), Where::All => Ok(()) } }
/// Whether it's so; None while it can't be told yet.
fn holds(w: &Where, of: &dyn Fn(&Named) -> Option<Val>) -> Option<bool> {
    match w {
        Where::All => Some(true),
        Where::And(a, b) => match (holds(a, of), holds(b, of)) { (Some(false), _) | (_, Some(false)) => Some(false), (Some(true), Some(true)) => Some(true), _ => None },
        Where::Or(a, b) => match (holds(a, of), holds(b, of)) { (Some(true), _) | (_, Some(true)) => Some(true), (Some(false), Some(false)) => Some(false), _ => None },
        Where::Is(a, s, b) => {
            let v = |p: &Part| match p { Part::Col(c) => of(c), Part::Is(v) => Some(v.clone()), _ => Some(Val::None) };
            let (a, b) = (v(a)?, v(b)?);
            Some(match (&a, &b) { (Val::Int(x), Val::Int(y)) => match s.as_str() { "=" => x == y, "<>" => x != y, "<" => x < y, ">" => x > y, "<=" => x <= y, _ => x >= y }, _ => match s.as_str() { "=" => a.text() == b.text(), "<>" => a.text() != b.text(), _ => false } })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> BTreeMap<String, Table> {
        let c = |n: &str, k| Col { name: n.into(), kind: k };
        let t = |s: &str| Val::Text(s.into());
        BTreeMap::from([
            ("File".into(), Table { cols: vec![c("File", 0x2d48), c("Component_", 0xd48), c("Size", 0x104)], rows: vec![vec![t("a"), t("one"), Val::Int(5)], vec![t("b"), t("two"), Val::Int(-3)], vec![t("c"), t("one"), Val::None]] }),
            ("Component".into(), Table { cols: vec![c("Component", 0x2d48), c("Directory_", 0xd48)], rows: vec![vec![t("one"), t("HERE")], vec![t("two"), t("THERE")]] }),
        ])
    }
    #[test]
    fn what_installers_ask_is_found() {
        let mut all = tables();
        let mut ask = |q: &str, a: &[Val]| Sql::read(q).unwrap_or_else(|| panic!("{q}")).run(&mut all, a).map(|t| t.rows.iter().map(|r| r.iter().map(Val::text).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(" "));
        for (q, a, r) in [
            ("SELECT `File`, `Size` FROM `File`", vec![], "a,5 b,-3 c,"),
            ("SELECT * FROM `File` WHERE `Component_`='two'", vec![], "b,two,-3"),
            ("select File.File, Component.Directory_ from File, Component where Component_ = Component and Directory_ = ?", vec![Val::Text("HERE".into())], "a,HERE c,HERE"),
            ("SELECT `File` FROM `File` WHERE `Size` > ? OR (`Size` IS NULL)", vec![Val::Int(0)], "a c"),
            ("SELECT DISTINCT `Component_` FROM `File` ORDER BY `Component_`", vec![], "one two"),
            ("SELECT `File` FROM `File` ORDER BY `Size`", vec![], "c b a"),
            ("INSERT INTO `File` (`File`,`Component_`,`Size`) VALUES (?,'two',7) TEMPORARY", vec![Val::Text("d".into())], ""),
            ("UPDATE `File` SET `Size`=9 WHERE `File`='d'", vec![], ""),
            ("DELETE FROM `File` WHERE `Component_`='one'", vec![], ""),
            ("SELECT * FROM `File`", vec![], "b,two,-3 d,two,9"),
        ] { assert_eq!(ask(q, &a).unwrap(), r, "{q}"); }
        assert_eq!(ask("SELECT `No` FROM `File`", &[]), Err(1615));
        assert_eq!(ask("SELECT * FROM `None`", &[]), Err(1615));
        for q in ["SELECT", "SELECT `a` FROM", "DROP TABLE `File`", "SELECT `a` FROM `b` WHERE `c`", "SELECT 'a"] { assert!(Sql::read(q).is_none(), "{q}"); }
    }
    #[test]
    fn names_and_texts_come_out_of_how_theyre_packed() {
        assert_eq!(unpacked("\u{4573}\u{41f2}\u{41b8}\u{47b7}\u{4126}\u{4825}"), "product.cab");
        assert_eq!(unpacked("\u{5}Summary"), "\u{5}Summary");
        let pool = [&0x4e4u32.to_le_bytes()[..], &[2, 0, 1, 0], &[0, 0, 0, 0], &[1, 0, 9, 0]].concat();
        assert_eq!(texts(&pool, b"ab\xe9").unwrap(), (vec!["".into(), "ab".into(), "".into(), "é".into()], 2));
        assert!(texts(&pool, b"a").is_none() && texts(&[], b"").is_none());
        assert_eq!(rows(&[1, 0, 2, 0, 9, 8, 7, 7, 7, 7], &[2, 3]), vec![vec![1, 0x07_08_09], vec![2, 0x07_07_07]]);
        assert!(summary(b"short").is_none());
        for b in [&b""[..], b"x", &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1], &[0; 600]] { let f = std::env::temp_dir().join(format!("bh-msi-{}-{}", std::process::id(), b.len())); fs::write(&f, b).unwrap(); assert!(Db::open(&f).is_err()); fs::remove_file(f).unwrap(); }
    }
    #[test]
    fn what_is_kept_is_the_same_again() {
        let d = std::env::temp_dir().join(format!("bh-kept-{}", std::process::id()));
        let mut a = Db { tables: tables(), about: About { maker: "North".into(), words: 2, ..About::default() }, from: Source::Folder("/nowhere".into()) };
        a.keep(&d).unwrap();
        let b = Db::open(&d).unwrap();
        assert!(a.tables == b.tables && a.about == b.about);
        fs::remove_dir_all(d).unwrap();
    }
}
