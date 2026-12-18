//! Only Theater writes the durable queue. A pull acknowledges one exact generation.
use super::{arg, lock, st, th};
use serde_json::{json, Value};
use std::{fs, sync::Mutex};

pub static EDIT: Mutex<()> = Mutex::new(());

fn push(q: &mut Value, op: &str, site: &th::Site, data: Value, seed: bool) {
    let seq = q["seq"].as_u64().unwrap_or(0) + 1;
    q["seq"] = json!(seq);
    let boot = if seed { String::new() } else { fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default() };
    let when = if seed { None } else { fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).map(|s| (s*1000.) as u64) };
    q["changes"].as_array_mut().unwrap().push(json!({"seq":seq,"op":op,"site":site.url,"data":data,"boot":boot.trim(),"when":when}));
}

fn add(q: &mut Value, x: &th::Site, seed: bool) {
    let data = th::jf::site_field(x);
    push(q,"add",x,data.clone(),seed);
    if x.favorite { push(q,"favorite",x,data.clone(),seed); }
    if x.opened > 0 { push(q,"watch",x,data.clone(),seed); }
    if !x.hidden.is_empty() { push(q,"hidden",x,data,seed); }
}

pub fn save(q: &Value) -> Result<(),String> {
    th::appfile::write_json(&st().dir.join("theater-queue.json"),q).map_err(|e| e.to_string())
}

pub fn queue() -> Result<Value,String> {
    let s = st();
    let file = s.dir.join("theater-queue.json");
    if file.try_exists().map_err(|e| e.to_string())? {
        let q: Value = serde_json::from_slice(&fs::read(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if !q["changes"].is_array() || !q["seq"].is_u64() || !q["stream"].is_string() { return Err("Invalid Theater queue".into()); }
        return Ok(q);
    }
    // First use is additive. Existing shelves have no trustworthy boot time.
    let mut q = json!({"stream":format!("{}-{}",th::now_ms(),std::process::id()),"seq":0,"changes":[]});
    let sites = lock(&s.sites);
    for x in sites.iter() { add(&mut q,x,true); }
    let titles = lock(&s.titles);
    for t in titles.iter() {
        if let Some(x) = sites.iter().find(|x| x.id == t.site) {
            if t.favorite { push(&mut q,"favorite",x,th::jf::title_field(t),true); }
            if t.opened > 0 { push(&mut q,"watch",x,th::jf::title_field(t),true); }
        }
    }
    // Keep relative Continue order for imported shelves without trusting a wall clock for conflicts.
    let mut watches: Vec<_> = q["changes"].as_array_mut().unwrap().iter_mut().filter(|c| c["op"] == "watch").collect();
    watches.sort_by_key(|c| c["data"]["opened"].as_u64().unwrap_or(0));
    for (i,c) in watches.into_iter().enumerate() { c["rank"] = json!(i+1); }
    save(&q)?;
    Ok(q)
}

pub fn edit(cmd: &str, a: &Value) -> Result<Value,String> {
    let _edit = lock(&EDIT);
    let s = st();
    if !th::jf::sync_on(&s.dir) { return super::local_call(cmd,a); }
    let mut q = queue()?;
    let id = arg(a,"id");
    let old = lock(&s.sites).iter().find(|x| x.id == id).cloned();
    let result = super::local_call(cmd,a)?;
    if cmd == "remove" || cmd == "edit" {
        if let Some(ref x) = old {
            if cmd == "remove" || !th::same_site(&x.url,result["url"].as_str().unwrap_or("")) {
                push(&mut q,"remove",x,th::jf::site_field(x),false);
            }
        }
    }
    let id = match cmd {
        "add" => arg(&result,"id"),
        "jellyfin_wait" => arg(&result["site"],"id"),
        "open_title" | "fav_title" => arg(a,"site"),
        _ => id,
    };
    if let Some(x) = lock(&s.sites).iter().find(|x| x.id == id) {
        match cmd {
            "edit" if old.as_ref().is_some_and(|prev| !th::same_site(&prev.url,&x.url)) => {
                add(&mut q,x,false);
                for t in lock(&s.titles).iter().filter(|t| t.site == id) {
                    if t.favorite { push(&mut q,"favorite",x,th::jf::title_field(t),false); }
                    if t.opened > 0 { push(&mut q,"watch",x,th::jf::title_field(t),false); }
                }
            }
            "add" | "edit" | "jellyfin_wait" => push(&mut q,"add",x,th::jf::site_field(x),false),
            "favorite" => push(&mut q,"favorite",x,th::jf::site_field(x),false),
            "hide_row" => push(&mut q,"hidden",x,th::jf::site_field(x),false),
            "open" | "open_title" => push(&mut q,"watch",x,th::jf::site_field(x),false),
            _ => {}
        }
        if matches!(cmd,"open_title" | "fav_title") {
            let title: th::Title = serde_json::from_value(result.clone()).map_err(|e| e.to_string())?;
            push(&mut q,if cmd == "open_title" { "watch" } else { "favorite" },x,th::jf::title_field(&title),false);
        }
    }
    if q["note"]["id"] == id && cmd == "remove" { q["note"] = Value::Null; }
    save(&q)?;
    Ok(result)
}
