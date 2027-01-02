//! The standard steps of an installer, by the page of each ("Standard Actions Reference"). A step changes nothing itself: it says what's to be done, and the
//! list is worked through when the installer comes to InstallFinalize.

use std::path::PathBuf;

use super::{db::Val, folder, long, version, work::{Op, Work}, Done, Fail, Kept, Session, ABSENT, FAILED, HERE};
use crate::{links, path, registry::{self, Do}};

/// Every step there is that we know; the ones without work here are said at the end of `standard`.
pub const KNOWN: &[&str] = &["ADMIN", "ADVERTISE", "AllocateRegistrySpace", "AppSearch", "BindImage", "CCPSearch", "CostFinalize", "CostInitialize", "CreateFolders", "CreateShortcuts", "DeleteServices", "DisableRollback", "DuplicateFiles", "ExecuteAction", "FileCost", "FindRelatedProducts", "ForceReboot", "INSTALL", "InstallExecute", "InstallExecuteAgain", "InstallFiles", "InstallFinalize", "InstallInitialize", "InstallODBC", "InstallServices", "InstallValidate", "InstallSFPCatalogFile", "IsolateComponents", "LaunchConditions", "MigrateFeatureStates", "MoveFiles", "MsiConfigureServices", "MsiPublishAssemblies", "MsiUnpublishAssemblies", "PatchFiles", "ProcessComponents", "PublishComponents", "PublishFeatures", "PublishProduct", "RegisterClassInfo", "RegisterComPlus", "RegisterExtensionInfo", "RegisterFonts", "RegisterMIMEInfo", "RegisterProduct", "RegisterProgIdInfo", "RegisterTypeLibraries", "RegisterUser", "RemoveDuplicateFiles", "RemoveEnvironmentStrings", "RemoveExistingProducts", "RemoveFiles", "RemoveFolders", "RemoveIniValues", "RemoveODBC", "RemoveRegistryValues", "RemoveShortcuts", "ResolveSource", "RMCCPSearch", "ScheduleReboot", "SelfRegModules", "SelfUnregModules", "SEQUENCE", "SetODBCFolders", "StartServices", "StopServices", "UnpublishComponents", "UnpublishFeatures", "UnregisterClassInfo", "UnregisterComPlus", "UnregisterExtensionInfo", "UnregisterFonts", "UnregisterMIMEInfo", "UnregisterProgIdInfo", "UnregisterTypeLibraries", "ValidateProductID", "WriteEnvironmentStrings", "WriteIniValues", "WriteRegistryValues"];

/// A text as the registry keeps it.
pub fn wide(t: &str) -> Vec<u8> { t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
fn several(t: &[&str]) -> Vec<u8> { let mut v: Vec<u8> = t.iter().filter(|t| !t.is_empty()).flat_map(|t| wide(t)).collect(); v.extend([0, 0]); v }
/// A value as the Registry table writes it: what begins with # is a number, bytes or a text with %names% in it; [~] parts several texts.
#[derive(Clone, PartialEq, Debug)]
pub enum Said { Is(u32, Vec<u8>), /// put before (true) or behind what's there
    More(bool, Vec<String>) }
pub fn said(raw: &str, t: &str) -> Said {
    if let Some(x) = t.strip_prefix("#x").or_else(|| t.strip_prefix("#X")) { let x: Vec<u8> = x.bytes().filter(u8::is_ascii_hexdigit).collect(); let x = if x.len() % 2 == 1 { [b"0".to_vec(), x].concat() } else { x }; return Said::Is(3, x.chunks(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()) }
    if let Some(x) = t.strip_prefix("#%") { return Said::Is(2, wide(x)) }
    if let Some(x) = t.strip_prefix("##") { return Said::Is(1, wide(&format!("#{x}"))) }
    if let Some(x) = t.strip_prefix('#') { if let Ok(n) = x.trim().parse::<i64>() { return Said::Is(4, (n as u32).to_le_bytes().into()) } if x.is_empty() { return Said::Is(4, vec![0; 4]) } return Said::Is(1, wide(t)) }
    if raw.contains("[~]") {
        let all: Vec<String> = t.split('\0').filter(|t| !t.is_empty()).map(String::from).collect();
        return match (raw.starts_with("[~]"), raw.ends_with("[~]")) { (true, false) => Said::More(false, all), (false, true) => Said::More(true, all), _ => Said::Is(7, several(&all.iter().map(String::as_str).collect::<Vec<_>>())) };
    }
    Said::Is(1, wide(t))
}
/// What's in the registry, the way a property gets it.
fn back(kind: u32, d: &[u8]) -> String {
    let text = || String::from_utf16_lossy(&d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').to_string();
    match kind { 1 => { let t = text(); if t.starts_with('#') { format!("#{t}") } else { t } } 2 => format!("#%{}", text()), 4 => format!("#{}", d.first_chunk::<4>().map_or(0, |b| u32::from_le_bytes(*b))), 7 => text().replace('\0', "[~]"), _ => format!("#x{}", d.iter().map(|b| format!("{b:02X}")).collect::<String>()) }
}
fn value_at(key: &str, name: &str) -> Option<(u32, Vec<u8>)> { registry::key_at(key)?.1.into_iter().find(|v| v.0.eq_ignore_ascii_case(name)).map(|v| (v.1, v.2)) }

impl Session {
    /// Does a standard step. False: it isn't one.
    pub fn standard(&mut self, name: &str, w: &mut Work) -> Result<bool, Fail> {
        if !KNOWN.contains(&name) { return Ok(false) }
        match name {
            "AppSearch" => self.search(),
            "LaunchConditions" => for r in self.db.rows("LaunchCondition") { if !self.holds(&r.t("Condition"))? { return Err(Fail { code: FAILED, said: self.text(&r.t("Description")) }) } },
            "FindRelatedProducts" => self.related(),
            "CostFinalize" => { self.find_dirs(); self.choose()?; }
            "InstallInitialize" => self.script = true,
            "InstallExecute" | "InstallExecuteAgain" => self.flush(w)?,
            "InstallFinalize" => { self.finish(); self.flush(w)?; self.script = false; }
            "RemoveExistingProducts" => self.replace(w)?,
            "ScheduleReboot" | "ForceReboot" => self.restart = true,
            "CreateFolders" => for r in self.db.rows("CreateFolder") { if self.to(&r.t("Component_")) == HERE { if let Some(d) = self.dirs.get(&r.t("Directory_")) { self.ops.push(Op::Folder(d.clone())); } } },
            "RemoveFolders" => for r in self.db.rows("CreateFolder") { if self.to(&r.t("Component_")) == ABSENT { if let Some(d) = self.dirs.get(&r.t("Directory_")) { self.ops.push(Op::FolderOff(d.clone())); } } },
            "InstallFiles" => self.files()?,
            "RemoveFiles" => self.files_off(),
            "DuplicateFiles" | "RemoveDuplicateFiles" => self.duplicates(name == "DuplicateFiles"),
            "MoveFiles" => self.moves(),
            "WriteRegistryValues" => self.values(),
            "RemoveRegistryValues" => self.values_off(),
            "CreateShortcuts" => self.shortcuts(),
            "RemoveShortcuts" => for r in self.db.rows("Shortcut") { if self.to(&r.t("Component_")) == ABSENT { if let Some(d) = self.dirs.get(&r.t("Directory_")) { self.ops.push(Op::FileOff(format!("{d}{}.lnk", long(&r.t("Name"))))); self.ops.push(Op::FolderOff(d.clone())); } } },
            "WriteEnvironmentStrings" => self.surroundings(true),
            "RemoveEnvironmentStrings" => self.surroundings(false),
            "WriteIniValues" | "RemoveIniValues" => self.ini(name == "WriteIniValues"),
            "RegisterExtensionInfo" | "UnregisterExtensionInfo" => self.endings(name.starts_with('R')),
            "RegisterProgIdInfo" | "UnregisterProgIdInfo" => self.kinds(name.starts_with('R')),
            "RegisterMIMEInfo" | "UnregisterMIMEInfo" => self.mime(name.starts_with('R')),
            "RegisterClassInfo" | "UnregisterClassInfo" => self.classes(name.starts_with('R')),
            "RegisterTypeLibraries" | "UnregisterTypeLibraries" => self.type_libraries(name.starts_with('R')),
            "RegisterFonts" | "UnregisterFonts" => self.fonts(name.starts_with('R')),
            "SelfRegModules" | "SelfUnregModules" => { let on = name == "SelfRegModules"; for r in self.db.rows("SelfReg") { let Some(f) = self.db.row("File", "File", &r.t("File_")) else { continue }; if self.to(&f.t("Component_")) == if on { HERE } else { ABSENT } { if let Some(p) = self.file_path(&r.t("File_")) { self.ops.push(Op::Register(p, on)); } } } }
            "RegisterProduct" => self.listed(),
            // What Windows has for these isn't here: it's said, and the rest goes on.
            "InstallServices" => { let all: Vec<String> = self.db.rows("ServiceInstall").iter().filter(|r| self.to(&r.t("Component_")) == HERE).map(|r| { let (a, b) = (self.text(&r.t("DisplayName")), self.text(&r.t("Name"))); if a.is_empty() { b } else { a } }).collect(); if !all.is_empty() { self.notes.push(format!("A part of it that runs by itself in the background on Windows doesn’t run here yet: {}.", all.join(", "))); } }
            "InstallODBC" => if ["ODBCDriver", "ODBCDataSource"].iter().any(|t| self.db.rows(t).iter().any(|r| self.to(&r.t("Component_")) == HERE)) { self.notes.push("It brings a way to reach databases (ODBC) that other programs can’t use here yet.".into()); },
            "MsiPublishAssemblies" => if self.db.rows("MsiAssembly").iter().any(|r| self.to(&r.t("Component_")) == HERE && r.t("File_Application").is_empty()) { self.notes.push("It brings parts for .NET that are shared between programs, which aren’t shared here yet.".into()); },
            _ => {}
        }
        Ok(true)
    }

    // ---- looking around
    fn search(&mut self) {
        let mut found: Vec<(String, String)> = Vec::new();
        for r in self.db.rows("AppSearch") { let p = r.t("Property"); if found.iter().any(|f| f.0 == p) { continue } if let Some(v) = self.look_for(&r.t("Signature_"), 0) { found.push((p, v)); } }
        for (p, v) in found { self.props.insert(p, v); }
    }
    fn look_for(&self, sign: &str, deep: u32) -> Option<String> {
        if deep > 20 { return None }
        let file = self.db.row("Signature", "Signature", sign);
        // (what was found is a folder or a file, and it counts only when it's there)
        let there = |v: &str, kind: i32| -> Option<String> {
            let v = v.trim_matches('"');
            if v.is_empty() { return None }
            match &file {
                Some(f) => { let p = path::real(v); let n = long(&f.t("FileName")).to_string(); if p.is_file() { if kind == 1 { return Some(v.into()) } return (path::show(&p).rsplit('\\').next()?.eq_ignore_ascii_case(&n)).then(|| v.into()) } let at = folder(v) + &n; path::real(&at).is_file().then_some(at) }
                None => if kind == 1 { path::real(v).is_file().then(|| v.into()) } else { path::real(v).is_dir().then(|| folder(v)) },
            }
        };
        if let Some(r) = self.db.row("RegLocator", "Signature_", sign) {
            let (kind, v) = value_at(&self.reg_key(r.n("Root"), &r.t("Key")), &self.text(&r.t("Name")))?;
            let how = r.int("Type").unwrap_or(1) & 15;
            let v = back(kind, &v);
            if how == 2 { return (!v.is_empty()).then_some(v) }
            return there(&crate::k32::expanded(v.strip_prefix("#%").unwrap_or(&v)), how);
        }
        if let Some(r) = self.db.row("CompLocator", "Signature_", sign) {
            let id = r.t("ComponentId");
            let k = Kept::all().into_iter().find_map(|k| k.comps.into_values().find(|c| c.0.eq_ignore_ascii_case(&id)))?.1;
            let how = r.int("Type").unwrap_or(1);
            return if how == 0 { there(k.rsplit_once('\\').map_or(&k, |x| x.0), 0) } else { there(&k, 1) };
        }
        if let Some(r) = self.db.row("IniLocator", "Signature_", sign) {
            let v = crate::said::profile(Some(self.text(&r.t("Section"))), Some(self.text(&r.t("Key"))), "", &format!("C:\\Windows\\{}", long(&r.t("FileName")))).0;
            let v = match r.n("Field") { 0 => v, n => v.split(',').nth(n as usize - 1).unwrap_or("").trim().into() };
            return match r.int("Type").unwrap_or(1) { 2 => (!v.is_empty()).then_some(v), k => there(&v, k) };
        }
        let r = self.db.row("DrLocator", "Signature_", sign)?;
        let (up, p) = (r.t("Parent"), self.place(&r.t("Path")));
        let at = if up.is_empty() { p } else { let u = self.look_for(&up, deep + 1)?; format!("{}{p}", folder(u.rsplit_once('\\').filter(|_| !u.ends_with('\\')).map_or(u.as_str(), |x| x.0))) };
        let at = if at.is_empty() { "C:\\".into() } else { folder(&at) };
        let Some(f) = file else { return path::real(&at).is_dir().then_some(at) };
        let n = long(&f.t("FileName")).to_lowercase();
        fn under(d: &std::path::Path, n: &str, deep: i32) -> Option<PathBuf> { let all: Vec<_> = std::fs::read_dir(d).ok()?.flatten().collect(); all.iter().find(|e| e.file_name().to_string_lossy().to_lowercase() == n && e.path().is_file()).map(|e| e.path()).or_else(|| if deep <= 0 { None } else { all.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).find_map(|e| under(&e.path(), n, deep - 1)) }) }
        under(&path::real(&at), &n, r.n("Depth")).map(|p| path::show(&p))
    }
    /// Other versions of it that are here already.
    fn related(&mut self) {
        if self.kept.is_some() { return }
        let (mut found, all, me): (Vec<(String, String)>, _, _) = (Vec::new(), Kept::all(), self.code());
        for r in self.db.rows("Upgrade") {
            let (code, low, high, how) = (r.t("UpgradeCode"), r.t("VersionMin"), r.t("VersionMax"), r.n("Attributes"));
            for k in &all {
                if !k.upgrade.eq_ignore_ascii_case(&code) || k.code.eq_ignore_ascii_case(&me) { continue }
                let v = version(&k.version);
                if !low.is_empty() && !(v > version(&low) || how & 0x100 != 0 && v == version(&low)) || !high.is_empty() && !(v < version(&high) || how & 0x200 != 0 && v == version(&high)) { continue }
                let langs = self.text(&r.t("Language"));
                if !langs.is_empty() && langs.split(',').any(|l| l.trim().parse() == Ok(k.language)) == (how & 0x400 != 0) { continue }
                found.push((r.t("ActionProperty"), k.code.clone()));
            }
        }
        for (p, c) in found { let v = self.props.entry(p).or_default(); if !v.contains(&c) { if !v.is_empty() { v.push(';'); } v.push_str(&c); } }
    }
    /// They're taken off. What goes wrong later brings them back.
    fn replace(&mut self, w: &mut Work) -> Done {
        if self.kept.is_some() { return Ok(()) }
        let mut all: Vec<String> = Vec::new();
        for r in self.db.rows("Upgrade") { if r.n("Attributes") & 2 == 0 { for c in self.p(&r.t("ActionProperty")).split(';').filter(|c| !c.is_empty()) { if !all.iter().any(|a| a == c) { all.push(c.into()); } } } }
        if !self.ops.is_empty() { self.flush(w)?; }
        for c in all {
            let Some(k) = Kept::load(&c) else { continue };
            super::log(&format!("takes off {} {}", k.name, k.version));
            let f = Kept::place(&c);
            let db = super::Db::open(&f).map_err(|said| Fail { code: FAILED, said })?;
            let mut s = Session::new(&f, db, Some(k), &[("REMOVE".into(), "ALL".into()), ("UPGRADINGPRODUCTCODE".into(), self.code()), ("UILevel".into(), "2".into())]);
            s.go(w)?;
        }
        Ok(())
    }

    // ---- files
    /// Where a file is before it's installed, when it isn't packed: in folders like the ones it goes to, beside the installer.
    fn loose(&self, comp: &str, name: &str) -> PathBuf {
        let mut at = Vec::new();
        let mut d = self.db.row("Component", "Component", comp).map(|r| r.t("Directory_")).unwrap_or_default();
        for _ in 0..100 { let Some(r) = self.db.row("Directory", "Directory", &d) else { break }; let (n, up) = (r.t("DefaultDir"), r.t("Directory_Parent")); if up.is_empty() || up == d { break } at.push(long(n.rsplit(':').next().unwrap_or("")).to_string()); d = up; }
        at.iter().rev().filter(|n| *n != "." && !n.is_empty()).fold(self.beside(), |p, n| { let e = p.join(n); if e.exists() { e } else { find(&p, n).unwrap_or(e) } }).join(name)
    }
    pub fn beside(&self) -> PathBuf { self.file.parent().unwrap_or(std::path::Path::new("/")).into() }
    fn files(&mut self) -> Done {
        let packed = self.db.about.words & 2 != 0;
        let mut media: Vec<(i32, String)> = self.db.rows("Media").iter().map(|r| (r.n("LastSequence"), r.t("Cabinet"))).collect();
        media.sort();
        let mut per: Vec<Vec<(String, String, String, i64)>> = media.iter().map(|_| Vec::new()).collect();
        let mut ops = Vec::new();
        for r in self.db.rows("File") {
            let comp = r.t("Component_");
            if self.to(&comp) != HERE { continue }
            let (id, name) = (r.t("File"), r.t("FileName"));
            let Some(to) = self.file_path(&id) else { continue };
            let how = r.n("Attributes");
            let n = media.iter().position(|m| m.0 >= r.n("Sequence")).unwrap_or(media.len().saturating_sub(1));
            if (if how & 0x2000 != 0 { false } else { packed || how & 0x4000 != 0 }) && media.get(n).is_some_and(|m| !m.1.is_empty()) { per[n].push((id, to, r.t("Version"), r.n("FileSize") as i64)); continue }
            let from = [self.loose(&comp, long(&name)), self.loose(&comp, name.split('|').next().unwrap_or("")), self.beside().join(long(&name))].into_iter().find(|p| p.is_file());
            let Some(from) = from else { return super::fail(format!("“{}” is missing beside this installer. The whole folder it came in is needed.", long(&name))) };
            ops.push(Op::Copy { from, to, version: r.t("Version") });
        }
        for (m, list) in media.into_iter().zip(per) { if !list.is_empty() { ops.push(Op::Files { cab: m.1, list }); } }
        self.ops.extend(ops);
        Ok(())
    }
    fn files_off(&mut self) {
        let mut off = Vec::new();
        for r in self.db.rows("RemoveFile") {
            let (to, when) = (self.to(&r.t("Component_")), r.n("InstallMode"));
            if !(to == HERE && when & 1 != 0 || to == ABSENT && when & 2 != 0) { continue }
            let p = r.t("DirProperty");
            let d = self.dirs.get(&p).cloned().unwrap_or_else(|| folder(&self.p(&p)));
            // (a folder that isn't known would be the drive itself)
            if d.len() < 4 { continue }
            let n = r.t("FileName");
            off.push(if n.is_empty() { Op::FolderOff(d) } else { Op::FilesOff(d, long(&n).into()) });
        }
        let mut dirs = Vec::new();
        for r in self.db.rows("File") { if self.to(&r.t("Component_")) == ABSENT { if let Some(p) = self.file_path(&r.t("File")) { off.push(Op::FileOff(p)); } } }
        for r in self.db.rows("Component") { if self.to(&r.t("Component")) == ABSENT { if let Some(d) = self.comp_dir(&r.t("Component")) { if !dirs.contains(&d) { dirs.push(d); } } } }
        dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
        self.ops.extend(off);
        self.ops.extend(dirs.into_iter().map(Op::FolderOff));
    }
    fn duplicates(&mut self, on: bool) {
        for r in self.db.rows("DuplicateFile") {
            if self.to(&r.t("Component_")) != if on { HERE } else { ABSENT } { continue }
            let Some(from) = self.file_path(&r.t("File_")) else { continue };
            let (n, d) = (r.t("DestName"), r.t("DestFolder"));
            let d = if d.is_empty() { folder(from.rsplit_once('\\').map_or("", |x| x.0)) } else { self.dirs.get(&d).cloned().unwrap_or_else(|| folder(&self.p(&d))) };
            if d.is_empty() { continue }
            let to = d + if n.is_empty() { from.rsplit('\\').next().unwrap_or("") } else { long(&n) };
            self.ops.push(if on { Op::Same(from, to, false) } else { Op::FileOff(to) });
        }
    }
    fn moves(&mut self) {
        for r in self.db.rows("MoveFile") {
            if self.to(&r.t("Component_")) != HERE { continue }
            let (from, to) = (self.p(&r.t("SourceFolder")), self.p(&r.t("DestFolder")));
            let (n, d) = (r.t("SourceName"), r.t("DestName"));
            if from.is_empty() || to.is_empty() { continue }
            let all: Vec<String> = if n.is_empty() { vec![String::new()] } else { std::fs::read_dir(path::real(&from)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| crate::file::fits(f, &n)).collect() };
            let one = all.len() == 1 && !d.is_empty();
            for f in all { let (a, b) = if f.is_empty() { (from.clone(), folder(&to) + if d.is_empty() { from.rsplit('\\').next().unwrap_or("") } else { long(&d) }) } else { (folder(&from) + &f, folder(&to) + if one { long(&d) } else { &f }) }; self.ops.push(Op::Same(a, b, r.n("Options") & 1 != 0)); }
        }
    }

    // ---- the registry
    fn values(&mut self) {
        let mut ops = Vec::new();
        for r in self.db.rows("Registry") {
            if self.to(&r.t("Component_")) != HERE { continue }
            let (key, name, raw) = (self.reg_key(r.n("Root"), &r.t("Key")), self.text(&r.t("Name")), r.t("Value"));
            if raw.is_empty() && (r.val("Name") == Val::None || matches!(name.as_str(), "+" | "*" | "-")) { if name != "-" { ops.push(Op::Reg(Do::Make(key))); } continue }
            ops.push(match said(&raw, &self.text(&raw)) { Said::Is(k, d) => Op::Reg(Do::Put(key, name, k, d)), Said::More(before, all) => Op::RegMore(key, name, before, all) });
        }
        self.ops.extend(ops);
    }
    fn values_off(&mut self) {
        let mut ops = Vec::new();
        for r in self.db.rows("Registry") {
            if self.to(&r.t("Component_")) != ABSENT { continue }
            let (key, name) = (self.reg_key(r.n("Root"), &r.t("Key")), self.text(&r.t("Name")));
            let only = r.t("Value").is_empty();
            if only && matches!(name.as_str(), "-" | "*") { ops.push(Op::Reg(Do::DropKey(key))); } else if only && name == "+" { ops.push(Op::KeyOff(key)); } else { ops.push(Op::Reg(Do::Drop(key.clone(), name))); ops.push(Op::KeyOff(key)); }
        }
        for r in self.db.rows("RemoveRegistry") { if self.to(&r.t("Component_")) == HERE { let (key, name) = (self.reg_key(r.n("Root"), &r.t("Key")), self.text(&r.t("Name"))); ops.push(Op::Reg(if name == "-" { Do::DropKey(key) } else { Do::Drop(key, name) })); } }
        self.ops.extend(ops);
    }
    /// A line of keys and values that come with one of its parts and go with it. `on`: they come.
    fn put(&mut self, key: String, name: &str, v: &str) { self.ops.push(Op::Reg(Do::Put(key, name.into(), 1, wide(v)))); }
    fn to_is(&self, comp: &str, on: bool) -> bool { self.to(comp) == if on { HERE } else { ABSENT } }
    /// An icon out of the installer, kept where Windows keeps them.
    fn icon(&mut self, n: &str) -> String { if n.is_empty() { return String::new() } let to = format!("C:\\Windows\\Installer\\{}\\icons\\{}", self.code().to_uppercase(), n.replace(['\\', '/', ':'], "_")); self.ops.push(Op::Small(format!("Icon.{n}"), to.clone())); to }

    fn endings(&mut self, on: bool) {
        let all: Vec<(String, String, String)> = self.db.rows("Extension").iter().filter(|r| self.to_is(&r.t("Component_"), on)).map(|r| (r.t("Extension"), r.t("Component_"), r.t("ProgId_"))).collect();
        for (end, comp, kind) in all {
            let key = format!("HKEY_CLASSES_ROOT\\.{end}");
            let Some(exe) = self.key_path(&comp) else { continue };
            if !on { if !kind.is_empty() && value_at(&key, "").is_some_and(|v| back(v.0, &v.1).eq_ignore_ascii_case(&kind)) { self.ops.push(Op::Reg(Do::Drop(key.clone(), String::new()))); self.ops.push(Op::KeyOff(key)); } continue }
            let at = if kind.is_empty() { key.clone() } else { self.put(key, "", &kind); format!("HKEY_CLASSES_ROOT\\{kind}") };
            let verbs: Vec<(String, String, String)> = self.db.rows("Verb").iter().filter(|v| v.t("Extension_") == end).map(|v| (v.t("Verb"), self.text(&v.t("Command")), self.text(&v.t("Argument")))).collect();
            for (verb, says, with) in verbs { if !says.is_empty() { self.put(format!("{at}\\shell\\{verb}"), "", &says); } self.put(format!("{at}\\shell\\{verb}\\command"), "", format!("\"{exe}\" {with}").trim_end()); }
        }
    }
    fn kinds(&mut self, on: bool) {
        // (one belongs to the part whose ending or class uses it, or to the one it's another name for)
        let all: Vec<(String, String, String, String, String, i32)> = self.db.rows("ProgId").iter().map(|r| (r.t("ProgId"), r.t("ProgId_Parent"), r.t("Class_"), self.text(&r.t("Description")), r.t("Icon_"), r.n("IconIndex"))).collect();
        for (id, up, class, says, icon, n) in all {
            let of = |p: &str, c: &str| -> bool { self.db.rows("Extension").iter().any(|r| r.t("ProgId_") == p && self.to_is(&r.t("Component_"), on)) || !c.is_empty() && self.db.rows("Class").iter().any(|r| r.t("CLSID") == c && self.to_is(&r.t("Component_"), on)) };
            if !(of(&id, &class) || !up.is_empty() && of(&up, &self.db.row("ProgId", "ProgId", &up).map(|r| r.t("Class_")).unwrap_or_default())) { continue }
            let key = format!("HKEY_CLASSES_ROOT\\{id}");
            if !on { self.ops.push(Op::Reg(Do::DropKey(key))); continue }
            self.put(key.clone(), "", &says);
            if !class.is_empty() { self.put(format!("{key}\\CLSID"), "", &class); }
            if !up.is_empty() { self.put(format!("{key}\\CurVer"), "", &up); }
            if !icon.is_empty() { let i = self.icon(&icon); self.put(format!("{key}\\DefaultIcon"), "", &format!("{i},{n}")); }
        }
    }
    fn mime(&mut self, on: bool) {
        let all: Vec<(String, String)> = self.db.rows("MIME").iter().filter(|r| self.db.row("Extension", "Extension", &r.t("Extension_")).is_some_and(|e| self.to_is(&e.t("Component_"), on))).map(|r| (r.t("ContentType"), r.t("Extension_"))).collect();
        for (t, end) in all { let key = format!("HKEY_CLASSES_ROOT\\MIME\\Database\\Content Type\\{t}"); if on { self.put(key, "Extension", &format!(".{end}")); self.put(format!("HKEY_CLASSES_ROOT\\.{end}"), "Content Type", &t); } else { self.ops.push(Op::Reg(Do::DropKey(key))); } }
    }
    fn classes(&mut self, on: bool) {
        let all: Vec<[String; 9]> = self.db.rows("Class").iter().filter(|r| self.to_is(&r.t("Component_"), on)).map(|r| ["CLSID", "Context", "Component_", "ProgId_Default", "Description", "AppId_", "Icon_", "Argument", "FileTypeMask"].map(|c| r.t(c))).collect();
        for [id, how, comp, kind, says, app, icon, with, _] in all {
            let key = format!("HKEY_CLASSES_ROOT\\CLSID\\{id}");
            if !on { self.ops.push(Op::Reg(Do::DropKey(key))); continue }
            let Some(p) = self.key_path(&comp) else { continue };
            if !says.is_empty() { self.put(key.clone(), "", &self.text(&says)); }
            let with = self.text(&with);
            self.put(format!("{key}\\{how}"), "", &if how.starts_with("LocalServer") { format!("\"{p}\" {with}").trim_end().to_string() } else { p });
            if how.starts_with("Inproc") && !with.is_empty() { self.put(format!("{key}\\{how}"), "ThreadingModel", &with); }
            if !kind.is_empty() { self.put(format!("{key}\\ProgID"), "", &kind); }
            if !app.is_empty() { self.put(key.clone(), "AppID", &app); }
            if !icon.is_empty() { let i = self.icon(&icon); self.put(format!("{key}\\DefaultIcon"), "", &i); }
        }
    }
    fn type_libraries(&mut self, on: bool) {
        let all: Vec<(String, i32, i32, String, String)> = self.db.rows("TypeLib").iter().filter(|r| self.to_is(&r.t("Component_"), on)).map(|r| (r.t("LibID"), r.n("Language"), r.n("Version"), r.t("Component_"), self.text(&r.t("Description")))).collect();
        for (id, lang, v, comp, says) in all {
            let key = format!("HKEY_CLASSES_ROOT\\TypeLib\\{id}\\{:x}.{:x}", v >> 8 & 0xffff, v & 0xff);
            if !on { self.ops.push(Op::Reg(Do::DropKey(key))); continue }
            let Some(p) = self.key_path(&comp) else { continue };
            self.put(key.clone(), "", &says);
            self.put(format!("{key}\\{lang:x}\\{}", if self.db.about.wide() { "win64" } else { "win32" }), "", &p);
        }
    }
    fn fonts(&mut self, on: bool) {
        let all: Vec<(String, String)> = self.db.rows("Font").iter().filter_map(|r| { let f = self.db.row("File", "File", &r.t("File_"))?; let n = long(&f.t("FileName")).to_string(); self.to_is(&f.t("Component_"), on).then(|| { let t = r.t("FontTitle"); (if t.is_empty() { format!("{} (TrueType)", n.rsplit_once('.').map_or(n.as_str(), |x| x.0)) } else { t }, n) }) }).collect();
        for (t, f) in all { let key = "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts".to_string(); if on { self.put(key, &t, &f); } else { self.ops.push(Op::Reg(Do::Drop(key, t))); } }
    }

    // ---- shortcuts, and what programs find around them
    fn shortcuts(&mut self) {
        let all: Vec<(String, String, String, String, String, String, String, i32, i32, String)> = self.db.rows("Shortcut").iter().filter(|r| self.to(&r.t("Component_")) == HERE).map(|r| (r.t("Directory_"), long(&r.t("Name")).to_string(), r.t("Component_"), r.t("Target"), self.text(&r.t("Arguments")), self.text(&r.t("Description")), r.t("Icon_"), r.n("IconIndex"), r.int("ShowCmd").unwrap_or(1), r.t("WkDir"))).collect();
        for (d, name, comp, target, with, says, icon, n, show, at) in all {
            let Some(d) = self.dirs.get(&d).cloned() else { continue };
            // (one that's the name of a feature leads to what its part is there for)
            let to = if target.contains('[') { self.place(&target) } else { self.key_path(&comp).unwrap_or_default() };
            let at = self.dirs.get(&at).cloned().unwrap_or_else(|| self.p(&at));
            let icon = self.icon(&icon);
            self.ops.push(Op::Put(format!("{d}{name}.lnk"), links::written(&to, &with, at.trim_end_matches('\\'), &says, &icon, n, show as u32)));
        }
    }
    fn surroundings(&mut self, on: bool) {
        let mut ops = Vec::new();
        for r in self.db.rows("Environment") {
            let to = self.to(&r.t("Component_"));
            let n = r.t("Name");
            let signs: String = n.chars().take_while(|c| "=+-!*".contains(*c)).collect();
            let has = |c: char| signs.contains(c);
            let key = if has('*') { "HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment" } else { "HKEY_CURRENT_USER\\Environment" };
            let v = self.text(&r.t("Value"));
            let off = if on { to == HERE && has('!') } else { to == ABSENT && (has('-') || !has('=') && !has('+') && !has('!')) };
            if off || on && to == HERE { ops.push(Op::Env { key: key.into(), name: n[signs.len()..].into(), value: v, off, only_new: has('+') && !has('=') }); }
        }
        self.ops.extend(ops);
    }
    fn ini(&mut self, on: bool) {
        let mut ops = Vec::new();
        for t in if on { &["IniFile"][..] } else { &["IniFile", "RemoveIniFile"] } {
            for r in self.db.rows(t) {
                let to = self.to(&r.t("Component_"));
                if if on || *t == "RemoveIniFile" { to != HERE } else { to != ABSENT } { continue }
                let p = r.t("DirProperty");
                let d = if p.is_empty() { "C:\\Windows\\".into() } else { self.dirs.get(&p).cloned().unwrap_or_else(|| folder(&self.p(&p))) };
                let (f, s, k, v, how) = (d + long(&r.t("FileName")), self.text(&r.t("Section")), self.text(&r.t("Key")), self.text(&r.t("Value")), r.n("Action"));
                ops.push(Op::Ini { file: f, section: s, key: k, value: if on { Some(v) } else { None }, only_new: how == 1 });
            }
        }
        self.ops.extend(ops);
    }

    // ---- the list of what's installed
    fn listed(&mut self) {
        if !self.feats.values().any(|f| f.1 == HERE) { return }
        let key = self.entry();
        let mut t = |n: &str, v: String| if !v.is_empty() { self.ops.push(Op::Reg(Do::Put(key.clone(), n.into(), 1, wide(&v)))); };
        let (code, p) = (self.props.get("ProductCode").cloned().unwrap_or_default(), |n: &str| self.props.get(n).cloned().unwrap_or_default());
        for (n, from) in [("DisplayVersion", "ProductVersion"), ("Publisher", "Manufacturer"), ("Comments", "ARPCOMMENTS"), ("Contact", "ARPCONTACT"), ("HelpLink", "ARPHELPLINK"), ("HelpTelephone", "ARPHELPTELEPHONE"), ("Readme", "ARPREADME"), ("Size", "ARPSIZE"), ("URLInfoAbout", "ARPURLINFOABOUT"), ("URLUpdateInfo", "ARPURLUPDATEINFO"), ("InstallLocation", "ARPINSTALLLOCATION"), ("DisplayName", "ProductName")] { t(n, p(from)); }
        t("UninstallString", format!("MsiExec.exe /X{code}"));
        t("ModifyPath", format!("MsiExec.exe /I{code}"));
        t("InstallSource", folder(&path::show(self.file.parent().unwrap_or(std::path::Path::new("/")))));
        let mut d: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { let now = libc::time(std::ptr::null_mut()); libc::localtime_r(&now, &mut d); }
        t("InstallDate", format!("{}{:02}{:02}", d.tm_year + 1900, d.tm_mon + 1, d.tm_mday));
        let [a, b, c] = version(&p("ProductVersion"));
        let size = self.db.rows("File").iter().filter(|r| self.to(&r.t("Component_")) == HERE).map(|r| r.n("FileSize") as i64).sum::<i64>() / 1024;
        let flag = |n: &str| self.has(n) as u32;
        let numbers = [("WindowsInstaller", 1), ("Version", a << 24 | (b & 255) << 16 | c & 0xffff), ("VersionMajor", a), ("VersionMinor", b), ("Language", p("ProductLanguage").parse().unwrap_or(0)), ("EstimatedSize", size as u32), ("NoModify", flag("ARPNOMODIFY")), ("NoRemove", flag("ARPNOREMOVE")), ("NoRepair", flag("ARPNOREPAIR")), ("SystemComponent", flag("ARPSYSTEMCOMPONENT"))];
        for (n, v) in numbers { if v != 0 || !n.starts_with("No") && n != "SystemComponent" { self.ops.push(Op::Reg(Do::Put(key.clone(), n.into(), 4, v.to_le_bytes().into()))); } }
        let i = self.p("ARPPRODUCTICON");
        if !i.is_empty() { let i = self.icon(&i); self.put(key, "DisplayIcon", &i); }
    }
    fn entry(&self) -> String { format!("{}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", if self.has("ALLUSERS") { "HKEY_LOCAL_MACHINE" } else { "HKEY_CURRENT_USER" }, self.code()) }
    /// At the end of the list: it's written down that it's here, or that it isn't any more.
    fn finish(&mut self) {
        if self.kept.is_some() && !self.feats.values().any(|f| f.1 == HERE || f.0 == HERE && f.1 != ABSENT) { self.ops.push(Op::Reg(Do::DropKey(self.entry()))); self.ops.push(Op::Forget(self.code())); } else if self.feats.values().any(|f| f.1 != super::NOTHING) { self.ops.push(Op::Keep); }
    }
}
fn find(d: &std::path::Path, n: &str) -> Option<PathBuf> { std::fs::read_dir(d).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(n)).map(|e| e.path()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_the_table_writes_them() {
        for (raw, t, r) in [("a", "a", Said::Is(1, wide("a"))), ("#1", "#1", Said::Is(4, vec![1, 0, 0, 0])), ("#-1", "#-1", Said::Is(4, vec![255; 4])), ("#x0aFF", "#x0aFF", Said::Is(3, vec![10, 255])), ("##1", "##1", Said::Is(1, wide("#1"))), ("#%%A%\\b", "#%%A%\\b", Said::Is(2, wide("%A%\\b"))),
            ("a[~]b", "a\0b", Said::Is(7, several(&["a", "b"]))), ("[~]b", "\0b", Said::More(false, vec!["b".into()])), ("b[~]", "b\0", Said::More(true, vec!["b".into()])), ("[~]a[~]", "\0a\0", Said::Is(7, several(&["a"])))] { assert_eq!(said(raw, t), r, "{raw}"); }
        for (k, d, t) in [(1, wide("#x"), "##x"), (1, wide("C:\\"), "C:\\"), (4, vec![5, 0, 0, 0], "#5"), (3, vec![1, 171], "#x01AB"), (2, wide("%A%"), "#%%A%"), (7, several(&["a", "b"]), "a[~]b")] { assert_eq!(back(k, &d), t); }
    }
    #[test]
    fn steps_are_known_by_their_names() { for (i, k) in KNOWN.iter().enumerate() { assert!(!KNOWN[..i].contains(k), "{k}"); } }
}
