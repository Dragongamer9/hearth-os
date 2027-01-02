//! "Update to Brackhorn" on Hearth OS (../../../move-app; the owner's boards 100 to 106, Jan 1, 2027): the part of it that runs as root. The app asks for the
//! admin password once and then sends a line of JSON for each thing, `{"do": "look"}`, and gets one back, `{"re": "look", ...}`, or `{"re": ..., "error": words}`.
//! Nothing here happens by itself: the download goes on without the window (a service of its own), and after the one start a service looks how it went.

use std::io::{BufRead, Write};
use std::process::Command;

use super::memory as m;
use super::*;

pub const DIR: &str = "/var/lib/brackhorn-setup";
const RUN: &str = "/run/brackhorn-setup";
/// How far the download is, and how the last try went: anybody on this PC may read them.
const PROGRESS: &str = "/run/brackhorn-setup/progress.json";
const AFTER: &str = "/var/lib/brackhorn-setup/after.json";
const GETTING: &str = "brackhorn-download.service";
const LATER: &str = "/etc/systemd/system/brackhorn-after.service";
const FILES: [&str; 1] = ["system.sqfs"];

fn public(to: &str, v: &Value) -> R<()> {
    use std::os::unix::fs::PermissionsExt;
    let to = Path::new(to);
    let dir = to.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(e2s)?;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    let new = to.with_extension("new");
    std::fs::write(&new, v.to_string()).map_err(e2s)?;
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o644)).map_err(e2s)?;
    std::fs::rename(new, to).map_err(e2s)
}

fn run_(c: &str, args: &[&str]) -> R<()> {
    let o = Command::new(c).args(args).output().map_err(|e| format!("{c}: {e}"))?;
    if o.status.success() { Ok(()) } else { Err(format!("{c}: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}

fn getting() -> bool {
    Command::new("systemctl").args(["is-active", "--quiet", GETTING]).status().is_ok_and(|s| s.success())
}

/// Brackhorn's own programs by name (made with the app, move-app/has.py), laid out as a folder `look` can read.
fn lay_has(list: &Path) -> R<PathBuf> {
    let v: Value = std::fs::read(list).map_err(e2s).and_then(|b| serde_json::from_slice(&b).map_err(e2s)).map_err(|e| format!("what's in Brackhorn can't be read: {e}"))?;
    let at = Path::new(RUN).join("has");
    let _ = std::fs::remove_dir_all(&at);
    let put = |p: &str, t: &str| -> R<()> {
        if p.starts_with('/') || p.split('/').any(|x| x.is_empty() || x == "..") {
            return Err(format!("{p} isn't a place in Brackhorn"));
        }
        std::fs::create_dir_all(at.join(p).parent().unwrap_or(&at)).and_then(|()| std::fs::write(at.join(p), t)).map_err(e2s)
    };
    for p in v["files"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        put(p, "")?;
    }
    for (p, t) in v["text"].as_object().into_iter().flatten() {
        put(p, t.as_str().unwrap_or_default())?;
    }
    Ok(at)
}

/// The parts of this PC by name, as the kernel found them.
fn parts() -> Value {
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines().find_map(|l| l.strip_prefix("model name").and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string())).unwrap_or_default();
    let (mut cards, mut sound, mut net) = (Vec::new(), false, false);
    for d in std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten() {
        let r = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap_or_default().trim().trim_start_matches("0x").to_string();
        match r("class").get(..2) {
            Some("03") => {
                let known = ["1002", "8086", "10de", "1af4", "1b36", "15ad"].contains(&r("vendor").as_str());
                cards.push(json!({"vendor": r("vendor"), "device": r("device"), "known": known}))
            }
            Some("04") => sound = true,
            Some("02") => net = true,
            _ => {}
        }
    }
    json!({"cpu": cpu, "cards": cards, "sound": sound, "network": net})
}

fn read_json(f: &str) -> Value {
    std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

fn seen() -> R<Value> {
    let mut v = json!({"secureBoot": install::secure_boot(), "parts": parts(), "asked": m::asked()?, "after": read_json(AFTER), "getting": getting()});
    let all = look(false);
    let own = own_uuid()?;
    v["look"] = all["systems"].as_array().into_iter().flatten().find(|s| s["uuid"] == own.as_str()).cloned().unwrap_or(Value::Null);
    // (Secure Boot has a page of its own)
    let stops: Vec<Value> = v["look"]["stops"].as_array().into_iter().flatten().filter(|s| !s.as_str().unwrap_or("").starts_with("Secure Boot is on")).cloned().collect();
    v["look"]["stops"] = stops.into();
    match m::list(None).and_then(|(t, s, k)| m::get(Path::new(DIR), &t, &s, &k, &crate::update::From::Web, false)) {
        Ok(o) => {
            v["offer"] = o["offer"].clone();
            let size = o["offer"]["size"].as_u64().unwrap_or(0);
            if let (Some(why), Some(l)) = (m::not_from_memory(size), v["look"]["stops"].as_array_mut()) {
                l.push(why.into());
            }
            v["have"] = (size > 0 && have() == size).into();
        }
        Err(e) => v["offerError"] = e.into(),
    }
    v["firmware"] = can_open_settings().into();
    Ok(v)
}

/// Bytes of the download that are there.
fn have() -> u64 {
    FILES.iter().chain(&["start.efi"]).filter_map(|f| std::fs::metadata(Path::new(DIR).join(f)).ok()).map(|x| x.len()).sum()
}

fn own_uuid() -> R<String> {
    m::own().map(|o| o.sup.uuid)
}

/// Can this PC be asked to open its own settings at the next start? (OsIndicationsSupported, its first bit)
fn can_open_settings() -> bool {
    install::firmware_get("OsIndicationsSupported").is_some_and(|b| b.first().is_some_and(|b| b & 1 == 1))
}

fn download() -> R<Value> {
    if getting() {
        return Ok(json!({}));
    }
    std::fs::create_dir_all(DIR).map_err(e2s)?;
    // (a copy that only root can change: the app's own is in somebody's folder)
    let (me, new) = (Path::new(DIR).join("hearth-move"), Path::new(DIR).join("hearth-move.new"));
    std::fs::copy("/proc/self/exe", &new).and_then(|_| std::fs::rename(&new, &me)).map_err(|e| format!("the download can't be started: {e}"))?;
    public(PROGRESS, &json!({"state": "getting", "done": have(), "all": 0}))?;
    run_("systemd-run", &["--collect", "--quiet", &format!("--unit={GETTING}"), &me.to_string_lossy(), "fetch"]).map_err(|e| format!("the download can't be started ({e})"))?;
    Ok(json!({}))
}

/// The download itself (the service): how far it is goes into PROGRESS.
pub fn fetch() -> R<()> {
    let r = m::list(None).and_then(|(t, s, k)| {
        let mut last = std::time::Instant::now();
        m::get_telling(Path::new(DIR), &t, &s, &k, &crate::update::From::Web, &mut |done, all| {
            if last.elapsed().as_millis() > 400 || done == all {
                last = std::time::Instant::now();
                let _ = public(PROGRESS, &json!({"state": "getting", "done": done, "all": all}));
            }
        })
    });
    match r {
        Ok(v) if v["offer"].is_object() => public(PROGRESS, &json!({"state": "ready", "version": v["offer"]["version"]})),
        Ok(_) => public(PROGRESS, &json!({"state": "failed", "why": "Brackhorn isn't in the Store's list any more"})),
        Err(e) => public(PROGRESS, &json!({"state": "failed", "why": e})).and(Err(e)),
    }
}

/// Everything ready, and the PC restarts into the setup.
fn restart() -> R<Value> {
    if getting() {
        return Err("it's still downloading".into());
    }
    let r = m::ready(Path::new(DIR), &json!({"files": FILES}))?;
    later()?;
    run_("systemctl", &["reboot"]).map_err(|e| format!("the PC didn't restart ({e}): restart it yourself, and the setup starts"))?;
    Ok(r)
}

/// At Hearth OS's next start: how did it go?
fn later() -> R<()> {
    let _ = std::fs::remove_file(AFTER);
    std::fs::write(LATER, format!("[Unit]\nDescription=How setting up Brackhorn went\nAfter=local-fs.target\n\n[Service]\nType=oneshot\nExecStart={DIR}/hearth-move after\n\n[Install]\nWantedBy=multi-user.target\n")).map_err(|e| format!("what comes after can't be written down: {e}"))?;
    run_("systemctl", &["daemon-reload"])?;
    run_("systemctl", &["enable", "--quiet", "brackhorn-after.service"])
}

pub fn after() -> R<()> {
    let a = m::asked()?;
    // (still to come: this PC was started some other way in between)
    if a["ready"] == true {
        return Ok(());
    }
    let up = if a["state"] == "beside" { m::came_up() } else { None };
    public(AFTER, &json!({"result": a["result"], "stopped": a["stopped"], "state": a["state"], "up": up}))?;
    m::unready()?;
    if a["state"] == "beside" {
        // it's on the drive now: the download isn't needed any more
        for f in FILES.iter().chain(&["start.efi"]) {
            let _ = std::fs::remove_file(Path::new(DIR).join(f));
        }
    }
    // (looked at again after another start of Brackhorn's: `once` switches it on again)
    let _ = run_("systemctl", &["disable", "--quiet", "brackhorn-after.service"]);
    let _ = std::fs::remove_file(LATER);
    Ok(())
}

fn answer(what: &str) -> R<Value> {
    match what {
        "look" => seen(),
        "download" => download(),
        "stop" => run_("systemctl", &["stop", GETTING]).and_then(|()| public(PROGRESS, &json!({"state": "stopped"}))).map(|()| json!({})),
        "restart" => restart(),
        "settings" => run_("systemctl", &["reboot", "--firmware-setup"]).map(|()| json!({})).map_err(|e| format!("this PC's settings can't be opened from here ({e})")),
        "once" => m::once().and_then(|v| later().map(|()| v)).and_then(|v| run_("systemctl", &["reboot"]).map(|()| v)),
        // (Brackhorn's own, from its part of the drive, as Recovery sends them)
        "log" => crate::recovery::send_logs(&crate::recovery::id_on(&m::own()?.disk).ok_or("Brackhorn's log can't be found")?, "Update to Brackhorn, without a stick"),
        "takeoff" => {
            let v = undo(&only_one()?)?;
            m::unready()?;
            let _ = std::fs::remove_dir_all(DIR);
            Ok(v)
        }
        "forget" => {
            m::unready()?;
            let _ = std::fs::remove_dir_all(DIR);
            Ok(json!({}))
        }
        _ => Err("that isn't something this does".into()),
    }
}

pub fn serve(has: Option<&Path>) -> R<()> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this needs the admin password".into());
    }
    if let Some(h) = has {
        let _ = HAS.set(lay_has(h)?);
    }
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        let what = v["do"].as_str().unwrap_or_default().to_string();
        let mut r = answer(&what).unwrap_or_else(|e| json!({"error": e}));
        r["re"] = what.into();
        println!("{r}");
        let _ = std::io::stdout().flush();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackhorns_programs_are_laid_out_and_nothing_leaves_the_folder() {
        let d = std::env::temp_dir().join(format!("hearth-has-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("bad.json"), r#"{"files": ["../../etc/passwd"]}"#).unwrap();
        assert!(lay_has(&d.join("bad.json")).is_err());
        assert!(lay_has(&d.join("none.json")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_what_it_knows_is_done() {
        assert!(answer("rm").is_err());
        assert!(answer("").is_err());
    }
}
