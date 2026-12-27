//! What Hearth Forge knows and how it reaches its service: the list of every model (helper/models.json, built in),
//! hearth-forge.py (built in too, written next to it so a Hearth Store update of the app updates both), the service on
//! the Nvidia PC (http://127.0.0.1:8191, or found by itself on your devices over the Hearth network by its `.hearth`
//! name: `find_server`) and the models made, kept in ~/Hearth/Forge with their photo, words and settings.

use hearth_oss::http::{self, Req};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const HELPER: &str = include_str!("../helper/hearth-forge.py");
pub const MODELS_JSON: &str = include_str!("../helper/models.json");
/// How it makes with each model, through the model's own code (loaded by hearth-forge.py inside the model's runtime).
pub const RUNNERS_PY: &str = include_str!("../helper/forge_runners.py");
/// Moves for any body (Animate it): gaits for any number of legs, slither, flap, reach (pure Python, no runner needed).
pub const GAIT_PY: &str = include_str!("../helper/forge_gait.py");
/// Rig it and Animate it on the model (forge_rig.py: the rigger's skin onto the model, choices, edits, moves) and the
/// motion capture two-legged bodies move with (forge_mocap.json: CMU's, free for any use).
pub const RIG_PY: &str = include_str!("../helper/forge_rig.py");
pub const MOCAP_JSON: &str = include_str!("../helper/forge_mocap.json");
/// The generators (forge_gen.py: weapons, items and monsters from parts, characters and clothing as creator recipes).
pub const GEN_PY: &str = include_str!("../helper/forge_gen.py");
/// The Anime finish: flat anime colours, drawn ink lines and a lighter mesh for a painted model.
pub const ANIME_PY: &str = include_str!("../helper/forge_anime.py");
/// The texture step on every core (forge_texture.py: the unwrap in parts, the gap fill in tiles, its sub-steps in
/// progress.json), with the full-detail mesh kept.
pub const TEXTURE_PY: &str = include_str!("../helper/forge_texture.py");
pub const PORT: u16 = 8191;

#[derive(Debug, Clone, Default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    pub makes: String,
    pub memory: String,
    /// ok, warn, bad, unknown, gated
    pub fit: String,
    pub fit_words: String,
    pub licence: String,
    pub free_for_paid: bool,
    pub pbr: bool,
    pub inputs: Vec<String>,
    pub default: bool,
    pub best: u32,
    pub runner: bool,
    pub pick: String,
    pub fits_note: String,
    pub gated: String,
    pub no_source: String,
    pub page: String,
    pub vram_all: f64,
}

pub struct Catalog {
    pub groups: Vec<(String, String)>,
    pub models: Vec<Model>,
    pub tripo_costs: Value,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

pub fn catalog() -> Catalog {
    let v: Value = serde_json::from_str(MODELS_JSON).unwrap_or(Value::Null);
    let groups = v.get("groups").and_then(Value::as_array).map(|a| a.iter().map(|g| (s(g, "id"), s(g, "label"))).collect()).unwrap_or_default();
    let models = v
        .get("models")
        .and_then(Value::as_array)
        .map(|a| {
            // Rig it's riggers (group "rig": UniRig, Puppeteer, Wan 2.2) aren't on the Models board: Rig it and
            // Animate it get them
            a.iter()
                .filter(|m| m.get("group").and_then(Value::as_str) != Some("rig"))
                .map(|m| Model {
                    id: s(m, "id"),
                    name: s(m, "name"),
                    maker: s(m, "maker"),
                    group: s(m, "group"),
                    makes: s(m, "makes"),
                    memory: s(m, "memory"),
                    fit: s(m, "fit"),
                    fit_words: s(m, "fitWords"),
                    licence: s(m, "licence"),
                    free_for_paid: m.get("freeForPaid").and_then(Value::as_bool).unwrap_or(false),
                    pbr: m.get("pbr").and_then(Value::as_bool).unwrap_or(false),
                    inputs: m.get("inputs").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
                    default: m.get("default").and_then(Value::as_bool).unwrap_or(false),
                    best: m.get("best").and_then(Value::as_u64).unwrap_or(0) as u32,
                    runner: m.get("runner").and_then(Value::as_str).is_some(),
                    pick: s(m, "pick"),
                    fits_note: s(m, "fitsNote"),
                    gated: s(m, "gated"),
                    no_source: s(m, "noSource"),
                    page: s(m, "page"),
                    vram_all: m.get("vramAll").and_then(Value::as_f64).unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default();
    Catalog { groups, models, tripo_costs: v.pointer("/tripo/costs").cloned().unwrap_or(Value::Null) }
}

/// Where the app keeps its own copy of the helper (and models.json beside it): ~/.local/share/hearth/forge.
pub fn data() -> PathBuf {
    hearth_oss::data_dir("forge")
}

/// ~/Hearth/Forge: every model made, with its photo, words and settings ($HEARTH_FORGE_DIR in the tests).
pub fn forge_dir() -> PathBuf {
    std::env::var_os("HEARTH_FORGE_DIR").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join("Hearth/Forge"))
}

/// hearth-forge.py, models.json and forge_runners.py written next to each other (only when they differ, atomically):
/// the service runs this copy, so the Store's newer app brings its newer helper.
pub fn helper() -> PathBuf {
    let d = data();
    let _ = std::fs::create_dir_all(&d);
    for (name, text) in [("hearth-forge.py", HELPER), ("models.json", MODELS_JSON), ("forge_runners.py", RUNNERS_PY), ("forge_gait.py", GAIT_PY), ("forge_rig.py", RIG_PY), ("forge_mocap.json", MOCAP_JSON), ("forge_gen.py", GEN_PY), ("forge_anime.py", ANIME_PY), ("forge_texture.py", TEXTURE_PY)] {
        let p = d.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(text) {
            let tmp = d.join(format!(".{name}.tmp"));
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
    d.join("hearth-forge.py")
}

pub fn helper_argv(args: &[&str]) -> Vec<String> {
    let mut v = vec!["python3".to_string(), helper().to_string_lossy().to_string()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

/// Work off the window's thread.
pub fn bg<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-forge".into()).spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.ok() }
}

pub fn get_json(base: &str, path: &str) -> Result<Value, String> {
    let r = http::send(&Req::get(&format!("{base}{path}")).timeout(10))?;
    if !r.ok() {
        return Err(r.json().and_then(|j| j.get("error").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| format!("it said {}", r.status)));
    }
    r.json().ok_or_else(|| "not JSON".into())
}

pub fn post_json(base: &str, path: &str, body: &Value) -> Result<Value, String> {
    let r = http::send(&Req::new("POST", &format!("{base}{path}")).json(body).timeout(60))?;
    let j = r.json().unwrap_or(Value::Null);
    if !r.ok() {
        return Err(j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("it said {}", r.status)));
    }
    Ok(j)
}

/// A file of a made model: from this device's ~/Hearth/Forge when it's here, else from the service.
pub fn made_file(base: &str, id: &str, name: &str) -> Option<Vec<u8>> {
    let local = forge_dir().join(id).join(name);
    if let Ok(b) = std::fs::read(&local) {
        return Some(b);
    }
    let r = http::send(&Req::get(&format!("{base}/made/{}/file/{}", http::enc_path(id), http::enc_path(name))).timeout(60)).ok()?;
    r.ok().then_some(r.body)
}

/// The models made on this device itself (Tripo3D's, or the Nvidia PC's own when the app runs there).
pub fn local_made() -> Vec<Value> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(forge_dir()) else { return out };
    for e in rd.flatten() {
        let d = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name == "models" || name == "exports" || name.starts_with('.') {
            continue;
        }
        let read = |f: &str| std::fs::read(d.join(f)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
        let ask = read("ask.json");
        if ask.is_null() {
            continue;
        }
        let done = read("done.json");
        let files: Vec<Value> = std::fs::read_dir(&d).map(|r| r.flatten().map(|f| json!(f.file_name().to_string_lossy())).collect()).unwrap_or_default();
        let at = done.get("at").and_then(Value::as_i64).or_else(|| ask.get("at").and_then(Value::as_i64)).unwrap_or(0);
        out.push(json!({"id": name, "title": ask.get("title").cloned().unwrap_or(json!(name)), "ask": ask, "stats": read("stats.json"), "done": done, "files": files, "at": at, "local": true}));
    }
    out
}

/// A made model's folder on this device, its model and words copied from the service when it was made elsewhere.
pub fn ensure_local(base: &str, id: &str) -> Result<PathBuf, String> {
    let d = forge_dir().join(id);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for f in ["ask.json", "stats.json", "done.json", "model.glb", "photo.png"] {
        if !d.join(f).is_file() {
            if let Some(b) = made_file(base, id, f) {
                let tmp = d.join(format!(".{f}.tmp"));
                std::fs::write(&tmp, &b).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, d.join(f)).map_err(|e| e.to_string())?;
            }
        }
    }
    if !d.join("model.glb").is_file() {
        return Err("its model isn't made yet".into());
    }
    Ok(d)
}

/// A number with a space between thousands (48 210, 71 204), as the board writes them.
pub fn spaced(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
/// A number with commas (2,275 credits), as the board writes credits.
pub fn commas(n: u64) -> String {
    spaced(n).replace(' ', ",")
}

/// "30 cm tall" → metres (0.3); "1 ft tall", "5 ft 7 in", "14 in" (the owner's US measurements; 1 ft = 0.3048 m);
/// a plain number is centimetres.
pub fn real_size_m(s: &str) -> f64 {
    let low = s.to_lowercase();
    // feet, with inches after them or not
    let ft_at = low.find("ft").or_else(|| low.find("feet")).or_else(|| low.find("foot")).or_else(|| low.find('\''));
    if let Some(i) = ft_at {
        let num = |x: &str| -> f64 { x.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse().unwrap_or(0.0) };
        let feet = num(&low[..i]);
        let rest = &low[i..];
        let rest = rest.trim_start_matches(|c: char| c.is_alphabetic() || c == '\'' || c == ' ');
        let inches = rest.find(|c: char| c.is_alphabetic() || c == '"').map(|j| num(&rest[..j])).unwrap_or_else(|| num(rest));
        return feet * 0.3048 + inches * 0.0254;
    }
    let num: String = low.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == ' ').filter(|c| *c != ' ').collect::<String>().replace(',', ".");
    let v: f64 = num.parse().unwrap_or(0.0);
    let unit = low.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',' || c == ' ');
    if unit.starts_with("mm") {
        v / 1000.0
    } else if unit.starts_with("m ") || unit == "m" || unit.starts_with("m tall") || unit.starts_with("metre") || unit.starts_with("meter") {
        v
    } else if unit.starts_with("in") {
        v * 0.0254
    } else {
        v / 100.0
    }
}

/// m:ss (0:48, 2:24).
pub fn mmss(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
/// "3 min 12 s".
pub fn min_s(secs: u64) -> String {
    if secs >= 60 {
        format!("{} min {} s", secs / 60, secs % 60)
    } else {
        format!("{secs} s")
    }
}

/// Whether `dir` is the project whose `file` speaks of `word`.
pub fn is_project(dir: &std::path::Path, file: &str, word: &str) -> bool {
    std::fs::read_to_string(dir.join(file)).is_ok_and(|t| t.to_lowercase().contains(word))
}

/// What a project a model went into is called: a game Hearth Forge knows, else plainly yours.
pub fn called(dir: &std::path::Path) -> &'static str {
    if is_project(dir, "project.godot", "gravesleep") {
        "Gravesleep"
    } else if is_project(dir, "project.json", "noclip") {
        "Noclip Protocol"
    } else if dir.join("project.godot").is_file() {
        "your Godot project"
    } else {
        "your O3DE project"
    }
}

/// Whether Gravesleep's and Noclip Protocol's projects are on this PC (chosen in Settings, or found): Send it to says their names only then
/// (everybody saw the owner's two games there).
pub fn games_here(godot: &str, o3de: &str) -> (bool, bool) {
    let here = |chosen: &str, file: &str, word: &str| if chosen.is_empty() { find_project(file, word).is_some() } else { is_project(std::path::Path::new(chosen), file, word) };
    (here(godot, "project.godot", "gravesleep"), here(o3de, "project.json", "noclip"))
}

/// The project a game's folder is: the first project.godot (or O3DE project.json) under the home folder, three
/// folders down at most, whose own name has this word in it.
pub fn find_project(file: &str, word: &str) -> Option<PathBuf> {
    let word = word.to_lowercase();
    let mut stack = vec![(hearth_ui::paths::home(), 0)];
    let mut seen = 0;
    while let Some((d, depth)) = stack.pop() {
        seen += 1;
        if seen > 4000 {
            break;
        }
        let f = d.join(file);
        if f.is_file() && std::fs::read_to_string(&f).map(|t| t.to_lowercase().contains(&word)).unwrap_or(false) {
            return Some(d);
        }
        if depth >= 3 {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with('.') || n == "node_modules" || n == "target" || n == "models" {
                    continue;
                }
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    None
}

pub fn copy_into(src: &Path, dir: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let to = dir.join(name);
    std::fs::copy(src, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// This PC's own service ($HEARTH_FORGE_LOCAL for CI's pictures of finding it on another PC).
pub fn local_base() -> String {
    std::env::var("HEARTH_FORGE_LOCAL").ok().filter(|u| u.starts_with("http://")).unwrap_or_else(|| format!("http://127.0.0.1:{PORT}"))
}

/// Where Hearth Forge's service is looked for by itself, in order: this PC, then each of your devices on the Hearth
/// network by its `.hearth` name and then its 10.77 address (a PC whose names aren't looked up here still answers by
/// address), then Tailscale's while it's there. (what to call it, its base address.) No address, code or key typed.
pub fn candidates(local: &str, peers: &[hearth_ui::net::Peer]) -> Vec<(String, String)> {
    let mut v = vec![("this PC".to_string(), local.trim_end_matches('/').to_string())];
    for p in peers {
        let shown = if p.host.ends_with(".hearth") { p.host.clone() } else if p.name.is_empty() { p.host.clone() } else { p.name.clone() };
        for h in [&p.host, &p.address] {
            if h.is_empty() || h.contains('/') || h.contains(' ') {
                continue;
            }
            let h = if h.contains(':') && !h.starts_with('[') { format!("[{h}]") } else { h.clone() };
            let b = format!("http://{h}:{PORT}");
            if !v.iter().any(|(_, x)| *x == b) {
                v.push((shown.clone(), b));
            }
        }
    }
    v
}

/// Asks every candidate at once (3 seconds each at most) and takes the first in `candidates`' order that answers as
/// Hearth Forge (its /status has "models"): (what to call it, its base address). None when none of yours answers.
pub fn find_server(local: &str) -> Option<(String, String)> {
    let c = prefer(candidates(local, &hearth_ui::net::peers()), &heavy_work_to());
    find_in(c)
}

/// Hearth Memory's "Send heavy work to" (~/.config/nimbus/memory.json `sendTo`, a device's name, only while Hearth
/// Memory is on): "" when it's this PC or not set.
pub fn heavy_work_to() -> String {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    let v: Value = hearth_ui::settings_file::read_json(&base.join("nimbus/memory.json"));
    if v["on"] != true {
        return String::new();
    }
    v["sendTo"].as_str().unwrap_or("").to_string()
}

/// The candidates with the picked device first (by its name or its .hearth name), the rest in their order.
pub fn prefer(c: Vec<(String, String)>, name: &str) -> Vec<(String, String)> {
    let n = name.trim().to_lowercase();
    if n.is_empty() {
        return c;
    }
    let slug: String = n.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let hit = |x: &(String, String)| {
        let w = x.0.to_lowercase();
        w == n || w.trim_end_matches(".hearth") == slug || x.1.to_lowercase().contains(&format!("//{slug}."))
    };
    let (mut first, rest): (Vec<_>, Vec<_>) = c.into_iter().partition(|x| hit(x));
    first.extend(rest);
    first
}

fn find_in(c: Vec<(String, String)>) -> Option<(String, String)> {
    let (tx, rx) = std::sync::mpsc::channel::<(usize, bool)>();
    for (i, (_, b)) in c.iter().enumerate() {
        let (tx, b) = (tx.clone(), b.clone());
        let _ = std::thread::Builder::new().name("hearth-forge-find".into()).spawn(move || {
            let ok = http::send(&Req::get(&format!("{b}/status")).timeout(3)).ok().filter(|r| r.ok()).and_then(|r| r.json()).map(|j| is_forge(&j)).unwrap_or(false);
            let _ = tx.send((i, ok));
        });
    }
    drop(tx);
    let mut answered = vec![None; c.len()];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while let Ok((i, ok)) = rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
        answered[i] = Some(ok);
        // The first in order that answered, once everything before it has said no.
        if let Some(first) = answered.iter().position(|a| *a != Some(false)) {
            if answered[first] == Some(true) {
                return Some(c[first].clone());
            }
        }
    }
    answered.iter().position(|a| *a == Some(true)).map(|i| c[i].clone())
}

/// A /status answer is Hearth Forge's own (not some other program on that port).
pub fn is_forge(j: &Value) -> bool {
    j.is_object() && (j.get("models").is_some() || j.get("card").is_some() || j.get("forge").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_work_goes_to_the_picked_device_first() {
        let c = vec![("this PC".to_string(), "http://127.0.0.1:8191".to_string()), ("chris-hearth.hearth".to_string(), "http://chris-hearth.hearth:8191".to_string()), ("ally".to_string(), "http://ally.hearth:8191".to_string())];
        let p = prefer(c.clone(), "chris-hearth");
        assert_eq!(p[0].0, "chris-hearth.hearth");
        assert_eq!(p.len(), 3);
        assert_eq!(prefer(c.clone(), ""), c);
        assert_eq!(prefer(c.clone(), "nobody"), c);
    }

    #[test]
    fn found_by_itself_this_pc_first_then_your_devices_by_hearth_name_then_address() {
        use hearth_ui::net::Peer;
        let peers = vec![
            Peer { name: "chris-hearth".into(), host: "chris-hearth.hearth".into(), address: "10.77.203.88".into(), online: true, relay: Some(false), via: "hearth" },
            Peer { name: "dad-hearth".into(), host: "dad-hearth.tail5678.ts.net".into(), address: "100.1.2.3".into(), online: true, relay: None, via: "tailscale" },
        ];
        let c = candidates("http://127.0.0.1:8191/", &peers);
        let urls: Vec<&str> = c.iter().map(|(_, u)| u.as_str()).collect();
        assert_eq!(urls, ["http://127.0.0.1:8191", "http://chris-hearth.hearth:8191", "http://10.77.203.88:8191", "http://dad-hearth.tail5678.ts.net:8191", "http://100.1.2.3:8191"]);
        // shown by its .hearth name (the port is Hearth Forge's own, 8191, never another)
        assert_eq!(c[1].0, "chris-hearth.hearth");
        assert_eq!(c[2].0, "chris-hearth.hearth");
        assert_eq!(PORT, 8191);
        // nothing odd ends up in an address
        let bad = vec![Peer { name: "x".into(), host: "a/b".into(), address: "fd7a::1".into(), online: true, relay: None, via: "tailscale" }];
        assert_eq!(candidates("http://127.0.0.1:8191", &bad).last().unwrap().1, "http://[fd7a::1]:8191");
        assert!(is_forge(&serde_json::json!({"protocol": 1, "models": {}})));
        assert!(!is_forge(&serde_json::json!({"ok": true})));
    }
    #[test]
    fn the_list_is_the_boards() {
        let c = catalog();
        assert_eq!(c.models.len(), 22, "All 22 models");
        assert_eq!(c.groups.len(), 4);
        assert!(c.models.iter().any(|m| m.default && m.id == "hunyuan3d-2"));
        assert_eq!(c.models.iter().filter(|m| m.best > 0).count(), 4, "Get the best 4 for my PC");
        let v: Value = serde_json::from_str(MODELS_JSON).unwrap();
        // Rig it's riggers (group "rig") are tested in hosts/linux/test/test_forge_rig.py: Wan 2.2 runs in ComfyUI
        for m in v["models"].as_array().unwrap().iter().filter(|m| m["group"] != "rig") {
            let r = m.get("runner").and_then(Value::as_str).expect("every model makes: each has its runner");
            assert!(v["runners"].get(r).is_some(), "{r}");
            assert_eq!(v["runners"][r]["commit"].as_str().unwrap().len(), 40);
        }
        assert!(c.models.iter().all(|m| m.runner && m.no_source.is_empty()), "every one of the 22 can be got and makes");
        assert!(RUNNERS_PY.contains("RUNNERS = {"));
    }
    #[test]
    fn numbers_as_the_board_writes_them() {
        assert_eq!(spaced(48210), "48 210");
        assert_eq!(spaced(71204), "71 204");
        assert_eq!(commas(2275), "2,275");
        assert_eq!(mmss(48), "0:48");
        assert_eq!(mmss(144), "2:24");
        assert_eq!(min_s(192), "3 min 12 s");
        assert!((real_size_m("30 cm tall") - 0.3).abs() < 1e-9);
        // US measurements (the Liquid Glass boards: "1 ft tall", a character "5 ft 7 in")
        assert!((real_size_m("1 ft tall") - 0.3048).abs() < 1e-9);
        assert!((real_size_m("5 ft 7 in") - (5.0 * 0.3048 + 7.0 * 0.0254)).abs() < 1e-9);
        assert!((real_size_m("2 feet") - 0.6096).abs() < 1e-9);
        assert!((real_size_m("14 in") - 0.3556).abs() < 1e-9);
        assert!((real_size_m("120 mm") - 0.12).abs() < 1e-9);
    }
}
