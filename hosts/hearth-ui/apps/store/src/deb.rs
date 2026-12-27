//! Apps that come only as a .deb (Hearth AI from 1.18.1; the list's "deb"): installed on the system through the same
//! `hearth-admin deb-install` as Session's sign-in and Boot checks, with the admin password each time, kept across
//! Hearth OS updates by hearth-unlock.
//!
//! * What's installed is read live from dpkg, never from a record (red flag 18): the app's own updater, Settings and
//!   apt change the same package. `deb.json` in the app's folder only remembers which release it came from, for
//!   Check and repair.
//! * A PC that still has the app as an AppImage moves over with its next Update: the .deb goes in, is opened, and only
//!   once it stays open do the AppImage and its menu entry go (`drop_old`). Its own folders are never touched.
//! * An older Store doesn't know "deb": it goes on looking for the AppImage that "asset" names, finds none in the new
//!   releases and changes nothing. That's why "asset" keeps the AppImage's name, why this file's record isn't
//!   store.json, and why its releases are kept under their own name in releases.json (release.rs `seen_key`).

use crate::catalog::{Deb, Entry};
use crate::files::{self, Check, Installed, Wrong};
use crate::paths;
use crate::release::Rel;
use serde_json::{json, Value};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ADMIN: &str = "/usr/libexec/nimbus/hearth-admin";

/// The system's files ($HEARTH_STORE_ROOT for tests and CI's pictures; never set on a PC).
fn root() -> PathBuf {
    std::env::var_os("HEARTH_STORE_ROOT").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}
fn on_system(p: &str) -> PathBuf {
    root().join(p.trim_start_matches('/'))
}

/// The program the package installs.
pub fn program(d: &Deb) -> PathBuf {
    on_system(&d.exe)
}

/// This Hearth OS installs .deb packages (the Debian edition; the old Fedora one doesn't).
pub fn supported() -> bool {
    on_system("/usr/bin/dpkg-query").exists() && on_system(ADMIN).exists()
}

/// dpkg has the package installed: its version, and whether its program is really there.
#[derive(Debug, Clone, PartialEq)]
pub struct Here {
    pub version: String,
    pub program: bool,
}

/// `dpkg-query -W -f '${db:Status-Abbrev}\t${Version}'`: installed only with "i" second ("ii "; "rc " is removed).
pub fn version_from(out: &str) -> Option<String> {
    let (st, v) = out.lines().next()?.split_once('\t')?;
    (st.chars().nth(1) == Some('i') && !v.trim().is_empty()).then(|| v.trim().to_string())
}

pub fn here(d: &Deb) -> Option<Here> {
    let out = Command::new("dpkg-query").args(["-W", "-f", "${db:Status-Abbrev}\t${Version}", &d.package]).stdin(Stdio::null()).output().ok()?;
    let version = version_from(&String::from_utf8_lossy(&out.stdout)).filter(|_| out.status.success())?;
    Some(Here { version, program: program(d).is_file() })
}

fn record_file(id: &str) -> PathBuf {
    paths::app_dir(id).join("deb.json")
}

/// What's installed as the Store shows it: dpkg's version, with the release's facts when the Store put that one in.
pub fn installed(e: &Entry, h: &Here) -> Installed {
    let v: Value = std::fs::read(record_file(&e.id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut i = Installed { version: h.version.clone(), deb: true, ..Default::default() };
    if s("version") == h.version {
        i.sha256 = s("sha256");
        i.url = s("url");
        i.page = s("page");
        i.size = v.get("size").and_then(Value::as_u64).unwrap_or(0);
        i.when = v.get("when").and_then(Value::as_i64).unwrap_or(0);
    }
    i
}

/// Runs hearth-admin with the admin password, and says what went wrong in its own plain words.
fn admin(args: &[&str]) -> Result<(), String> {
    let out = Command::new("pkexec").arg(ADMIN).args(args).stdin(Stdio::null()).output().map_err(|_| "The password window couldn't open, so nothing was changed. Try again.")?;
    if out.status.success() {
        return Ok(());
    }
    if matches!(out.status.code(), Some(126 | 127)) {
        return Err("The admin password wasn't given, so nothing was changed.".into());
    }
    let (o, e) = (String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string());
    let why = o.lines().rev().find_map(|l| l.strip_prefix("error: ")).or_else(|| e.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("").trim().to_string();
    Err(if why.is_empty() { "Hearth OS couldn't do it. Try again.".into() } else { why })
}

/// The checked download goes in. Ok(true): the app's old AppImage is still here, to go once the .deb has opened fine.
/// The same version again (Repair) is taken off first: apt leaves a version it already has as it is.
pub fn install(e: &Entry, rel: &Rel) -> Result<bool, String> {
    let d = e.deb.as_ref().ok_or("This app has no .deb.")?;
    let part = files::part_file(e);
    // Checked again right before it's installed: what was checked is what goes in. hearth-admin wants a .deb by name.
    files::check_download(&part, &rel.sha256)?;
    let file = paths::app_dir(&e.id).join(format!("{}.deb", d.package));
    std::fs::rename(&part, &file).map_err(|x| format!("Couldn't get the download ready ({x}). Nothing was changed."))?;
    let same = |h: &Here| crate::cmp_versions(&h.version, &rel.version) == std::cmp::Ordering::Equal;
    let mut taken_off = false;
    let r = (|| {
        if here(d).map(|h| same(&h)).unwrap_or(false) {
            admin(&["deb-remove", &d.package])?;
            taken_off = true;
        }
        admin(&["deb-install", &file.to_string_lossy()])
    })();
    let _ = std::fs::remove_file(&file);
    if let Err(why) = r {
        return Err(if taken_off { format!("{} was taken off to be put back, but it didn't go in again: {why} Install it here again. Its settings and data are still there.", e.name) } else { why });
    }
    match here(d) {
        Some(h) if h.program && same(&h) => {}
        _ => return Err(format!("{} {} couldn't be found on this PC after installing it. Try again.", e.name, rel.version)),
    }
    let v = json!({"version": here(d).map(|h| h.version).unwrap_or_default(), "sha256": rel.sha256, "size": rel.size, "url": rel.url, "page": rel.page, "when": files::now()});
    files::write_atomic(&record_file(&e.id), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes()).map_err(|x| format!("Installed, but the Store couldn't note which release it is ({x})."))?;
    Ok(old_here(e))
}

/// The AppImage this app was before is still in the Store's folder.
pub fn old_here(e: &Entry) -> bool {
    e.deb.is_some() && files::app_file(e).is_file()
}

/// The .deb works: the old AppImage goes, with the Store's record of it, its menu entry and its icon (the package
/// brings its own). Nothing else in the home folder is touched. False: the .deb isn't open, so everything stays.
pub fn drop_old(e: &Entry) -> bool {
    let Some(d) = e.deb.as_ref() else { return false };
    if running(d).is_empty() || !here(d).map(|h| h.program).unwrap_or(false) {
        return false;
    }
    for f in [files::previous_file(e), files::app_file(e), paths::app_dir(&e.id).join("store.json"), paths::desktop_file(&e.id), paths::icon_file(&e.id)] {
        let _ = std::fs::remove_file(f);
    }
    true
}

/// The package comes off (the admin password first; refused, nothing changes).
pub fn remove(d: &Deb) -> Result<(), String> {
    if here(d).is_none() {
        return Ok(());
    }
    admin(&["deb-remove", &d.package])?;
    if here(d).is_some() { Err("it's still installed. Try again.".into()) } else { Ok(()) }
}

/// This person's processes of the installed program. (/opt can be a link, and an update replaces the file under a
/// running app: Linux then adds " (deleted)" to its path.)
pub fn running(d: &Deb) -> Vec<i32> {
    let p = program(d);
    let real = p.parent().and_then(|x| std::fs::canonicalize(x).ok()).and_then(|x| p.file_name().map(|n| x.join(n))).unwrap_or(p);
    let want = real.to_string_lossy().to_string();
    // SAFETY: getuid has no arguments and can't fail.
    let me = unsafe { libc::getuid() };
    let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
    rd.flatten()
        .filter_map(|x| {
            let pid = x.file_name().to_str()?.parse::<i32>().ok()?;
            let exe = std::fs::read_link(x.path().join("exe")).ok()?;
            let exe = exe.to_string_lossy();
            (exe.strip_suffix(" (deleted)").unwrap_or(&exe) == want && x.metadata().ok()?.uid() == me).then_some(pid)
        })
        .collect()
}

pub fn start(d: &Deb) -> bool {
    std::os::unix::process::CommandExt::process_group(&mut Command::new(program(d)), 0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(hearth_ui::run::reap).is_ok()
}

/// `dpkg -V`'s lines for files in `dir` that aren't as the package left them: (changed, missing). Documentation the
/// system leaves out on purpose, and anything outside the app's own folder, doesn't count.
pub fn verify_lines(out: &str, dir: &Path) -> (usize, usize) {
    let (mut changed, mut missing) = (0, 0);
    for l in out.lines() {
        let Some(at) = l.find(" /") else { continue };
        if !Path::new(l[at..].trim()).starts_with(dir) {
            continue;
        }
        if l.starts_with("missing") { missing += 1 } else { changed += 1 }
    }
    (changed, missing)
}

/// Check and repair: every file of the app against the package's own list, that it may run, its menu entry and icon.
/// All of it is put right the same way, by putting the same version in again.
pub fn check(d: &Deb) -> Check {
    let mut c = Check { fuse: true, ..Default::default() };
    let exe = program(d);
    let out = Command::new("dpkg").args(["-V", &d.package]).stdin(Stdio::null()).output();
    let dir = Path::new(&d.exe).parent().unwrap_or(Path::new("/opt"));
    c.matches = match &out {
        Ok(o) => {
            let (changed, missing) = verify_lines(&String::from_utf8_lossy(&o.stdout), dir);
            if changed > 0 {
                c.wrong.push((format!("{changed} of its files"), Wrong::Changed));
            }
            if missing > 0 {
                c.wrong.push((format!("{missing} of its files"), Wrong::Missing));
            }
            Some(changed + missing == 0)
        }
        Err(_) => None,
    };
    c.runnable = std::fs::metadata(&exe).map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false);
    if !c.runnable && c.matches != Some(false) {
        c.wrong.push((d.package.clone(), Wrong::Changed));
    }
    let list = Command::new("dpkg-query").args(["-L", &d.package]).stdin(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let all_there = |dir: &str, end: &str| list.lines().filter(|l| l.starts_with(dir) && l.ends_with(end)).all(|l| on_system(l).exists());
    c.menu = all_there("/usr/share/applications/", ".desktop");
    c.icon = all_there("/usr/share/icons/", ".png");
    if !c.menu {
        c.wrong.push(("Its menu entry".into(), Wrong::Missing));
    }
    if !c.icon {
        c.wrong.push(("Its icon".into(), Wrong::Missing));
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release;

    /// A pretend PC: dpkg-query, dpkg and pkexec stand-ins on PATH that keep one package's version in a file, and
    /// the system's files under a folder. `pkexec` runs what hearth-admin would, or says no when `refuse` is there.
    struct Pc {
        d: tempfile::TempDir,
        path: std::ffi::OsString,
    }
    impl Pc {
        fn new() -> Pc {
            let d = tempfile::tempdir().unwrap();
            let h = d.path();
            std::env::set_var("HOME", h.join("home"));
            std::env::set_var("XDG_DATA_HOME", h.join("home/.local/share"));
            std::env::set_var("XDG_CACHE_HOME", h.join("home/.cache"));
            std::env::set_var("XDG_CONFIG_HOME", h.join("home/.config"));
            std::env::set_var("HEARTH_STORE_ROOT", h.join("root"));
            let bin = h.join("bin");
            for x in ["bin", "home", "root/usr/bin", "root/usr/libexec/nimbus", "root/opt/Hearth AI"] {
                std::fs::create_dir_all(h.join(x)).unwrap();
            }
            std::fs::write(h.join("root/usr/bin/dpkg-query"), b"").unwrap();
            std::fs::write(h.join(format!("root{ADMIN}")), b"").unwrap();
            let sh = |n: &str, body: &str| {
                let f = bin.join(n);
                std::fs::write(&f, format!("#!/bin/sh\nW='{}'\n{body}\n", h.display())).unwrap();
                std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
            };
            sh("dpkg-query", "[ \"$1\" = -W ] || exit 0\n[ -s \"$W/version\" ] || exit 1\nprintf 'ii \\t%s' \"$(cat \"$W/version\")\"");
            sh("dpkg", "cat \"$W/verify\" 2>/dev/null; exit 0");
            // A pretend .deb's bytes are its version; its program is a real one (sh).
            sh("pkexec", "echo \"$*\" >> \"$W/asked\"\n[ -e \"$W/refuse\" ] && exit 126\ncase \"$2\" in\n deb-install) [ -e \"$W/apt-fails\" ] && { echo 'progress: 5 x'; echo \"error: couldn't install hearth-ai (no room left)\"; exit 1; }\n  cp \"$3\" \"$W/version\"; cp -L \"$(command -v sh)\" \"$W/root/opt/Hearth AI/hearth-ai\";;\n deb-remove) rm -f \"$W/version\" \"$W/root/opt/Hearth AI/hearth-ai\";;\nesac");
            let path = std::env::var_os("PATH").unwrap_or_default();
            std::env::set_var("PATH", format!("{}:{}", bin.display(), path.to_string_lossy()));
            Pc { d, path }
        }
        fn asked(&self) -> Vec<String> {
            std::fs::read_to_string(self.d.path().join("asked")).unwrap_or_default().lines().map(str::to_string).collect()
        }
        fn put(&self, f: &str, s: &str) {
            std::fs::write(self.d.path().join(f), s).unwrap();
        }
    }
    impl Drop for Pc {
        fn drop(&mut self) {
            std::env::set_var("PATH", &self.path);
            std::env::remove_var("HEARTH_STORE_ROOT");
        }
    }

    fn list_entry() -> Value {
        json!({"id": "hearth-ai", "name": "Hearth AI", "icon": "moon", "github": "Hearth-Organization/Hearth-AI", "asset": "x86_64.AppImage", "sums": "SHA256SUMS.txt",
               "file": "Hearth-AI.AppImage", "deb": {"package": "hearth-ai", "asset": "amd64.deb", "exe": "/opt/Hearth AI/hearth-ai"}, "data": ["~/HearthAI", "~/.config/Hearth AI"]})
    }
    fn entry() -> Entry {
        Entry::from_json(&list_entry(), false).unwrap()
    }
    fn sha(b: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
    }
    fn download(e: &Entry, v: &str) -> Rel {
        std::fs::create_dir_all(paths::app_dir(&e.id)).unwrap();
        std::fs::write(files::part_file(e), v).unwrap();
        Rel { version: v.into(), sha256: sha(v.as_bytes()), size: v.len() as u64, url: format!("https://x/{v}.deb"), ..Default::default() }
    }
    fn old_appimage(e: &Entry) {
        std::fs::create_dir_all(paths::app_dir(&e.id)).unwrap();
        std::fs::write(files::app_file(e), b"old").unwrap();
        files::record(e, "0.6.0", &sha(b"old"), 3, "https://x/old", "").unwrap();
        files::write_menu(e).unwrap();
        for f in ["HearthAI/memories.jsonl", ".config/Hearth AI/settings.json"] {
            let p = hearth_ui::paths::home().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"hers").unwrap();
        }
    }
    fn hers_kept() -> bool {
        ["HearthAI/memories.jsonl", ".config/Hearth AI/settings.json"].iter().all(|f| std::fs::read(hearth_ui::paths::home().join(f)).map(|b| b == b"hers").unwrap_or(false))
    }

    #[test]
    fn install_update_and_remove_with_the_password() {
        let pc = Pc::new();
        let e = entry();
        assert!(supported());
        assert_eq!(files::installed_here(&e).err(), Some(false), "never installed");
        let r = download(&e, "1.18.1");
        assert_eq!(install(&e, &r), Ok(false));
        let i = files::installed_here(&e).unwrap();
        assert_eq!((i.version.as_str(), i.deb, i.url.as_str()), ("1.18.1", true, "https://x/1.18.1.deb"));
        assert!(!files::part_file(&e).exists() && !paths::app_dir(&e.id).join("hearth-ai.deb").exists(), "nothing downloaded is left behind");
        assert!(!paths::desktop_file(&e.id).exists(), "the package brings its own menu entry");
        let r = download(&e, "1.18.2");
        install(&e, &r).unwrap();
        assert_eq!(files::installed_here(&e).unwrap().version, "1.18.2");
        // Her own updater (or apt) put a newer one in: what's shown is what's there.
        pc.put("version", "1.18.3");
        let i = files::installed_here(&e).unwrap();
        assert_eq!((i.version.as_str(), i.url.as_str()), ("1.18.3", ""));
        files::uninstall(&e, true).unwrap();
        assert_eq!(files::installed_here(&e).err(), Some(false));
        let deb = paths::app_dir(&e.id).join("hearth-ai.deb");
        assert_eq!(pc.asked(), [format!("{ADMIN} deb-install {}", deb.display()), format!("{ADMIN} deb-install {}", deb.display()), format!("{ADMIN} deb-remove hearth-ai")]);
    }

    #[test]
    fn a_wrong_download_never_reaches_the_password_window() {
        let pc = Pc::new();
        let e = entry();
        let r = Rel { sha256: "0".repeat(64), ..download(&e, "1.18.1") };
        assert!(install(&e, &r).unwrap_err().contains("didn't match"));
        assert!(install(&e, &Rel { sha256: String::new(), ..download(&e, "1.18.1") }).is_err(), "no SHA-256: never");
        assert!(pc.asked().is_empty());
        assert!(!files::part_file(&e).exists());
    }

    #[test]
    fn no_password_or_a_failed_install_changes_nothing() {
        let pc = Pc::new();
        let e = entry();
        old_appimage(&e);
        pc.put("refuse", "");
        assert!(install(&e, &download(&e, "1.18.1")).unwrap_err().contains("password wasn't given"));
        std::fs::remove_file(pc.d.path().join("refuse")).unwrap();
        pc.put("apt-fails", "");
        assert!(install(&e, &download(&e, "1.18.1")).unwrap_err().contains("no room left"));
        let i = files::installed_here(&e).unwrap();
        assert_eq!((i.version.as_str(), i.deb), ("0.6.0", false), "the AppImage is still the one in use");
        assert!(paths::desktop_file(&e.id).exists() && hers_kept());
        // Uninstall refused: still installed, and nothing in the home folder went.
        std::fs::remove_file(pc.d.path().join("apt-fails")).unwrap();
        install(&e, &download(&e, "1.18.1")).unwrap();
        pc.put("refuse", "");
        assert!(files::uninstall(&e, false).is_err());
        assert_eq!(files::installed_here(&e).unwrap().version, "1.18.1");
        assert!(hers_kept());
    }

    #[test]
    fn an_old_appimage_goes_only_after_the_deb_has_opened() {
        let _pc = Pc::new();
        let e = entry();
        let d = e.deb.clone().unwrap();
        old_appimage(&e);
        assert_eq!(files::installed_here(&e).unwrap().version, "0.6.0");
        assert_eq!(install(&e, &download(&e, "1.18.1")), Ok(true), "the AppImage is still here");
        assert_eq!(files::installed_here(&e).unwrap().version, "1.18.1");
        assert!(!drop_old(&e), "the .deb hasn't opened yet");
        assert!(files::app_file(&e).exists() && paths::desktop_file(&e.id).exists());
        let mut p = Command::new(program(&d)).args(["-c", "read x"]).stdin(Stdio::piped()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(running(&d), vec![p.id() as i32]);
        assert_eq!(files::running(&e), vec![p.id() as i32]);
        assert!(drop_old(&e));
        // An update replaces the file under the running app: it's still found (and can be closed).
        std::fs::remove_file(program(&d)).unwrap();
        assert_eq!(running(&d), vec![p.id() as i32]);
        let _ = p.kill();
        let _ = p.wait();
        assert!(!files::app_file(&e).exists() && !paths::desktop_file(&e.id).exists() && !paths::icon_file(&e.id).exists() && !paths::app_dir(&e.id).join("store.json").exists());
        assert!(hers_kept(), "her memories and settings are never touched");
    }

    #[test]
    fn repair_puts_the_same_version_in_again() {
        let pc = Pc::new();
        let e = entry();
        let d = e.deb.clone().unwrap();
        let r = download(&e, "1.18.1");
        install(&e, &r).unwrap();
        assert!(check(&d).wrong.is_empty(), "{:?}", check(&d).wrong);
        pc.put("verify", "??5??????   /opt/Hearth AI/resources/app.asar\nmissing     /opt/Hearth AI/locales/en-US.pak\nmissing     /usr/share/doc/hearth-ai/changelog.gz\n");
        let c = check(&d);
        assert_eq!((c.matches, c.needs_download(), c.wrong.len()), (Some(false), true, 2));
        install(&e, &download(&e, "1.18.1")).unwrap();
        let asked = pc.asked();
        assert!(asked[1].ends_with("deb-remove hearth-ai") && asked[2].contains("deb-install"), "apt leaves the same version alone: {asked:?}");
        // The package is there but its program isn't: not installed, it needs repair.
        std::fs::remove_file(program(&d)).unwrap();
        assert_eq!(files::installed_here(&e).err(), Some(true));
    }

    #[test]
    fn versions_from_dpkg() {
        assert_eq!(version_from("ii \t1.18.1"), Some("1.18.1".into()));
        assert_eq!(version_from("rc \t1.18.1"), None, "removed, only its settings left");
        assert_eq!(version_from("un \t"), None);
        assert_eq!(version_from(""), None);
    }

    #[test]
    fn a_store_from_before_reads_the_new_entry_and_changes_nothing() {
        let sums = "https://github.com/x/SHA256SUMS.txt";
        let release = json!({"tag_name": "v1.18.1", "assets": [{"name": "Hearth-AI-1.18.1-amd64.deb", "size": 9, "browser_download_url": "https://github.com/x/a.deb"},
                                                              {"name": "SHA256SUMS.txt", "browser_download_url": sums}]});
        let new = entry();
        assert_eq!(release::from_github(&new, &release).unwrap().asset, "Hearth-AI-1.18.1-amd64.deb");
        // Before: "deb" wasn't read at all, so the app was only what the other words say.
        let mut before = list_entry();
        before.as_object_mut().unwrap().remove("deb");
        let old = Entry::from_json(&before, false).unwrap();
        assert!(old.deb.is_none());
        assert_eq!((old.kind, old.file.as_str(), old.asset.as_str()), (new.kind, new.file.as_str(), new.asset.as_str()), "every word it knows says the same");
        assert!(release::from_github(&old, &release).is_none(), "no AppImage in the release: nothing to install, never the .deb as an AppImage");
        // The two never read each other's note of the newest release.
        let _pc = Pc::new();
        let mut seen = release::Seen::default();
        seen.put(&new, &release::from_github(&new, &release).unwrap());
        assert!(seen.rel(&old.id).is_none());
        assert_eq!(seen.rel_of(&new).unwrap().version, "1.18.1");
        let mut seen = release::Seen::default();
        seen.put(&old, &Rel { version: "0.6.0".into(), asset: "Hearth-AI-0.6.0-x86_64.AppImage".into(), ..Default::default() });
        assert!(seen.rel_of(&new).is_none(), "an AppImage is never handed to apt");
    }

    #[test]
    fn where_there_are_no_debs_nothing_is_offered() {
        let pc = Pc::new();
        let e = entry();
        let mut seen = release::Seen::default();
        seen.put(&e, &Rel { version: "1.18.1".into(), ..Default::default() });
        assert!(seen.rel_of(&e).is_some());
        std::fs::remove_file(pc.d.path().join("root/usr/bin/dpkg-query")).unwrap();
        assert!(seen.rel_of(&e).is_none());
    }
}
