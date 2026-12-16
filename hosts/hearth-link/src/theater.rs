//! Theater has its own switch. Only the holder selection and wake path are shared with saves.
use crate::node::Node;
use serde_json::{json, Value};
use std::{fs, path::Path, sync::Arc, time::Duration};

fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn guard(dir: &Path, name: &str) -> Result<fs::File, String> {
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true)
        .open(dir.join(name)).map_err(|e| e.to_string())?;
    f.lock().map_err(|e| e.to_string())?;
    Ok(f)
}

fn site_key(url: &str) -> String {
    url.trim_end_matches('/').trim_start_matches("https://").trim_start_matches("http://").to_ascii_lowercase()
}

fn stamp(change: &Value, req: &Value, now: u64) -> Option<u64> {
    let boot = req["boot"].as_str()?;
    if boot.is_empty() || change["boot"] != boot { return None; }
    let age = req["uptime"].as_u64()?.checked_sub(change["when"].as_u64()?)?;
    Some(now.saturating_sub(age))
}

// Independent clocks prevent a star change from rewinding Continue or resurrecting a deleted tile.
fn merge(db: &mut Value, req: &Value, peer: &str, name: &str, now: u64) -> Result<Value, String> {
    let stream = req["stream"].as_str().filter(|s| !s.is_empty() && s.len() <= 64).ok_or("Missing stream")?;
    let sender = format!("{peer}/{stream}");
    let mut ack = db["ack"][&sender].as_u64().unwrap_or(0);
    for c in req["changes"].as_array().ok_or("Missing changes")? {
        let seq = c["seq"].as_u64().ok_or("Missing sequence")?;
        if seq <= ack { continue; }
        ack = seq;
        let url = c["site"].as_str().ok_or("Missing site")?;
        let key = site_key(url);
        if key.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) { continue; }
        let at = stamp(c, req, now);
        let time = at.unwrap_or(0);
        let kind = c["op"].as_str().unwrap_or("");
        let site = &mut db["records"][&key];
        let data = &c["data"];
        let title = data["site"].is_string();
        if !title && data["url"] != url { return Err("Site address mismatch".into()); }
        if !title && kind != "add" && kind != "remove" && !site["data"].is_object() { continue; }
        let item = if title {
            if site["data"]["removed"] == true || !site["data"].is_object() { continue; }
            if let Some(t) = site["deleted"].as_u64() {
                if at.is_none() || time < t { continue; }
            }
            let link = data["url"].as_str().ok_or("Missing title link")?;
            &mut site["titles"][link]
        } else { site };
        let field = match kind {
            "add" | "remove" => "presence",
            "favorite" => "star",
            "watch" => "watch",
            "hidden" => "hidden",
            _ => continue,
        };
        if kind != "add" && kind != "remove" && item["data"]["removed"] == true { continue; }
        if kind == "remove" && !title && item["titles"].as_object().is_some_and(|titles| titles.values().any(|t|
            ["watch","star"].iter().any(|k| t[*k].as_u64().is_some_and(|n| at.is_none() || n > time)))) { continue; }
        if let Some(old) = item[field].as_u64().filter(|_| kind != "hidden") {
            if at.is_none() || time < old { continue; }
            if time == old && kind == "watch" && data["progress"].as_f64() < item["data"]["progress"].as_f64() { continue; }
        }
        if kind == "remove" {
            if item["watch"].as_u64().is_some_and(|t| at.is_none() || t > time)
                || item["star"].as_u64().is_some_and(|t| at.is_none() || t > time) { continue; }
            *item = json!({"presence":time,"deleted":time,"data":{"removed":true,"url":data["url"],"site":data["site"],"id":data["id"],"parent":url}});
            continue;
        }
        if item["data"]["removed"] == true { item["data"] = Value::Null; }
        item[field] = json!(time);
        let out = &mut item["data"];
        if !out.is_object() || kind == "add" {
            for k in ["id","url","category","name","added","kind","title","site","year","episodes"] {
                if !data[k].is_null() { out[k] = data[k].clone(); }
            }
            out["source"] = json!(name);
            out["parent"] = json!(url);
        }
        match kind {
            "favorite" => out["favorite"] = json!(data["favorite"] == true),
            "watch" => {
                out["opened"] = json!(at.unwrap_or_else(|| c["rank"].as_u64().unwrap_or(1).clamp(1,100_000)));
                if title {
                    out["progress"] = json!(data["progress"].as_f64().unwrap_or(0.).clamp(0.,1.));
                    out["left"] = json!(data["left"].as_str().unwrap_or(""));
                }
            }
            "hidden" => {
                let mut rows = out["hidden"].as_array().cloned().unwrap_or_default();
                for row in data["hidden"].as_array().into_iter().flatten() {
                    if row.is_string() && !rows.contains(row) { rows.push(row.clone()); }
                }
                out["hidden"] = Value::Array(rows);
            }
            _ => {}
        }
    }
    db["ack"][&sender] = json!(ack);
    let mut reply = json!({"stream":stream,"ack":ack,"sites":{},"titles":{}});
    for (key, site) in db["records"].as_object().into_iter().flatten() {
        if !site["data"]["id"].is_string() { continue; }
        reply["sites"][key] = site["data"].clone();
        for (url, t) in site["titles"].as_object().into_iter().flatten() {
            reply["titles"][format!("{key}\n{url}")] = t["data"].clone();
        }
    }
    Ok(reply)
}

fn require_sync(dir: &Path) -> Result<(), String> {
    if dir.join("sync-off").try_exists().unwrap_or(true) {
        return Err("Theater sync is off".into());
    }
    Ok(())
}

fn outgoing(dir: &Path) -> Result<Value, String> {
    require_sync(dir)?;
    let q = read(&dir.join("theater-queue.json"))?;
    if !q["changes"].is_array() || !q["seq"].is_u64() { return Err("Invalid Theater queue".into()); }
    let mut req = json!({"stream":q["stream"],"seq":q["seq"],"changes":q["changes"]});
    req["op"] = json!("theater.exchange");
    Ok(req)
}

fn apply_exchange(dir: &Path, hub_dir: &Path, peer: &str, name: &str, req: &Value) -> Result<Value, String> {
    require_sync(dir)?;
    let _guard = guard(hub_dir,"theater-hub.lock")?;
    let file = hub_dir.join("theater-hub.json");
    let mut db = if file.try_exists().map_err(|e| e.to_string())? { read(&file)? } else { json!({"records":{},"ack":{}}) };
    if !db["records"].is_object() || !db["ack"].is_object() { return Err("Unreadable Theater hub".into()); }
    let reply = merge(&mut db,req,peer,name,crate::now_ms())?;
    require_sync(dir)?;
    crate::write_atomic(&file,db.to_string().as_bytes())?;
    Ok(reply)
}

fn save_pull(dir: &Path, reply: &Value) -> Result<(), String> {
    require_sync(dir)?;
    crate::write_atomic(&dir.join("theater-pull.json"), reply.to_string().as_bytes())
}

impl Node {
    fn theater_holder(&self) -> Result<String,String> {
        if crate::savesync::saves_busy() { return Err("Game saves are syncing. Theater will retry later.".into()); }
        let cfg = crate::savesync::read_cfg(&self.dir);
        if cfg.unreadable || cfg.holder.is_empty() { return Err("No Theater holder selected".into()); }
        require_sync(&crate::sync::theater_dir(&self.home))?;
        if cfg.holder != "me" && !crate::lock(&self.peers).is_mine(&cfg.holder) { return Err("Holder is no longer paired".into()); }
        Ok(cfg.holder)
    }

    pub(crate) fn theater_exchange(&self, peer: &str, req: &Value) -> Result<Value,String> {
        if self.theater_holder()? != "me" { return Err("Another PC holds Theater".into()); }
        let name = if peer == self.me { self.name() } else {
            let peers = crate::lock(&self.peers);
            if !peers.is_mine(peer) { return Err("Only your own devices can sync Theater".into()); }
            peers.get(peer).ok_or("Unknown device")?.name.clone()
        };
        apply_exchange(&crate::sync::theater_dir(&self.home), &self.dir, peer, &name, req)
    }

    pub(crate) async fn theater_pass(self: &Arc<Self>) -> Result<Value,String> {
        crate::savesync::theater_when_idle(self.theater_idle_pass()).await
    }

    async fn theater_idle_pass(self: &Arc<Self>) -> Result<Value,String> {
        static PASS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _pass = PASS.lock().await;
        let dir = crate::sync::theater_dir(&self.home);
        let holder = self.theater_holder()?;
        let mut req = outgoing(&dir)?;
        if self.theater_holder()? != holder { return Err("Holder changed".into()); }
        req["boot"] = json!(fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim());
        req["uptime"] = json!(fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).map(|s| (s*1000.) as u64));
        let mut reply = if holder == "me" {
            self.theater_exchange(&self.me,&req)?
        } else {
            tokio::time::timeout(Duration::from_secs(15),self.request(&holder,&req)).await
                .map_err(|_| "Theater holder is offline")??
        };
        if let Some(e) = reply["error"].as_str() { return Err(e.into()); }
        if reply["stream"] != req["stream"] || reply["ack"] != req["seq"] || !reply["sites"].is_object() || !reply["titles"].is_object() {
            return Err("Incomplete Theater reply".into());
        }
        let _guard = guard(&dir,"theater-sync.lock")?;
        if self.theater_holder()? != holder { return Err("Holder changed".into()); }
        reply["server"] = json!(if holder == "me" { self.name() } else { crate::lock(&self.peers).get(&holder).ok_or("Unpaired")?.name.clone() });
        reply["last"] = json!(crate::now_ms());
        save_pull(&dir, &reply)?;
        Ok(json!({"ok":true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(seq: u64, op: &str, when: u64) -> Value {
        json!({"seq":seq,"op":op,"when":when,"boot":"a","site":"https://cinema.example/",
            "data":{"id":"s1","url":"https://cinema.example/","name":"Weekend Cinema"}})
    }

    fn send(db: &mut Value, id: &str, now: u64, changes: Vec<Value>) -> Value {
        merge(db,&json!({"stream":"test","uptime":1000,"boot":"a","changes":changes}),id,id,now).unwrap()
    }

    fn seeded() -> Value {
        let mut db = json!({});
        send(&mut db,"PC",10000,vec![event(1,"add",1000)]);
        db
    }

    #[test]
    fn sync_switch_off_sends_and_applies_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let queue = dir.join("theater-queue.json");
        let hub = dir.join("theater-hub.json");
        let pull = dir.join("theater-pull.json");
        let pending = json!({"stream":"test","seq":1,"changes":[event(1,"remove",1000)]});
        let kept = seeded();
        fs::write(&queue, pending.to_string()).unwrap();
        fs::write(&hub, kept.to_string()).unwrap();
        fs::write(&pull, "{}").unwrap();

        // Simulate an exchange already in flight when the owner switches sync off.
        let mut req = outgoing(dir).unwrap();
        req["boot"] = json!("a");
        req["uptime"] = json!(1000);
        let switch = dir.join("sync-off");
        fs::write(&switch, "off").unwrap();
        assert_eq!(outgoing(dir).unwrap_err(), "Theater sync is off");
        assert_eq!(apply_exchange(dir, dir, "TV", "Hearth TV", &req).unwrap_err(), "Theater sync is off");
        assert_eq!(save_pull(dir, &json!({"ack":1})).unwrap_err(), "Theater sync is off");
        assert_eq!(read(&queue).unwrap(), pending);
        assert_eq!(read(&hub).unwrap(), kept);
        assert_eq!(read(&pull).unwrap(), json!({}));
        assert_eq!(fs::read_to_string(&switch).unwrap(), "off");

        // The exact same queued remove is valid once the owner turns sync back on.
        fs::remove_file(&switch).unwrap();
        let reply = apply_exchange(dir, dir, "TV", "Hearth TV", &req).unwrap();
        assert_eq!(reply["sites"]["cinema.example"]["removed"], true);
        save_pull(dir, &reply).unwrap();
        assert_eq!(read(&pull).unwrap(), reply);
    }

    #[test]
    fn missing_site_is_not_a_remove() {
        let v = send(&mut seeded(),"TV",11000,vec![]);
        assert_eq!(v["sites"]["cinema.example"]["name"],"Weekend Cinema");
    }

    #[test]
    fn deliberate_remove_reaches_other_devices() {
        let mut db = seeded();
        send(&mut db,"TV",11000,vec![event(1,"remove",1000)]);
        let v = send(&mut db,"PC",12000,vec![]);
        assert_eq!(v["sites"]["cinema.example"]["removed"],true);
        let v = send(&mut db,"PC",13000,vec![event(2,"add",1000)]);
        assert_eq!(v["sites"]["cinema.example"]["name"],"Weekend Cinema");
    }

    #[test]
    fn wrong_device_clock_does_not_win() {
        let mut db = seeded();
        send(&mut db,"PC",11000,vec![event(2,"watch",1000)]);
        let mut late = event(1,"watch",100);
        late["data"]["opened"] = json!(u64::MAX);
        let v = send(&mut db,"TV",11500,vec![late]);
        assert_eq!(v["sites"]["cinema.example"]["opened"],11000);
    }

    #[test]
    fn before_restart_loses_to_kept_site() {
        let mut stale = event(1,"remove",1000);
        stale["boot"] = json!("previous");
        let v = send(&mut seeded(),"TV",99000,vec![stale]);
        assert_eq!(v["sites"]["cinema.example"]["source"],"PC");
    }

    #[test]
    fn tie_keeps_further_position_but_later_rewind_wins() {
        let mut db = seeded();
        for (seq,now,progress,want) in [(1,11000,0.8,0.8),(2,11000,0.1,0.8),(3,12000,0.1,0.1)] {
            let mut c = event(seq,"watch",1000);
            c["data"] = json!({"site":"s1","title":"Show","url":"https://cinema.example/show","progress":progress});
            let v = send(&mut db,"TV",now,vec![c]);
            assert_eq!(v["titles"].as_object().unwrap().values().next().unwrap()["progress"],want);
        }
    }

    #[test]
    fn unfavorite_keeps_the_site_and_retries_are_idempotent() {
        let mut db = seeded();
        let mut star = event(1,"favorite",1000);
        star["data"]["favorite"] = json!(true);
        send(&mut db,"TV",11000,vec![star.clone()]);
        let mut off = event(2,"favorite",1000);
        off["data"]["favorite"] = json!(false);
        send(&mut db,"PC",12000,vec![off]);
        let v = send(&mut db,"TV",13000,vec![star]);
        assert_eq!(v["sites"]["cinema.example"]["favorite"],false);
        assert_eq!(v["sites"]["cinema.example"]["name"],"Weekend Cinema");
    }
}
