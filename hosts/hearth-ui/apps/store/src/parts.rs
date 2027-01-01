//! Quick updates for Hearth's own apps and Mantel (Hearth OS 1.17; docs/HEARTH-STORE.md "Quick updates"; mockups
//! docs/mockups/1.17-quick-updates). The work is done by `/usr/libexec/hearth/hearth-part`, the same helper every
//! app's start asks which copy to use, so the Store and the starts never disagree: the Store only reads what's
//! installed (its part.json and its failures) and asks the helper to install, remove or try again.

use crate::catalog::Part;
use std::path::PathBuf;

/// The helper (HEARTH_PART for the tests' fixture).
pub fn helper() -> PathBuf {
    std::env::var_os("HEARTH_PART").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/libexec/hearth/hearth-part"))
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/nonexistent"))
}

fn root() -> PathBuf {
    std::env::var_os("HEARTH_PARTS").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share/hearth/parts"))
}

fn state_dir() -> PathBuf {
    std::env::var_os("HEARTH_PARTS_STATE").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state/hearth/parts"))
}

fn run_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// What's installed of one part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Have {
    pub version: String,
    pub os: String,
    /// When it was installed (unix time).
    pub installed: i64,
    /// Failed starts in a row of this version (2: the built-in one until the next version).
    pub fails: u32,
    /// It failed in this sign-in (the built-in one until you sign in again).
    pub failed_now: bool,
    /// Its part.json is there but its program (or Mantel's folder) isn't: the copy can't run, so it isn't installed
    /// (red flag 18: checked live, never taken from part.json alone). Get / Update puts it back.
    pub missing: bool,
}

impl Have {
    /// The built-in one is used instead of it until the next version (it didn't start twice).
    pub fn gave_up(&self) -> bool {
        self.fails >= 2
    }
}

fn json(p: PathBuf) -> Option<serde_json::Value> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// The part's copy in your home folder, if there is one.
pub fn have(id: &str) -> Option<Have> {
    if id.is_empty() || id.contains('/') || id.starts_with('.') {
        return None;
    }
    let i = json(root().join(id).join("part.json"))?;
    let s = |k: &str| i.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let version = s("version");
    if version.is_empty() {
        return None;
    }
    let st = json(state_dir().join(format!("{id}.json"))).unwrap_or_default();
    let fails = if st.get("version").and_then(|x| x.as_str()) == Some(version.as_str()) { st.get("fails").and_then(|x| x.as_u64()).unwrap_or(0) as u32 } else { 0 };
    let os = match i.get("os") {
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
        _ => s("os"),
    };
    // Where hearth-part runs it from (its `chosen`): <id>/<version>/<path>. Missing: nothing of it can run.
    let inner = s("path");
    let inner = inner.trim_matches('/');
    let prog = if inner.is_empty() { root().join(id).join(&version) } else { root().join(id).join(&version).join(inner) };
    let missing = inner.split('/').any(|x| x == "..") || version.contains('/') || !prog.exists();
    Some(Have { version, os, installed: i.get("installed").and_then(|x| x.as_i64()).unwrap_or(0), fails, failed_now: run_dir().join(format!("hearth-part-{id}.failed")).exists(), missing })
}

/// The part's copy in your home folder is there and can run (its program, not only its part.json).
pub fn usable(id: &str) -> bool {
    have(id).map(|h| !h.missing).unwrap_or(false)
}

/// Made for this Hearth OS: "1.17" fits 1.17 and 1.17.2 (never 1.170); nothing known: no.
pub fn fits(made_for: &str, here: &str) -> bool {
    let one = |here: &str| !here.is_empty() && made_for.split(',').map(str::trim).any(|m| !m.is_empty() && (here == m || here.starts_with(&format!("{m}."))));
    one(here.trim()) || also().os.iter().any(|o| one(o))
}

/// Hearth from scratch: what it takes besides what's made for it (the system's own also-for.json; hearth-part there checks that a
/// copy can start before it's put in). Hearth OS on Debian has no such file, and nothing changes there.
#[derive(Debug, Default)]
pub struct Also {
    pub os: Vec<String>,
    /// The Store's mark "runsOn" this system goes by, up to which number (its name is what the system says it is: "scratch").
    pub runs: std::collections::BTreeMap<String, u64>,
    /// The Store version the built-in copy is as new as.
    pub built_in: std::collections::BTreeMap<String, String>,
    /// Parts of which only a copy that knows that system works there: offered when the list marks it so ("runsOn"), and not before.
    pub must_know: std::collections::BTreeSet<String>,
    /// What can't work there (by the entry's or the part's id), and what to use instead.
    pub not_here: std::collections::BTreeMap<String, String>,
    /// The same, up to a version (app → version, why).
    pub not_yet: std::collections::BTreeMap<String, (String, String)>,
    /// What an app from its own release is started with there (app → its argument).
    pub start_with: std::collections::BTreeMap<String, String>,
}

pub fn also() -> &'static Also {
    static A: std::sync::OnceLock<Also> = std::sync::OnceLock::new();
    A.get_or_init(|| also_from(&json(std::env::var_os("HEARTH_ALSO_FOR").map(PathBuf::from).unwrap_or_else(|| "/usr/share/hearth/store/also-for.json".into())).unwrap_or_default()))
}

pub fn also_from(v: &serde_json::Value) -> Also {
    let map = |k: &str| v.get(k).and_then(|m| m.as_object()).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
    Also {
        must_know: v.get("mustHave").and_then(|m| m.as_object()).into_iter().flatten().map(|(k, _)| k.clone()).collect(),
        runs: v.get("runs").and_then(|m| m.as_object()).into_iter().flatten().filter_map(|(k, n)| Some((k.clone(), n.as_u64()?))).collect(),
        os: v.get("os").and_then(|o| o.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(), built_in: map("builtIn"), not_here: map("notHere"), start_with: map("startWith"),
        not_yet: v.get("notYet").and_then(|m| m.as_object()).into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), (v.get(0)?.as_str()?.to_string(), v.get(1)?.as_str()?.to_string())))).collect(),
    }
}

/// Which Hearth OS a part in the list is for: this system's own name when the list says it runs on it ("runsOn", tools/store-runs-on.py),
/// whatever Hearth OS on Debian is called by then; else what "os" says, as always.
pub fn made_for(os: String, marks: Option<&serde_json::Value>, also: &Also) -> String {
    let mine = |(k, n): (&String, &u64)| marks?.get(k)?.as_u64().filter(|m| (1..=*n).contains(m)).map(|_| k.clone());
    also.runs.iter().find_map(mine).unwrap_or(os)
}

/// The same for the part `id`. One that has to know this system, and isn't marked as one that does, is for no system that's here: it would be fetched
/// and then refused, and the person told of an update that can't be (the owner's laptop, Dec 31, 2026: Mantel, Settings, the Store itself).
pub fn made_for_part(id: &str, os: String, marks: Option<&serde_json::Value>, also: &Also) -> String {
    let to = made_for(os, marks, also);
    if also.must_know.contains(id) && !also.runs.contains_key(&to) { "another system".into() } else { to }
}

/// The version of the built-in copy of a part: Hearth OS's own, or what the system says it is.
pub fn built_in(id: &str, hearth: &str) -> String {
    also().built_in.get(id).cloned().unwrap_or_else(|| hearth.to_string())
}

/// A version hearth-part refused on this PC because it can't run on it (its version, why): never offered again.
pub fn refused(id: &str) -> Option<(String, String)> {
    if id.is_empty() || id.contains('/') {
        return None;
    }
    let v = json(state_dir().join(format!("{id}.refused.json")))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    Some((s("version")?, s("why")?))
}

/// The version that's running now: the Store's copy when it may be used, else the one built into Hearth OS (shown as
/// the Hearth OS version, which is the built-in one's version).
pub fn running(h: Option<&Have>, hearth: &str) -> String {
    match h {
        Some(h) if fits(&h.os, hearth) && !h.gave_up() && !h.failed_now && !h.missing => h.version.clone(),
        _ => hearth.to_string(),
    }
}

/// A test version's update: only once you've got it, made for this Hearth OS, newer than yours.
pub fn test_offer<'a>(p: &'a Part, h: Option<&Have>, hearth: &str) -> Option<&'a Part> {
    let h = h?;
    (fits(&p.os, hearth) && h.version != p.version && crate::newer(&p.version, &h.version)).then_some(p)
}

/// A test version can be got here: made for this Hearth OS (whatever its own number).
pub fn test_fits(p: &Part, hearth: &str) -> bool {
    fits(&p.os, hearth)
}

/// The update to offer: made for this Hearth OS and newer than what runs (and than the built-in one).
pub fn offer<'a>(p: &'a Part, h: Option<&Have>, hearth: &str) -> Option<&'a Part> {
    if !fits(&p.os, hearth) {
        return None;
    }
    // A copy whose program is gone counts as none: the built-in one runs, and the update puts the copy back.
    let h = h.filter(|h| !h.missing);
    let own = built_in(&p.id, hearth);
    let base = match h {
        // (where the built-in copy's own version is known, an older copy that's in use, after going back, counts as what runs)
        Some(h) if fits(&h.os, hearth) && (crate::newer(&h.version, &own) || (also().built_in.contains_key(&p.id) && !h.gave_up() && !h.failed_now)) => h.version.clone(),
        _ => own,
    };
    (crate::newer(&p.version, &base) && h.map(|h| h.version != p.version).unwrap_or(true)).then_some(p)
}

fn helper_run(args: &[&str]) -> Result<(), String> {
    let out = std::process::Command::new(helper()).args(args).output().map_err(|e| format!("Hearth's update helper couldn't start ({e})."))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim_start_matches("hearth-part: ").to_string();
        Err(if last.is_empty() { "The update didn't install; nothing changed.".into() } else { format!("{last}.") })
    }
}

/// Download, check against the signed list's SHA-256, put in place in one step (hearth-part install). Then, for
/// Mantel, its desktop restarts to use it (labwc's autostart starts it again at once; windows stay open).
/// Ok(Some(seconds)) for Mantel: how long its desktop took to come back with the new one (None: not seen within 15 s).
pub fn install(p: &Part) -> Result<Option<u64>, String> {
    install_channel(p, false)
}

/// The same, for the main or the test version (a system part's test version comes from the list's "tests").
pub fn install_channel(p: &Part, test: bool) -> Result<Option<u64>, String> {
    if p.system {
        install_system(p, test)?;
        return Ok(None);
    }
    helper_run(&["install", &p.id, &p.version, &p.url, &p.sha256, &p.os, &p.path])?;
    restart_service_part(&p.id);
    place_app_start(&p.id);
    if p.id == "mantel" || p.id == "mantel-rust" {
        let t0 = std::time::Instant::now();
        restart_mantel();
        return Ok(came_back(t0));
    }
    Ok(None)
}

/// The same, for Update all Hearth apps from another PC (`--update-all`): nothing restarts (not the desktop, not a
/// service): the new version is used from the next sign-in or restart, which is left to the person (the owner's rule:
/// an update tells you when a restart is needed, and never restarts by itself).
pub fn install_quiet(p: &Part, test: bool) -> Result<(), String> {
    if p.system {
        return Err("needs the admin password on that PC: open the Hearth Store there".into());
    }
    helper_run(&["install", &p.id, &p.version, &p.url, &p.sha256, &p.os, &p.path])?;
    // A service's copy is the one its service starts from its next start (nothing restarts now): without this the
    // copy sat unused until the Store was next opened (the Dec 5 Hearth Link 1.18.4 that never ran).
    if crate::paths::fixture().is_none() {
        place_dropin_quiet(&p.id);
        place_app_start(&p.id);
    }
    Ok(())
}

/// A service part's drop-in put in place with nothing restarted (systemd only reads its files again).
pub fn place_dropin_quiet(id: &str) {
    if let Some((id, unit, builtin)) = SERVICE_PARTS.iter().find(|(p, _, _)| *p == id) {
        if let Ok(true) = write_dropin(id, unit, builtin) {
            systemctl(&["daemon-reload"]);
        }
    }
}

/// `use_store_copies` for Update all with no window: the drop-ins, and nothing restarts. Hearth Link itself starts
/// that update, so restarting Hearth Link here would stop the update it had just started.
pub fn use_store_copies_quiet() {
    for (id, _, _) in SERVICE_PARTS {
        if have(id).is_some() {
            place_dropin_quiet(id);
        }
    }
    use_app_copies();
}

/// Whether your desktop's shell is running again (polled for up to 15 s after the restart), and after how long.
fn came_back(t0: std::time::Instant) -> Option<u64> {
    let uid = unsafe { libc::getuid() }.to_string();
    std::thread::sleep(std::time::Duration::from_millis(300));
    while t0.elapsed().as_secs() < 15 {
        let up = ["quickshell -p .*/shell$", "/hearth-mantel session$"]
            .iter()
            .any(|pat| std::process::Command::new("pgrep").args(["-u", &uid, "-f", pat]).stdout(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false));
        if up {
            return Some(t0.elapsed().as_secs().max(1));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    None
}

/// How much of a quick update hearth-part has downloaded so far (bytes), while it installs: the file it downloads
/// into (`.download-*` in the part's folder). None: not downloading (not started, or unpacking).
pub fn downloaded(pid: &str) -> Option<u64> {
    downloaded_in(&root(), pid)
}

/// The same, in a folder of parts (for the test).
pub fn downloaded_in(root: &std::path::Path, pid: &str) -> Option<u64> {
    let dir = root.join(pid);
    std::fs::read_dir(dir).ok()?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(".download-")).filter_map(|f| f.metadata().ok().map(|m| m.len())).max()
}

/// The fraction done (0..1) of a quick update of `size` bytes from what's downloaded (None: size unknown or not
/// downloading; the bar then sweeps).
pub fn fraction(got: Option<u64>, size: u64) -> Option<f32> {
    match (got, size) {
        (Some(g), s) if s > 0 => Some((g as f32 / s as f32).clamp(0.0, 1.0)),
        _ => None,
    }
}

/// Apps that were archived (taken off the Hearth Store's list): a copy still installed is moved out of the way, so
/// what starts Desktop Mode can never pick it again. Mantel in Rust (archived Dec 9, 2026): the labwc autostart built
/// into Hearth OS 1.18.0 starts its Store copy whenever there is one, and on the owner's dad's PC it took over and
/// fell into a gamescope error (Dec 10). Nothing is deleted (it goes to ~/.local/share/hearth/parts-archived) and no
/// setting is changed (red flag 9).
pub const RETIRED: &[&str] = &["mantel-rust"];

/// Moves the retired apps' copies aside; the ones it moved.
pub fn retire_archived() -> Vec<String> {
    retire_in(&root(), RETIRED)
}

pub fn retire_in(parts: &std::path::Path, ids: &[&str]) -> Vec<String> {
    let mut moved = Vec::new();
    let Some(base) = parts.parent() else { return moved };
    let keep = base.join("parts-archived");
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for id in ids {
        let from = parts.join(id);
        if !from.is_dir() || std::fs::symlink_metadata(&from).map(|m| m.file_type().is_symlink()).unwrap_or(true) {
            continue;
        }
        if std::fs::create_dir_all(&keep).is_ok() && std::fs::rename(&from, keep.join(format!("{id}-{ts}"))).is_ok() {
            moved.push(id.to_string());
        }
    }
    moved
}

/// Back to the built-in one for good (the copy goes to the Trash).
pub fn remove(id: &str) -> Result<(), String> {
    helper_run(&["remove", id])?;
    restart_service_part(id);
    remove_app_start(id);
    if id == "mantel" || id == "mantel-rust" {
        restart_mantel();
    }
    Ok(())
}

/// The version before that hearth-part still has, if any.
pub fn before(id: &str) -> Option<String> {
    let v = json(root().join(id).join("part.json"))?.get("before")?.get("version")?.as_str()?.to_string();
    (!v.is_empty() && !v.contains('/') && root().join(id).join(&v).is_dir()).then_some(v)
}
/// That one again; this one is kept in turn.
pub fn back(id: &str) -> Result<(), String> {
    helper_run(&["previous", id])?;
    restart_service_part(id);
    Ok(())
}

/// Try it again: its failures are forgotten (hearth-part retry).
pub fn retry(id: &str) -> Result<(), String> {
    helper_run(&["retry", id])
}

// ------------------------------------------------------------------ system parts (1.18: helpers that run as root)
/// hearth-system-part's view of the system parts: id → the version in use ("" for the built-in one) and versions it
/// gave up on. Read as you (status needs no root); the fixture's for CI's pictures. On Hearth from scratch also the programs for
/// the whole PC that the Store put beside the system (hearth-extra: Tailscale, Podman...), which answers in the same words.
pub fn system_status() -> std::collections::BTreeMap<String, Have> {
    let mut out = std::collections::BTreeMap::new();
    let text = if let Some(f) = crate::paths::fixture() {
        std::fs::read_to_string(f.join("system-parts.json")).unwrap_or_default()
    } else if std::path::Path::new("/var/lib/hearth/system-parts").is_dir() {
        std::process::Command::new("/usr/libexec/hearth/hearth-system-part").arg("status").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    let extra = if crate::paths::fixture().is_none() && std::path::Path::new(EXTRA).exists() {
        std::process::Command::new(EXTRA).arg("status").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    for text in [text, extra] {
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        for (id, x) in v.as_object().into_iter().flatten() {
            let s = |k: &str| x.get(k).and_then(|y| y.as_str()).unwrap_or("").to_string();
            let version = s("version");
            if version.is_empty() {
                continue;
            }
            let bad = x.get("bad").and_then(|b| b.as_array()).map(|b| b.iter().any(|y| y.as_str() == Some(version.as_str()))).unwrap_or(false);
            out.insert(id.clone(), Have { version, os: if x.get("fits").and_then(|f| f.as_bool()).unwrap_or(false) { "fits".into() } else { String::new() }, installed: x.get("installed").and_then(|t| t.as_i64()).unwrap_or(0), fails: if bad { 2 } else { 0 }, failed_now: false, missing: false });
        }
    }
    out
}

/// A system part's update: the admin password (pkexec, 49-hearth-admin.rules), then hearth-system-part checks the
/// signed list itself (the built-in one, or the Store's refreshed one, given here only as text it checks) and installs
/// only the copy that list names. Its services start again with it; the PC doesn't restart.
pub fn install_system(p: &Part, test: bool) -> Result<(), String> {
    use std::io::Write;
    let (cj, cs) = crate::catalog::cached_paths();
    let extra = match (std::fs::read_to_string(&cj), std::fs::read_to_string(&cs)) {
        (Ok(c), Ok(s)) => serde_json::json!({"catalog": c, "sig": s.trim()}).to_string(),
        _ => "null".into(),
    };
    let mut child = std::process::Command::new("pkexec")
        .args(["/usr/libexec/nimbus/hearth-admin", "system-part-install", &p.id])
        .args(if test { &["test"][..] } else { &[][..] })
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("The admin helper couldn't start ({e})."))?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(extra.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| format!("{e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && !text.lines().any(|l| l.starts_with("error: ")) {
        Ok(())
    } else if out.status.code() == Some(126) || out.status.code() == Some(127) {
        Err("It needs the admin password; nothing changed.".into())
    } else {
        Err(text.lines().rev().find_map(|l| l.strip_prefix("error: ")).map(|s| format!("{s}; nothing changed.")).unwrap_or_else(|| "It didn't install; nothing changed.".into()))
    }
}

/// Remove or try again a system part (the admin password: hearth-admin through pkexec).
pub fn system_cmd(cmd: &str, id: &str) -> Result<(), String> {
    let out = std::process::Command::new("pkexec").args(["/usr/libexec/nimbus/hearth-admin", cmd, id]).stdin(std::process::Stdio::null()).output().map_err(|e| format!("The admin helper couldn't start ({e})."))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && !text.lines().any(|l| l.starts_with("error: ")) {
        Ok(())
    } else {
        Err(text.lines().rev().find_map(|l| l.strip_prefix("error: ")).map(|s| format!("{s}; nothing changed.")).unwrap_or_else(|| "It needs the admin password; nothing changed.".into()))
    }
}

// ------------------------------------------------------------------ Decky plugins (Hearth Sync, Hearth Link, Hearth Music)
pub const DECKY: &str = "/usr/libexec/nimbus/hearth-decky";

/// hearth-decky plugins-status (as you): folder → (installed or built-in version, newer one on offer or "").
pub fn decky_status() -> std::collections::BTreeMap<String, (String, String)> {
    let text = if let Some(f) = crate::paths::fixture() {
        std::fs::read_to_string(f.join("decky-status.json")).unwrap_or_default()
    } else if std::path::Path::new(DECKY).exists() {
        crate::net::run_short(30, &[DECKY, "plugins-status"]).unwrap_or_default()
    } else {
        String::new()
    };
    decky_parse(&text)
}

pub fn decky_parse(text: &str) -> std::collections::BTreeMap<String, (String, String)> {
    let mut out = std::collections::BTreeMap::new();
    let line = text.lines().rev().map(str::trim).find(|l| l.starts_with('{')).unwrap_or("");
    let v: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    let avail = v.get("available").cloned().unwrap_or_default();
    if let Some(m) = v.get("plugins").and_then(|p| p.as_object()) {
        for (id, x) in m {
            let s = |k: &str| x.get(k).and_then(|y| y.as_str()).unwrap_or("").to_string();
            let have = if s("installed").is_empty() { s("builtin") } else { s("installed") };
            let new = avail.get(id).and_then(|y| y.as_str()).unwrap_or("").to_string();
            out.insert(id.clone(), (have, new));
        }
    }
    out
}

/// Get the newer Hearth plugins (checked against their release's SHA-256 by hearth-decky; put in place at Decky's next
/// start, the built-in ones kept to go back to).
pub fn decky_update() -> Result<(), String> {
    let out = std::process::Command::new(DECKY).arg("plugins-update").output().map_err(|e| format!("Hearth's plugin updater couldn't start ({e})."))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let v: serde_json::Value = text.lines().rev().find_map(|l| serde_json::from_str(l.trim()).ok()).unwrap_or_default();
    if v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        Err(v.get("error").and_then(|x| x.as_str()).map(|s| format!("{s}.")).unwrap_or_else(|| "The plugins didn't update; nothing changed.".into()))
    }
}

// ------------------------------------------------------------------ Store apps (Hearth's apps that aren't in the image)
/// Where a Store app's program would be if it were built into Hearth OS: hearth-part starts the Store's copy when
/// there's none there (it never is, for a Store app), the same way every Hearth shortcut calls it.
pub fn builtin_path(pid: &str) -> String {
    format!("/usr/libexec/hearth/apps/{pid}")
}

/// The folder of the Store's copy now in use (~/.local/share/hearth/parts/<id>/<version>).
pub fn copy_dir(pid: &str) -> Option<PathBuf> {
    let h = have(pid)?;
    Some(root().join(pid).join(h.version))
}

/// The Store app's command, as its menu entry and Open run it.
pub fn store_command(p: &Part) -> Vec<String> {
    vec![helper().to_string_lossy().to_string(), "run".into(), p.id.clone(), builtin_path(&p.id)]
}

/// Opens a Store app (its Store copy, through hearth-part), not waiting for it.
pub fn store_launch(p: &Part) -> bool {
    let c = store_command(p);
    std::process::Command::new(&c[0]).args(&c[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(hearth_ui::run::reap).is_ok()
}

fn bin_dir() -> PathBuf {
    home().join(".local/bin")
}
const MARK: &str = "# Hearth Store: a Hearth app from the Store";

/// The menu entry made from the one that came in the Store copy (share/applications/*.desktop) when it has one, its
/// Exec pointed at the Store copy (through hearth-part); else one made from the list. `icon`: the icon's path.
pub fn store_desktop(e: &crate::catalog::Entry, p: &Part, shipped: Option<&str>, icon: &str) -> String {
    let cmd = store_command(p).join(" ");
    let one = |s: &str| s.replace(['\n', '\r'], " ");
    let mut out = String::new();
    if let Some(d) = shipped.filter(|d| d.contains("[Desktop Entry]")) {
        let mut in_main = false;
        for l in d.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                in_main = t == "[Desktop Entry]";
                if !in_main {
                    // (other actions run other programs: left out)
                    break;
                }
                out.push_str(l);
                out.push('\n');
                continue;
            }
            if !in_main || t.starts_with("TryExec=") || t.starts_with("X-Hearth-Store=") || t.starts_with("Actions=") || t.starts_with("DBusActivatable=") {
                continue;
            }
            if let Some(x) = t.strip_prefix("Exec=") {
                // the program (its first word) becomes the Store copy's start; its arguments stay
                let rest: Vec<&str> = x.split_whitespace().skip(1).collect();
                out.push_str(&format!("Exec={cmd}{}{}\n", if rest.is_empty() { "" } else { " " }, rest.join(" ")));
            } else if t.starts_with("Icon=") {
                out.push_str(&format!("Icon={icon}\n"));
            } else {
                out.push_str(l);
                out.push('\n');
            }
        }
        if !out.contains("\nExec=") {
            out.push_str(&format!("Exec={cmd}\n"));
        }
        if !out.contains("\nIcon=") {
            out.push_str(&format!("Icon={icon}\n"));
        }
    } else {
        out = format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={cmd}\nIcon={icon}\nCategories=Utility;\nTerminal=false\n",
            one(&e.name),
            one(if e.tagline.is_empty() { &e.card } else { &e.tagline })
        );
    }
    out.push_str(&format!("X-Hearth-Store={}\n", e.id));
    out
}

/// After Get (and each update): the app's menu entry, its icon and its command (~/.local/bin/<program>, so anything
/// that starts it by name finds the Store's copy: red flag 13), from what came in its Store copy.
pub fn store_menu(e: &crate::catalog::Entry) -> std::io::Result<()> {
    let Some(p) = e.part.as_ref().filter(|p| !p.system) else { return Ok(()) };
    let dir = copy_dir(&p.id);
    let first = |sub: &str, ext: &str| -> Option<PathBuf> {
        let d = dir.as_ref()?.join(sub);
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|x| x.path()).filter(|x| x.extension().map(|y| y == ext).unwrap_or(false)).collect();
        v.sort();
        v.into_iter().next()
    };
    let icon = crate::paths::icon_file(&e.id);
    match first("share/icons/hicolor/scalable/apps", "svg").and_then(|f| std::fs::read(f).ok()) {
        Some(b) => crate::files::write_atomic(&icon, &b)?,
        None => crate::files::write_atomic(&icon, crate::files::icon_svg(e).as_bytes())?,
    }
    let shipped = first("share/applications", "desktop").and_then(|f| std::fs::read_to_string(f).ok());
    crate::files::write_atomic(&crate::paths::desktop_file(&e.id), store_desktop(e, p, shipped.as_deref(), &icon.to_string_lossy()).as_bytes())?;
    let prog = e.program();
    if !prog.is_empty() && !prog.starts_with('.') && prog.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        let b = bin_dir().join(&prog);
        let ours = std::fs::read_to_string(&b).map(|t| t.contains(MARK)).unwrap_or(true);
        if ours {
            let c = store_command(p);
            crate::files::write_atomic(&b, format!("#!/bin/sh\n{MARK} ({}); the Store removes it with the app.\nexec {} {} {} {} \"$@\"\n", e.name, c[0], c[1], c[2], c[3]).as_bytes())?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

/// Hearth from scratch's programs for the whole PC (os-bases/scratch/init/src/extras.rs).
pub const EXTRA: &str = "/usr/bin/hearth-extra";

/// Uninstall a Store app: its Store copy to the Trash (hearth-part remove), its menu entry, icon and command gone; with
/// `keep` its own folders stay, else they go to the Trash too. Returns what of its own went to the Trash.
pub fn store_uninstall(e: &crate::catalog::Entry, keep: bool) -> Result<Vec<PathBuf>, String> {
    let Some(p) = e.part.as_ref() else { return Ok(Vec::new()) };
    if p.system {
        system_cmd(if keep { "system-part-remove" } else { "system-part-erase" }, &p.id)?;
        let own = if keep { Vec::new() } else { crate::files::data_dirs(e) };
        return own.iter().map(|d| crate::files::trash(d).map_err(|x| x.to_string())).collect();
    }
    remove(&p.id)?;
    let _ = std::fs::remove_file(crate::paths::desktop_file(&e.id));
    let _ = std::fs::remove_file(crate::paths::icon_file(&e.id));
    let prog = e.program();
    if !prog.is_empty() && !prog.contains('/') {
        let b = bin_dir().join(&prog);
        if std::fs::read_to_string(&b).map(|t| t.contains(MARK)).unwrap_or(false) {
            let _ = std::fs::remove_file(&b);
        }
    }
    let mut moved = Vec::new();
    if !keep {
        for d in crate::files::data_dirs(e) {
            moved.push(crate::files::trash(&d).map_err(|x| x.to_string())?);
        }
    }
    Ok(moved)
}

/// A Store app's update: once you've got it, made for this Hearth OS, another version than yours (its own number:
/// there's no built-in one to compare with).
pub fn store_offer<'a>(p: &'a Part, h: Option<&Have>, hearth: &str) -> Option<&'a Part> {
    // (a copy whose program is gone isn't installed: Get puts it back, never an update by itself)
    let h = h.filter(|h| !h.missing)?;
    (fits(&p.os, hearth) && h.version != p.version && (crate::newer(&p.version, &h.version) || !fits(&h.os, hearth))).then_some(p)
}

// ------------------------------------------------------------------ parts a background service runs (Hearth Link)
/// Parts that a systemd user service starts: (id, unit, the built-in command). The image's unit starts the built-in
/// program directly, so without this the Store's copy was installed and never ran (the owner, Dec 5, 2026: Hearth Link
/// 1.18.4 from the Store while 1.18.0 kept running, so PC Remote Play couldn't find his Nvidia PC). Hearth Store adds a
/// drop-in to your own systemd folder (no password, nothing on the system) that starts the Store's copy the way every
/// app's start does (hearth-part: the built-in one whenever the copy is missing, wasn't made for this Hearth OS or
/// failed), then restarts only that service. hosts/linux/test/test_store_parts.py fails a service part missing here.
pub const SERVICE_PARTS: &[(&str, &str, &str)] = &[
    ("hearth-link", "hearth-link.service", "/usr/bin/hearth-link serve"),
    ("hearth-time", "hearth-time.service", "/usr/bin/hearth-time --service"),
    ("hearth-connect", "hearth-connect.service", "/usr/bin/hearth-connect --daemon"),
    ("hearth-disks", "hearth-disks-health.service", "/usr/bin/hearth-disks --health-watch"),
];

fn user_units() -> PathBuf {
    if let Some(d) = std::env::var_os("HEARTH_SYSTEMD_USER") {
        return PathBuf::from(d);
    }
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("systemd/user")
}

/// The drop-in's file for a service.
pub fn dropin_path(unit: &str) -> PathBuf {
    user_units().join(format!("{unit}.d")).join("hearth-store-copy.conf")
}

/// The drop-in: the Store's copy through hearth-part when one is installed and the helper is there, else the built-in
/// command, exactly as before (red flag 2: Hearth Link always starts).
pub fn dropin_text(id: &str, builtin: &str) -> String {
    let (prog, args) = builtin.split_once(' ').unwrap_or((builtin, ""));
    format!(
        "# Hearth Store: start the Store's copy of {id} when one is installed (hearth-part chooses it, or the built-in one\n\
         # when it's missing, not made for this Hearth OS or failed to start); otherwise the built-in one, as before.\n\
         [Service]\n\
         ExecStart=\n\
         ExecStart=/bin/sh -c 'if [ -e \"%h/.local/share/hearth/parts/{id}/part.json\" ] && [ -x /usr/libexec/hearth/hearth-part ]; then exec /usr/libexec/hearth/hearth-part run {id} {prog} {args}; fi; exec {builtin}'\n"
    )
}

fn systemctl(args: &[&str]) {
    let _ = std::process::Command::new("systemctl").arg("--user").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// Writes the drop-in when it's missing or different (in one step: a temporary file, then a rename). True when it changed.
pub fn write_dropin(id: &str, unit: &str, builtin: &str) -> std::io::Result<bool> {
    let path = dropin_path(unit);
    let text = dropin_text(id, builtin);
    if std::fs::read_to_string(&path).map(|t| t == text).unwrap_or(false) {
        return Ok(false);
    }
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(".hearth-store-copy.conf.tmp");
    std::fs::write(&tmp, &text)?;
    std::fs::rename(&tmp, &path)?;
    Ok(true)
}

/// Every service part with a Store copy starts that copy: the drop-in is put in place and, when it was new or changed,
/// the service restarts once (only that service, never the PC). Runs whenever the Store starts (its window and the
/// daily check), so a copy installed before this fix is used too. Gives the parts it restarted.
pub fn use_store_copies() -> Vec<&'static str> {
    let mut done = Vec::new();
    use_app_copies();
    for (id, unit, builtin) in SERVICE_PARTS {
        if have(id).is_none() {
            continue;
        }
        if let Ok(true) = write_dropin(id, unit, builtin) {
            systemctl(&["daemon-reload"]);
            systemctl(&["try-restart", unit]);
            done.push(*id);
        }
    }
    done
}

/// After installing or removing a service part: its drop-in, then the service restarts to use what's there now.
fn restart_service_part(id: &str) {
    if let Some((id, unit, builtin)) = SERVICE_PARTS.iter().find(|(p, _, _)| *p == id) {
        if let Ok(true) = write_dropin(id, unit, builtin) {
            systemctl(&["daemon-reload"]);
        }
        systemctl(&["try-restart", unit]);
    }
}

// ------------------------------------------------------------------ built-in apps whose program is in /usr/bin itself
/// Built-in apps whose Hearth OS program is the program itself, not a two-line start (Hearth Theater: the image installs
/// /usr/bin/hearth-theater directly): (id, program, the built-in program). Without this the Store's copy would be
/// installed and never run. After it's installed (and whenever the Store starts) the Store puts, in your home folder
/// only, a start that runs the copy through hearth-part (the built-in one whenever the copy is missing, wasn't made for
/// this Hearth OS or fails) as ~/.local/bin/<program>, and the app's menu entry pointing at it
/// (~/.local/share/applications/<program>.desktop, which stands in for the image's). Mantel, Settings and Game Mode
/// start these through hearth-part themselves. hosts/linux/test/test_store_parts.py fails one missing here.
pub const APP_PARTS: &[(&str, &str, &str)] = &[
    ("hearth-theater", "hearth-theater", "/usr/bin/hearth-theater"),
    // Hearth's web apps (the owner, Dec 22, 2026: the new Edit layout in every app; until then these 20 programs, 34 apps,
    // could only change with a whole Hearth OS release, against red flags 13 and 14)
    ("hearth-calculator", "hearth-calculator", "/usr/bin/hearth-calculator"),
    ("hearth-camera", "hearth-camera", "/usr/bin/hearth-camera"),
    ("hearth-connect", "hearth-connect", "/usr/bin/hearth-connect"),
    ("hearth-contacts", "hearth-contacts", "/usr/bin/hearth-contacts"),
    ("hearth-disks", "hearth-disks", "/usr/bin/hearth-disks"),
    ("hearth-documents", "hearth-documents", "/usr/bin/hearth-documents"),
    ("hearth-emoji", "hearth-emoji", "/usr/bin/hearth-emoji"),
    ("hearth-fonts", "hearth-fonts", "/usr/bin/hearth-fonts"),
    ("hearth-maps", "hearth-maps", "/usr/bin/hearth-maps"),
    ("hearth-nearby", "hearth-nearby", "/usr/bin/hearth-nearby"),
    ("hearth-office", "hearth-office", "/usr/bin/hearth-office"),
    ("hearth-paint", "hearth-paint", "/usr/bin/hearth-paint"),
    ("hearth-photos", "hearth-photos", "/usr/bin/hearth-photos"),
    ("hearth-player", "hearth-player", "/usr/bin/hearth-player"),
    ("hearth-recorder", "hearth-recorder", "/usr/bin/hearth-recorder"),
    ("hearth-share", "hearth-share", "/usr/bin/hearth-share"),
    ("hearth-terminal", "hearth-terminal", "/usr/bin/hearth-terminal"),
    ("hearth-text", "hearth-text", "/usr/bin/hearth-text"),
    ("hearth-time", "hearth-time", "/usr/bin/hearth-time"),
    ("hearth-tools", "hearth-tools", "/usr/bin/hearth-tools"),
];
/// Programs that are several apps, each under its own name (in the image a link to the program, which reads the name it
/// was started by; a Store copy is started by its own path, so it's told which one): (id, the name, what tells it).
pub const APP_NAMES: &[(&str, &str, &str)] = &[
    ("hearth-time", "hearth-clock", "--app clock"),
    ("hearth-time", "hearth-calendar", "--app calendar"),
    ("hearth-time", "hearth-notes", "--app notes"),
    ("hearth-time", "hearth-weather", "--app weather"),
    ("hearth-office", "hearth-write", "--app write"),
    ("hearth-office", "hearth-sheets", "--app sheets"),
    ("hearth-office", "hearth-slides", "--app slides"),
];
const START_MARK: &str = "# Hearth Store: the start of a built-in app's Store copy";

/// The start's shell line: the Store's copy through hearth-part when one is installed and the helper is there, else
/// the built-in program, exactly as before (red flag 2).
pub fn app_start_line(id: &str, builtin: &str) -> String {
    app_start_line_as(id, builtin, "")
}

/// The same for one of a program's several apps (APP_NAMES).
fn app_start_line_as(id: &str, builtin: &str, tell: &str) -> String {
    let tell = if tell.is_empty() { String::new() } else { format!("{tell} ") };
    format!("[ -n \"$HOME\" ] && [ -e \"$HOME/.local/share/hearth/parts/{id}/part.json\" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run {id} {builtin} {tell}\"$@\"; exec {builtin} {tell}\"$@\"")
}

pub fn app_start_text(id: &str, builtin: &str) -> String {
    app_start_text_as(id, builtin, "")
}

fn app_start_text_as(id: &str, builtin: &str, tell: &str) -> String {
    format!("#!/bin/sh\n{START_MARK} ({id}); the Store removes it with the copy.\n{}\n", app_start_line_as(id, builtin, tell))
}

/// The names a part's program is started by, each with what tells it which app it is.
fn app_names(id: &str, prog: &'static str) -> Vec<(&'static str, &'static str)> {
    std::iter::once((prog, "")).chain(APP_NAMES.iter().filter(|(p, _, _)| *p == id).map(|(_, n, t)| (*n, *t))).collect()
}

/// What opens one of these apps from its entry's "open" ("hearth-calendar", "hearth-tools --app logs"): the Store's copy
/// when there is one, else the built-in one. None for every other app (opened as before).
pub fn app_open_command(open: &str) -> Option<Vec<String>> {
    let mut w = open.split_whitespace();
    let name = w.next()?;
    let (id, _, builtin, tell) = APP_PARTS.iter().find_map(|(id, prog, b)| app_names(id, prog).into_iter().find(|(n, _)| *n == name).map(|(n, t)| (*id, n, *b, t)))?;
    let mut c = vec!["/bin/sh".to_string(), "-c".into(), app_start_line_as(id, builtin, tell), name.to_string()];
    c.extend(w.map(String::from));
    Some(c)
}

/// What opens it: its start through /bin/sh (also when ~/.local/bin isn't on the PATH).
#[cfg(test)]
pub fn app_start_command(id: &str) -> Option<Vec<String>> {
    let (id, prog, builtin) = APP_PARTS.iter().find(|(p, _, _)| *p == id)?;
    Some(vec!["/bin/sh".into(), "-c".into(), app_start_line(id, builtin), (*prog).into()])
}

fn app_start_path(prog: &str) -> PathBuf {
    bin_dir().join(prog)
}

fn app_entry_path(prog: &str) -> PathBuf {
    crate::paths::data().join("applications").join(format!("{prog}.desktop"))
}

/// The menu entry: the image's (or the copy's) own, its Exec the start, its arguments kept, marked as the Store's.
pub fn app_entry_text(id: &str, shipped: &str, start: &str) -> String {
    let mut out = String::new();
    let mut in_main = false;
    for l in shipped.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            in_main = t == "[Desktop Entry]";
            if !in_main {
                break;
            }
        } else if t.starts_with("TryExec=") || t.starts_with("X-Hearth-Store") || t.starts_with("DBusActivatable=") || t.starts_with("Actions=") {
            continue;
        } else if let Some(x) = t.strip_prefix("Exec=") {
            let rest: Vec<&str> = x.split_whitespace().skip(1).collect();
            out.push_str(&format!("Exec={start}{}{}\n", if rest.is_empty() { "" } else { " " }, rest.join(" ")));
            continue;
        }
        out.push_str(l);
        out.push('\n');
    }
    if !out.contains("[Desktop Entry]") {
        out = format!("[Desktop Entry]\nType=Application\nName={id}\nExec={start}\n");
    }
    out.push_str(&format!("X-Hearth-Store-Start={id}\n"));
    out
}

fn ours(path: &std::path::Path, mark: &str) -> bool {
    std::fs::read_to_string(path).map(|t| t.contains(mark)).unwrap_or(false)
}

/// Puts an app part's start and menu entry in place (only when there's a copy; never over a file of someone else's).
/// True when something changed.
pub fn place_app_start(id: &str) -> bool {
    let Some((id, prog, _)) = APP_PARTS.iter().find(|(p, _, _)| *p == id) else { return false };
    if have(id).is_none() {
        return false;
    }
    let mut shipped = image_entries(id, prog, std::path::Path::new("/usr/share/applications"));
    if shipped.is_empty() {
        let own = copy_dir(id).and_then(|c| std::fs::read_to_string(c.join(format!("share/applications/{prog}.desktop"))).ok());
        if APP_NAMES.iter().all(|(p, _, _)| *p != *id) {
            shipped.push((prog.to_string(), own.unwrap_or_default()));
        }
    }
    place_app_starts_at(id, &bin_dir(), &crate::paths::data().join("applications"), &shipped)
}

/// The image's menu entries that start this program, by any of its names: (the file's name without .desktop, its text).
fn image_entries(id: &str, prog: &'static str, dir: &std::path::Path) -> Vec<(String, String)> {
    let names = app_names(id, prog);
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let stem = e.file_name().to_string_lossy().strip_suffix(".desktop")?.to_string();
                    let text = std::fs::read_to_string(e.path()).ok()?;
                    let exec = entry_program(&text)?;
                    names.iter().any(|(n, _)| exec == *n || exec == format!("/usr/bin/{n}")).then_some((stem, text))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// The program a menu entry starts (its first Exec).
fn entry_program(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("Exec=")).and_then(|x| x.split_whitespace().next()).map(String::from)
}

/// The same, into these folders (~/.local/bin, ~/.local/share/applications), from this menu entry.
#[cfg(test)]
pub fn place_app_start_at(id: &str, bin: &std::path::Path, apps: &std::path::Path, shipped: &str) -> bool {
    place_app_starts_at(id, bin, apps, &[(id.to_string(), shipped.to_string())])
}

/// A start for each of the program's names, and each of its menu entries pointing at its own start.
pub fn place_app_starts_at(id: &str, bin: &std::path::Path, apps: &std::path::Path, shipped: &[(String, String)]) -> bool {
    let Some((id, prog, builtin)) = APP_PARTS.iter().find(|(p, _, _)| *p == id) else { return false };
    let mut changed = false;
    let free = |p: &std::path::Path, mark: &str| !p.exists() || ours(p, mark);
    let names = app_names(id, prog);
    for (name, tell) in &names {
        let b = bin.join(name);
        let text = app_start_text_as(id, builtin, tell);
        if free(&b, START_MARK) && std::fs::read_to_string(&b).map(|t| t != text).unwrap_or(true) && crate::files::write_atomic(&b, text.as_bytes()).is_ok() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o755));
            changed = true;
        }
    }
    let mark = format!("X-Hearth-Store-Start={id}");
    for (stem, text) in shipped {
        let starts = entry_program(text).unwrap_or_default();
        let name = names.iter().map(|(n, _)| *n).find(|n| starts == *n || starts.ends_with(&format!("/{n}"))).unwrap_or(prog);
        let d = apps.join(format!("{stem}.desktop"));
        let entry = app_entry_text(id, text, &bin.join(name).to_string_lossy());
        if free(&d, &mark) && std::fs::read_to_string(&d).map(|t| t != entry).unwrap_or(true) && crate::files::write_atomic(&d, entry.as_bytes()).is_ok() {
            changed = true;
        }
    }
    changed
}

/// Every app part with a Store copy has its start and menu entry (runs whenever the Store starts).
pub fn use_app_copies() {
    for (id, _, _) in APP_PARTS {
        place_app_start(id);
    }
}

/// After the copy is removed: its start and menu entry go too (only the Store's own), so the image's are used.
fn remove_app_start(id: &str) {
    remove_app_start_at(id, &bin_dir(), &crate::paths::data().join("applications"));
}

pub fn remove_app_start_at(id: &str, bin: &std::path::Path, apps: &std::path::Path) {
    if let Some((id, prog, _)) = APP_PARTS.iter().find(|(p, _, _)| *p == id) {
        for (name, _) in app_names(id, prog) {
            let b = bin.join(name);
            if ours(&b, START_MARK) {
                let _ = std::fs::remove_file(&b);
            }
        }
        let mark = format!("X-Hearth-Store-Start={id}");
        for e in std::fs::read_dir(apps).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
            let d = e.path();
            if d.extension().is_some_and(|x| x == "desktop") && std::fs::read_to_string(&d).is_ok_and(|t| t.lines().any(|l| l.trim() == mark)) {
                let _ = std::fs::remove_file(&d);
            }
        }
    }
}

fn restart_mantel() {
    // Only Mantel's own shell (quickshell -p …/shell), only yours; the session's loop starts it again right away.
    let uid = unsafe { libc::getuid() }.to_string();
    let _ = std::process::Command::new("pkill").args(["-u", &uid, "-f", "quickshell -p .*/shell$"]).status();
    // Mantel in Rust (test): its one program; labwc's autostart then starts whichever may be used.
    let _ = std::process::Command::new("pkill").args(["-u", &uid, "-f", "/hearth-mantel session$"]).status();
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_archived_apps_copy_is_moved_aside_never_deleted() {
        let d = tempfile::tempdir().unwrap();
        let parts = d.path().join("parts");
        std::fs::create_dir_all(parts.join("mantel-rust/1.18.1")).unwrap();
        std::fs::create_dir_all(parts.join("mantel/1.18.16")).unwrap();
        assert_eq!(retire_in(&parts, RETIRED), vec!["mantel-rust".to_string()]);
        assert!(!parts.join("mantel-rust").exists());
        assert!(parts.join("mantel").exists(), "only the archived one");
        let kept: Vec<_> = std::fs::read_dir(d.path().join("parts-archived")).unwrap().collect();
        assert_eq!(kept.len(), 1);
        assert!(retire_in(&parts, RETIRED).is_empty(), "nothing the second time");
    }

    use super::*;

    #[test]
    fn a_quick_updates_bar_follows_what_hearth_part_has_downloaded() {
        // The owner, Dec 5: Update all should show a bar going across for each update. hearth-part downloads into
        // `.download-*` in the part's folder; the bar is its size over the update's.
        let dir = std::env::temp_dir().join(format!("hearth-store-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("hearth-link")).unwrap();
        assert_eq!(downloaded_in(&dir, "hearth-link"), None, "not downloading yet");
        assert_eq!(downloaded_in(&dir, "nothing-here"), None);
        std::fs::write(dir.join("hearth-link/.download-abc.tar.gz"), vec![0u8; 400]).unwrap();
        std::fs::write(dir.join("hearth-link/part.json"), vec![0u8; 9000]).unwrap();
        assert_eq!(downloaded_in(&dir, "hearth-link"), Some(400), "only the download counts");
        assert_eq!(fraction(Some(400), 1000), Some(0.4));
        assert_eq!(fraction(Some(5000), 1000), Some(1.0), "never past the end");
        assert_eq!(fraction(None, 1000), None, "not started: the bar slides");
        assert_eq!(fraction(Some(10), 0), None, "size unknown: the bar slides");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hearth_links_service_starts_the_stores_copy_and_falls_back_to_the_built_in_one() {
        // The owner's Dec 5 bug: Hearth Link 1.18.4 installed from the Store, 1.18.0 still running.
        let t = dropin_text("hearth-link", "/usr/bin/hearth-link serve");
        assert!(t.contains("ExecStart=\nExecStart=/bin/sh -c '"), "the image's command is replaced, not added to: {t}");
        assert!(t.contains("exec /usr/libexec/hearth/hearth-part run hearth-link /usr/bin/hearth-link serve;"));
        assert!(t.trim_end().ends_with("exec /usr/bin/hearth-link serve'"), "the built-in one when there's no copy or helper");
        assert!(t.contains("%h/.local/share/hearth/parts/hearth-link/part.json"));
        let line = t.lines().last().unwrap();
        assert_eq!(line.matches('\'').count(), 2, "one quoted shell line: {line}");
        let dir = std::env::temp_dir().join(format!("hearth-store-units-{}", std::process::id()));
        std::env::set_var("HEARTH_SYSTEMD_USER", &dir);
        assert!(write_dropin("hearth-link", "hearth-link.service", "/usr/bin/hearth-link serve").unwrap(), "new: written");
        assert!(!write_dropin("hearth-link", "hearth-link.service", "/usr/bin/hearth-link serve").unwrap(), "the same: left alone (no restart every time the Store opens)");
        assert_eq!(std::fs::read_to_string(dir.join("hearth-link.service.d/hearth-store-copy.conf")).unwrap(), t);
        std::env::remove_var("HEARTH_SYSTEMD_USER");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Theater: the image's /usr/bin/hearth-theater is the program itself, so its Store copy needs a start of its own.
    #[test]
    fn theaters_start_runs_the_stores_copy_and_falls_back_to_the_built_in_one() {
        assert!(APP_PARTS.iter().any(|(id, prog, b)| *id == "hearth-theater" && *prog == "hearth-theater" && *b == "/usr/bin/hearth-theater"));
        let t = app_start_text("hearth-theater", "/usr/bin/hearth-theater");
        assert!(t.starts_with("#!/bin/sh\n"));
        assert!(t.contains("exec /usr/libexec/hearth/hearth-part run hearth-theater /usr/bin/hearth-theater \"$@\";"), "{t}");
        assert!(t.trim_end().ends_with("exec /usr/bin/hearth-theater \"$@\""), "the built-in one when there's no copy or helper: {t}");
        let c = app_start_command("hearth-theater").unwrap();
        assert_eq!(&c[..2], &["/bin/sh".to_string(), "-c".to_string()]);
        assert_eq!(c[3], "hearth-theater");
        assert!(app_start_command("hearth-files-app").is_none());
        let shipped = "[Desktop Entry]\nName=Theater\nExec=/usr/bin/hearth-theater %u\nTryExec=/usr/bin/hearth-theater\nIcon=hearth-theater\nStartupWMClass=hearth-theater\n\n[Desktop Action x]\nExec=/usr/bin/other\n";
        let e = app_entry_text("hearth-theater", shipped, "/home/x/.local/bin/hearth-theater");
        assert!(e.contains("\nExec=/home/x/.local/bin/hearth-theater %u\n"), "{e}");
        assert!(!e.contains("TryExec") && !e.contains("/usr/bin/other"), "{e}");
        assert!(e.contains("Icon=hearth-theater") && e.contains("StartupWMClass=hearth-theater"));
        assert!(e.ends_with("X-Hearth-Store-Start=hearth-theater\n"));
        let none = app_entry_text("hearth-theater", "", "/s");
        assert!(none.starts_with("[Desktop Entry]") && none.contains("Exec=/s\n"));
    }

    /// The start and menu entry are never written over someone else's file, and go with the copy.
    #[test]
    fn theaters_start_is_placed_with_its_copy_and_removed_with_it() {
        let d = tempfile::tempdir().unwrap();
        let (bin, apps) = (d.path().join("bin"), d.path().join("applications"));
        let shipped = "[Desktop Entry]\nName=Theater\nExec=/usr/bin/hearth-theater\nIcon=hearth-theater\n";
        assert!(place_app_start_at("hearth-theater", &bin, &apps, shipped));
        let b = bin.join("hearth-theater");
        assert!(std::fs::read_to_string(&b).unwrap().contains("hearth-part run hearth-theater /usr/bin/hearth-theater"));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&b).unwrap().permissions().mode() & 0o111, 0o111, "runnable");
        let entry = apps.join("hearth-theater.desktop");
        assert!(std::fs::read_to_string(&entry).unwrap().contains(&format!("Exec={}", b.display())));
        assert!(!place_app_start_at("hearth-theater", &bin, &apps, shipped), "the same: left alone");
        remove_app_start_at("hearth-theater", &bin, &apps);
        assert!(!b.exists() && !entry.exists(), "gone with the copy");
        // someone's own ~/.local/bin/hearth-theater is never replaced or removed
        std::fs::write(&b, "#!/bin/sh\necho mine\n").unwrap();
        place_app_start_at("hearth-theater", &bin, &apps, shipped);
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "#!/bin/sh\necho mine\n");
        remove_app_start_at("hearth-theater", &bin, &apps);
        assert!(b.exists());
        assert!(!place_app_start_at("hearth-files-app", &bin, &apps, shipped), "only the parts listed");
    }

    /// The owner, Dec 22, 2026: Edit layout in every app; these could only change with a whole Hearth OS release.
    #[test]
    fn a_program_thats_several_apps_has_a_start_and_an_entry_for_each() {
        let d = tempfile::tempdir().unwrap();
        let (bin, apps, image) = (d.path().join("bin"), d.path().join("applications"), d.path().join("image"));
        std::fs::create_dir_all(&image).unwrap();
        for (f, x) in [("hearth-clock", "hearth-clock"), ("hearth-calendar", "hearth-calendar %u"), ("other", "other"), ("hearth-logs", "hearth-tools --app logs"), ("hearth-network", "hearth-tools --app network")] {
            std::fs::write(image.join(format!("{f}.desktop")), format!("[Desktop Entry]\nName={f}\nExec=/usr/bin/{x}\nMimeType=text/x;\n")).unwrap();
        }
        let e = image_entries("hearth-time", "hearth-time", &image);
        assert_eq!(e.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["hearth-calendar", "hearth-clock"]);
        assert!(place_app_starts_at("hearth-time", &bin, &apps, &e));
        let s = std::fs::read_to_string(bin.join("hearth-calendar")).unwrap();
        assert!(s.contains("hearth-part run hearth-time /usr/bin/hearth-time --app calendar \"$@\";") && s.trim_end().ends_with("exec /usr/bin/hearth-time --app calendar \"$@\""), "{s}");
        let t = std::fs::read_to_string(apps.join("hearth-calendar.desktop")).unwrap();
        assert!(t.contains(&format!("Exec={} %u\n", bin.join("hearth-calendar").display())) && t.contains("MimeType=text/x;"), "{t}");
        assert!(!place_app_starts_at("hearth-time", &bin, &apps, &e), "the same: left alone");
        let e = image_entries("hearth-tools", "hearth-tools", &image);
        place_app_starts_at("hearth-tools", &bin, &apps, &e);
        let t = std::fs::read_to_string(apps.join("hearth-logs.desktop")).unwrap();
        assert!(t.contains(&format!("Exec={} --app logs\n", bin.join("hearth-tools").display())), "{t}");
        remove_app_start_at("hearth-time", &bin, &apps);
        assert!(!bin.join("hearth-clock").exists() && !apps.join("hearth-clock.desktop").exists());
        assert!(bin.join("hearth-tools").exists() && apps.join("hearth-logs.desktop").exists(), "another app's stay");
        let c = app_open_command("hearth-tools --app logs").unwrap();
        assert_eq!(&c[3..], ["hearth-tools", "--app", "logs"]);
        assert!(app_open_command("hearth-weather").unwrap()[2].contains("--app weather"));
        assert!(app_open_command("okular").is_none() && app_open_command("").is_none());
    }

    /// A part.json whose program isn't there is not an installed app (the owner, Dec 10, 2026: "IF AN APP ISNT
    /// INSTALLED ON THE PC IS SHOULD NOT SHOW ITS INSTALLED"): it's missing, the built-in one runs, and the update
    /// (or Get) puts it back; never offered as an update by itself for a Store app.
    #[test]
    fn a_part_json_without_its_program_is_not_installed() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("HEARTH_PARTS", d.path());
        std::env::set_var("HEARTH_PARTS_STATE", d.path().join("state"));
        std::fs::create_dir_all(d.path().join("hearth-files-app/1.17.2")).unwrap();
        std::fs::write(d.path().join("hearth-files-app/part.json"), r#"{"id": "hearth-files-app", "version": "1.17.2", "os": "1.17", "path": "hearth-files-app", "installed": 1}"#).unwrap();
        let h = have("hearth-files-app").unwrap();
        assert!(h.missing, "part.json alone");
        assert!(!usable("hearth-files-app"));
        assert_eq!(running(Some(&h), "1.17"), "1.17", "the built-in one runs");
        assert!(offer(&part("1.17.2", "1.17"), Some(&h), "1.17").is_some(), "the same version again puts it back");
        assert!(store_offer(&part("1.17.3", "1.17"), Some(&h), "1.17").is_none(), "a Store app's broken copy is got again by hand, never updated by itself");
        std::fs::write(d.path().join("hearth-files-app/1.17.2/hearth-files-app"), "#!/bin/sh\n").unwrap();
        let h = have("hearth-files-app").unwrap();
        assert!(!h.missing && usable("hearth-files-app"));
        assert_eq!(running(Some(&h), "1.17"), "1.17.2");
        // Mantel's copy is a folder (its "path" is "shell")
        std::fs::create_dir_all(d.path().join("mantel/1.17.1")).unwrap();
        std::fs::write(d.path().join("mantel/part.json"), r#"{"id": "mantel", "version": "1.17.1", "os": "1.17", "path": "shell"}"#).unwrap();
        assert!(have("mantel").unwrap().missing);
        std::fs::create_dir_all(d.path().join("mantel/1.17.1/shell")).unwrap();
        assert!(!have("mantel").unwrap().missing);
        // a path that leaves its folder is never it
        std::fs::write(d.path().join("mantel/part.json"), r#"{"id": "mantel", "version": "1.17.1", "os": "1.17", "path": "../../x"}"#).unwrap();
        assert!(have("mantel").unwrap().missing);
        std::env::remove_var("HEARTH_PARTS");
        std::env::remove_var("HEARTH_PARTS_STATE");
    }

    fn part(v: &str, os: &str) -> Part {
        Part { id: "hearth-files-app".into(), version: v.into(), os: os.into(), path: "hearth-files-app".into(), url: "https://x/y".into(), sha256: "0".repeat(64), size: 1, notes: vec![], missing: vec![], system: false }
    }

    #[test]
    fn a_test_version_is_only_updated_once_you_have_it() {
        let p = part("1.17.2", "1.17");
        assert!(test_offer(&p, None, "1.17").is_none(), "not got: no update offered");
        let h = Have { version: "1.17.1".into(), os: "1.17".into(), ..Default::default() };
        assert!(test_offer(&p, Some(&h), "1.17.4").is_some(), "its own number, not the Hearth OS one");
        let same = Have { version: "1.17.2".into(), os: "1.17".into(), ..Default::default() };
        assert!(test_offer(&p, Some(&same), "1.17").is_none());
        assert!(test_fits(&p, "1.17.3") && !test_fits(&p, "1.18"));
    }

    #[test]
    fn a_store_app_updates_only_once_its_got() {
        let p = part("1.18.2", "1.18");
        assert!(store_offer(&p, None, "1.18").is_none(), "not got: Get, never an update");
        let h = Have { version: "1.18.1".into(), os: "1.18".into(), ..Default::default() };
        assert!(store_offer(&p, Some(&h), "1.18").is_some());
        let same = Have { version: "1.18.2".into(), os: "1.18".into(), ..Default::default() };
        assert!(store_offer(&p, Some(&same), "1.18").is_none());
        assert!(store_offer(&p, Some(&h), "1.19").is_none(), "not made for this Hearth OS");
    }

    #[test]
    fn a_store_apps_menu_entry_runs_its_store_copy() {
        let e = crate::catalog::Entry::from_json(&serde_json::json!({"id": "forge", "name": "Hearth Forge", "kind": "app", "open": "hearth-forge-app",
            "part": {"id": "hearth-forge-app", "version": "1.18.1", "os": "1.18", "path": "hearth-forge-app", "url": "https://x/y", "sha256": "0".repeat(64)}}), false).unwrap();
        let p = e.part.clone().unwrap();
        let shipped = "[Desktop Entry]\nType=Application\nName=Hearth Forge\nExec=/usr/bin/hearth-forge-app %f\nTryExec=/usr/bin/hearth-forge-app\nIcon=hearth-forge\nCategories=Graphics;\n\n[Desktop Action x]\nExec=/usr/bin/other\n";
        let d = store_desktop(&e, &p, Some(shipped), "/h/icon.svg");
        assert!(d.contains("\nExec=/usr/libexec/hearth/hearth-part run hearth-forge-app /usr/libexec/hearth/apps/hearth-forge-app %f\n"), "{d}");
        assert!(!d.contains("TryExec") && !d.contains("/usr/bin/other"));
        assert!(d.contains("\nIcon=/h/icon.svg\n") && d.contains("Categories=Graphics;") && d.contains("X-Hearth-Store=forge"));
        let made = store_desktop(&e, &p, None, "/h/icon.svg");
        assert!(made.starts_with("[Desktop Entry]") && made.contains("Name=Hearth Forge") && made.contains("Exec=/usr/libexec/hearth/hearth-part run hearth-forge-app"));
    }

    /// Got (the Store copy as hearth-part leaves it), its menu entry, icon and command; then uninstalled with the real
    /// hearth-part: the copy goes to the Trash, the entry, icon and command go, its own folders stay.
    #[test]
    fn a_store_app_got_then_uninstalled() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        for (k, v) in [("HOME", h.to_path_buf()), ("XDG_DATA_HOME", h.join(".local/share")), ("XDG_CONFIG_HOME", h.join(".config")), ("XDG_CACHE_HOME", h.join(".cache")), ("HEARTH_PARTS", h.join(".local/share/hearth/parts")), ("HEARTH_PARTS_STATE", h.join(".local/state/hearth/parts"))] {
            std::env::set_var(k, v);
        }
        let e = crate::catalog::Entry::from_json(&serde_json::json!({"id": "forge", "name": "Hearth Forge", "kind": "app", "open": "hearth-forge-app", "data": ["~/.config/hearth-forge"],
            "part": {"id": "hearth-forge-app", "version": "1.18.1", "os": "1.18", "path": "hearth-forge-app", "url": "https://x/y", "sha256": "0".repeat(64)}}), false).unwrap();
        assert!(have("hearth-forge-app").is_none());
        let v = h.join(".local/share/hearth/parts/hearth-forge-app/1.18.1");
        std::fs::create_dir_all(v.join("share/applications")).unwrap();
        std::fs::create_dir_all(v.join("share/icons/hicolor/scalable/apps")).unwrap();
        std::fs::write(v.join("hearth-forge-app"), b"#!/bin/sh\n").unwrap();
        std::fs::write(v.join("share/applications/hearth-forge.desktop"), "[Desktop Entry]\nName=Hearth Forge\nExec=/usr/bin/hearth-forge-app\nIcon=hearth-forge\n").unwrap();
        std::fs::write(v.join("share/icons/hicolor/scalable/apps/hearth-forge.svg"), "<svg>forge</svg>").unwrap();
        std::fs::write(h.join(".local/share/hearth/parts/hearth-forge-app/part.json"), r#"{"id": "hearth-forge-app", "version": "1.18.1", "os": "1.18", "path": "hearth-forge-app", "installed": 1}"#).unwrap();
        std::fs::create_dir_all(h.join(".config/hearth-forge")).unwrap();
        assert_eq!(have("hearth-forge-app").map(|x| x.version), Some("1.18.1".into()));
        store_menu(&e).unwrap();
        let desk = std::fs::read_to_string(crate::paths::desktop_file("forge")).unwrap();
        assert!(desk.contains("Exec=/usr/libexec/hearth/hearth-part run hearth-forge-app"), "{desk}");
        assert_eq!(std::fs::read_to_string(crate::paths::icon_file("forge")).unwrap(), "<svg>forge</svg>", "the icon that came with it");
        let bin = std::fs::read_to_string(h.join(".local/bin/hearth-forge-app")).unwrap();
        assert!(bin.contains(MARK) && bin.contains("run hearth-forge-app"));
        // someone's own command of that name is never replaced
        std::fs::write(h.join(".local/bin/hearth-forge-app"), "#!/bin/sh\necho mine\n").unwrap();
        store_menu(&e).unwrap();
        assert!(std::fs::read_to_string(h.join(".local/bin/hearth-forge-app")).unwrap().contains("mine"));
        std::fs::remove_file(h.join(".local/bin/hearth-forge-app")).unwrap();
        store_menu(&e).unwrap();
        let hp = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../os/system_files/usr/libexec/hearth/hearth-part");
        if hp.exists() && std::process::Command::new("python3").arg("--version").output().is_ok() {
            std::env::set_var("HEARTH_PART", &hp);
            store_uninstall(&e, true).unwrap();
            std::env::remove_var("HEARTH_PART");
            assert!(have("hearth-forge-app").is_none(), "its Store copy is gone");
            assert!(!crate::paths::desktop_file("forge").exists() && !crate::paths::icon_file("forge").exists());
            assert!(!h.join(".local/bin/hearth-forge-app").exists());
            assert!(h.join(".config/hearth-forge").exists(), "its own folders stay by default");
        }
        std::env::remove_var("HEARTH_PARTS");
        std::env::remove_var("HEARTH_PARTS_STATE");
    }

    #[test]
    fn reads_the_decky_plugins() {
        let m = decky_parse("{\"ok\": true, \"plugins\": {\"decky-hearth-sync\": {\"installed\": \"1.18.0\", \"builtin\": \"1.18.0\"}, \"decky-hearth-link\": {\"installed\": null, \"builtin\": \"1.18.0\"}}, \"available\": {\"decky-hearth-sync\": \"1.18.1\"}}");
        assert_eq!(m["decky-hearth-sync"], ("1.18.0".to_string(), "1.18.1".to_string()));
        assert_eq!(m["decky-hearth-link"], ("1.18.0".to_string(), String::new()));
    }

    #[test]
    fn an_update_says_which_other_system_it_runs_on() {
        let scratch = also_from(&serde_json::json!({"os": [], "runs": {"scratch": 2}}));
        let of = |marks: serde_json::Value, also: &Also| made_for("1.19".into(), Some(&marks), also);
        // up to what the system promises, whatever Hearth OS on Debian is called by then
        assert_eq!(of(serde_json::json!({"scratch": 1}), &scratch), "scratch");
        assert_eq!(of(serde_json::json!({"scratch": 2, "other": 9}), &scratch), "scratch");
        for no in [serde_json::json!({"scratch": 3}), serde_json::json!({"scratch": 0}), serde_json::json!({"scratch": "1"}), serde_json::json!({"other": 1}), serde_json::json!([])] {
            assert_eq!(of(no.clone(), &scratch), "1.19", "{no}");
        }
        assert_eq!(made_for("1.19".into(), None, &scratch), "1.19");
        // Hearth OS on Debian isn't any other system: the mark changes nothing there
        assert_eq!(of(serde_json::json!({"scratch": 1}), &Also::default()), "1.19");
        // what has to know this system is offered only when it's marked so
        let picky = also_from(&serde_json::json!({"os": ["1.19"], "runs": {"scratch": 2}, "mustHave": {"mantel": ["shell/x", "y"]}}));
        let one = serde_json::json!({"scratch": 1});
        assert!(!fits(&made_for_part("mantel", "1.19".into(), None, &picky), "1.19"));
        assert_eq!(made_for_part("mantel", "1.19".into(), Some(&one), &picky), "scratch");
        assert_eq!(made_for_part("notes", "1.19".into(), None, &picky), "1.19");
        assert_eq!(made_for_part("mantel", "1.19".into(), None, &Also::default()), "1.19");
    }

    #[test]
    fn fits_only_its_hearth_os() {
        assert!(fits("1.17", "1.17") && fits("1.17", "1.17.2") && !fits("1.17", "1.170") && !fits("1.1", "1.17") && !fits("1.17", "") && fits("1.16, 1.17", "1.17"));
    }

    #[test]
    fn offers_only_newer_for_this_hearth_os() {
        assert!(offer(&part("1.17.1", "1.17"), None, "1.17").is_some());
        assert!(offer(&part("1.17.1", "1.16"), None, "1.17").is_none());
        assert!(offer(&part("1.17", "1.17"), None, "1.17").is_none()); // the built-in one is that already
        let h = Have { version: "1.17.1".into(), os: "1.17".into(), ..Default::default() };
        assert!(offer(&part("1.17.1", "1.17"), Some(&h), "1.17").is_none());
        assert!(offer(&part("1.17.2", "1.17"), Some(&h), "1.17").is_some());
        let gave_up = Have { fails: 2, ..h.clone() };
        assert_eq!(running(Some(&gave_up), "1.17"), "1.17");
        assert_eq!(running(Some(&h), "1.17"), "1.17.1");
    }
}
