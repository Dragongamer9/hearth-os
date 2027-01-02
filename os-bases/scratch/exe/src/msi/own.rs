//! Steps of the maker's own ("Custom Actions" on Microsoft's pages): a property that's set, a program that's run, a function in a .dll. A .dll gets a process
//! of its own, 32 or 64 bit as it is: what it may know of the installer goes there as a file, and what it changed comes back in another. So a fault in
//! it ends only itself. Scripts (VBScript, JScript) can't be run: that's said.

use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering::SeqCst}};

use serde_json::{json, Value};

use super::{api, db, folder, work::{Op, Work}, Done, Fail, Session, FAILED, OFF};
use crate::{access, k32, path, pe, run};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When { Now, /// only when it's undone
    Back, /// only when all of it is done
    End }
#[derive(Clone, PartialEq, Debug)]
enum How { /// the program, its whole line, and where it begins
    Program(PathBuf, String, String), /// the .dll, the function in it, and what it may know
    Dll(PathBuf, String, Value) }
#[derive(Clone, PartialEq, Debug)]
pub struct Call { pub name: String, pub when: When, how: How, /// how it ends doesn't count
    any: bool, /// nobody waits for it
    alone: bool }

/// A folder for this one call, which goes with it.
struct Room(PathBuf);
impl Room { fn new() -> std::io::Result<Room> { static N: AtomicU32 = AtomicU32::new(0); let d = path::real("C:\\Windows\\Temp").join(format!("msi{}-{}", std::process::id(), N.fetch_add(1, SeqCst))); std::fs::create_dir_all(&d)?; Ok(Room(d)) } }
impl Drop for Room { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Starts one of Windows' programs in the same space; gives what it ended with, or nothing when nobody waits.
pub fn started(file: &Path, line: &str, at: &str, more: Option<&Path>, wait: bool) -> std::io::Result<Option<u32>> {
    let (mut c, code) = access::raised(true, || k32::command(file, line, &k32::env_all()))?;
    c.env(access::CHIEF, "1");
    if !at.is_empty() && path::real(at).is_dir() { c.current_dir(path::real(at)); }
    if let Some(d) = more { c.env(ACT, d); }
    let mut k = c.spawn()?;
    if !wait { std::thread::spawn(move || k.wait()); return Ok(None) }
    let s = k.wait()?;
    Ok(Some(run::code_of(code.as_ref(), s.code())))
}
/// The program a line begins with, also one without " around a name with blanks in it.
fn program_of(line: &str, at: &str) -> Option<PathBuf> {
    let l = line.trim_start();
    let try_it = |n: &str| -> Option<PathBuf> { let n = n.trim_matches('"'); if n.is_empty() { return None } let all = if n.contains(['\\', ':']) { vec![n.to_string()] } else { vec![folder(at) + n, format!("C:\\Windows\\System32\\{n}"), format!("C:\\Windows\\{n}")] }; all.iter().flat_map(|n| [n.clone(), format!("{n}.exe")]).map(|n| path::real(&n)).find(|p| p.is_file()) };
    if let Some(r) = l.strip_prefix('"') { return try_it(&r[..r.find('"')?]) }
    l.match_indices(' ').map(|i| i.0).chain([l.len()]).find_map(|i| try_it(&l[..i]))
}

impl Call {
    fn wrong<T>(&self, why: &str) -> Result<T, Fail> { super::fail(format!("A step of this installer didn’t work: {} ({why})", self.name)) }
    /// Runs it. What a .dll changed comes back when there's an installer that goes on.
    pub fn run(&self, s: &mut Session) -> Done { self.go(Some(s)) }
    pub fn alone(&self) -> Done { self.go(None) }
    fn go(&self, s: Option<&mut Session>) -> Done {
        let code = match &self.how {
            How::Program(f, line, at) => match started(f, line, at, None, !self.alone) { Ok(c) => c.unwrap_or(0), Err(e) => if self.any { 0 } else { return self.wrong(&e.to_string()) } },
            How::Dll(f, entry, with) => {
                let room = match Room::new() { Ok(r) => r, Err(e) => return self.wrong(&e.to_string()) };
                let mut v = with.clone();
                v["entry"] = json!(entry);
                if let Err(e) = std::fs::write(room.0.join("ask.json"), v.to_string()) { return self.wrong(&e.to_string()) }
                let code = match started(f, super::PLACE, "", Some(&room.0), true) { Ok(c) => c.unwrap_or(0), Err(e) => if self.any { 0 } else { return self.wrong(&e.to_string()) } };
                if let (Some(s), Some(v)) = (s, std::fs::read(room.0.join("back.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())) { drop(room); take_back(s, &v)?; }
                code
            }
        };
        match code {
            0 => Ok(()),
            // (ERROR_NO_MORE_ITEMS: the steps after it aren't needed; each of ours looks for itself)
            259 => Ok(()),
            c if self.any => { super::log(&format!("{} ended with {c}, which doesn't count", self.name)); Ok(()) }
            OFF => Err(Fail { code: OFF, said: String::new() }),
            c => self.wrong(&format!("it ended with {c}")),
        }
    }
}

/// What a .dll may know: everything while the steps are gone through, and only three things when it's run later, as on Windows.
pub fn known(s: &Session, later: Option<&str>) -> Value {
    let map = |m: &BTreeMap<String, String>| m.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>();
    let states = |m: &BTreeMap<String, (i32, i32)>| m.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1]))).collect::<serde_json::Map<_, _>>();
    if let Some(d) = later { return json!({ "later": true, "file": s.file.to_string_lossy(), "props": { "CustomActionData": d, "ProductCode": s.code(), "UserSID": access::my_sid() } }) }
    json!({ "file": s.file.to_string_lossy(), "props": map(&s.props), "dirs": map(&s.dirs), "fixed": map(&s.fixed), "features": states(&s.feats), "components": states(&s.comps), "script": s.script, "kept": s.kept.as_ref().map(|k| k.code.clone()), "tables": s.changed.iter().filter_map(|n| Some((n.clone(), table_out(s.db.tables.get(n)?)))).collect::<serde_json::Map<_, _>>() })
}
pub fn table_out(t: &db::Table) -> Value { json!({ "cols": t.cols.iter().map(|c| json!([c.name, c.kind])).collect::<Vec<_>>(), "rows": t.rows.iter().map(|r| r.iter().map(|v| match v { db::Val::None => Value::Null, db::Val::Int(n) => json!(n), db::Val::Text(t) => json!(t), db::Val::Bin(t) => json!([t]) }).collect::<Vec<_>>()).collect::<Vec<_>>() }) }
pub fn table_in(x: &Value) -> Option<db::Table> {
    let cols = x["cols"].as_array()?.iter().map(|c| Some(db::Col { name: c[0].as_str()?.into(), kind: c[1].as_u64()? as u16 })).collect::<Option<Vec<_>>>()?;
    let rows = x["rows"].as_array()?.iter().map(|r| Some(r.as_array()?.iter().map(|v| match v { Value::Number(n) => db::Val::Int(n.as_i64().unwrap_or(0) as i32), Value::String(t) => db::Val::Text(t.clone()), Value::Array(a) => db::Val::Bin(a.first().and_then(|v| v.as_str()).unwrap_or("").into()), _ => db::Val::None }).collect())).collect::<Option<Vec<Vec<_>>>>()?;
    Some(db::Table { cols, rows })
}
pub fn texts(v: &Value) -> BTreeMap<String, String> { v.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect() }
pub fn states(v: &Value) -> BTreeMap<String, (i32, i32)> { v.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), (v[0].as_i64().unwrap_or(-1) as i32, v[1].as_i64().unwrap_or(-1) as i32))).collect() }
fn take_back(s: &mut Session, v: &Value) -> Done {
    if v["props"].is_object() { s.props = texts(&v["props"]); }
    for (n, d) in texts(&v["moved"]) { s.move_dir(&n, &d); }
    if v["features"].is_object() { s.feats = states(&v["features"]); }
    if v["components"].is_object() { s.comps = states(&v["components"]); }
    for (n, t) in v["tables"].as_object().into_iter().flatten() { if let Some(t) = table_in(t) { s.db.tables.insert(n.clone(), t); s.changed.insert(n.clone()); } }
    // (steps it asked for, each with what it's to be told)
    for a in v["asked"].as_array().into_iter().flatten() { let (n, d) = (a[0].as_str().unwrap_or(""), a[1].as_str().unwrap_or("")); s.props.insert(n.into(), d.into()); s.own_call(n)?; }
    Ok(())
}

impl Session {
    /// A small file of its, as a file that can be run.
    fn small_file(&mut self, n: &str, end: &str) -> Result<PathBuf, Fail> {
        if let Some(p) = self.made.iter().find(|m| m.0 == n) { return Ok(p.1.clone()) }
        let b = self.db.small_all(&format!("Binary.{n}")).ok_or_else(|| Fail { code: FAILED, said: format!("This installer is damaged: {n} isn’t in it.") })?;
        let d = path::real("C:\\Windows\\Temp");
        let p = (0..).map(|i| d.join(format!("MSI{:X}{i:X}.{end}", std::process::id()))).find(|p| !p.exists()).unwrap();
        std::fs::write(&p, b).map_err(|e| Fail { code: FAILED, said: format!("{n} couldn’t be written: {e}") })?;
        self.made.push((n.into(), p.clone()));
        Ok(p)
    }
    pub fn own(&mut self, name: &str, w: &mut Work) -> Done { let _ = w; self.own_call(name) }
    /// One of the maker's steps: done now, or written down for when its turn comes.
    pub fn own_call(&mut self, name: &str) -> Done {
        let Some(r) = self.db.row("CustomAction", "Action", name) else { return super::fail(format!("This installer wants a step Brackhorn doesn't have yet: {name}")) };
        let (kind, source, target) = (r.n("Type"), r.t("Source"), r.t("Target"));
        let (any, later) = (kind & 0x40 != 0, kind & 0x400 != 0);
        let at = |s: &Session, d: &str| s.dirs.get(d).cloned().unwrap_or_else(|| s.p(d));
        let how = match kind & 0x3f {
            51 => { let v = self.text(&target); if v.is_empty() { self.props.remove(&source); } else { self.props.insert(source, v); } return Ok(()) }
            35 => { let v = self.place(&target); self.move_dir(&source, &v); return Ok(()) }
            19 => { let t = self.text(&target); let t = match t.trim().parse::<i32>() { Ok(n) => self.db.rows("Error").iter().find(|r| r.n("Error") == n).map(|r| self.text(&r.t("Message"))).unwrap_or(t), Err(_) => t }; return super::fail(t) }
            1 => How::Dll(self.small_file(&source, "tmp")?, target, Value::Null),
            17 => How::Dll(path::real(&self.file_path(&source).unwrap_or_default()), target, Value::Null),
            2 => { let f = self.small_file(&source, "exe")?; let l = format!("\"{}\" {}", path::show(&f), self.text(&target)); How::Program(f, l, String::new()) }
            18 => { let p = self.file_path(&source).unwrap_or_default(); How::Program(path::real(&p), format!("\"{p}\" {}", self.text(&target)), p.rsplit_once('\\').map_or("", |x| x.0).into()) }
            50 => { let p = self.place(&format!("[{source}]")); let d = p.rsplit_once('\\').map_or("", |x| x.0).to_string(); How::Program(path::real(&p), format!("\"{p}\" {}", self.text(&target)), d) }
            34 => {
                let (d, l) = (at(self, &source), self.text(&target));
                // (one that's run later can be a file that isn't there yet)
                match program_of(&l, &d) { Some(f) => How::Program(f, l, d), None if later => How::Program(path::real(run::apart(&l).first().map_or("", String::as_str)), l, d), None if any => return Ok(()), None => return super::fail(format!("A step of this installer didn’t work: {name} ({l} isn’t there)")) }
            }
            5 | 6 | 21 | 22 | 37 | 38 | 53 | 54 => { if any { super::log(&format!("{name} is a script: left out, it doesn't count")); return Ok(()) } return super::fail(format!("This installer wants something Brackhorn doesn't have yet: a script ({name})")) }
            k => return super::fail(format!("This installer wants something Brackhorn doesn't have yet: a step of kind {k} ({name})")),
        };
        let data = self.p(name);
        let how = match how { How::Dll(f, e, _) => How::Dll(f, e, known(self, later.then_some(data.as_str()))), h => h };
        let when = if !later { When::Now } else if kind & 0x100 != 0 { When::Back } else if kind & 0x200 != 0 { When::End } else { When::Now };
        let c = Call { name: name.into(), when, how, any, alone: any && kind & 0x80 != 0 };
        if later { if !self.script { return super::fail(format!("A step of this installer comes at the wrong time: {name}")) } self.ops.push(Op::Own(Box::new(c))); Ok(()) } else { super::log(&format!("{name}: {}", match &c.how { How::Program(_, l, _) => l.as_str(), How::Dll(_, e, _) => e.as_str() })); c.run(self) }
    }
}
impl Drop for Session { fn drop(&mut self) { for m in &self.made { let _ = std::fs::remove_file(&m.1); } } }

/// A .dll that writes itself into the registry by a function of its own (DllRegisterServer).
pub fn register(s: &mut Session, dll: &str, on: bool) -> Done { let e = if on { "DllRegisterServer" } else { "DllUnregisterServer" }; Call { name: format!("{e} of {}", dll.rsplit('\\').next().unwrap_or(dll)), when: When::Now, how: How::Dll(path::real(dll), e.into(), known(s, Some(""))), any: !on, alone: false }.alone() }

// ---- the process a .dll is in
pub const ACT: &str = "BRACKHORN_ACT";
/// Whether this one was started for a .dll's function.
pub fn asked() -> bool { std::env::var_os(ACT).is_some() }
pub fn start(file: &Path) -> ! {
    let room = PathBuf::from(std::env::var_os(ACT).unwrap_or_default());
    *ROOM.lock().unwrap() = room;
    run::start_with(file, &[super::PLACE.into()], Some(act))
}
static ROOM: std::sync::Mutex<PathBuf> = std::sync::Mutex::new(PathBuf::new());
unsafe fn act(base: usize) -> u32 {
    // (only this one is for a .dll: what it starts itself isn't)
    std::env::remove_var(ACT);
    let room = ROOM.lock().unwrap().clone();
    let Some(v) = std::fs::read(room.join("ask.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return FAILED };
    let entry = v["entry"].as_str().unwrap_or("").to_string();
    let Some(f) = pe::address(base, &pe::Asked::Name(entry.clone())) else { eprintln!("there's no {entry} in it"); return FAILED };
    let h = api::begin(&v);
    let code = run::inside(crate::old::back(f), h as usize);
    if let Some(v) = api::finish() { let _ = std::fs::write(room.join("back.json"), v.to_string()); }
    code
}
