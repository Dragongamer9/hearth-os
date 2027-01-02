//! Installers that are a database (.msi), and what Windows runs them with (msiexec). Our own, from Microsoft's pages on Windows Installer: the tables are
//! read (`db.rs`), the steps in them are gone through in their order, and what each standard step says is to be done is written down first (`steps.rs`) and
//! then done in one go that can be undone (`work.rs`). Steps of the maker's own are programs and .dlls that are run (`own.rs`, and for what such a .dll asks
//! of the installer `api.rs`).
//!
//! The maker's own pages of windows aren't shown: one page of ours says what it is, shows its licence and asks (`ask.rs`), and the rest goes by what the
//! installer does when it's run without anybody there. What it put where is kept in C:\Windows\Installer\{its id}, for taking it off again.

pub mod api;
mod ask;
mod cab;
mod db;
pub mod own;
mod says;
mod steps;
mod work;

use std::{collections::{BTreeMap, BTreeSet}, os::fd::AsRawFd, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::SeqCst}};

use serde_json::{json, Value};

use crate::{access, k32, last, path, run};
pub use db::{Db, Row, Sql, Table, Val};

pub const PLACE: &str = "C:\\Windows\\System32\\msiexec.exe";
/// Windows' numbers for how it went (winerror.h's, as its page "MsiExec.exe and InstMsi.exe Error Messages" lists them).
pub const OFF: u32 = 1602; pub const FAILED: u32 = 1603; pub const UNKNOWN: u32 = 1605; pub const BUSY: u32 = 1618; pub const NOT_OPENED: u32 = 1619; pub const NOT_READ: u32 = 1620; pub const LINE: u32 = 1639; pub const RESTART: u32 = 3010;
/// What a component or a feature is (INSTALLSTATE).
pub const NOTHING: i32 = -1; pub const ABSENT: i32 = 2; pub const HERE: i32 = 3;

pub fn is_package(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) }

/// Why it didn't go on: Windows' number, and the words for the person.
#[derive(Clone, PartialEq, Debug)]
pub struct Fail { pub code: u32, pub said: String }
pub fn fail<T>(said: impl Into<String>) -> Result<T, Fail> { Err(Fail { code: FAILED, said: said.into() }) }
pub type Done = Result<(), Fail>;
pub fn log(t: &str) { if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("msi: {t}"); } }

/// A name as the tables have it: the short one, a |, and the long one.
pub fn long(n: &str) -> &str { n.split_once('|').map_or(n, |x| x.1) }
fn folder(t: &str) -> String { if t.is_empty() || t.ends_with('\\') { t.into() } else { format!("{t}\\") } }

// ---- what's installed here
/// What was written down about a program when it was put in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept { pub code: String, pub name: String, pub version: String, pub upgrade: String, pub language: i32, pub source: String, pub feats: BTreeSet<String>, /// each component's own id, and the file or folder that says it's there
    pub comps: BTreeMap<String, (String, String)>, pub props: BTreeMap<String, String>, pub dirs: BTreeMap<String, String> }
pub fn rooms() -> PathBuf { path::real("C:\\Windows\\Installer") }
fn good(code: &str) -> bool { code.len() == 38 && code.starts_with('{') && code.ends_with('}') && code[1..37].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') }
impl Kept {
    pub fn place(code: &str) -> PathBuf { rooms().join(code.to_uppercase()) }
    pub fn load(code: &str) -> Option<Kept> {
        if !good(code) { return None }
        let v: Value = serde_json::from_slice(&std::fs::read(Kept::place(code).join("installed.json")).ok()?).ok()?;
        let t = |n: &str| v[n].as_str().unwrap_or("").to_string();
        let map = |n: &str| v[n].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect();
        Some(Kept { code: t("code"), name: t("name"), version: t("version"), upgrade: t("upgrade"), language: v["language"].as_i64().unwrap_or(0) as i32, source: t("source"), feats: v["features"].as_array().into_iter().flatten().filter_map(|f| Some(f.as_str()?.to_string())).collect(), comps: v["components"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), (v[0].as_str().unwrap_or("").into(), v[1].as_str().unwrap_or("").into()))).collect(), props: map("properties"), dirs: map("folders") })
    }
    pub fn save(&self) -> std::io::Result<()> {
        let v = json!({ "code": self.code, "name": self.name, "version": self.version, "upgrade": self.upgrade, "language": self.language, "source": self.source, "features": self.feats, "components": self.comps.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1]))).collect::<serde_json::Map<_, _>>(), "properties": self.props, "folders": self.dirs });
        db::whole(&Kept::place(&self.code).join("installed.json"), serde_json::to_string_pretty(&v)?.as_bytes())
    }
    pub fn all() -> Vec<Kept> { let mut v: Vec<Kept> = std::fs::read_dir(rooms()).into_iter().flatten().flatten().filter_map(|e| Kept::load(&e.file_name().to_string_lossy())).collect(); v.sort_by(|a, b| a.code.cmp(&b.code)); v }
}
/// Versions are told apart by their first three numbers.
pub fn version(t: &str) -> [u32; 3] { let mut v = t.split('.').map(|n| n.trim().parse().unwrap_or(0)); [v.next().unwrap_or(0), v.next().unwrap_or(0), v.next().unwrap_or(0)] }

// ---- one installer that's run
pub struct Session {
    pub db: Db,
    pub props: BTreeMap<String, String>,
    /// Where each folder of its is, with a \ at the end; and those somebody said themselves.
    pub dirs: BTreeMap<String, String>,
    pub fixed: BTreeMap<String, String>,
    /// Each feature and each component: what it was, and what it's to be (NOTHING: it stays as it is).
    pub feats: BTreeMap<String, (i32, i32)>,
    pub comps: BTreeMap<String, (i32, i32)>,
    pub kept: Option<Kept>,
    /// Where it's read from, and the folder its loose files are in.
    pub file: PathBuf,
    pub ops: Vec<work::Op>,
    /// Between InstallInitialize and InstallFinalize, where what changes something is written down first.
    pub script: bool,
    pub restart: bool,
    /// What the person should know at the end: parts that aren't done here.
    pub notes: Vec<String>,
    /// Tables that a .dll of its changed while it ran.
    pub changed: BTreeSet<String>,
    /// Small files of its that are files for as long as it runs.
    pub made: Vec<(String, PathBuf)>,
    /// The properties that were said before anything was worked out.
    pub before: BTreeSet<String>,
}

impl Session {
    pub fn new(file: &Path, db: Db, kept: Option<Kept>, given: &[(String, String)]) -> Session {
        let mut props = usual();
        for r in db.rows("Property") { props.insert(r.t("Property"), r.t("Value")); }
        let mut fixed = BTreeMap::new();
        if let Some(k) = &kept { props.extend(k.props.clone()); fixed.extend(k.dirs.clone()); props.insert("Installed".into(), "00:00:00".into()); props.insert("ProductState".into(), "5".into()); } else { props.insert("ProductState".into(), "-1".into()); }
        for (k, v) in given { if v.is_empty() { props.remove(k); } else { props.insert(k.clone(), v.clone()); } }
        // (2: for everybody when the one who installs may, and that's always so here, unless it's said otherwise)
        if props.get("ALLUSERS").is_some_and(|a| a == "2") { if props.get("MSIINSTALLPERUSER").is_some_and(|p| p == "1") { props.remove("ALLUSERS"); } else { props.insert("ALLUSERS".into(), "1".into()); } }
        let mut s = Session { db, props, dirs: BTreeMap::new(), fixed, feats: BTreeMap::new(), comps: BTreeMap::new(), kept, file: file.into(), ops: Vec::new(), script: false, restart: false, notes: Vec::new(), changed: BTreeSet::new(), made: Vec::new(), before: BTreeSet::new() };
        for (n, v) in s.places() { s.props.entry(n.into()).or_insert(v); }
        s.before = s.props.keys().cloned().collect();
        s
    }
    pub fn p(&self, n: &str) -> String { self.props.get(n).cloned().unwrap_or_default() }
    pub fn has(&self, n: &str) -> bool { self.props.get(n).is_some_and(|v| !v.is_empty()) }
    pub fn code(&self) -> String { self.p("ProductCode") }
    pub fn name(&self) -> String { let n = self.p("ProductName"); if n.is_empty() { self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { n } }

    /// Windows' own folders, as properties.
    fn places(&self) -> Vec<(&'static str, String)> {
        let all = self.has("ALLUSERS");
        let f = |n: u32| last::folder(n, 0).unwrap_or_default();
        let one = |everybody, yours| f(if all { everybody } else { yours });
        vec![("ProgramFilesFolder", "C:\\Program Files (x86)".into()), ("ProgramFiles64Folder", "C:\\Program Files".into()), ("CommonFilesFolder", "C:\\Program Files (x86)\\Common Files".into()), ("CommonFiles64Folder", "C:\\Program Files\\Common Files".into()),
            ("ProgramFiles6432Folder", if self.db.about.wide() { "C:\\Program Files" } else { "C:\\Program Files (x86)" }.into()), ("SystemFolder", "C:\\Windows\\SysWOW64".into()), ("System64Folder", "C:\\Windows\\System32".into()), ("System16Folder", "C:\\Windows\\System".into()), ("WindowsFolder", "C:\\Windows".into()), ("WindowsVolume", "C:".into()),
            ("TempFolder", f(0x1c) + "\\Temp"), ("LocalAppDataFolder", f(0x1c)), ("AppDataFolder", f(0x1a)), ("CommonAppDataFolder", f(0x23)), ("FontsFolder", f(0x14)), ("PersonalFolder", f(5)), ("MyPicturesFolder", f(0x27)), ("ProgramMenuFolder", one(0x17, 2)), ("StartMenuFolder", one(0x16, 0xb)), ("DesktopFolder", one(0x19, 0x10)),
            ("StartupFolder", one(0x17, 2) + "\\Startup"), ("AdminToolsFolder", one(0x17, 2) + "\\Administrative Tools"), ("TemplateFolder", f(0x1a) + "\\Microsoft\\Windows\\Templates"), ("SendToFolder", f(0x1a) + "\\Microsoft\\Windows\\SendTo"), ("FavoritesFolder", f(0x28) + "\\Favorites"), ("ROOTDRIVE", "C:".into())].into_iter().map(|(n, v)| (n, folder(&v))).collect()
    }

    /// What a name between [ ] is.
    pub fn of(&self, n: &str) -> Option<String> {
        if let Some(e) = n.strip_prefix('%') { return k32::env_get(e) }
        if let Some(f) = n.strip_prefix(['#', '!']) { return self.file_path(f) }
        if let Some(c) = n.strip_prefix('$') { return self.comp_dir(c) }
        self.props.get(n).cloned()
    }
    pub fn text(&self, t: &str) -> String { says::text(t, &|n| self.of(n)) }
    /// The same for a place: several texts in one don't belong there.
    pub fn place(&self, t: &str) -> String { self.text(t).replace('\0', "").trim().trim_matches('"').to_string() }
    /// Whether a condition is so.
    pub fn holds(&self, t: &str) -> Result<bool, Fail> {
        let of = |n: &str| {
            let state = |m: &BTreeMap<String, (i32, i32)>, n: &str, to: bool| Some(m.get(n).map_or(NOTHING, |x| if to { x.1 } else { x.0 }).to_string());
            match n.as_bytes().first() { Some(b'$') => state(&self.comps, &n[1..], true), Some(b'?') => state(&self.comps, &n[1..], false), Some(b'&') => state(&self.feats, &n[1..], true), Some(b'!') => state(&self.feats, &n[1..], false), _ => self.of(n) }
        };
        says::holds(t, &of).ok_or_else(|| Fail { code: FAILED, said: format!("Something in this installer can’t be read: {t}") })
    }

    pub fn comp_dir(&self, c: &str) -> Option<String> { self.dirs.get(&self.db.row("Component", "Component", c)?.t("Directory_")).cloned() }
    pub fn file_path(&self, f: &str) -> Option<String> { let r = self.db.row("File", "File", f)?; Some(self.comp_dir(&r.t("Component_"))? + long(&r.t("FileName"))) }
    /// What says a component is there: its file, its place in the registry, or its folder.
    pub fn key_path(&self, c: &str) -> Option<String> { let r = self.db.row("Component", "Component", c)?; let k = r.t("KeyPath"); if k.is_empty() { self.comp_dir(c) } else if r.n("Attributes") & 4 != 0 { Some(format!("registry:{k}")) } else { self.file_path(&k) } }

    // ---- what goes where
    /// Where each folder is: as it's said, or under the one it belongs to.
    pub fn find_dirs(&mut self) {
        let mut up: BTreeMap<String, (String, String)> = BTreeMap::new();
        for r in self.db.rows("Directory") { let d = r.t("DefaultDir"); up.insert(r.t("Directory"), (r.t("Directory_Parent"), long(d.split(':').next().unwrap_or("")).to_string())); }
        fn at(n: &str, up: &BTreeMap<String, (String, String)>, s: &Session, deep: u32) -> String {
            if let Some(d) = s.fixed.get(n) { return d.clone() }
            if let Some(v) = s.props.get(n).filter(|v| !v.is_empty()) { return folder(&path::whole(v)) }
            let Some((p, name)) = up.get(n).filter(|_| deep < 200) else { return folder(&s.p("ROOTDRIVE")) };
            if p.is_empty() || p == n { return folder(&s.p("ROOTDRIVE")) }
            let above = at(p, up, s, deep + 1);
            if name == "." || name.is_empty() { above } else { format!("{above}{name}\\") }
        }
        let all: BTreeMap<String, String> = up.keys().map(|n| (n.clone(), at(n, &up, self, 0))).collect();
        for (n, d) in &all { self.props.insert(n.clone(), d.clone()); }
        self.dirs = all;
    }
    /// A folder somebody decides on later: what's under it goes along.
    pub fn move_dir(&mut self, n: &str, to: &str) -> bool {
        if !self.dirs.contains_key(n) { return false }
        let under: BTreeSet<String> = { let up: BTreeMap<String, String> = self.db.rows("Directory").iter().map(|r| (r.t("Directory"), r.t("Directory_Parent"))).collect(); up.keys().filter(|k| { let mut k: &str = k; for _ in 0..200 { if k == n { return true } match up.get(k) { Some(p) if !p.is_empty() && p != k && !self.fixed.contains_key(k) => k = p, _ => return false } } false }).cloned().collect() };
        for u in under { self.props.remove(&u); }
        self.fixed.insert(n.into(), folder(&path::whole(to)));
        self.find_dirs();
        true
    }

    /// Which of its parts come, stay and go.
    pub fn choose(&mut self) -> Done {
        let was: BTreeSet<String> = self.kept.as_ref().map(|k| k.feats.clone()).unwrap_or_default();
        let most = self.p("INSTALLLEVEL").parse().unwrap_or(1).max(1);
        let list = |n: &str| -> Vec<String> { self.p(n).split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect() };
        let (add, off, again) = ([list("ADDLOCAL"), list("ADDSOURCE"), list("ADDDEFAULT")].concat(), list("REMOVE"), list("REINSTALL"));
        let names = |l: &[String], n: &str| l.iter().any(|x| x == n || x.eq_ignore_ascii_case("ALL"));
        let mut all: BTreeMap<String, (String, i32, i32)> = BTreeMap::new();
        for r in self.db.rows("Feature") { all.insert(r.t("Feature"), (r.t("Feature_Parent"), r.n("Level"), r.n("Attributes"))); }
        for r in self.db.rows("Condition") { if self.holds(&r.t("Condition"))? { if let Some(f) = all.get_mut(&r.t("Feature_")) { f.1 = r.n("Level"); } } }
        let first = self.kept.is_none();
        let above = |n: &str| -> Vec<String> { let (mut v, mut n) = (Vec::new(), n.to_string()); while let Some(f) = all.get(&n).filter(|f| !f.0.is_empty() && v.len() < 50) { n = f.0.clone(); v.push(n.clone()); } v };
        let by_level: BTreeSet<&String> = all.iter().filter(|(_, f)| f.1 > 0 && f.1 <= most).map(|(n, _)| n).collect();
        // (one that's asked for brings those it belongs to, and the ones that always come with it)
        let mut asked: BTreeSet<String> = BTreeSet::new();
        for (n, f) in &all { if f.1 > 0 && names(&add, n) { asked.insert(n.clone()); asked.extend(above(n)); } else if first && add.is_empty() && by_level.contains(n) && above(n).iter().all(|p| by_level.contains(p)) { asked.insert(n.clone()); } }
        for _ in 0..50 { let more: Vec<String> = all.iter().filter(|(n, f)| f.2 & 2 != 0 && f.1 > 0 && !asked.contains(*n) && asked.contains(&f.0)).map(|(n, _)| n.clone()).collect(); if more.is_empty() { break } asked.extend(more); }
        let gone = |n: &str| names(&off, n) || above(n).iter().any(|p| names(&off, p));
        let feats: BTreeMap<String, (i32, i32)> = all.keys().map(|n| { let had = was.contains(n); let to = if gone(n) { if had { ABSENT } else { NOTHING } } else if asked.contains(n) && !had || had && names(&again, n) { HERE } else { NOTHING }; (n.clone(), (if had { HERE } else { ABSENT }, to)) }).collect();
        let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in self.db.rows("FeatureComponents") { users.entry(r.t("Component_")).or_default().push(r.t("Feature_")); }
        self.feats = feats;
        // (a component that another program here has as well stays when this one goes)
        let code = self.code();
        let others: BTreeSet<String> = Kept::all().into_iter().filter(|k| !k.code.eq_ignore_ascii_case(&code)).flat_map(|k| k.comps.into_values().map(|c| c.0.to_uppercase())).collect();
        let had = self.kept.as_ref().map(|k| k.comps.clone()).unwrap_or_default();
        let mut comps = BTreeMap::new();
        for r in self.db.rows("Component") {
            let (n, id, how) = (r.t("Component"), r.t("ComponentId"), r.n("Attributes"));
            let of: Vec<(i32, i32)> = users.get(&n).into_iter().flatten().filter_map(|f| self.feats.get(f)).copied().collect();
            let was = had.contains_key(&n);
            let to = if of.iter().any(|f| f.1 == HERE) {
                let there = || self.key_path(&n).is_some_and(|k| match k.strip_prefix("registry:") { Some(k) => self.in_registry(k), None => path::real(&k).exists() });
                if !self.holds(&r.t("Condition"))? || how & 0x80 != 0 && !was && there() { NOTHING } else { HERE }
            } else if was && of.iter().all(|f| f.1 == ABSENT || f.0 != HERE) { if how & 0x10 != 0 || id.is_empty() || others.contains(&id.to_uppercase()) { NOTHING } else { ABSENT } } else { NOTHING };
            comps.insert(n, (if was { HERE } else { ABSENT }, to));
        }
        self.comps = comps;
        Ok(())
    }
    fn in_registry(&self, k: &str) -> bool { let Some(r) = self.db.row("Registry", "Registry", k) else { return false }; let (key, name) = (self.reg_key(r.n("Root"), &r.t("Key")), self.text(&r.t("Name"))); crate::registry::key_at(&key).is_some_and(|x| name.is_empty() || matches!(name.as_str(), "+" | "-" | "*") || x.1.iter().any(|v| v.0.eq_ignore_ascii_case(&name))) }
    pub fn reg_key(&self, root: i32, key: &str) -> String { format!("{}\\{}", match root { 0 => "HKEY_CLASSES_ROOT", 1 => "HKEY_CURRENT_USER", 2 => "HKEY_LOCAL_MACHINE", 3 => "HKEY_USERS", _ => if self.has("ALLUSERS") { "HKEY_LOCAL_MACHINE" } else { "HKEY_CURRENT_USER" } }, self.text(key).trim_matches('\\')) }
    pub fn to(&self, comp: &str) -> i32 { self.comps.get(comp).map_or(NOTHING, |c| c.1) }

    // ---- its steps, one after the other
    pub fn go(&mut self, w: &mut work::Work) -> Done {
        let mut all: Vec<(i32, String, String)> = self.db.rows("InstallExecuteSequence").iter().map(|r| (r.n("Sequence"), r.t("Action"), r.t("Condition"))).filter(|r| r.0 > 0).collect();
        all.sort();
        for (_, name, when) in all {
            if w.called_off() { return Err(Fail { code: OFF, said: String::new() }) }
            if !self.holds(&when)? { continue }
            log(&name);
            self.step(&name, w)?;
        }
        if !self.ops.is_empty() { self.flush(w)?; }
        Ok(())
    }
    pub fn step(&mut self, name: &str, w: &mut work::Work) -> Done {
        if self.standard(name, w)? { return Ok(()) }
        if self.db.row("CustomAction", "Action", name).is_some() { return self.own(name, w) }
        if self.db.row("Dialog", "Dialog", name).is_some() { return Ok(()) }
        fail(format!("This installer wants a step Brackhorn doesn't have yet: {name}"))
    }
    /// What was written down is done.
    pub fn flush(&mut self, w: &mut work::Work) -> Done { let ops = std::mem::take(&mut self.ops); w.run(self, ops) }

    /// What to remember of it, as it is when everything's done.
    pub fn to_keep(&self) -> Kept {
        let mut k = self.kept.clone().unwrap_or_default();
        for (n, f) in &self.feats { if f.1 == HERE { k.feats.insert(n.clone()); } else if f.1 == ABSENT { k.feats.remove(n); } }
        for r in self.db.rows("Component") { let n = r.t("Component"); match self.to(&n) { HERE => { let p = self.key_path(&n).unwrap_or_default(); k.comps.insert(n, (r.t("ComponentId"), p)); } ABSENT => { k.comps.remove(&n); } _ => {} } }
        // (what was said for it then is needed when it goes: where it is, and for whom)
        k.props = self.props.iter().filter(|(n, _)| !n.chars().any(char::is_lowercase) && !matches!(n.as_str(), "REMOVE" | "REINSTALL" | "REINSTALLMODE" | "ADDLOCAL" | "ADDSOURCE" | "ADDDEFAULT" | "ADVERTISE" | "ACTION" | "EXECUTEACTION" | "DATABASE" | "CURRENTDIRECTORY" | "SOURCEDIR") && !n.contains("PASSWORD")).map(|(a, b)| (a.clone(), b.clone())).collect();
        k.dirs = self.dirs.clone();
        (k.code, k.name, k.version, k.upgrade, k.language) = (self.code(), self.name(), self.p("ProductVersion"), self.p("UpgradeCode"), self.p("ProductLanguage").parse().unwrap_or(0));
        if !self.file.is_dir() { k.source = path::show(&self.file); }
        k
    }
}

/// What every installer finds: which Windows it is, whose PC, what it may do.
fn usual() -> BTreeMap<String, String> {
    let user = path::places().user.clone();
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { let now = libc::time(std::ptr::null_mut()); libc::localtime_r(&now, &mut t); }
    let memory = std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| m.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    // (from Windows 8.1 on every one says 603 and 9600 here, as Microsoft's page on VersionNT has it)
    [("VersionNT", "603"), ("VersionNT64", "603"), ("WindowsBuild", "9600"), ("ServicePackLevel", "0"), ("ServicePackLevelMinor", "0"), ("MsiNTProductType", "1"), ("VersionMsi", "5.00"), ("VersionDatabase", "500"), ("Intel", "6"), ("MsiAMD64", "6"), ("Msix64", "6"), ("Privileged", "1"), ("AdminUser", "1"), ("MsiRunningElevated", "1"), ("MsiTrueAdminUser", "1"), ("SystemLanguageID", "1033"), ("UserLanguageID", "1033"), ("ShellAdvtSupport", "1"), ("OLEAdvtSupport", "1"), ("TTCSupport", "1"), ("ColorBits", "32"), ("ScreenX", "1920"), ("ScreenY", "1080"), ("UILevel", "3"), ("ACTION", "INSTALL"), ("EXECUTEACTION", "INSTALL"), ("INSTALLLEVEL", "1")].into_iter().map(|(a, b)| (a.to_string(), b.to_string()))
        .chain([("LogonUser", user.clone()), ("USERNAME", user), ("ComputerName", k32::env_get("COMPUTERNAME").unwrap_or_default()), ("UserSID", access::my_sid()), ("PhysicalMemory", memory.to_string()), ("VirtualMemory", memory.to_string()), ("Date", format!("{}/{}/{}", t.tm_mon + 1, t.tm_mday, t.tm_year + 1900)), ("Time", format!("{}:{:02}:{:02}", t.tm_hour, t.tm_min, t.tm_sec))].map(|(a, b)| (a.to_string(), b))).collect()
}

// ---- msiexec
#[derive(Clone, PartialEq, Debug)]
enum Want { Install(String), Remove(String), Again(String), Help }
/// What the line says: what's wanted, how much is shown (2 nothing, 3 how far it is, 5 everything), and the properties it gives.
type Line = (Want, u32, Vec<(String, String)>);
fn read_line(rest: &str) -> Option<Line> {
    let w = lined(rest)?;
    let (mut want, mut show, mut given) = (None, 5, Vec::new());
    let mut i = 0;
    while i < w.len() {
        let a = &w[i];
        i += 1;
        if let Some(o) = a.strip_prefix(['/', '-']) {
            let low = o.to_lowercase();
            // (what it's about can be the next word, or right behind the letter)
            let mut next = |from: usize| -> Option<String> { let r = o[from..].trim_matches('"').to_string(); if !r.is_empty() { return Some(r) } let n = w.get(i).cloned(); i += 1; n };
            match low.as_str() {
                "quiet" => { show = 2; continue } "passive" => { show = 3; continue } "norestart" | "forcerestart" | "promptrestart" => continue,
                "package" => { want = Some(Want::Install(next(o.len())?)); continue }
                "uninstall" => { want = Some(Want::Remove(next(o.len())?)); continue }
                "help" => { want = Some(Want::Help); continue }
                "log" => { next(o.len())?; continue }
                _ => {}
            }
            match low.chars().next()? {
                'i' => want = Some(Want::Install(next(1)?)),
                'x' => want = Some(Want::Remove(next(1)?)),
                'f' => { let n = low[1..].find(|c: char| !"pomuscedavn".contains(c) || c == '{').unwrap_or(o.len() - 1); want = Some(Want::Again(next(1 + n)?)); }
                'q' => show = match low[1..].trim_end_matches(['+', '-', '!']) { "" | "n" => 2, "b" => 3, _ => 5 },
                'l' => { next(o.len())?; }
                '?' | 'h' => want = Some(Want::Help),
                _ => return None,
            }
        } else if let Some((n, v)) = a.split_once('=') { if n.is_empty() || n.contains(char::is_whitespace) { return None } given.push((n.to_uppercase(), v.into())); } else { return None }
    }
    Some((want?, show, given))
}
/// msiexec takes its line apart its own way: NAME="a ""b"" c", with " twice for one in it.
fn lined(t: &str) -> Option<Vec<String>> {
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut word, mut quoted, mut any, mut i) = (Vec::new(), String::new(), false, false, 0);
    while i < c.len() {
        if c[i] == '"' { if quoted && c.get(i + 1) == Some(&'"') { word.push('"'); i += 1; } else { quoted = !quoted; } any = true; }
        else if c[i].is_whitespace() && !quoted { if any { out.push(std::mem::take(&mut word)); any = false; } }
        else { word.push(c[i]); any = true; }
        i += 1;
    }
    if any { out.push(word); }
    (!quoted).then_some(out)
}

/// Whether somebody asked for it to stop.
pub static STOP: AtomicBool = AtomicBool::new(false);

pub fn exec(rest: &str) -> u32 {
    let Some((want, show, given)) = read_line(rest) else { ask::say("This can’t be installed", "What was said to Windows’ installer isn’t something it knows.", false); return LINE };
    let r = match want { Want::Help => { ask::say("Windows’ installer", "msiexec /i FILE.msi puts a program in, /x takes it off again. /quiet shows nothing, /passive only how far it is.", true); return 0 } w => start(w, show, given) };
    match r {
        Ok(code) => code,
        Err(f) => { if f.code != OFF { eprintln!("{}", f.said); if show > 2 { ask::say("That didn’t work", &f.said, false); } } f.code }
    }
}
fn start(want: Want, show: u32, mut given: Vec<(String, String)>) -> Result<u32, Fail> {
    let _ = std::fs::create_dir_all(rooms());
    // (one at a time, as on Windows)
    let lock = std::fs::File::create(rooms().join("lock"));
    if let Ok(l) = &lock { if unsafe { libc::flock(l.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { return Err(Fail { code: BUSY, said: "Another program is being installed right now. Try again when it’s done.".into() }) } }
    let (what, off, again) = match want { Want::Install(w) => (w, false, false), Want::Remove(w) => (w, true, false), Want::Again(w) => (w, false, true), Want::Help => return Ok(0) };
    let not_here = || Fail { code: UNKNOWN, said: "This program isn’t installed here.".into() };
    let (file, kept) = if good(&what) { let k = Kept::load(&what).ok_or_else(not_here)?; (if off { Kept::place(&what) } else { path::real(&k.source) }, Some(k)) } else { (path::real(&what), None) };
    if !file.exists() { return Err(Fail { code: NOT_OPENED, said: if kept.is_some() { "The file it was installed from isn’t there any more.".into() } else { format!("{} isn’t there.", what.rsplit(['\\', '/']).next().unwrap_or(&what)) } }) }
    let db = Db::open(&file).map_err(|said| Fail { code: NOT_READ, said: { let mut c = said.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str() + ".").unwrap_or_default() } })?;
    let kept = kept.or_else(|| Kept::load(&db.property("ProductCode")));
    if (off || again) && kept.is_none() { return Err(not_here()) }
    let (file, db) = if off { let f = Kept::place(&db.property("ProductCode")); let d = Db::open(&f).map_err(|said| Fail { code: FAILED, said })?; (f, d) } else { (file, db) };
    if off { given.push(("REMOVE".into(), "ALL".into())); }
    if again || kept.is_some() && !given.iter().any(|g| matches!(g.0.as_str(), "REMOVE" | "ADDLOCAL" | "REINSTALL")) { given.push(("REINSTALL".into(), "ALL".into())); }
    given.push(("UILevel".into(), show.min(3).to_string()));
    let mut s = Session::new(&file, db, kept, &given);
    let (name, going) = (s.name(), s.p("REMOVE").eq_ignore_ascii_case("ALL"));
    if show > 3 && !ask::first(&mut s, going) { return Err(Fail { code: OFF, said: String::new() }) }
    let r = ask::meanwhile(&name, going, show > 2, move |told| {
        let mut w = work::Work::new(told);
        let r = s.go(&mut w);
        match r { Ok(()) => { w.keep(); Ok((if s.restart { RESTART } else { 0 }, std::mem::take(&mut s.notes))) } Err(f) => { log(&format!("{} {}", f.code, f.said)); w.undo(&mut s); Err(f) } }
    });
    let (code, notes) = r?;
    for n in &notes { eprintln!("{name}: {n}"); }
    if show > 3 || show == 3 && !notes.is_empty() { ask::say(&format!("{name} is {}", if going { "gone" } else { "installed" }), &notes.join("\n\n"), true); }
    Ok(code)
}

/// What's in an installer that isn't here yet, for `--can`: functions its own .dlls ask for, and steps of a kind that can't be run.
pub fn missing(file: &Path) -> Result<Vec<(String, String)>, String> {
    let mut db = Db::open(file)?;
    let used: BTreeSet<String> = db.rows("InstallExecuteSequence").iter().filter(|r| r.n("Sequence") > 0).map(|r| r.t("Action")).collect();
    let (mut out, mut dlls) = (BTreeSet::new(), BTreeSet::new());
    for n in &used {
        match db.row("CustomAction", "Action", n) {
            Some(r) => match r.n("Type") & 0x3f { 1 => { dlls.insert(r.t("Source")); } 5 | 6 | 21 | 22 | 37 | 38 | 53 | 54 => { out.insert(("msi".into(), format!("script:{n}"))); } _ => {} },
            None => if !steps::KNOWN.contains(&n.as_str()) && db.row("Dialog", "Dialog", n).is_none() { out.insert(("msi".into(), n.clone())); },
        }
    }
    for (i, d) in dlls.into_iter().enumerate() {
        let Some(b) = db.small_all(&format!("Binary.{d}")) else { continue };
        let f = std::env::temp_dir().join(format!("brackhorn-msi-{}-{i}.dll", std::process::id()));
        if std::fs::write(&f, b).is_ok() { if let Ok(m) = crate::pe::missing(&f) { out.extend(m); } }
        let _ = std::fs::remove_file(f);
    }
    Ok(out.into_iter().collect())
}

/// So that a program that looks for it finds it, and a shortcut to it works. (cmd/mod.rs puts it in)
pub fn about() { let _ = run::ABOUT.set(run::About { file: path::real(PLACE), args: vec![PLACE.into()], line: PLACE.into() }); STOP.store(false, SeqCst); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_what_is_wanted() {
        let t = |s: &str| s.to_string();
        for (l, w) in [
            ("/i \"C:\\a b\\x.msi\" /qn INSTALLDIR=\"C:\\My \"\"own\"\" place\\\" A=1", Some((Want::Install(t("C:\\a b\\x.msi")), 2, vec![(t("INSTALLDIR"), t("C:\\My \"own\" place\\")), (t("A"), t("1"))]))),
            ("/X{23170F69-40C1-2702-2409-000001000000}", Some((Want::Remove(t("{23170F69-40C1-2702-2409-000001000000}")), 5, vec![]))),
            ("/x x.msi /passive /norestart /l*v C:\\log.txt", Some((Want::Remove(t("x.msi")), 3, vec![]))),
            ("-package x.msi -quiet", Some((Want::Install(t("x.msi")), 2, vec![]))),
            ("/fa x.msi /qb!", Some((Want::Again(t("x.msi")), 3, vec![]))),
            ("/i", None), ("x.msi", None), ("", None), ("/i \"x", None), ("/z x", None),
        ] { assert_eq!(read_line(l), w, "{l}"); }
    }
    #[test]
    fn versions_and_names() {
        assert!(version("4.38") < version("24.09.00.0") && version("1.2.3.9") == version("1.2.3"));
        assert_eq!((long("7zip|7-Zip"), long("Lang")), ("7-Zip", "Lang"));
        assert!(good("{23170F69-40C1-2702-2409-000001000000}") && !good("{../../../../../../../../../../../../..}") && !good("x"));
    }
}
