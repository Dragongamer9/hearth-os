//! msi.dll: what a .dll that came with an installer asks about it, and what any program asks about what's installed. Written from each function's page.
//! In a .dll's own process (own.rs) there's one installer, as it was told; what's changed is given back when its function is done.

use std::{collections::BTreeMap, io::Read, path::PathBuf, sync::Mutex};

use serde_json::{json, Value};

use super::{db::{Table, Val}, own, says, version, Db, Kept, Session, Sql, ABSENT, HERE, NOTHING, UNKNOWN};
use crate::{path, win::*};

const MORE: u32 = 234; const NO_MORE: u32 = 259; const BAD: u32 = 6; const WRONG: u32 = 87; const SYNTAX: u32 = 1615; const FAILED: u32 = 1627; const NO_FEATURE: u32 = 1606; const NO_COMPONENT: u32 = 1607; const NO_PROPERTY: u32 = 1608;

enum Thing { /// the installer itself
    Install, /// its tables, or those of a file that was opened
    Tables(Option<Box<Db>>), View { of: u32, sql: Sql, got: Option<Table>, at: usize }, Record(Vec<Val>, BTreeMap<u32, (Vec<u8>, usize)>) }
struct State { s: Option<Session>, later: bool, things: Vec<Option<Thing>>, moved: BTreeMap<String, String>, asked: Vec<(String, String)>, shows: u32 }
static S: Mutex<State> = Mutex::new(State { s: None, later: false, things: Vec::new(), moved: BTreeMap::new(), asked: Vec::new(), shows: 5 });
fn st<T>(f: impl FnOnce(&mut State) -> T) -> T { f(&mut S.lock().unwrap_or_else(|e| e.into_inner())) }
impl State {
    fn give(&mut self, t: Thing) -> u32 { let i = self.things.iter().position(Option::is_none).unwrap_or(self.things.len()); if i == self.things.len() { self.things.push(Some(t)); } else { self.things[i] = Some(t); } i as u32 + 1 }
    fn at(&mut self, h: u32) -> Option<&mut Thing> { self.things.get_mut((h as usize).checked_sub(1)?)?.as_mut() }
    fn session(&mut self, h: u32) -> Option<&mut Session> { matches!(self.at(h), Some(Thing::Install)).then_some(())?; self.s.as_mut() }
    fn record(&mut self, h: u32) -> Option<&mut Vec<Val>> { match self.at(h) { Some(Thing::Record(v, _)) => Some(v), _ => None } }
    fn db(&mut self, h: u32) -> Option<&mut Db> { if matches!(self.at(h), Some(Thing::Tables(None))) { return self.s.as_mut().map(|s| &mut s.db) } match self.at(h) { Some(Thing::Tables(Some(d))) => Some(d), _ => None } }
}

/// The installer as its .dll is told of it. Gives the handle its function gets.
pub fn begin(v: &Value) -> u32 {
    let later = v["later"] == true;
    let file = PathBuf::from(v["file"].as_str().unwrap_or(""));
    let mut db = if later { Db::none() } else { Db::open(&file).unwrap_or_else(|e| { eprintln!("{e}"); Db::none() }) };
    for (n, t) in v["tables"].as_object().into_iter().flatten() { if let Some(t) = own::table_in(t) { db.tables.insert(n.clone(), t); } }
    let s = Session { db, props: own::texts(&v["props"]), dirs: own::texts(&v["dirs"]), fixed: own::texts(&v["fixed"]), feats: own::states(&v["features"]), comps: own::states(&v["components"]), kept: v["kept"].as_str().and_then(Kept::load), file, ops: Vec::new(), script: v["script"] == true, restart: false, notes: Vec::new(), changed: Default::default(), made: Vec::new(), before: Default::default() };
    st(|x| { x.s = Some(s); x.later = later; x.give(Thing::Install) })
}
/// What its function changed.
pub fn finish() -> Option<Value> {
    st(|x| {
        if x.later { return None }
        let s = x.s.as_ref()?;
        let k = own::known(s, None);
        Some(json!({ "props": k["props"], "features": k["features"], "components": k["components"], "tables": k["tables"], "moved": x.moved, "asked": x.asked.iter().map(|a| json!([a.0, a.1])).collect::<Vec<_>>() }))
    })
}

/// A text into the program's own room: how long it is comes back, also when it doesn't fit.
unsafe fn out<T: Copy + Default>(t: &[T], to: *mut T, n: *mut u32) -> u32 {
    if n.is_null() { return if to.is_null() { 0 } else { WRONG } }
    let room = *n as usize;
    *n = t.len() as u32;
    if to.is_null() { return 0 }
    if room == 0 { return MORE }
    let k = t.len().min(room - 1);
    std::ptr::copy_nonoverlapping(t.as_ptr(), to, k);
    *to.add(k) = T::default();
    if k < t.len() { MORE } else { 0 }
}
unsafe fn out_w(t: &str, to: *mut u16, n: *mut u32) -> u32 { out(&w(t), to, n) }
unsafe fn out_a(t: &str, to: *mut u8, n: *mut u32) -> u32 { out(t.as_bytes(), to, n) }

fn set(h: u32, n: &str, v: &str) -> u32 { if n.is_empty() { return WRONG } st(|x| match x.session(h) { Some(s) => { if v.is_empty() { s.props.remove(n); } else { s.props.insert(n.into(), v.into()); } 0 } None => BAD }) }
fn get(h: u32, n: &str) -> Option<String> { st(|x| x.session(h).map(|s| s.p(n))) }
fn open_view(h: u32, q: &str) -> Result<u32, u32> { let Some(sql) = Sql::read(q) else { super::log(&format!("can't read: {q}")); return Err(SYNTAX) }; st(|x| { let Some(d) = x.db(h) else { return Err(BAD) }; if let Some(t) = sql.one().or(sql.writes()) { if !d.tables.keys().any(|k| k.eq_ignore_ascii_case(t)) { return Err(SYNTAX) } } Ok(x.give(Thing::View { of: h, sql, got: None, at: 0 })) }) }
fn execute(v: u32, r: u32) -> u32 {
    st(|x| {
        let asked = match r { 0 => Vec::new(), r => match x.record(r) { Some(v) => v.iter().skip(1).cloned().collect(), None => return BAD } };
        let Some(Thing::View { of, sql, .. }) = x.at(v) else { return BAD };
        let (of, sql) = (*of, sql.clone());
        let Some(d) = x.db(of) else { return BAD };
        let t = match sql.run(&mut d.tables, &asked) { Ok(t) => t, Err(e) => return e };
        if let (Some(n), Some(s), true) = (sql.writes(), x.s.as_mut(), matches!(x.things.get(of as usize - 1), Some(Some(Thing::Tables(None))))) { if let Some(k) = s.db.tables.keys().find(|k| k.eq_ignore_ascii_case(n)).cloned() { s.changed.insert(k); } }
        if let Some(Thing::View { got, at, .. }) = x.at(v) { *got = Some(t); *at = 0; }
        0
    })
}
fn fetch(v: u32) -> Result<u32, u32> { st(|x| { let Some(Thing::View { got, at, .. }) = x.at(v) else { return Err(BAD) }; let Some(t) = got else { return Err(FAILED) }; let Some(r) = t.rows.get(*at) else { return Err(NO_MORE) }; *at += 1; let r = std::iter::once(Val::None).chain(r.iter().cloned()).collect(); Ok(x.give(Thing::Record(r, BTreeMap::new()))) }) }
/// What's in a small file that a record leads to, whole.
fn stream(x: &mut State, r: u32, i: u32) -> Option<()> {
    let Some(Thing::Record(v, read)) = x.at(r) else { return None };
    if read.contains_key(&i) { return Some(()) }
    let Val::Bin(n) = v.get(i as usize)?.clone() else { return None };
    let mut b = Vec::new();
    x.s.as_mut()?.db.small(&n)?.read_to_end(&mut b).ok()?;
    if let Some(Thing::Record(_, read)) = x.at(r) { read.insert(i, (b, 0)); }
    Some(())
}
fn record_text(r: u32, i: u32) -> Result<String, u32> { st(|x| match x.record(r) { Some(v) => Ok(v.get(i as usize).map(Val::text).unwrap_or_default()), None => Err(BAD) }) }
fn record_set(r: u32, i: u32, v: Val) -> u32 { st(|x| match x.record(r) { Some(r) => match r.get_mut(i as usize) { Some(p) => { *p = v; 0 } None => WRONG }, None => BAD }) }
fn said(t: String) -> Val { if t.is_empty() { Val::None } else { Val::Text(t) } }
/// A record as a text: its first place says how, with [1] for what's in the next.
fn formed(x: &mut State, h: u32, r: u32) -> Option<String> {
    let v: Vec<String> = x.record(r)?.iter().map(Val::text).collect();
    let how = if v[0].is_empty() { (1..v.len()).map(|i| format!("{i}: [{i}] ")).collect() } else { v[0].clone() };
    let s = x.session(h);
    let of = |n: &str| match n.parse::<usize>() { Ok(i) => v.get(i).cloned(), Err(_) => s.as_ref().and_then(|s| s.of(n)) };
    Some(says::text(&how, &of))
}
fn state(h: u32, n: &str, part: bool) -> Result<(i32, i32), u32> { st(|x| x.session(h).map_or(Err(BAD), |s| if part { s.comps.get(n).copied().ok_or(NO_COMPONENT) } else { s.feats.get(n).copied().ok_or(NO_FEATURE) })) }
fn wish(h: u32, n: &str, part: bool, to: i32) -> u32 { st(|x| match x.session(h) { None => BAD, Some(s) => { let (m, e) = if part { (&mut s.comps, NO_COMPONENT) } else { (&mut s.feats, NO_FEATURE) }; match m.get_mut(n) { Some(v) => { v.1 = if to == v.0 { NOTHING } else { to }; 0 } None => e } } }) }
fn move_to(h: u32, n: &str, to: &str) -> u32 { st(|x| { let Some(s) = x.session(h) else { return BAD }; if s.move_dir(n, to) { x.moved.insert(n.into(), to.into()); 0 } else { 267 } }) }
fn act(h: u32, n: &str) -> u32 {
    st(|x| {
        let Some(s) = x.session(h) else { return BAD };
        let Some(r) = s.db.row("CustomAction", "Action", n) else { return 1626 };
        let (kind, data) = (r.n("Type"), s.p(n));
        // (one that's to be done later is done by the installer, with what it's to be told now; of the others only the simple ones can be done from here)
        if kind & 0x400 != 0 { x.asked.push((n.into(), data)); return 0 }
        if matches!(kind & 0x3f, 51) { return if s.own_call(n).is_ok() { 0 } else { super::FAILED } }
        eprintln!("This installer wants something Brackhorn doesn't have yet: the step {n} out of another one");
        FAILED
    })
}
fn holds(h: u32, t: &str) -> u32 { if t.trim().is_empty() { return 2 } st(|x| match x.session(h).map(|s| s.holds(t)) { Some(Ok(true)) => 1, Some(Ok(false)) => 0, _ => 3 }) }
fn message(h: u32, kind: u32, r: u32) -> i32 { let t = st(|x| formed(x, h, r)).unwrap_or_default(); if !matches!(kind >> 24, 0x0a | 0x0b | 0x0c | 0x0d) && !t.is_empty() { super::log(t.trim_end()); } if super::STOP.load(std::sync::atomic::Ordering::SeqCst) { 2 } else { 1 } }

// ---- what's installed, for every program
fn info(code: &str, n: &str) -> Result<String, u32> {
    let k = Kept::load(code).ok_or(UNKNOWN)?;
    let p = |n: &str| k.props.get(n).cloned().unwrap_or_default();
    let v = version(&k.version);
    Ok(match n.to_lowercase().as_str() { "productname" | "installedproductname" => k.name.clone(), "versionstring" => k.version.clone(), "version" => (v[0] << 24 | v[1] << 16 | v[2]).to_string(), "versionmajor" => v[0].to_string(), "versionminor" => v[1].to_string(), "language" => k.language.to_string(), "publisher" => crate::registry::key_at(&format!("HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", k.code)).and_then(|x| x.1.into_iter().find(|v| v.0 == "Publisher")).map(|v| String::from_utf16_lossy(&v.2.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').into()).unwrap_or_default(), "installlocation" => p("ARPINSTALLLOCATION"), "installsource" => k.source.rsplit_once('\\').map_or(String::new(), |x| format!("{}\\", x.0)), "packagename" => k.source.rsplit('\\').next().unwrap_or("").into(), "localpackage" => format!("C:\\Windows\\Installer\\{}", k.code), "assignmenttype" => if p("ALLUSERS").is_empty() { "0" } else { "1" }.into(), "state" => "5".into(), _ => return Err(NO_PROPERTY) })
}
fn nth(i: u32, up: Option<&str>) -> Option<String> { Kept::all().into_iter().filter(|k| up.is_none_or(|u| k.upgrade.eq_ignore_ascii_case(u))).nth(i as usize).map(|k| k.code) }
/// Where a component is: what says it's there, and how it is.
fn component(product: Option<&str>, id: &str) -> Option<(String, i32)> { Kept::all().into_iter().filter(|k| product.is_none_or(|p| k.code.eq_ignore_ascii_case(p))).find_map(|k| k.comps.into_values().find(|c| c.0.eq_ignore_ascii_case(id))).map(|c| { let there = c.1.starts_with("registry:") || path::real(&c.1).exists(); (c.1, if there { HERE } else { ABSENT }) }) }
/// Another installer, with a process of its own.
fn install(what: &str, line: &str) -> u32 { let show = match st(|x| x.shows) & 0xff { 2 => "/quiet", 3 | 1 => "/passive", _ => "" }; let l = format!("{} {what} {show} {line}", super::PLACE); own::started(&path::real(super::PLACE), &l, "", None, true).ok().flatten().unwrap_or(FAILED) }

win! {
    fn MsiCloseHandle(h: u32) -> u32 { st(|x| { if h == 0 { return 0 } match x.things.get_mut(h as usize - 1) { Some(t @ Some(_)) => { if !matches!(t, Some(Thing::Install)) { *t = None; } 0 } _ => BAD } }) }
    fn MsiCloseAllHandles() -> u32 { st(|x| { let mut n = 0; for t in &mut x.things { if t.as_ref().is_some_and(|t| !matches!(t, Thing::Install)) { *t = None; n += 1; } } n }) }

    fn MsiGetPropertyW(h: u32, n: *const u16, to: *mut u16, room: *mut u32) -> u32 { match get(h, &wide(n)) { Some(t) => out_w(&t, to, room), None => BAD } }
    fn MsiGetPropertyA(h: u32, n: *const u8, to: *mut u8, room: *mut u32) -> u32 { match get(h, &narrow(n)) { Some(t) => out_a(&t, to, room), None => BAD } }
    fn MsiSetPropertyW(h: u32, n: *const u16, v: *const u16) -> u32 { set(h, &wide(n), &wide(v)) }
    fn MsiSetPropertyA(h: u32, n: *const u8, v: *const u8) -> u32 { set(h, &narrow(n), &narrow(v)) }
    fn MsiGetActiveDatabase(h: u32) -> u32 { st(|x| if x.later || x.session(h).is_none() { 0 } else { x.give(Thing::Tables(None)) }) }
    fn MsiGetLanguage(h: u32) -> u16 { get(h, "ProductLanguage").and_then(|t| t.parse().ok()).unwrap_or(0) }
    fn MsiGetMode(h: u32, mode: u32) -> i32 { st(|x| match mode { 8 => x.s.as_ref().is_some_and(|s| s.kept.is_some()) as i32, 9 => 0, 16 => x.later as i32, _ => 0 }) }
    fn MsiSetMode(h: u32, mode: u32, on: i32) -> u32 { if matches!(mode, 6 | 7) { 0 } else { 5 } }
    fn MsiGetLastErrorRecord() -> u32 { 0 }
    fn MsiDoActionW(h: u32, n: *const u16) -> u32 { act(h, &wide(n)) }
    fn MsiDoActionA(h: u32, n: *const u8) -> u32 { act(h, &narrow(n)) }
    fn MsiEvaluateConditionW(h: u32, t: *const u16) -> u32 { holds(h, &wide(t)) }
    fn MsiEvaluateConditionA(h: u32, t: *const u8) -> u32 { holds(h, &narrow(t)) }
    fn MsiGetTargetPathW(h: u32, n: *const u16, to: *mut u16, room: *mut u32) -> u32 { match st(|x| x.session(h).map(|s| s.dirs.get(&wide(n)).cloned())) { None => BAD, Some(None) => 267, Some(Some(t)) => out_w(&t, to, room) } }
    fn MsiGetTargetPathA(h: u32, n: *const u8, to: *mut u8, room: *mut u32) -> u32 { match st(|x| x.session(h).map(|s| s.dirs.get(&narrow(n)).cloned())) { None => BAD, Some(None) => 267, Some(Some(t)) => out_a(&t, to, room) } }
    fn MsiSetTargetPathW(h: u32, n: *const u16, to: *const u16) -> u32 { move_to(h, &wide(n), &wide(to)) }
    fn MsiSetTargetPathA(h: u32, n: *const u8, to: *const u8) -> u32 { move_to(h, &narrow(n), &narrow(to)) }
    fn MsiGetComponentStateW(h: u32, n: *const u16, was: *mut i32, to: *mut i32) -> u32 { match state(h, &wide(n), true) { Ok((a, b)) => { *was = a; *to = b; 0 } Err(e) => e } }
    fn MsiGetComponentStateA(h: u32, n: *const u8, was: *mut i32, to: *mut i32) -> u32 { match state(h, &narrow(n), true) { Ok((a, b)) => { *was = a; *to = b; 0 } Err(e) => e } }
    fn MsiSetComponentStateW(h: u32, n: *const u16, to: i32) -> u32 { wish(h, &wide(n), true, to) }
    fn MsiSetComponentStateA(h: u32, n: *const u8, to: i32) -> u32 { wish(h, &narrow(n), true, to) }
    fn MsiGetFeatureStateW(h: u32, n: *const u16, was: *mut i32, to: *mut i32) -> u32 { match state(h, &wide(n), false) { Ok((a, b)) => { *was = a; *to = b; 0 } Err(e) => e } }
    fn MsiGetFeatureStateA(h: u32, n: *const u8, was: *mut i32, to: *mut i32) -> u32 { match state(h, &narrow(n), false) { Ok((a, b)) => { *was = a; *to = b; 0 } Err(e) => e } }
    fn MsiProcessMessage(h: u32, kind: u32, r: u32) -> i32 { message(h, kind, r) }
    fn MsiFormatRecordW(h: u32, r: u32, to: *mut u16, room: *mut u32) -> u32 { match st(|x| formed(x, h, r)) { Some(t) => out_w(&t, to, room), None => BAD } }
    fn MsiFormatRecordA(h: u32, r: u32, to: *mut u8, room: *mut u32) -> u32 { match st(|x| formed(x, h, r)) { Some(t) => out_a(&t, to, room), None => BAD } }

    // (only to look: a program that wants to make or change such a file is told no)
    fn MsiOpenDatabaseW(f: *const u16, how: *const u16, to: *mut u32) -> u32 { if how as usize != 0 { return 5 } match Db::open(&path::real(&wide(f))) { Ok(d) => { *to = st(|x| x.give(Thing::Tables(Some(Box::new(d))))); 0 } Err(_) => 110 } }
    fn MsiOpenDatabaseA(f: *const u8, how: *const u8, to: *mut u32) -> u32 { if how as usize != 0 { return 5 } match Db::open(&path::real(&narrow(f))) { Ok(d) => { *to = st(|x| x.give(Thing::Tables(Some(Box::new(d))))); 0 } Err(_) => 110 } }
    fn MsiDatabaseOpenViewW(h: u32, q: *const u16, to: *mut u32) -> u32 { match open_view(h, &wide(q)) { Ok(v) => { *to = v; 0 } Err(e) => e } }
    fn MsiDatabaseOpenViewA(h: u32, q: *const u8, to: *mut u32) -> u32 { match open_view(h, &narrow(q)) { Ok(v) => { *to = v; 0 } Err(e) => e } }
    fn MsiDatabaseIsTablePersistentW(h: u32, n: *const u16) -> i32 { st(|x| x.db(h).map_or(3, |d| if d.tables.contains_key(&wide(n)) { 1 } else { 2 })) }
    fn MsiDatabaseIsTablePersistentA(h: u32, n: *const u8) -> i32 { st(|x| x.db(h).map_or(3, |d| if d.tables.contains_key(&narrow(n)) { 1 } else { 2 })) }
    fn MsiDatabaseGetPrimaryKeysW(h: u32, n: *const u16, to: *mut u32) -> u32 { let n = wide(n); st(|x| { let Some(d) = x.db(h) else { return BAD }; let Some(t) = d.tables.get(&n) else { return 1628 }; let v = std::iter::once(Val::Text(n.clone())).chain(t.cols.iter().filter(|c| c.key()).map(|c| Val::Text(c.name.clone()))).collect(); *to = x.give(Thing::Record(v, BTreeMap::new())); 0 }) }
    fn MsiViewExecute(v: u32, r: u32) -> u32 { execute(v, r) }
    fn MsiViewFetch(v: u32, to: *mut u32) -> u32 { match fetch(v) { Ok(r) => { *to = r; 0 } Err(e) => { *to = 0; e } } }
    fn MsiViewClose(v: u32) -> u32 { st(|x| match x.at(v) { Some(Thing::View { got, at, .. }) => { *got = None; *at = 0; 0 } _ => BAD }) }
    fn MsiViewGetColumnInfo(v: u32, what: i32, to: *mut u32) -> u32 { st(|x| { let Some(Thing::View { got: Some(t), .. }) = x.at(v) else { return BAD }; let r = std::iter::once(Val::None).chain(t.cols.iter().map(|c| Val::Text(if what == 0 { c.name.clone() } else { c.said() }))).collect(); *to = x.give(Thing::Record(r, BTreeMap::new())); 0 }) }
    // (1 and 7: a new row, for as long as it's installed)
    fn MsiViewModify(v: u32, how: i32, r: u32) -> u32 {
        if !matches!(how, 1 | 7) { eprintln!("This installer wants something Brackhorn doesn't have yet: rows changed in place ({how})"); return 120 }
        let names = st(|x| { let row = x.record(r)?.iter().skip(1).cloned().collect::<Vec<_>>(); let Some(Thing::View { of, sql, got: Some(t), .. }) = x.at(v) else { return None }; Some((*of, sql.one()?.to_string(), t.cols.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), row)) });
        let Some((of, table, cols, row)) = names else { return BAD };
        let q = format!("INSERT INTO `{table}` ({}) VALUES ({}) TEMPORARY", cols.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(","), vec!["?"; cols.len()].join(","));
        let Ok(n) = open_view(of, &q) else { return SYNTAX };
        let rec = st(|x| x.give(Thing::Record(std::iter::once(Val::None).chain(row).collect(), BTreeMap::new())));
        let e = execute(n, rec);
        MsiCloseHandle(rec);
        MsiCloseHandle(n);
        e
    }

    fn MsiCreateRecord(n: u32) -> u32 { if n > 65535 { return 0 } st(|x| x.give(Thing::Record(vec![Val::None; n as usize + 1], BTreeMap::new()))) }
    fn MsiRecordGetFieldCount(r: u32) -> u32 { st(|x| x.record(r).map_or(u32::MAX, |v| v.len() as u32 - 1)) }
    fn MsiRecordIsNull(r: u32, i: u32) -> i32 { st(|x| x.record(r).is_none_or(|v| v.get(i as usize).is_none_or(|v| *v == Val::None)) as i32) }
    fn MsiRecordDataSize(r: u32, i: u32) -> u32 { st(|x| { if stream(x, r, i).is_some() { if let Some(Thing::Record(_, m)) = x.at(r) { return m[&i].0.len() as u32 } } match x.record(r).and_then(|v| v.get(i as usize)) { Some(Val::Int(_)) => 4, Some(Val::Text(t)) => w(t).len() as u32, _ => 0 } }) }
    fn MsiRecordGetInteger(r: u32, i: u32) -> i32 { st(|x| x.record(r).and_then(|v| v.get(i as usize)?.int()).unwrap_or(i32::MIN)) }
    fn MsiRecordSetInteger(r: u32, i: u32, v: i32) -> u32 { record_set(r, i, Val::Int(v)) }
    fn MsiRecordGetStringW(r: u32, i: u32, to: *mut u16, n: *mut u32) -> u32 { match record_text(r, i) { Ok(t) => out_w(&t, to, n), Err(e) => e } }
    fn MsiRecordGetStringA(r: u32, i: u32, to: *mut u8, n: *mut u32) -> u32 { match record_text(r, i) { Ok(t) => out_a(&t, to, n), Err(e) => e } }
    fn MsiRecordSetStringW(r: u32, i: u32, t: *const u16) -> u32 { record_set(r, i, said(wide(t))) }
    fn MsiRecordSetStringA(r: u32, i: u32, t: *const u8) -> u32 { record_set(r, i, said(narrow(t))) }
    fn MsiRecordClearData(r: u32) -> u32 { st(|x| match x.record(r) { Some(v) => { v.fill(Val::None); 0 } None => BAD }) }
    fn MsiRecordReadStream(r: u32, i: u32, to: *mut u8, n: *mut u32) -> u32 { st(|x| { if stream(x, r, i).is_none() { return WRONG } let Some(Thing::Record(_, m)) = x.at(r) else { return BAD }; let Some((b, at)) = m.get_mut(&i) else { return WRONG }; let left = b.len() - *at; if to.is_null() { *n = left as u32; return 0 } let k = left.min(*n as usize); std::ptr::copy_nonoverlapping(b.as_ptr().add(*at), to, k); *at += k; *n = k as u32; 0 }) }

    fn MsiSetInternalUI(shows: u32, h: *mut usize) -> u32 { st(|x| std::mem::replace(&mut x.shows, if shows == 0 { 5 } else { shows })) }
    fn MsiEnableLogW(how: u32, f: *const u16, more: u32) -> u32 { 0 }
    fn MsiEnableLogA(how: u32, f: *const u8, more: u32) -> u32 { 0 }
    fn MsiInstallProductW(f: *const u16, line: *const u16) -> u32 { install(&format!("/i \"{}\"", path::whole(&wide(f))), &wide(line)) }
    fn MsiInstallProductA(f: *const u8, line: *const u8) -> u32 { install(&format!("/i \"{}\"", path::whole(&narrow(f))), &narrow(line)) }
    fn MsiConfigureProductW(code: *const u16, level: i32, to: i32) -> u32 { let c = wide(code); if Kept::load(&c).is_none() { return 1605 } install(&format!("{}{c}", if to == ABSENT { "/x" } else { "/i" }), "") }
    fn MsiConfigureProductExW(code: *const u16, level: i32, to: i32, line: *const u16) -> u32 { let c = wide(code); if Kept::load(&c).is_none() { return 1605 } install(&format!("{}{c}", if to == ABSENT { "/x" } else { "/i" }), &wide(line)) }
    fn MsiQueryProductStateW(code: *const u16) -> i32 { if Kept::load(&wide(code)).is_some() { 5 } else { NOTHING } }
    fn MsiQueryProductStateA(code: *const u8) -> i32 { if Kept::load(&narrow(code)).is_some() { 5 } else { NOTHING } }
    fn MsiQueryFeatureStateW(code: *const u16, n: *const u16) -> i32 { Kept::load(&wide(code)).map_or(NOTHING, |k| if k.feats.contains(&wide(n)) { HERE } else { ABSENT }) }
    fn MsiGetProductInfoW(code: *const u16, n: *const u16, to: *mut u16, room: *mut u32) -> u32 { match info(&wide(code), &wide(n)) { Ok(t) => out_w(&t, to, room), Err(e) => e } }
    fn MsiGetProductInfoA(code: *const u8, n: *const u8, to: *mut u8, room: *mut u32) -> u32 { match info(&narrow(code), &narrow(n)) { Ok(t) => out_a(&t, to, room), Err(e) => e } }
    fn MsiEnumProductsW(i: u32, to: *mut u16) -> u32 { match nth(i, None) { Some(c) => { put(&w(&c), to, 39); 0 } None => NO_MORE } }
    fn MsiEnumProductsA(i: u32, to: *mut u8) -> u32 { match nth(i, None) { Some(c) => { put(c.as_bytes(), to, 39); 0 } None => NO_MORE } }
    fn MsiEnumRelatedProductsW(up: *const u16, r: u32, i: u32, to: *mut u16) -> u32 { match nth(i, Some(&wide(up))) { Some(c) => { put(&w(&c), to, 39); 0 } None => NO_MORE } }
    fn MsiEnumRelatedProductsA(up: *const u8, r: u32, i: u32, to: *mut u8) -> u32 { match nth(i, Some(&narrow(up))) { Some(c) => { put(c.as_bytes(), to, 39); 0 } None => NO_MORE } }
    fn MsiGetComponentPathW(code: *const u16, id: *const u16, to: *mut u16, room: *mut u32) -> i32 { match component(Some(&wide(code)), &wide(id)) { Some((p, s)) => if out_w(&p, to, room) == MORE { -3 } else { s }, None => NOTHING } }
    fn MsiGetComponentPathA(code: *const u8, id: *const u8, to: *mut u8, room: *mut u32) -> i32 { match component(Some(&narrow(code)), &narrow(id)) { Some((p, s)) => if out_a(&p, to, room) == MORE { -3 } else { s }, None => NOTHING } }
    fn MsiLocateComponentW(id: *const u16, to: *mut u16, room: *mut u32) -> i32 { match component(None, &wide(id)) { Some((p, s)) => if out_w(&p, to, room) == MORE { -3 } else { s }, None => NOTHING } }
}
