//! What an installer's steps want done, one thing after another, and how each is undone: when something goes wrong, or the person calls it off, everything
//! is as it was before. What's taken away or written over waits in C:\Config.Msi until it's all done.

use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}, sync::atomic::Ordering::SeqCst};

use super::{cab, own::{self, Call}, steps::wide, version, Done, Fail, Session, FAILED, OFF};
use crate::{file, k32, path, registry::{self, Do}, run, said, user::res};

#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Folder(String),
    /// gone when nothing's in it
    FolderOff(String),
    /// out of a cabinet: its name, and of each file the name in there, where it goes, its version and how big it is
    Files { cab: String, list: Vec<(String, String, String, i64)> },
    Copy { from: PathBuf, to: String, version: String },
    /// a copy of a file that's here, or the file itself put elsewhere
    Same(String, String, bool),
    FileOff(String), FilesOff(String, String),
    Put(String, Vec<u8>), Small(String, String),
    Reg(Do), RegMore(String, String, bool, Vec<String>),
    /// a key that goes when nothing's in it
    KeyOff(String),
    Env { key: String, name: String, value: String, off: bool, only_new: bool },
    Ini { file: String, section: String, key: String, value: Option<String>, only_new: bool },
    /// a .dll that writes itself into the registry (or out of it)
    Register(String, bool),
    Own(Box<Call>),
    Keep, Forget(String),
}
enum Undo { Made(PathBuf), Was(PathBuf, PathBuf), Dir(PathBuf), DirOff(PathBuf), Reg(Vec<Do>), Text(String), Ini(String, String, String, Option<String>), Own(Box<Call>) }
/// How far it is, for the window: what's being done, and how much of all.
pub struct Told { pub what: String, pub part: u64, pub of: u64 }
pub struct Work { undo: Vec<Undo>, later: Vec<Call>, told: Option<Box<dyn Fn(Told) + Send>>, kept: usize, gone: Vec<PathBuf>, part: u64, of: u64, said: u64 }

fn why(e: &io::Error, what: &str) -> Fail { let code = crate::win::from_io(e); Fail { code: FAILED, said: if code == crate::win::err::FULL { format!("There isn’t enough room on the disk for {what}.") } else { format!("{what} couldn’t be written: {}", k32::words(code)) } } }
fn called(p: &str) -> String { p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p).to_string() }

/// A file's own version, as the four numbers it says.
fn version_of(p: &Path) -> Option<u64> { let v = res::version(&path::show(p))?; let at = v.windows(4).position(|w| w == [0xbd, 0x04, 0xef, 0xfe])?; let n = |o: usize| Some(u32::from_le_bytes(v.get(at + o..at + o + 4)?.try_into().ok()?) as u64); Some(n(8)? << 32 | n(12)?) }
fn version_said(t: &str) -> Option<u64> { let v: Vec<u64> = t.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?; (!v.is_empty()).then(|| (0..4).fold(0, |a, i| a << 16 | v.get(i).copied().unwrap_or(0) & 0xffff)) }
/// Whether the one that's there stays: it's newer, or somebody changed it since it was put there.
fn stays(p: &Path, new: &str) -> bool {
    let Ok(m) = p.symlink_metadata() else { return false };
    if m.is_dir() { return false }
    match (version_of(p), version_said(new)) { (Some(a), Some(b)) => a > b, (Some(_), None) => true, (None, Some(_)) => false, _ => match (m.created(), m.modified()) { (Ok(c), Ok(w)) => w.duration_since(c).is_ok_and(|d| d.as_secs() > 2), _ => false } }
}

impl Work {
    pub fn new(told: Option<Box<dyn Fn(Told) + Send>>) -> Work { Work { undo: Vec::new(), later: Vec::new(), told, kept: 0, gone: Vec::new(), part: 0, of: 0, said: 0 } }
    pub fn called_off(&self) -> bool { super::STOP.load(SeqCst) }
    fn tell(&mut self, what: &str, more: u64) {
        self.part += more;
        // (a hundred times over the whole way is enough)
        let now = self.part * 200 / self.of.max(1);
        if now != self.said || more == 0 { self.said = now; if let Some(t) = &self.told { t(Told { what: what.into(), part: self.part, of: self.of }); } }
    }

    // ---- files, with what was there kept
    fn dir(&mut self, d: &Path) -> io::Result<()> {
        if d.is_dir() { return Ok(()) }
        if let Some(up) = d.parent() { self.dir(up)?; }
        match fs::create_dir(d) { Ok(()) => { self.undo.push(Undo::Dir(d.into())); Ok(()) } Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()), Err(e) => Err(e) }
    }
    /// Puts what's there aside. Nothing there is fine.
    fn aside(&mut self, p: &Path) -> io::Result<()> {
        if p.symlink_metadata().is_err() { return Ok(()) }
        let d = path::real("C:\\Config.Msi");
        fs::create_dir_all(&d)?;
        let to = loop { self.kept += 1; let t = d.join(format!("{}-{}.rbf", std::process::id(), self.kept)); if t.symlink_metadata().is_err() { break t } };
        if fs::rename(p, &to).is_err() { fs::copy(p, &to)?; fs::remove_file(p)?; }
        self.undo.push(Undo::Was(p.into(), to));
        Ok(())
    }
    fn fresh(&mut self, p: &Path) -> io::Result<fs::File> {
        if let Some(d) = p.parent() { self.dir(d)?; }
        self.aside(p)?;
        let f = fs::OpenOptions::new().write(true).create_new(true).open(p)?;
        self.undo.push(Undo::Made(p.into()));
        Ok(f)
    }
    fn put(&mut self, to: &str, b: &[u8]) -> Done { let p = path::real(to); self.fresh(&p).and_then(|mut f| io::Write::write_all(&mut f, b)).map_err(|e| why(&e, &called(to))) }
    fn dir_off(&mut self, d: &str) {
        // (never one of Windows' own, which other programs have as well)
        let low = d.trim_end_matches('\\').to_lowercase();
        if low.matches('\\').count() < 2 || ["\\start menu", "\\programs", "\\startup", "\\desktop", "\\common files", "\\roaming", "\\local", "\\temp", "\\documents", "\\system32", "\\syswow64", "\\fonts", "\\installer"].iter().any(|e| low.ends_with(e)) { return }
        let p = path::real(d);
        if fs::remove_dir(&p).is_ok() { self.undo.push(Undo::DirOff(p)); if let Some((up, _)) = d.trim_end_matches('\\').rsplit_once('\\') { self.dir_off(up); } }
    }

    // ---- the registry: what was there is looked at first
    fn reg(&mut self, all: Vec<Do>) -> Done {
        let (mut undo, mut seen): (Vec<Do>, BTreeMap<String, bool>) = (Vec::new(), BTreeMap::new());
        let mut texts = Vec::new();
        for d in &all {
            match d {
                Do::Make(k) | Do::Put(k, ..) => {
                    // (the first key on the way that isn't there goes again with everything in it)
                    let mut at = k.len();
                    let mut new = None;
                    loop { let p = &k[..at]; if !p.contains('\\') || *seen.entry(p.to_lowercase()).or_insert_with(|| registry::key_at(p).is_some()) { break } new = Some(p.to_string()); at = p.rfind('\\').unwrap_or(0); }
                    if let Some(n) = new { let mut p = k.as_str(); loop { seen.insert(p.to_lowercase(), true); if p.len() <= n.len() { break } p = &p[..p.rfind('\\').unwrap_or(0)]; } undo.push(Do::DropKey(n)); } else if let Do::Put(_, n, ..) = d { undo.push(match registry::key_at(k).and_then(|x| x.1.into_iter().find(|v| v.0.eq_ignore_ascii_case(n))) { Some(v) => Do::Put(k.clone(), v.0, v.1, v.2), None => Do::Drop(k.clone(), n.clone()) }); }
                }
                Do::Drop(k, n) => if let Some(v) = registry::key_at(k).and_then(|x| x.1.into_iter().find(|v| v.0.eq_ignore_ascii_case(n))) { undo.push(Do::Put(k.clone(), v.0, v.1, v.2)); },
                Do::DropKey(k) => if let Some(t) = registry::written(k) { texts.push(t); seen.clear(); },
            }
        }
        let r = registry::do_all(all);
        if r != 0 { return Err(Fail { code: FAILED, said: format!("The registry couldn’t be written: {}", k32::words(r)) }) }
        undo.reverse();
        self.undo.extend(texts.into_iter().map(Undo::Text));
        self.undo.push(Undo::Reg(undo));
        Ok(())
    }
    fn key_off(&mut self, k: &str) -> Done {
        let mut k = k.to_string();
        // (HKEY_LOCAL_MACHINE\Software and what's right under it stay)
        while k.matches('\\').count() >= 2 && registry::key_at(&k).is_some_and(|x| x.1.is_empty() && x.2.is_empty()) { self.reg(vec![Do::DropKey(k.clone())])?; k.truncate(k.rfind('\\').unwrap_or(0)); }
        Ok(())
    }

    /// Does all of them.
    pub fn run(&mut self, s: &mut Session, ops: Vec<Op>) -> Done {
        // (how big the files are says how far it is; everything else counts a little)
        self.of += ops.iter().map(|o| match o { Op::Files { list, .. } => list.iter().map(|f| f.3.max(0) as u64 + 2000).sum(), _ => 2000 }).sum::<u64>();
        let mut regs: Vec<Do> = Vec::new();
        for o in ops {
            if self.called_off() { return Err(Fail { code: OFF, said: String::new() }) }
            // (the registry is written once for many values, not once for each)
            if let Op::Reg(d) = o { regs.push(d); self.part += 2000; continue }
            if !regs.is_empty() { self.reg(std::mem::take(&mut regs))?; }
            self.one(s, o)?;
        }
        if !regs.is_empty() { self.reg(regs)?; }
        self.tell("", 0);
        Ok(())
    }
    fn one(&mut self, s: &mut Session, o: Op) -> Done {
        if !matches!(o, Op::Files { .. }) { self.tell("", 2000); }
        match o {
            Op::Reg(d) => self.reg(vec![d])?,
            Op::Folder(d) => self.dir(&path::real(&d)).map_err(|e| why(&e, &called(&d)))?,
            Op::FolderOff(d) => self.dir_off(&d),
            Op::Files { cab, list } => self.unpack(s, &cab, list)?,
            Op::Copy { from, to, version } => { let p = path::real(&to); if !stays(&p, &version) { self.tell(&called(&to), 0); self.fresh(&p).and_then(|mut f| { let mut i = fs::File::open(&from)?; io::copy(&mut i, &mut f)?; if let Ok(t) = i.metadata().and_then(|m| m.modified()) { f.set_modified(t)?; } Ok(()) }).map_err(|e| why(&e, &called(&to)))?; } }
            Op::Same(a, b, goes) => { let (p, q) = (path::real(&a), path::real(&b)); if p.is_file() && p != q { self.fresh(&q).and_then(|mut f| io::copy(&mut fs::File::open(&p)?, &mut f)).map_err(|e| why(&e, &called(&b)))?; if goes { self.aside(&p).map_err(|e| why(&e, &called(&a)))?; } } }
            Op::FileOff(f) => { let p = path::real(&f); if !p.is_dir() { self.aside(&p).map_err(|e| why(&e, &called(&f)))?; } }
            Op::FilesOff(d, n) => for e in fs::read_dir(path::real(&d)).into_iter().flatten().flatten() { let f = e.file_name().to_string_lossy().into_owned(); if file::fits(&f, &n) && !e.path().is_dir() { self.aside(&e.path()).map_err(|e| why(&e, &f))?; } },
            Op::Put(to, b) => self.put(&to, &b)?,
            Op::Small(n, to) => match s.db.small_all(&n) { Some(b) => self.put(&to, &b)?, None => super::log(&format!("there's no {n} in it")) },
            Op::RegMore(k, n, before, all) => {
                let had: Vec<String> = registry::key_at(&k).and_then(|x| x.1.into_iter().find(|v| v.0.eq_ignore_ascii_case(&n))).map(|v| String::from_utf16_lossy(&v.2.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).split('\0').filter(|t| !t.is_empty()).map(String::from).collect()).unwrap_or_default();
                let all = if before { [all, had].concat() } else { [had, all].concat() };
                let d = all.iter().flat_map(|t| wide(t)).chain([0, 0]).collect();
                self.reg(vec![Do::Put(k, n, 7, d)])?;
            }
            Op::KeyOff(k) => self.key_off(&k)?,
            Op::Env { key, name, value, off, only_new } => if let Some(d) = environment(&key, &name, &value, off, only_new) { self.reg(vec![d])?; },
            Op::Ini { file, section, key, value, only_new } => {
                let (had, there) = (said::profile(Some(section.clone()), Some(key.clone()), "\u{1}", &file).0, path::real(&file).is_file());
                let had = (had != "\u{1}").then_some(had);
                if value.is_none() && !there || only_new && had.is_some() { return Ok(()) }
                if let Some(d) = path::real(&file).parent() { self.dir(d).map_err(|e| why(&e, &called(&file)))?; }
                if !there { self.undo.push(Undo::Made(path::real(&file))); }
                if said::write(&section, Some(key.clone()), value, &file) == 0 { return super::fail(format!("{} couldn’t be written.", called(&file))) }
                self.undo.push(Undo::Ini(file, section, key, had));
            }
            Op::Register(dll, on) => { self.tell(&called(&dll), 0); let r = own::register(s, &dll, on); if let Err(e) = r { if on { return Err(e) } super::log(&e.said); } }
            Op::Own(c) => match c.when {
                own::When::Back => self.undo.push(Undo::Own(c)),
                own::When::End => self.later.push(*c),
                own::When::Now => { super::log(&format!("{} (in its place)", c.name)); c.run(s)?; }
            },
            Op::Keep => {
                let k = s.to_keep();
                let d = super::Kept::place(&k.code);
                self.dir(&super::rooms()).and_then(|_| { let had = d.join("installed.json"); self.aside(&had)?; if !s.file.is_dir() { let t = d.join("tables.json"); self.aside(&t)?; } self.dir(&d)?; if !s.file.is_dir() { s.db.keep(&d)?; for f in [d.join("tables.json"), d.join("small")] { self.undo.push(Undo::Made(f)); } } self.undo.push(Undo::Made(had)); k.save() }).map_err(|e| why(&e, "What was installed"))?;
            }
            Op::Forget(code) => { let d = super::Kept::place(&code); self.aside(&d.join("installed.json")).map_err(|e| why(&e, "What’s installed"))?; self.gone.push(d); }
        }
        Ok(())
    }
    fn unpack(&mut self, s: &mut Session, name: &str, list: Vec<(String, String, String, i64)>) -> Done {
        let mut wanted: BTreeMap<String, (String, String)> = list.into_iter().map(|f| (f.0, (f.1, f.2))).collect();
        let outside = (!name.starts_with('#')).then(|| s.beside().join(name));
        let mut r: Box<dyn io::Read + '_> = match &outside {
            Some(f) => Box::new(io::BufReader::with_capacity(1 << 18, fs::File::open(path::real(&path::show(f))).map_err(|_| Fail { code: FAILED, said: format!("“{name}” is missing beside this installer. The whole folder it came in is needed.") })?)),
            None => s.db.small(&name[1..]).ok_or_else(|| Fail { code: FAILED, said: "The files in this installer aren’t there: it’s damaged, or wasn’t downloaded whole.".into() })?,
        };
        let me = std::cell::RefCell::new(self);
        let off = std::cell::Cell::new(false);
        let (mut left, mut bad) = (wanted.len(), None);
        let done = cab::read(&mut *r, |f| {
            if me.borrow().called_off() { off.set(true); return Err(io::ErrorKind::Interrupted.into()) }
            let Some((to, v)) = wanted.remove(&f.name) else { return Ok(None) };
            left -= 1;
            let (p, mut me) = (path::real(&to), me.borrow_mut());
            me.tell(&called(&to), f.size as u64 + 2000);
            if stays(&p, &v) { super::log(&format!("{to} stays as it is")); return Ok(None) }
            me.fresh(&p).map(|o| Some(io::BufWriter::with_capacity(1 << 17, o))).inspect_err(|e| bad = Some(why(e, &called(&to))))
        }, |f, w: io::BufWriter<fs::File>| { let o = w.into_inner().map_err(|e| e.into_error())?; if f.when > 0 { o.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(f.when as u64))?; } Ok(()) });
        if off.get() { return Err(Fail { code: OFF, said: String::new() }) }
        if let Some(b) = bad { return Err(b) }
        done.map_err(|e| if e.kind() == io::ErrorKind::Unsupported { Fail { code: FAILED, said: format!("This installer needs something Brackhorn doesn't have yet: {e}") } } else if matches!(e.raw_os_error(), Some(_)) { why(&e, "Its files") } else { Fail { code: FAILED, said: format!("The files in this installer can’t be read ({e}). Downloading it again can help.") } })?;
        if left > 0 { return super::fail("This installer is damaged: some of its files aren’t in it.") }
        Ok(())
    }

    /// It's all done: what was kept for going back goes.
    pub fn keep(&mut self) {
        for c in std::mem::take(&mut self.later) { if let Err(e) = c.alone() { super::log(&e.said); } }
        for u in std::mem::take(&mut self.undo) { if let Undo::Was(_, old) = u { let _ = fs::remove_file(old); } }
        let _ = fs::remove_dir(path::real("C:\\Config.Msi"));
        for d in std::mem::take(&mut self.gone) { let _ = fs::remove_dir_all(d); }
    }
    /// Everything back, the last thing first.
    pub fn undo(&mut self, _s: &mut Session) {
        let n = self.undo.len() as u64;
        (self.part, self.of) = (0, n.max(1));
        for u in std::mem::take(&mut self.undo).into_iter().rev() {
            self.tell("\u{1}", 1);
            let r = match u {
                Undo::Made(p) => if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) },
                Undo::Was(p, old) => fs::rename(&old, &p).or_else(|_| fs::copy(&old, &p).and_then(|_| fs::remove_file(&old))),
                Undo::Dir(d) => fs::remove_dir(&d),
                Undo::DirOff(d) => fs::create_dir_all(&d),
                Undo::Reg(d) => { registry::do_all(d); Ok(()) }
                Undo::Text(t) => { registry::take_in(&t); Ok(()) }
                Undo::Ini(f, s, k, v) => { if path::real(&f).is_file() { said::write(&s, Some(k), v, &f); } Ok(()) }
                Undo::Own(c) => { super::log(&format!("{} (going back)", c.name)); if let Err(e) = c.alone() { super::log(&e.said); } Ok(()) }
            };
            if let Err(e) = r { if e.kind() != io::ErrorKind::NotFound { super::log(&format!("going back: {e}")); } }
        }
        let _ = fs::remove_dir(path::real("C:\\Config.Msi"));
        self.gone.clear();
        self.later.clear();
    }
}

/// What becomes of a name in the surroundings. "\0;C:\x" puts it behind what's there, "C:\x;\0" before.
fn environment(key: &str, name: &str, v: &str, off: bool, only_new: bool) -> Option<Do> {
    let had = registry::key_at(key).and_then(|x| x.1.into_iter().find(|v| v.0.eq_ignore_ascii_case(name))).map(|v| (v.1, String::from_utf16_lossy(&v.2.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').to_string()));
    changed(had.as_ref().map(|h| h.1.as_str()), v, off, only_new).map(|r| match r { Some(t) => { let kind = if t.contains('%') || had.as_ref().is_some_and(|h| h.0 == 2) { 2 } else { 1 }; Do::Put(key.into(), name.into(), kind, wide(&t)) } None => Do::Drop(key.into(), name.into()) })
}
/// None: nothing changes. Some(None): it goes.
fn changed(had: Option<&str>, v: &str, off: bool, only_new: bool) -> Option<Option<String>> {
    let mine: String = v.replace('\0', "").trim_matches(';').into();
    let (list, h) = (v.contains('\0'), had.unwrap_or(""));
    let others = || h.split(';').filter(|p| !p.is_empty() && !p.trim_end_matches('\\').eq_ignore_ascii_case(mine.trim_end_matches('\\'))).collect::<Vec<_>>().join(";");
    if off { had?; if list || h.split(';').any(|p| p.eq_ignore_ascii_case(&mine)) && h.contains(';') { let o = others(); return (o != h).then(|| (!o.is_empty()).then_some(o)) } return (mine.is_empty() || h.eq_ignore_ascii_case(&mine)).then_some(None) }
    if only_new && had.is_some() { return None }
    if !list { return (had != Some(v)).then(|| (!v.is_empty()).then(|| v.to_string())) }
    if h.split(';').any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(mine.trim_end_matches('\\'))) { return None }
    Some(Some(if h.is_empty() { mine } else if v.starts_with('\0') { format!("{};{mine}", h.trim_end_matches(';')) } else { format!("{mine};{h}") }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_gets_one_more_and_loses_it_again() {
        let s = |t: &str| Some(Some(t.to_string()));
        for (had, v, off, new, r) in [
            (Some("C:\\a"), "\0;C:\\b", false, false, s("C:\\a;C:\\b")), (Some("C:\\a;"), "\0;C:\\b", false, false, s("C:\\a;C:\\b")), (Some("C:\\a"), "C:\\b;\0", false, false, s("C:\\b;C:\\a")), (None, "\0;C:\\b", false, false, s("C:\\b")), (Some("C:\\B\\;C:\\a"), "\0;C:\\b", false, false, None),
            (Some("C:\\a;C:\\b"), "\0;C:\\b", true, false, s("C:\\a")), (Some("C:\\b"), "\0;C:\\b", true, false, Some(None)), (Some("C:\\a"), "\0;C:\\b", true, false, None), (None, "\0;C:\\b", true, false, None),
            (None, "1", false, false, s("1")), (Some("0"), "1", false, false, s("1")), (Some("0"), "1", false, true, None), (Some("1"), "1", true, false, Some(None)), (Some("2"), "1", true, false, None), (Some("2"), "", true, false, Some(None)),
        ] { assert_eq!(changed(had, v, off, new), r, "{had:?} {v:?} {off}"); }
    }
    #[test]
    fn versions_of_files() { assert!(version_said("24.9.0.0") == Some(24 << 48 | 9 << 32) && version_said("1033").is_some() && version_said("other_file").is_none() && version("1.2") == [1, 2, 0]); }
}
