//! The wallpapers on this PC: what Steam already downloaded (Wallpaper Engine's Workshop folder in every Steam library,
//! Debian's Steam and the Flatpak one), Wallpaper Engine's own, and the videos the person added. Only read. Of Steam's
//! own files only libraryfolders.vdf (where its libraries are) is opened: never a sign-in, a token, or its settings.
use frame_scene::{WallpaperProject, WallpaperType};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const APP: &str = "431960";
/// Nobody has this many; a broken folder can't make the list endless.
const MAX_ITEMS: usize = 5000;
const MAX_VDF: u64 = 4 << 20;
/// The biggest wallpaper package played (upstream allows 4 GB, more than most PCs could hold beside a game).
pub const MAX_PKG: u64 = 2 << 30;
pub const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];
pub const VIDEOS: [&str; 9] = ["mp4", "webm", "mkv", "mov", "avi", "m4v", "wmv", "ogv", "gif"];

pub const WINDOWS_PROGRAM: &str = "This wallpaper is a Windows program. Hearth never runs those as a wallpaper.";

fn steam_roots(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [".local/share/Steam", ".steam/steam", ".steam/root", ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam", ".var/app/com.valvesoftware.Steam/data/Steam",
        "snap/steam/common/.local/share/Steam"].iter().map(|p| home.join(p)).collect();
    if let Some(d) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) { v.push(d.join("Steam")); }
    v
}
/// Every Steam library folder, each once, however many links lead to it.
pub fn steam_libraries(home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: &Path| if let Ok(p) = p.canonicalize() { if p.join("steamapps").is_dir() && !out.contains(&p) { out.push(p); } };
    for root in steam_roots(home) {
        add(&root);
        for f in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
            if let Ok(text) = frame_scene::read_text_file(&root.join(f), MAX_VDF) {
                for p in frame_scene::parse_steam_library_paths(&text) { add(&p); }
            }
        }
    }
    out
}
pub fn assets(libraries: &[PathBuf]) -> Option<PathBuf> {
    libraries.iter().map(|l| l.join("steamapps/common/wallpaper_engine/assets")).find(|p| p.is_dir())
}

/// One wallpaper, ready to play or with the reason it can't.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    /// "video", "picture", "scene", "web", "program" or "other"
    pub kind: &'static str,
    /// Its folder (or the video itself).
    pub path: PathBuf,
    /// The folder whose files are played: another wallpaper's for a preset.
    pub base: PathBuf,
    /// The file that starts it, inside `base`.
    pub file: PathBuf,
    pub preview: Option<PathBuf>,
    pub options: Vec<Value>,
    /// What a preset sets.
    pub preset: Map<String, Value>,
    pub why_not: Option<String>,
    pub missing: Vec<String>,
}
impl Item {
    pub fn json(&self) -> Value {
        json!({"id": self.id, "title": self.title, "type": self.kind, "path": self.path, "preview": self.preview.as_ref().or((self.kind == "picture").then_some(&self.file)),
               "bytes": self.file.metadata().map(|m| m.len()).ok(), "from": if self.id.starts_with("file:") { "you" } else if self.id.starts_with("we:") { "wallpaper_engine" } else { "workshop" },
               "options": self.options, "playable": self.why_not.is_none(), "why_not": self.why_not, "missing": self.missing,
               "has_sound": self.kind != "picture", "volume_works": matches!(self.kind, "video" | "scene"), "frame_limit_works": matches!(self.kind, "scene" | "web")})
    }
}

/// Text from a stranger's file, for showing: no tags, no control characters, not endless.
pub fn plain(text: &str, max: usize) -> String {
    let (mut out, mut tag) = (String::new(), false);
    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => { tag = false; out.push(' '); }
            c if tag || c.is_control() => if !tag { out.push(' ') },
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}
fn label(name: &str, text: &str) -> String {
    let t = plain(text, 120);
    if t == "ui_browse_properties_scheme_color" { return "Main color".into(); }
    if !t.is_empty() && !t.starts_with("ui_") { return t; }
    let n = plain(&name.replace(['_', '-'], " "), 120);
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(n)
}
/// A wallpaper's options in the order its maker chose. File and folder ones are left out: a wallpaper can't see files.
fn options(p: &WallpaperProject) -> Vec<Value> {
    let mut all: Vec<_> = p.all_properties().iter().filter(|(_, o)| matches!(o.property_type.to_ascii_lowercase().as_str(), "bool" | "color" | "slider" | "combo" | "textinput")).collect();
    all.sort_by(|a, b| (a.1.order, a.0).cmp(&(b.1.order, b.0)));
    all.into_iter().take(200).map(|(name, o)| json!({"name": name, "label": label(name, &o.text), "type": o.property_type.to_ascii_lowercase(),
        "default": o.value, "min": o.min, "max": o.max, "condition": o.condition,
        "choices": o.options.iter().take(200).map(|c| json!({"label": plain(&c.label, 120), "value": c.value})).collect::<Vec<_>>()})).collect()
}

/// `file` inside `dir`, refusing anything that leads out of it (.., /, a link elsewhere).
pub fn inside(dir: &Path, file: &str) -> Option<PathBuf> {
    let file = file.trim().replace('\\', "/");
    if file.is_empty() || !Path::new(&file).components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) { return None; }
    let (d, f) = (dir.canonicalize().ok()?, dir.join(&file).canonicalize().ok()?);
    (f.starts_with(&d) && f.is_file()).then_some(f)
}
fn package(dir: &Path, file: &str) -> Option<PathBuf> {
    let stem = Path::new(file.trim()).file_stem().and_then(|s| s.to_str()).unwrap_or("scene").to_string();
    ["scene.pkg".to_string(), format!("{stem}.pkg"), file.to_string(), "scene.json".into()].iter().find_map(|f| inside(dir, f))
}
fn own_kind(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_str()?.to_ascii_lowercase();
    if VIDEOS.contains(&e.as_str()) { Some("video") } else { PICTURES.contains(&e.as_str()).then_some("picture") }
}

/// Reads one wallpaper folder. `find` finds another by its Workshop number (for presets).
pub fn folder(id: &str, dir: &Path, assets: Option<&Path>, find: &dyn Fn(&str) -> Option<PathBuf>) -> Option<Item> {
    let p = WallpaperProject::load_or_infer_from_dir(dir)?;
    let mut it = Item { id: id.into(), title: plain(&p.title, 200), kind: "other", path: dir.into(), base: dir.into(), file: PathBuf::new(),
        preview: p.preview.as_deref().and_then(|f| inside(dir, f)), options: options(&p), preset: Map::new(), why_not: None, missing: vec![] };
    if it.title.is_empty() { it.title = plain(&dir.file_name().unwrap_or_default().to_string_lossy(), 200); }
    let mut play = p.clone();
    if p.wallpaper_type() == WallpaperType::Preset || (p.file.trim().is_empty() && p.preset_target().is_some()) {
        it.preset = p.preset_overrides().into_iter().collect();
        let base = p.preset_target().filter(|t| t.len() < 32 && t.bytes().all(|b| b.is_ascii_digit())).and_then(find);
        match base.and_then(|b| WallpaperProject::load_or_infer_from_dir(&b).map(|q| (b, q))) {
            Some((b, q)) if q.wallpaper_type() != WallpaperType::Preset => { it.options = options(&q); it.base = b; play = q; }
            _ => {
                it.why_not = Some("This one changes another wallpaper that isn't downloaded. Subscribe to that one in Steam too.".into());
                it.missing.push("the wallpaper it changes".into());
                return Some(it);
            }
        }
    }
    let broken = || Some("Its main file is missing. Steam can check it: Wallpaper Engine › Properties › Verify.".to_string());
    match play.wallpaper_type() {
        WallpaperType::Video => { it.kind = "video"; match inside(&it.base, &play.file) { Some(f) => it.file = f, None => it.why_not = broken() } }
        WallpaperType::Web => { it.kind = "web"; match inside(&it.base, &play.file) { Some(f) => it.file = f, None => it.why_not = broken() } }
        WallpaperType::Scene => {
            it.kind = "scene";
            match package(&it.base, &play.file) {
                Some(f) if f.metadata().map(|m| m.len()).unwrap_or(0) > MAX_PKG => it.why_not = Some("It's over 2 GB, which is more than Hearth plays.".into()),
                Some(f) => it.file = f,
                None => it.why_not = broken(),
            }
            if assets.is_none() { it.missing.push("Wallpaper Engine's own files (install Wallpaper Engine in Steam). Many scenes use them; parts of this one may not show.".into()); }
        }
        WallpaperType::Application => { it.kind = "program"; it.why_not = Some(WINDOWS_PROGRAM.into()); }
        _ => it.why_not = Some("Hearth can't play this kind of wallpaper yet.".into()),
    }
    Some(it)
}
/// A video or picture of the person's own (Wallpaper Engine isn't needed for it).
pub fn own_file(path: &Path) -> Option<Item> {
    let path = path.canonicalize().ok()?;
    let kind = own_kind(&path).filter(|_| path.is_file())?;
    Some(Item { id: format!("file:{}", path.display()), title: plain(&path.file_stem()?.to_string_lossy(), 200), kind, base: path.clone(), file: path.clone(),
        path, preview: None, options: vec![], preset: Map::new(), why_not: None, missing: vec![] })
}

pub struct Library { pub libraries: Vec<PathBuf>, pub assets: Option<PathBuf>, home: PathBuf }
impl Library {
    pub fn new(home: &Path) -> Self { let l = steam_libraries(home); Self { assets: assets(&l), libraries: l, home: home.into() } }
    fn workshop(&self, id: &str) -> Option<PathBuf> {
        if id.is_empty() || id.len() > 32 || !id.bytes().all(|b| b.is_ascii_digit()) { return None; }
        self.libraries.iter().map(|l| l.join("steamapps/workshop/content").join(APP).join(id)).find(|p| p.is_dir())
    }
    /// A wallpaper by what the list calls it, its folder, or a video's path.
    pub fn find(&self, what: &str) -> Result<Item, String> {
        let gone = || format!("Hearth can't find that wallpaper on this PC: {}", plain(what, 200));
        let find = |id: &str| self.workshop(id);
        if let Some(d) = self.workshop(what) { return folder(what, &d, self.assets.as_deref(), &find).ok_or_else(|| "That wallpaper's folder has nothing in it to play.".into()); }
        if let Some(name) = what.strip_prefix("we:") {
            if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') { return Err(gone()); }
            return self.own_folders().into_iter().map(|d| d.join(name)).find(|d| d.is_dir()).and_then(|d| folder(what, &d, self.assets.as_deref(), &find)).ok_or_else(gone);
        }
        let p = PathBuf::from(what.strip_prefix("file:").unwrap_or(what));
        if !p.is_absolute() { return Err(gone()); }
        let p = p.canonicalize().map_err(|_| gone())?;
        // The box shows a wallpaper its own folder. Never the home folder itself, or one it's in.
        if p.is_dir() && self.home.canonicalize().is_ok_and(|h| h.starts_with(&p)) { return Err("That folder holds more than a wallpaper.".into()); }
        if p.is_dir() { return folder(&format!("file:{}", p.display()), &p, self.assets.as_deref(), &find).ok_or_else(|| "That folder has nothing in it to play.".into()); }
        own_file(&p).ok_or_else(|| "Hearth plays videos (MP4, WebM, MKV, MOV, AVI, GIF), pictures (PNG, JPG, WebP) and Wallpaper Engine's wallpapers.".into())
    }
    fn own_folders(&self) -> Vec<PathBuf> {
        self.libraries.iter().flat_map(|l| ["defaultprojects", "myprojects"].map(|d| l.join("steamapps/common/wallpaper_engine/projects").join(d))).collect()
    }
    pub fn list(&self, added: &[String]) -> Value {
        let mut items: Vec<Item> = Vec::new();
        let find = |id: &str| self.workshop(id);
        let dirs = |d: PathBuf| { let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).filter_map(|e| Some((e.file_name().into_string().ok()?, e.path()))).take(MAX_ITEMS).collect(); v.sort(); v };
        for l in &self.libraries {
            for (n, p) in dirs(l.join("steamapps/workshop/content").join(APP)) { if !items.iter().any(|i| i.id == n) { items.extend(folder(&n, &p, self.assets.as_deref(), &find)); } }
        }
        for d in self.own_folders() { for (n, p) in dirs(d) { let id = format!("we:{n}"); if !items.iter().any(|i| i.id == id) { items.extend(folder(&id, &p, self.assets.as_deref(), &find)); } } }
        let mut gone = Vec::new();
        for a in added { match self.find(a) { Ok(i) => if !items.iter().any(|x| x.id == i.id) { items.push(i) }, Err(_) => gone.push(a.clone()) } }
        items.truncate(MAX_ITEMS);
        let we = self.assets.is_some();
        json!({"ok": true, "wallpapers": items.iter().map(Item::json).collect::<Vec<_>>(), "added_but_gone": gone,
               "steam_libraries": self.libraries,
               "wallpaper_engine": {"installed": we, "note": if we { Value::Null } else { json!("Wallpaper Engine isn't installed in Steam on this PC. Your own videos play without it; its wallpapers come from it.") }}})
    }
}
/// The person's values for a wallpaper's options: only ones it has, of the right kind, and not endless.
pub fn clean_options(item: &Item, values: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for (k, v) in values {
        let o = item.options.iter().find(|o| o["name"] == json!(k)).ok_or_else(|| format!("This wallpaper has no option called {}.", plain(k, 60)))?;
        let good = match o["type"].as_str().unwrap_or("") {
            "bool" => v.is_boolean(),
            "slider" => v.as_f64().is_some_and(|x| x >= o["min"].as_f64().unwrap_or(f64::MIN) && x <= o["max"].as_f64().unwrap_or(f64::MAX)),
            "combo" => o["choices"].as_array().is_some_and(|c| c.iter().any(|c| &c["value"] == v)),
            "color" => v.as_str().is_some_and(|s| { let p: Vec<_> = s.split_whitespace().map(|x| x.parse::<f64>()).collect(); p.len() == 3 && p.iter().all(|x| x.as_ref().is_ok_and(|x| (0.0..=1.0).contains(x))) }),
            _ => v.as_str().is_some_and(|s| s.len() <= 4096),
        };
        if !good { return Err(format!("That value doesn't fit the option {}.", o["label"].as_str().unwrap_or(k))); }
        out.insert(k.clone(), v.clone());
    }
    Ok(out)
}
