//! Programs that work for the whole PC but don't come with it (Tailscale, Podman, Syncthing...), got from the Hearth Store. On
//! Debian the image has them, or apt puts them in; here they go *beside* the read-only system, never into it (apps/STORE.md):
//!
//!   /data/system/extras/<id>/<version>/files/...    what its maker published, as it was
//!   /data/system/extras/<id>/<version>/extra.json   what the list said about it: its commands, its services
//!   /data/system/extras/state.json                  which version of each is used, and how that went
//!   /run/hearth/extras/{at,bin}                     this start's: at/<id> is the version used, bin/ its commands
//!
//! What makes a bad one harmless:
//!  * nothing of it is used before the sign-in screen or the desktop is on the screen (`wait_and_use`), and nothing of the
//!    system asks for it; its services are made in /run, so taking it off leaves nothing behind;
//!  * it can't take the place of anything the system has: a command Hearth already has a program for is refused;
//!  * two starts in a row that ended within a minute of using a version that hasn't shown it works here: it's left off, and
//!    said. A new system counts as new ground, so that is asked again after every system update;
//!  * all or nothing: checked, unpacked and tried beside the old version, then one file (state.json) says which one is used.
//!
//! No script of a download's is ever run as an installer. The list says everything it does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use crate::update::fits;
use crate::{elf, etc, layers};

type R<T> = Result<T, String>;

/// The list that came with the system (its files are named by their SHA-256 in the read-only image, which is as good as signed).
pub const LIST: &str = "/usr/share/hearth/store/extras.json";
/// After this long a version that was just taken into use counts as harmless.
pub const PROVEN_AFTER: Duration = Duration::from_secs(60);
/// Starts that ended before that, before it's left off.
const TRIES: u64 = 2;

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug)]
pub struct Extra {
    pub id: String,
    pub name: String,
    pub version: String,
    pub os: Value,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub put: Value,
    raw: Value,
}

/// Where a file inside a version may be: never out of it.
fn inside(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.split('/').any(|x| x.is_empty() || x == ".." || x == ".")
}

fn unit_name(n: &str) -> bool {
    layers::safe(n) && (n.ends_with(".service") || n.ends_with(".timer"))
}

impl Extra {
    pub fn from_json(v: &Value) -> Option<Extra> {
        let p = &v["part"];
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let x = Extra { id: s(p, "id"), name: s(v, "name"), version: s(p, "version"), os: p["os"].clone(), url: s(p, "url"), sha256: s(p, "sha256").to_lowercase(), size: p["size"].as_u64().unwrap_or(0), put: v["put"].clone(), raw: v.clone() };
        let ok = layers::safe(&x.id)
            && layers::safe(&x.version)
            && x.sha256.len() == 64
            && x.size > 0
            && !x.name.is_empty()
            && !x.commands().is_empty()
            && x.commands().iter().all(|(n, c)| layers::safe(n) && inside(&c.run))
            && x.files().iter().all(|(n, _)| inside(n))
            && ["services", "user-services"].iter().all(|k| x.map(k).keys().all(|n| unit_name(n)))
            && x.map("menu").keys().all(|n| layers::safe(n) && n.ends_with(".desktop"))
            && (x.put["take"].is_null() || x.put["take"].as_str().is_some_and(inside));
        ok.then_some(x)
    }

    fn map(&self, key: &str) -> BTreeMap<String, String> {
        self.put[key].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
    }

    fn files(&self) -> BTreeMap<String, String> {
        self.map("files")
    }

    /// name -> the program (and what it's given in its environment).
    fn commands(&self) -> BTreeMap<String, Run> {
        let one = |v: &Value| match v {
            Value::String(s) => Some(Run { run: s.clone(), env: Vec::new() }),
            Value::Object(o) => Some(Run { run: o.get("run")?.as_str()?.into(), env: o.get("env").and_then(Value::as_object).map(|e| e.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default() }),
            _ => None,
        };
        self.put["commands"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), one(v)?))).collect()).unwrap_or_default()
    }
}

struct Run {
    run: String,
    env: Vec<(String, String)>,
}

/// The ones in a list that are for this system.
pub fn read_list(text: &[u8], os: &str) -> R<Vec<Extra>> {
    let v: Value = serde_json::from_slice(text).map_err(|e| format!("the Store's list can't be read: {e}"))?;
    Ok(v["extras"].as_array().into_iter().flatten().filter_map(Extra::from_json).filter(|x| fits(&x.os, os)).collect())
}

/// The list that came with the system, with newer versions from the Store's own when that one is signed by Hearth.
pub fn offers(own: &[u8], store: Option<(&[u8], &str)>, key: Option<&[u8; 32]>, os: &str) -> R<Vec<Extra>> {
    let mut all = read_list(own, os)?;
    if let (Some((text, sig)), Some(key)) = (store, key) {
        if crate::update::signed(key, text, sig) {
            for x in read_list(text, os)? {
                match all.iter_mut().find(|o| o.id == x.id) {
                    Some(o) if layers::newer(&x.version, &o.version) => *o = x,
                    Some(_) => {}
                    None => all.push(x),
                }
            }
        }
    }
    Ok(all)
}

pub struct Extras {
    pub base: PathBuf,
    pub run: PathBuf,
    pub root: PathBuf,
    /// Hearth's service manager looks for units here too; empty at every start.
    pub units: PathBuf,
    pub user_units: PathBuf,
    /// Commands the image has no name ready for (local/bin), and menu entries (local/share/applications).
    pub local: PathBuf,
    /// Which system this is, down to the update it runs: what has shown it works does so on this one.
    pub ground: String,
    /// (the tests: nothing is asked of a service manager)
    pub quiet: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn link(to: &Path, at: &Path) -> R<()> {
    let tmp = at.with_file_name(format!(".{}.new", at.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(to, &tmp).map_err(e2s)?;
    std::fs::rename(&tmp, at).map_err(e2s)
}

impl Extras {
    pub fn here() -> Extras {
        let line = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
        let entry = crate::slots::running(&line).unwrap_or_default();
        // the slot's own system: written over in place by a whole new one, whose parts then say other versions
        let parts = std::fs::read_to_string("/usr/share/hearth/parts.json").unwrap_or_default();
        Extras {
            base: "/data/system/extras".into(),
            run: "/run/hearth/extras".into(),
            root: "/".into(),
            units: "/run/systemd/system".into(),
            user_units: "/run/systemd/user".into(),
            local: "/usr/local".into(),
            ground: format!("{entry} {}", parts.split_whitespace().collect::<String>()),
            quiet: false,
        }
    }

    fn state_file(&self) -> PathBuf {
        self.base.join("state.json")
    }

    /// A file that can't be read is an error, never "nothing is installed": saving over it would lose what is.
    pub fn state(&self) -> R<serde_json::Map<String, Value>> {
        let read = |p: &Path| -> R<serde_json::Map<String, Value>> {
            let b = std::fs::read(p).map_err(e2s)?;
            serde_json::from_slice::<Value>(&b).ok().and_then(|v| v.as_object().cloned()).ok_or_else(|| "it's damaged".to_string())
        };
        let f = self.state_file();
        if !f.exists() && !f.with_extension("json.bak").exists() {
            return Ok(Default::default());
        }
        read(&f).or_else(|e| read(&f.with_extension("json.bak")).map_err(|_| format!("the list of what's installed can't be read ({e}): nothing was changed")))
    }

    fn save(&self, s: &serde_json::Map<String, Value>) -> R<()> {
        std::fs::create_dir_all(&self.base).map_err(e2s)?;
        let f = self.state_file();
        if std::fs::read(&f).ok().is_some_and(|b| serde_json::from_slice::<Value>(&b).is_ok_and(|v| v.is_object())) {
            std::fs::copy(&f, f.with_extension("json.bak")).map_err(e2s)?;
        }
        let text = serde_json::to_string_pretty(&Value::Object(s.clone())).map_err(e2s)? + "\n";
        etc::replace(&f, &text, 0o644).map_err(e2s)
    }

    fn change(&self, id: &str, f: impl FnOnce(&mut Value)) -> R<()> {
        let mut s = self.state()?;
        if let Some(v) = s.get_mut(id) {
            f(v);
        }
        self.save(&s)
    }

    fn at(&self, id: &str, version: &str) -> PathBuf {
        self.base.join(id).join(version)
    }

    fn kept(&self, id: &str, version: &str) -> R<Extra> {
        if !layers::safe(id) || !layers::safe(version) {
            return Err("a bad name".into());
        }
        let b = std::fs::read(self.at(id, version).join("extra.json")).map_err(|e| format!("{id} {version} isn't whole ({e})"))?;
        serde_json::from_slice(&b).ok().and_then(|v| Extra::from_json(&v)).ok_or_else(|| format!("{id} {version} isn't whole"))
    }

    fn ctl(&self, args: &[&str]) -> bool {
        !self.quiet && Command::new("systemctl").args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }

    // ------------------------------------------------------------------ getting

    /// A command that Hearth has itself is never replaced.
    fn command_free(&self, x: &Extra) -> R<()> {
        for name in x.commands().keys() {
            let p = self.root.join("usr/bin").join(name);
            let ours = std::fs::read_link(&p).is_ok_and(|t| t.starts_with(&self.run) || t.starts_with("/run/hearth/extras"));
            if !ours && std::fs::symlink_metadata(&p).is_ok() {
                return Err(format!("{} brings a command this Hearth already has ({name})", x.name));
            }
            for (id, v) in self.state()? {
                let other = v["version"].as_str().and_then(|v| self.kept(&id, v).ok());
                if id != x.id && other.as_ref().is_some_and(|o| o.commands().contains_key(name)) {
                    return Err(format!("{} brings a command {} already has ({name})", x.name, other.map(|o| o.name).unwrap_or_default()));
                }
            }
        }
        Ok(())
    }

    /// Checked, unpacked, tried; nothing is used yet. Its folder is only there when all of it is right.
    pub fn unpack(&self, x: &Extra, file: &Path) -> R<()> {
        self.command_free(x)?;
        let len = std::fs::metadata(file).map_err(e2s)?.len();
        if len != x.size || layers::sha256_of(file).map_err(e2s)? != x.sha256 {
            return Err(format!("the download of {} isn't what the Store's list says, so nothing changed", x.name));
        }
        let home = self.base.join(&x.id);
        let new = home.join(".new");
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(new.join("files")).map_err(e2s)?;
        let done = self.fill(x, file, &new);
        if let Err(e) = done {
            let _ = std::fs::remove_dir_all(&new);
            return Err(e);
        }
        let to = self.at(&x.id, &x.version);
        let _ = std::fs::remove_dir_all(&to);
        unsafe { libc::sync() };
        std::fs::rename(&new, &to).map_err(e2s)?;
        std::fs::File::open(&home).and_then(|d| d.sync_all()).map_err(e2s)
    }

    fn fill(&self, x: &Extra, file: &Path, new: &Path) -> R<()> {
        let files = new.join("files");
        let kind = x.url.rsplit('/').next().unwrap_or("").to_lowercase();
        let tool = |mut c: Command| -> R<()> {
            let o = c.output().map_err(|e| format!("couldn't unpack {}: {e}", x.name))?;
            o.status.success().then_some(()).ok_or_else(|| format!("couldn't unpack {}: {}", x.name, String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").trim()))
        };
        if kind.ends_with(".tar.gz") || kind.ends_with(".tgz") {
            let f = std::fs::File::open(file).map_err(e2s)?;
            let mut a = tar::Archive::new(flate2::read::GzDecoder::new(f));
            a.set_preserve_ownerships(false);
            a.unpack(&files).map_err(|e| format!("couldn't unpack {}: {e}", x.name))?;
        } else if kind.ends_with(".bz2") && !kind.ends_with(".tar.bz2") {
            // one program, packed by itself: it gets the name the list runs it by
            let name = x.commands().into_values().next().map(|c| c.run).unwrap_or_default();
            let out = std::fs::File::create(files.join(name)).map_err(e2s)?;
            let mut c = Command::new("bzip2");
            c.arg("-dc").arg(file).stdout(out);
            tool(c)?;
        } else {
            let open = |f: &Path, to: &Path| {
                let mut c = Command::new("bsdtar");
                c.args(["-x", "--no-same-owner", "--no-same-permissions", "-f"]).arg(f).arg("-C").arg(to);
                tool(c)
            };
            if kind.ends_with(".deb") {
                // Only the files in it: what its own scripts would do is in the list, or isn't done.
                let deb = new.join("deb");
                std::fs::create_dir_all(&deb).map_err(e2s)?;
                open(file, &deb)?;
                let data = std::fs::read_dir(&deb).map_err(e2s)?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("data.tar")));
                open(&data.ok_or_else(|| format!("{} isn't packed the way the list says", x.name))?, &files)?;
                std::fs::remove_dir_all(&deb).map_err(e2s)?;
            } else {
                open(file, &files)?;
            }
        }
        if let Some(take) = x.put["take"].as_str() {
            let (from, tmp) = (files.join(take), new.join("inner"));
            if !std::fs::symlink_metadata(&from).is_ok_and(|m| m.is_dir()) {
                return Err(format!("{} isn't packed the way the list says", x.name));
            }
            std::fs::rename(from, &tmp).map_err(e2s)?;
            std::fs::remove_dir_all(&files).map_err(e2s)?;
            std::fs::rename(&tmp, &files).map_err(e2s)?;
        }
        for _ in 0..x.put["strip"].as_u64().unwrap_or(0) {
            let v: Vec<PathBuf> = std::fs::read_dir(&files).map_err(e2s)?.flatten().map(|e| e.path()).collect();
            let [one] = v.as_slice() else { return Err(format!("{} isn't packed the way the list says", x.name)) };
            let tmp = new.join("inner");
            std::fs::rename(one, &tmp).map_err(e2s)?;
            std::fs::remove_dir(&files).map_err(e2s)?;
            std::fs::rename(&tmp, &files).map_err(e2s)?;
        }
        for (n, text) in x.files() {
            let f = files.join(&n);
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d).map_err(e2s)?;
            }
            std::fs::write(&f, self.told(x, &text)).map_err(e2s)?;
        }
        let commands = x.commands();
        for (n, c) in &commands {
            let p = files.join(&c.run);
            if !p.is_file() {
                return Err(format!("{} doesn't have the program it should ({n}), so nothing changed", x.name));
            }
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).map_err(e2s)?;
        }
        safe_tree(&files, &files)?;
        for c in commands.values() {
            if let Some(why) = elf::cant_start(&files.join(&c.run), &files, &self.root) {
                return Err(format!("{} {} can't run here: {why}. Nothing changed", x.name, x.version));
            }
        }
        if let Some(argv) = x.put["check"].as_array() {
            self.try_it(x, &files, &argv.iter().filter_map(Value::as_str).collect::<Vec<_>>())?;
        }
        let text = serde_json::to_string_pretty(&x.raw).map_err(e2s)? + "\n";
        etc::replace(&new.join("extra.json"), &text, 0o644).map_err(e2s)
    }

    /// Its own "which version are you", as nobody, before anything uses it.
    fn try_it(&self, x: &Extra, files: &Path, argv: &[&str]) -> R<()> {
        use std::os::unix::process::CommandExt;
        let commands = x.commands();
        let Some((name, rest)) = argv.split_first() else { return Ok(()) };
        let run = commands.get(*name).ok_or_else(|| format!("{}: its check asks for a command it doesn't have", x.name))?;
        let mut c = Command::new(files.join(&run.run));
        c.args(rest).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", "/tmp").current_dir("/").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        if unsafe { libc::geteuid() } == 0 {
            c.uid(65534).gid(65534);
        }
        // ("Text file busy": something else that was starting a program just then still had this one's file open, for a moment)
        let mut p = (0..40).find_map(|_| match c.spawn() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                None
            }
            r => Some(r),
        }).unwrap_or_else(|| c.spawn()).map_err(|e| format!("{} doesn't start here ({e}), so nothing changed", x.name))?;
        for _ in 0..300 {
            if let Some(s) = p.try_wait().map_err(e2s)? {
                if s.success() {
                    return Ok(());
                }
                let said = p.wait_with_output().map(|o| String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("").to_string()).unwrap_or_default();
                return Err(format!("{} doesn't work here ({s}{}{said}), so nothing changed", x.name, if said.is_empty() { "" } else { ": " }));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = p.kill();
        let _ = p.wait();
        Err(format!("{} didn't answer when it was tried, so nothing changed", x.name))
    }

    /// `@here@` in the list's texts is where its files are, the same whichever version is used.
    fn told(&self, x: &Extra, text: &str) -> String {
        text.replace("@here@", &self.run.join("at").join(&x.id).to_string_lossy())
    }

    // ------------------------------------------------------------------ using

    /// Its commands and services are there from now on (this start). Services that should run aren't started yet.
    fn show(&self, x: &Extra) -> R<()> {
        let files = self.at(&x.id, &x.version).join("files");
        for d in [self.run.join("at"), self.run.join("bin"), self.units.clone(), self.user_units.clone()] {
            std::fs::create_dir_all(&d).map_err(|e| format!("couldn't make {}: {e}", d.display()))?;
        }
        link(&files, &self.run.join("at").join(&x.id))?;
        for (name, c) in x.commands() {
            let at = self.run.join("bin").join(&name);
            let real = self.run.join("at").join(&x.id).join(&c.run);
            if c.env.is_empty() {
                link(&real, &at)?;
            } else {
                // (what's already set is the person's, and stays)
                let set: String = c.env.iter().map(|(k, v)| format!("export {k}=\"${{{k}:-{}}}\"\n", self.told(x, v))).collect();
                let _ = std::fs::remove_file(&at);
                etc::replace(&at, &format!("#!/bin/sh\n{set}exec {} \"$@\"\n", real.display()), 0o755).map_err(e2s)?;
            }
            if std::fs::symlink_metadata(self.root.join("usr/bin").join(&name)).is_err() {
                let _ = std::fs::create_dir_all(self.local.join("bin"));
                link(&at, &self.local.join("bin").join(&name))?;
            }
        }
        // Its menu entry: a link to this start's, so one that's left off isn't in the menu.
        for (n, text) in x.map("menu") {
            let at = self.run.join("menu").join(&n);
            let _ = std::fs::create_dir_all(self.run.join("menu"));
            etc::replace(&at, &self.told(x, &text), 0o644).map_err(e2s)?;
            let _ = std::fs::create_dir_all(self.local.join("share/applications"));
            link(&at, &self.local.join("share/applications").join(&n))?;
        }
        for (key, dir) in [("services", &self.units), ("user-services", &self.user_units)] {
            for (n, text) in x.map(key) {
                etc::replace(&dir.join(n), &self.told(x, &text), 0o644).map_err(e2s)?;
            }
        }
        Ok(())
    }

    /// A link of ours goes; anything else of that name is somebody else's.
    fn unlink(&self, at: &Path, to: &Path) {
        if std::fs::read_link(at).is_ok_and(|t| t == to) {
            let _ = std::fs::remove_file(at);
        }
    }

    /// Nothing of it is there any more (its files stay).
    fn hide(&self, x: &Extra) {
        for (name, _) in x.commands() {
            let at = self.run.join("bin").join(&name);
            let _ = std::fs::remove_file(&at);
            self.unlink(&self.local.join("bin").join(&name), &at);
        }
        for n in x.map("menu").keys() {
            let at = self.run.join("menu").join(n);
            let _ = std::fs::remove_file(&at);
            self.unlink(&self.local.join("share/applications").join(n), &at);
        }
        for (key, dir) in [("services", &self.units), ("user-services", &self.user_units)] {
            for n in x.map(key).keys() {
                let _ = std::fs::remove_file(dir.join(n));
            }
        }
        let _ = std::fs::remove_file(self.run.join("at").join(&x.id));
    }

    fn running(&self, x: &Extra) -> Vec<String> {
        x.map("services").into_keys().filter(|n| self.ctl(&["is-active", "--quiet", n])).collect()
    }

    /// Starts what should run: what ran before, what a person or Settings turned on, what the list says starts with it.
    fn start(&self, x: &Extra, before: &[String]) -> R<()> {
        self.ctl(&["daemon-reload"]);
        let on = x.put["start"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
        let mut asked = Vec::new();
        for n in x.map("services").into_keys() {
            if before.contains(&n) || on.contains(&n) || self.ctl(&["is-enabled", "--quiet", &n]) {
                self.ctl(&["start", &n]);
                asked.push(n);
            }
        }
        if asked.is_empty() || self.quiet {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(3));
        match asked.iter().find(|n| self.ctl(&["is-failed", "--quiet", n])) {
            Some(n) => Err(format!("{} {} didn't start ({n})", x.name, x.version)),
            None => Ok(()),
        }
    }

    /// The version that's unpacked is the one used from now on; the one before stays to go back to. When its service doesn't
    /// start, the one before is used again at once.
    pub fn switch(&self, id: &str, version: &str) -> R<()> {
        let x = self.kept(id, version)?;
        let mut s = self.state()?;
        let was = s.get(id).cloned().unwrap_or(Value::Null);
        let old = was["version"].as_str().filter(|v| *v != version).and_then(|v| self.kept(id, v).ok());
        let ran = old.as_ref().map(|o| self.running(o)).unwrap_or_else(|| self.running(&x));
        for n in &ran {
            self.ctl(&["stop", n]);
        }
        if let Some(o) = &old {
            self.hide(o);
        }
        let previous = old.as_ref().map(|o| o.version.clone()).or_else(|| was["previous"].as_str().map(str::to_string)).filter(|p| p != version && self.at(id, p).is_dir());
        // written down before it's used: a PC that stops now finds it here, unproven, with one try gone
        s.insert(id.into(), json!({"version": version, "previous": previous, "name": x.name, "installed": now(), "proven": "", "tries": 1}));
        self.save(&s)?;
        unsafe { libc::sync() };
        if let Err(e) = self.show(&x).and_then(|_| self.start(&x, &ran)) {
            for n in self.running(&x) {
                self.ctl(&["stop", &n]);
            }
            self.hide(&x);
            let mut s = self.state()?;
            let back = match &old {
                Some(o) => {
                    s.insert(id.into(), was);
                    self.save(&s)?;
                    self.show(o).and_then(|_| self.start(o, &ran)).is_ok()
                }
                None => {
                    s.remove(id);
                    self.save(&s)?;
                    let _ = std::fs::remove_dir_all(self.base.join(id));
                    self.ctl(&["daemon-reload"]);
                    false
                }
            };
            return Err(format!("{e}{}", if back { format!(", so {} is used again", old.map(|o| o.version).unwrap_or_default()) } else { ", so nothing was installed".into() }));
        }
        self.tidy(id);
        Ok(())
    }

    /// Only the version used and the one before it stay.
    fn tidy(&self, id: &str) {
        let Ok(s) = self.state() else { return };
        let keep: Vec<&str> = [s[id]["version"].as_str(), s[id]["previous"].as_str()].into_iter().flatten().collect();
        for e in std::fs::read_dir(self.base.join(id)).into_iter().flatten().flatten() {
            if !keep.contains(&e.file_name().to_string_lossy().as_ref()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    pub fn back(&self, id: &str) -> R<String> {
        let s = self.state()?;
        let p = s.get(id).and_then(|v| v["previous"].as_str()).ok_or("there's no version before this one here")?.to_string();
        self.switch(id, &p)?;
        Ok(p)
    }

    /// Off this PC, completely. What it kept for itself (`data` in the list: Tailscale's sign-in) stays unless asked.
    pub fn remove(&self, id: &str, data: bool) -> R<()> {
        let mut s = self.state()?;
        let v = s.get(id).cloned().ok_or("it isn't on this PC")?;
        if let Some(x) = v["version"].as_str().and_then(|v| self.kept(id, v).ok()) {
            for n in x.map("services").keys() {
                self.ctl(&["disable", "--now", n]);
            }
            self.hide(&x);
            if data {
                for d in x.put["data"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    // only a folder of its own under /var/lib
                    if d.strip_prefix("/var/lib/").is_some_and(layers::safe) {
                        let _ = std::fs::remove_dir_all(self.root.join(d.trim_start_matches('/')));
                    }
                }
            }
        }
        s.remove(id);
        self.save(&s)?;
        std::fs::remove_dir_all(self.base.join(id)).map_err(|e| format!("couldn't take all of it away: {e}"))?;
        self.ctl(&["daemon-reload"]);
        Ok(())
    }

    /// One that was left off is tried again.
    pub fn retry(&self, id: &str) -> R<()> {
        let s = self.state()?;
        let v = s.get(id).and_then(|v| v["version"].as_str()).ok_or("it isn't on this PC")?.to_string();
        self.change(id, |v| {
            v["off"] = Value::Null;
            v["tries"] = 1.into();
            v["proven"] = "".into();
        })?;
        let x = self.kept(id, &v)?;
        self.show(&x)?;
        self.start(&x, &[])
    }

    /// At a start, once the screen is up: everything installed is there. What to say about the ones left off.
    pub fn use_all(&self) -> R<Vec<String>> {
        if !self.quiet {
            crate::accounts::sub_ids(Path::new("/etc")); // (people from before Podman, or from another Hearth)
        }
        let mut s = self.state()?;
        let mut said = Vec::new();
        let mut use_ = Vec::new();
        for (id, v) in s.iter_mut() {
            let version = v["version"].as_str().unwrap_or("").to_string();
            let name = v["name"].as_str().unwrap_or(id).to_string();
            let mut off = |v: &mut Value, why: String| {
                said.push(format!("{name} {version} is left off: {why}"));
                v["off"] = why.into();
            };
            if v["off"].is_string() {
                // (what the one before a system update couldn't do, this system may)
                if v["ground"].as_str() == Some(self.ground.as_str()) {
                    let why = v["off"].as_str().unwrap_or("").to_string();
                    off(v, why);
                    continue;
                }
                v["off"] = Value::Null;
                v["tries"] = 0.into();
            }
            v["ground"] = self.ground.clone().into();
            let x = match self.kept(id, &version) {
                Ok(x) => x,
                Err(e) => {
                    off(v, format!("{e}. Get it again in the Hearth Store"));
                    continue;
                }
            };
            if v["proven"].as_str() != Some(self.ground.as_str()) {
                let tries = v["tries"].as_u64().unwrap_or(0);
                if tries >= TRIES {
                    off(v, format!("the PC stopped {tries} times right after it started"));
                    continue;
                }
                let files = self.at(id, &version).join("files");
                if let Some(why) = x.commands().values().find_map(|c| elf::cant_start(&files.join(&c.run), &files, &self.root)) {
                    off(v, why);
                    continue;
                }
                v["tries"] = (tries + 1).into();
            }
            use_.push(x);
        }
        if s.is_empty() {
            return Ok(said);
        }
        self.save(&s)?;
        unsafe { libc::sync() };
        for x in use_ {
            if let Err(e) = self.show(&x).and_then(|_| self.start(&x, &[])) {
                said.push(e);
            }
        }
        Ok(said)
    }

    /// The PC has gone on for a while with them, or is being turned off in the ordinary way: they're harmless here.
    pub fn proven(&self, all: bool) -> R<()> {
        let was = self.state()?;
        let mut s = was.clone();
        for v in s.values_mut().filter(|v| !v["off"].is_string()) {
            v["tries"] = 0.into();
            v["ground"] = self.ground.clone().into();
            if all {
                v["proven"] = self.ground.clone().into();
            }
        }
        if s == was { Ok(()) } else { self.save(&s) }
    }

    /// As the Store reads its system parts: id -> version, whether it's for this system, the version that doesn't work.
    pub fn status(&self) -> R<Value> {
        let mut out = serde_json::Map::new();
        for (id, v) in self.state()? {
            let there = v["version"].as_str().is_some_and(|x| self.kept(&id, x).is_ok());
            let bad: Vec<Value> = if v["off"].is_string() { vec![v["version"].clone()] } else { vec![] };
            out.insert(id, json!({"version": v["version"], "previous": v["previous"], "name": v["name"], "installed": v["installed"], "fits": there, "bad": bad, "off": v["off"]}));
        }
        Ok(Value::Object(out))
    }
}

/// Everything in it is root's, only root can change it, nothing gets rights from its file, and no link leads out of it.
fn safe_tree(top: &Path, dir: &Path) -> R<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = unsafe { libc::geteuid() } == 0;
    for e in std::fs::read_dir(dir).map_err(e2s)?.flatten() {
        let (p, t) = (e.path(), e.file_type().map_err(e2s)?);
        if t.is_symlink() {
            let to = std::fs::read_link(&p).map_err(e2s)?;
            let mut deep = p.parent().and_then(|d| d.strip_prefix(top).ok()).map(|d| d.components().count() as i64).unwrap_or(0);
            for c in to.components() {
                match c {
                    std::path::Component::ParentDir => deep -= 1,
                    std::path::Component::Normal(_) => deep += 1,
                    std::path::Component::CurDir => {}
                    _ => deep = -1,
                }
                if deep < 0 {
                    return Err(format!("it has a link that leads out of it ({}), so nothing changed", e.file_name().to_string_lossy()));
                }
            }
            continue;
        }
        if !t.is_dir() && !t.is_file() {
            return Err(format!("it has something that isn't a file in it ({}), so nothing changed", e.file_name().to_string_lossy()));
        }
        if root {
            std::os::unix::fs::chown(&p, Some(0), Some(0)).map_err(e2s)?;
        }
        let mode = std::fs::metadata(&p).map_err(e2s)?.permissions().mode();
        let mode = if t.is_dir() || mode & 0o100 != 0 { 0o755 } else { 0o644 };
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).map_err(e2s)?;
        if t.is_dir() {
            safe_tree(top, &p)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pc {
        d: PathBuf,
        e: Extras,
    }
    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.d);
        }
    }

    fn pc(name: &str) -> Pc {
        let d = std::env::temp_dir().join(format!("hearth-extras-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("root/usr/bin")).unwrap();
        let e = Extras { base: d.join("extras"), run: d.join("run"), root: d.join("root"), units: d.join("units"), user_units: d.join("user-units"), local: d.join("local"), ground: "a 1".into(), quiet: true };
        Pc { d, e }
    }

    fn packed(pc: &Pc, id: &str, version: &str, says: &str, more: Value) -> (Extra, PathBuf) {
        let f = pc.d.join(format!("{id}-{version}.tar.gz"));
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(&f).unwrap(), flate2::Compression::fast()));
        let body = format!("#!/bin/sh\n{says}\n");
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o6777);
        h.set_cksum();
        t.append_data(&mut h, format!("{id}-{version}/{id}"), body.as_bytes()).unwrap();
        if more["link"].is_string() {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            t.append_link(&mut h, format!("{id}-{version}/link"), more["link"].as_str().unwrap()).unwrap();
        }
        t.into_inner().unwrap().finish().unwrap();
        let mut put = json!({"strip": 1, "commands": {id: id}, "check": [id, "version"], "services": {format!("{id}d.service"): "[Service]\nExecStart=@here@/x\n"}, "menu": {format!("{id}.desktop"): "[Desktop Entry]\nName=It\n"}});
        for (k, v) in more["put"].as_object().into_iter().flatten() {
            put[k] = v.clone();
        }
        let v = json!({"name": id.to_uppercase(), "part": {"id": id, "version": version, "os": "scratch", "url": format!("https://x/{id}.tar.gz"),
            "sha256": layers::sha256_of(&f).unwrap(), "size": std::fs::metadata(&f).unwrap().len()}, "put": put});
        (Extra::from_json(&v).unwrap(), f)
    }

    fn says(pc: &Pc, name: &str) -> String {
        Command::new(pc.e.run.join("bin").join(name)).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "gone".into())
    }

    #[test]
    fn got_updated_taken_back_and_removed_without_a_trace() {
        use std::os::unix::fs::PermissionsExt;
        let p = pc("life");
        let (x, f) = packed(&p, "thing", "1", "echo one", Value::Null);
        p.e.unpack(&x, &f).unwrap();
        p.e.switch("thing", "1").unwrap();
        assert_eq!(says(&p, "thing"), "one");
        assert_eq!(std::fs::metadata(p.e.run.join("at/thing/thing")).unwrap().permissions().mode() & 0o7777, 0o755, "no rights from the file");
        assert!(std::fs::read_to_string(p.e.units.join("thingd.service")).unwrap().contains(&format!("{}/at/thing/x", p.e.run.display())));
        assert!(p.e.local.join("bin/thing").exists(), "a name the image has no place for");
        assert!(std::fs::read_to_string(p.e.local.join("share/applications/thing.desktop")).unwrap().contains("Name=It"));
        let (x, f) = packed(&p, "thing", "2", "echo two", Value::Null);
        p.e.unpack(&x, &f).unwrap();
        p.e.switch("thing", "2").unwrap();
        assert_eq!(says(&p, "thing"), "two");
        assert_eq!(p.e.back("thing").unwrap(), "1");
        assert_eq!(says(&p, "thing"), "one");
        assert_eq!(p.e.back("thing").unwrap(), "2", "and forward again");
        p.e.remove("thing", false).unwrap();
        assert_eq!(says(&p, "thing"), "gone");
        for gone in [p.e.base.join("thing"), p.e.units.join("thingd.service"), p.e.local.join("bin/thing"), p.e.local.join("share/applications/thing.desktop"), p.e.run.join("at/thing")] {
            assert!(std::fs::symlink_metadata(&gone).is_err(), "{}", gone.display());
        }
        assert_eq!(p.e.status().unwrap(), json!({}));
    }

    #[test]
    fn what_isnt_right_changes_nothing() {
        let p = pc("bad");
        let (x, f) = packed(&p, "thing", "1", "echo one", Value::Null);
        p.e.unpack(&x, &f).unwrap();
        p.e.switch("thing", "1").unwrap();
        // not what the list says
        let (mut x, f) = packed(&p, "thing", "2", "echo two", Value::Null);
        x.sha256 = "0".repeat(64);
        assert!(p.e.unpack(&x, &f).unwrap_err().contains("isn't what the Store's list says"));
        // it doesn't work when it's tried
        let (x, f) = packed(&p, "thing", "3", "echo broken >&2; exit 3", Value::Null);
        assert!(p.e.unpack(&x, &f).unwrap_err().contains("broken"));
        // a link out of its own folder
        for l in ["/etc/passwd", "../../../x"] {
            let (x, f) = packed(&p, "thing", "4", "echo four", json!({"link": l}));
            assert!(p.e.unpack(&x, &f).unwrap_err().contains("leads out"), "{l}");
        }
        // a program that isn't in it
        let (x, f) = packed(&p, "thing", "5", "echo five", json!({"put": {"commands": {"thing": "thing", "other": "other"}}}));
        assert!(p.e.unpack(&x, &f).unwrap_err().contains("doesn't have the program"));
        assert_eq!(says(&p, "thing"), "one");
        assert_eq!(std::fs::read_dir(p.e.base.join("thing")).unwrap().count(), 1, "nothing half done is left");
        // a command Hearth has
        std::fs::write(p.e.root.join("usr/bin/other"), "").unwrap();
        let (x, f) = packed(&p, "other", "1", "echo", Value::Null);
        assert!(p.e.unpack(&x, &f).unwrap_err().contains("already has"));
        // names that lead elsewhere are never read
        let v = |k: &str, to: Value| {
            let mut r = x.raw.clone();
            if k == "id" { r["part"]["id"] = to } else { r["put"][k] = to }
            Extra::from_json(&r).is_none()
        };
        assert!(v("id", "../x".into()) && v("commands", json!({"a": "../../bin/sh"})) && v("services", json!({"../x.service": ""})) && v("files", json!({"/etc/x": ""})));
    }

    #[test]
    fn one_that_stops_the_pc_is_left_off_after_two_starts() {
        let p = pc("stops");
        let (x, f) = packed(&p, "thing", "1", "echo one", Value::Null);
        p.e.unpack(&x, &f).unwrap();
        p.e.switch("thing", "1").unwrap(); // the first try, and the PC stops
        let again = |e: &Extras| {
            let _ = std::fs::remove_dir_all(&e.run);
            e.use_all().unwrap()
        };
        assert!(again(&p.e).is_empty()); // the second, and it stops again
        assert_eq!(says(&p, "thing"), "one");
        let said = again(&p.e);
        assert!(said[0].contains("the PC stopped 2 times"), "{said:?}");
        assert_eq!(says(&p, "thing"), "gone");
        assert_eq!(p.e.status().unwrap()["thing"]["bad"], json!(["1"]));
        assert!(!again(&p.e).is_empty(), "it stays off");
        p.e.retry("thing").unwrap();
        p.e.proven(true).unwrap();
        for _ in 0..5 {
            assert!(again(&p.e).is_empty(), "one that has shown it works isn't counted");
        }
        // a new system: asked again
        let e = Extras { ground: "b 2".into(), base: p.e.base.clone(), run: p.e.run.clone(), root: p.e.root.clone(), units: p.e.units.clone(), user_units: p.e.user_units.clone(), local: p.e.local.clone(), quiet: true };
        assert!(again(&e).is_empty() && again(&e).is_empty() && !again(&e).is_empty());
    }

    #[test]
    fn what_was_installed_isnt_forgotten_when_the_list_of_it_breaks() {
        let p = pc("kept");
        let (x, f) = packed(&p, "thing", "1", "echo one", Value::Null);
        p.e.unpack(&x, &f).unwrap();
        p.e.switch("thing", "1").unwrap();
        p.e.proven(true).unwrap();
        std::fs::write(p.e.state_file(), "{").unwrap();
        assert_eq!(p.e.status().unwrap()["thing"]["version"], "1", "from the copy beside it");
        std::fs::write(p.e.state_file().with_extension("json.bak"), "").unwrap();
        assert!(p.e.state().is_err() && p.e.use_all().is_err() && p.e.remove("thing", false).is_err());
        assert_eq!(std::fs::read_to_string(p.e.state_file()).unwrap(), "{", "never written over");
    }

    #[test]
    fn the_stores_own_list_counts_only_when_signed() {
        use ed25519_dalek::{Signer, SigningKey};
        let sk = SigningKey::from_bytes(&[7; 32]);
        let key = sk.verifying_key().to_bytes();
        let list = |v: &str, os: &str| json!({"extras": [{"name": "T", "part": {"id": "t", "version": v, "os": os, "url": "https://x/t.tgz", "sha256": "a".repeat(64), "size": 1}, "put": {"commands": {"t": "t"}}}]}).to_string();
        let own = list("1.9", "scratch");
        let v = |t: &str, sig: &str| offers(own.as_bytes(), Some((t.as_bytes(), sig)), Some(&key), "scratch").unwrap()[0].version.clone();
        let sign = |t: &str| layers::hex(&sk.sign(t.as_bytes()).to_bytes());
        assert_eq!(v(&list("1.10", "scratch"), &sign(&list("1.10", "scratch"))), "1.10");
        assert_eq!(v(&list("1.10", "scratch"), &sign("something else")), "1.9");
        assert_eq!(v(&list("1.8", "scratch"), &sign(&list("1.8", "scratch"))), "1.9", "never an older one");
        assert_eq!(v(&list("1.10", "1.18"), &sign(&list("1.10", "1.18"))), "1.9", "not one for Debian");
    }
}
