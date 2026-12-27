//! Update all Hearth apps, on this PC and all your other PCs at once (the owner, Dec 5, 2026: "i also want a button
//! that updates all the hearth apps"; mockup docs/mockups/settings-other-pcs/settings-7-updates.png). Each PC runs the
//! Hearth Store's own Update all with no window (`hearth-store-app --update-all`, the Store's copy when there is one)
//! and reports each app as it goes, for Settings' bars. An asleep PC is woken first (it's asked again for a few
//! minutes). Nothing restarts by itself: what's running uses its new version from its next start.
//!
//! Between devices: apps.start, apps.status, apps.cancel. From the UI: apps.update {here?}, apps.status, apps.cancel.

use crate::node::Node;
use serde_json::{json, Value};
use std::io::BufRead;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// How long an asleep PC is asked again after it's woken.
const WAKE_TRIES: u32 = 12;

fn status() -> &'static Mutex<Value> { static S: OnceLock<Mutex<Value>> = OnceLock::new(); S.get_or_init(|| Mutex::new(json!({"state": "idle", "apps": []}))) }
fn child() -> &'static Mutex<Option<Child>> { static C: OnceLock<Mutex<Option<Child>>> = OnceLock::new(); C.get_or_init(|| Mutex::new(None)) }
/// The PCs being woken to update (id → name).
fn waking() -> &'static Mutex<std::collections::BTreeMap<String, String>> { static W: OnceLock<Mutex<std::collections::BTreeMap<String, String>>> = OnceLock::new(); W.get_or_init(Default::default) }

/// The Store's Update all with no window.
fn update_cmd() -> Vec<String> {
    if let Ok(c) = std::env::var("HEARTH_LINK_APPS_CMD") { return c.split_whitespace().map(str::to_string).collect(); }
    let part = "/usr/libexec/hearth/hearth-part";
    if std::path::Path::new(part).exists() {
        vec!["python3".into(), part.into(), "run".into(), "hearth-store-app".into(), "/usr/bin/hearth-store-app".into(), "--update-all".into()]
    } else {
        vec!["/usr/bin/hearth-store-app".into(), "--update-all".into()]
    }
}

/// One line of `--update-all`, applied to the status: an app's state, or the end.
pub fn take_line(st: &mut Value, line: &str) {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return };
    if v["done"] == true {
        st["updated"] = v["updated"].clone();
        st["failed"] = v["failed"].clone();
        // (the Store couldn't look for updates: why, in words)
        if v["error"].is_string() { st["error"] = v["error"].clone(); }
        return;
    }
    let Some(id) = v["app"].as_str() else { return };
    if !st["apps"].is_array() { st["apps"] = json!([]); }
    let apps = st["apps"].as_array_mut().expect("apps");
    let i = match apps.iter().position(|a| a["app"] == id) {
        Some(i) => i,
        None => { apps.push(json!({"app": id})); apps.len() - 1 }
    };
    if let (Some(a), Some(m)) = (apps[i].as_object_mut(), v.as_object()) {
        for (k, x) in m { a.insert(k.clone(), x.clone()); }
    }
}

fn busy() -> bool { crate::lock(status())["state"] == "running" }

/// Starts Update all here (when it isn't already going): the status as it is now.
pub fn start_here() -> Value {
    // (Also while one that was stopped is still closing: its reader would take the new one for its own.)
    if busy() || crate::lock(child()).is_some() { return crate::lock(status()).clone(); }
    let cmd = update_cmd();
    // Its own process group: Stop reaches the Store itself, not only the helper that started it.
    let spawned = Command::new(&cmd[0]).process_group(0).args(&cmd[1..]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    match spawned {
        Ok(mut c) => {
            let out = c.stdout.take();
            *crate::lock(status()) = json!({"state": "running", "apps": [], "at": crate::now_ms()});
            *crate::lock(child()) = Some(c);
            std::thread::spawn(move || {
                if let Some(o) = out {
                    for line in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                        take_line(&mut crate::lock(status()), &line);
                    }
                }
                let ok = crate::lock(child()).take().and_then(|mut c| c.wait().ok()).map(|s| s.success()).unwrap_or(false);
                let mut st = crate::lock(status());
                if st["state"] == "running" {
                    st["state"] = json!(if ok { "done" } else { "error" });
                    st["at"] = json!(crate::now_ms());
                }
            });
        }
        Err(e) => { *crate::lock(status()) = json!({"state": "error", "apps": [], "error": format!("The Hearth Store isn't on this PC ({e})"), "at": crate::now_ms()}); }
    }
    crate::lock(status()).clone()
}

pub fn status_here() -> Value { crate::lock(status()).clone() }

/// Stop: the app being updated finishes or is left as it was (hearth-part puts a copy in place in one step).
pub fn cancel_here() -> Value {
    // The whole group, and asked rather than killed: stopping only hearth-part left the Store updating while this
    // said stopped (the review of Dec 5, 2026).
    if let Some(c) = crate::lock(child()).as_ref() {
        // SAFETY: a signal to the process group the update was started as the leader of.
        unsafe { libc::kill(-(c.id() as i32), libc::SIGTERM); }
    }
    let mut st = crate::lock(status());
    if st["state"] == "running" { st["state"] = json!("stopped"); }
    st.clone()
}

impl Node {
    async fn apps_ask(self: &Arc<Self>, op: &str) -> Vec<Value> {
        let peers: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        let mut set = tokio::task::JoinSet::new();
        for (id, name) in peers {
            let (n, op) = (self.clone(), op.to_string());
            set.spawn(async move {
                let mut v = match tokio::time::timeout(Duration::from_secs(10), n.request(&id, &json!({"op": op}))).await {
                    Ok(Ok(v)) => v,
                    Ok(Err(e)) if e.starts_with("Unknown request") => json!({"state": "unsupported"}),
                    _ => json!({"state": if crate::lock(waking()).contains_key(&id) { "waking" } else { "offline" }}),
                };
                v["id"] = json!(id);
                v["name"] = json!(name);
                (id, v)
            });
        }
        let mut out = Vec::new();
        while let Some(r) = set.join_next().await { if let Ok((_, v)) = r { out.push(v); } }
        out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        out
    }

    /// An asleep PC: woken, then asked to start again every 15 seconds for a few minutes.
    fn apps_wake_and_start(self: &Arc<Self>, id: String, name: String) {
        if crate::lock(waking()).insert(id.clone(), name).is_some() { return; }
        let n = self.clone();
        tokio::spawn(async move {
            let _ = n.family_command("peer.wake", &json!({"id": id})).await;
            for _ in 0..WAKE_TRIES {
                tokio::time::sleep(Duration::from_secs(15)).await;
                if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(10), n.request(&id, &json!({"op": "apps.start"}))).await { break; }
            }
            crate::lock(waking()).remove(&id);
        });
    }

    pub(crate) async fn apps_answer(self: Arc<Self>, op: &str) -> Result<Value, String> {
        match op {
            "apps.start" => tokio::task::spawn_blocking(start_here).await.map_err(|e| e.to_string()),
            "apps.status" => Ok(status_here()),
            "apps.cancel" => Ok(cancel_here()),
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    pub async fn apps_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        let me = |v: Value, name: String| { let mut v = v; v["id"] = json!(self.me); v["name"] = json!(name); v["me"] = json!(true); v };
        let my_name = crate::lock(&self.cfg).display_name();
        match cmd {
            "apps.update" => {
                let devices = self.apps_ask("apps.start").await;
                for d in &devices {
                    if d["state"] == "offline" {
                        self.apps_wake_and_start(d["id"].as_str().unwrap_or("").to_string(), d["name"].as_str().unwrap_or("").to_string());
                    }
                }
                let mut devices = self.apps_ask("apps.status").await;
                if a["here"] != false { devices.insert(0, me(tokio::task::spawn_blocking(start_here).await.map_err(|e| e.to_string())?, my_name)); }
                Ok(json!({"devices": devices}))
            }
            "apps.status" => {
                let mut devices = self.apps_ask("apps.status").await;
                devices.insert(0, me(status_here(), my_name));
                Ok(json!({"devices": devices}))
            }
            "apps.cancel" => {
                let mut devices = self.apps_ask("apps.cancel").await;
                devices.insert(0, me(cancel_here(), my_name));
                Ok(json!({"devices": devices}))
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stores_lines_become_each_apps_bar() {
        let mut st = json!({"state": "running", "apps": []});
        take_line(&mut st, r#"{"app": "hearth-store-app", "name": "Hearth Store", "from": "1.18.6", "to": "1.18.7", "state": "waiting", "pct": 0}"#);
        take_line(&mut st, r#"{"app": "hearth-store-app", "name": "Hearth Store", "state": "downloading", "pct": 62}"#);
        take_line(&mut st, "not json");
        take_line(&mut st, r#"{"app": "hearth-files-app", "name": "Files", "state": "done", "pct": 100, "note": "Used from its next start"}"#);
        take_line(&mut st, r#"{"done": true, "updated": 1, "failed": 0}"#);
        let apps = st["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0]["pct"], 62);
        assert_eq!(apps[0]["from"], "1.18.6", "what came first stays");
        assert_eq!(apps[1]["state"], "done");
        assert_eq!(st["updated"], 1);
        assert!(st["error"].is_null());
        take_line(&mut st, r#"{"done": true, "updated": 0, "failed": 0, "error": "Check that this PC is online"}"#);
        assert_eq!(st["error"], "Check that this PC is online");
    }

    #[test]
    fn update_all_runs_and_reports_here() {
        std::env::set_var("HEARTH_LINK_APPS_CMD", "sh -c echo");
        // `sh -c echo` prints an empty line: running, then done.
        let st = start_here();
        assert!(st["state"] == "running" || st["state"] == "done");
        for _ in 0..50 { if status_here()["state"] != "running" { break; } std::thread::sleep(Duration::from_millis(50)); }
        assert_eq!(status_here()["state"], "done");
        for _ in 0..50 { if crate::lock(child()).is_none() { break; } std::thread::sleep(Duration::from_millis(50)); }
        // Stop stops what was started, and what that started (a script standing in for hearth-part and the Store).
        let mark = std::env::temp_dir().join(format!("hl-apps-stop-{}", std::process::id()));
        let script = std::env::temp_dir().join(format!("hl-apps-stop-{}.sh", std::process::id()));
        std::fs::write(&script, format!("sleep 2 && touch {} &\nwait\n", mark.display())).unwrap();
        std::env::set_var("HEARTH_LINK_APPS_CMD", format!("sh {}", script.display()));
        assert_eq!(start_here()["state"], "running");
        assert_eq!(cancel_here()["state"], "stopped");
        for _ in 0..100 { if crate::lock(child()).is_none() { break; } std::thread::sleep(Duration::from_millis(50)); }
        assert!(crate::lock(child()).is_none(), "it closed");
        std::thread::sleep(Duration::from_millis(2500));
        assert!(!mark.exists(), "what it started went on after Stop");
        let _ = std::fs::remove_file(&script);
    }
}
