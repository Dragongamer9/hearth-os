//! Flatpak in the Hearth Store (the owner, Dec 3, 2026: "i want to make our Store the only store on the PC, meaning i
//! want Flatpacks in our store under a Flatpack section"; mockups docs/mockups/hearth-store-one-store, checklist
//! docs/mockups/checklists/hearth-store-one-store.md).
//!
//! * What's on Flathub: Flathub's own public API (flathub.org/api/v2: search, categories, popular, an app's details and
//!   whether its maker is verified); nothing is signed in to, nothing is sent but the search words.
//! * What's on this PC and doing it: the `flatpak` command (in every Hearth OS image): installed apps and their
//!   updates, install for you (`--user`) or for everyone on this PC (`--system`, which asks for the admin password),
//!   uninstall, clear out shared parts no app uses, and what an app can reach with `flatpak override` to change it.
//! * Every list can come from a fixture (HEARTH_STORE_FIXTURE: flathub-*.json, flatpak-*.txt) for CI's pictures.

use serde_json::Value;

pub const API: &str = "https://flathub.org/api/v2";
pub const REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

/// One app on Flathub, as a list shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FlatApp {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub icon: String,
    pub developer: String,
    pub verified: bool,
    pub installs_month: u64,
    pub license: String,
    pub free: bool,
    pub categories: Vec<String>,
}

/// The Store's categories (the mockup's names) and Flathub's main categories each takes in.
pub const CATEGORIES: &[(&str, &[&str])] = &[
    ("Games", &["Game"]),
    ("Make things", &["Graphics"]),
    ("Work", &["Office"]),
    ("Internet", &["Network"]),
    ("Watch and listen", &["AudioVideo"]),
    ("Learn", &["Education", "Science"]),
    ("For developers", &["Development"]),
    ("Tools", &["Utility", "System"]),
];

/// Flathub's hits (search, a category, popular: each has `hits`) as apps, or an answer that's a plain list of them.
pub fn parse_hits(v: &Value) -> Vec<FlatApp> {
    let list = v["hits"].as_array().or_else(|| v.as_array());
    list.map(|a| a.iter().filter_map(app_of).collect()).unwrap_or_default()
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}

fn app_of(h: &Value) -> Option<FlatApp> {
    let id = s(h, "app_id");
    let id = if id.is_empty() { s(h, "id") } else { id };
    if !valid_id(&id) {
        return None;
    }
    Some(FlatApp {
        name: { let n = s(h, "name"); if n.is_empty() { id.clone() } else { n } },
        summary: s(h, "summary"),
        icon: s(h, "icon"),
        developer: s(h, "developer_name"),
        verified: h["verification_verified"] == true || h["verification_verified"] == "true",
        installs_month: h["installs_last_month"].as_u64().unwrap_or(0),
        license: s(h, "project_license"),
        free: h["is_free_license"] == true,
        categories: h["main_categories"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect())
            .or_else(|| h["main_categories"].as_str().map(|c| vec![c.to_string()])).unwrap_or_default(),
        id,
    })
}

/// A Flatpak app id (reverse-DNS: org.kde.krita), never anything that could be read as a command's option.
pub fn valid_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2 && id.len() <= 255 && !id.starts_with('-')
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

/// "1.2M installs", "640K installs", "88 installs" (the mockup's counts).
pub fn installs_words(n: u64) -> String {
    match n {
        0 => String::new(),
        n if n >= 1_000_000 => format!("{:.1}M installs", n as f64 / 1e6).replace(".0M", "M"),
        n if n >= 1000 => format!("{}K installs", n / 1000),
        n => format!("{n} installs"),
    }
}

/// An app's full details (Flathub's appstream answer): its line, what it is, pictures and its newest version.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details {
    pub description: String,
    pub screenshots: Vec<String>,
    pub version: String,
    pub released: u64,
    pub homepage: String,
    /// What its maker says is new in this version.
    pub notes: String,
    /// Flathub's own sizes (its summary): the download and what it takes on disk, 0 when it didn't say.
    pub download_size: u64,
    pub installed_size: u64,
}

pub fn parse_details(v: &Value) -> Details {
    let desc = s(v, "description");
    let shots = v["screenshots"].as_array().map(|a| a.iter().filter_map(|x| {
        // the biggest picture of each (sizes: {"1248x702": url, ...}), else its first source
        let sz = x["sizes"].as_object();
        sz.and_then(|m| m.iter().max_by_key(|(k, _)| k.split('x').next().and_then(|w| w.parse::<u32>().ok()).unwrap_or(0)).and_then(|(_, u)| u.as_str().map(str::to_string)))
            .or_else(|| x["src"].as_str().map(str::to_string))
    }).filter(|u| u.starts_with("https://")).take(6).collect()).unwrap_or_default();
    let rel = v["releases"].as_array().and_then(|a| a.first());
    Details {
        description: plain(&desc),
        screenshots: shots,
        version: rel.map(|r| s(r, "version")).unwrap_or_default(),
        released: rel.and_then(|r| r["timestamp"].as_str().and_then(|t| t.parse().ok()).or_else(|| r["timestamp"].as_u64())).unwrap_or(0),
        homepage: v["urls"]["homepage"].as_str().unwrap_or("").to_string(),
        notes: rel.map(|r| plain(&s(r, "description"))).unwrap_or_default(),
        download_size: 0,
        installed_size: 0,
    }
}

/// AppStream's description (a little HTML: <p>, <ul><li>) as plain lines.
pub fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    let mut name = String::new();
    for ch in html.chars() {
        match ch {
            '<' => { tag = true; name.clear(); }
            '>' => {
                tag = false;
                let n = name.trim_start_matches('/').split_whitespace().next().unwrap_or("").to_lowercase();
                if (n == "p" || n == "ul") && name.starts_with('/') && !out.ends_with('\n') { out.push('\n'); }
                if n == "li" && !name.starts_with('/') { if !out.ends_with('\n') && !out.is_empty() { out.push('\n'); } out.push_str("• "); }
            }
            c if tag => name.push(c),
            c => out.push(c),
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'")
        .lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// What an app can reach, in plain words (Flathub's or flatpak's metadata [Context]): each with whether it's allowed.
#[derive(Debug, Clone, PartialEq)]
pub struct Reach {
    pub what: &'static str,
    pub why: String,
    pub allowed: bool,
    /// The `flatpak override` option that takes it away (and its opposite gives it back).
    pub off: String,
}

/// From a metadata file's [Context] (shared=network;ipc; sockets=x11;pulseaudio; devices=dri;all; filesystems=home;
/// xdg-download;). Unknown or rare parts are left out rather than guessed.
pub fn parse_reach(metadata: &str) -> Vec<Reach> {
    let mut ctx = std::collections::HashMap::new();
    let mut in_ctx = false;
    for l in metadata.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_ctx = l == "[Context]";
            continue;
        }
        if in_ctx {
            if let Some((k, v)) = l.split_once('=') {
                ctx.insert(k.trim().to_string(), v.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>());
            }
        }
    }
    let has = |k: &str, v: &str| ctx.get(k).map(|l| l.iter().any(|x| x == v)).unwrap_or(false);
    let fs = ctx.get("filesystems").cloned().unwrap_or_default();
    let mut out = Vec::new();
    out.push(Reach { what: "The internet", why: "to download and go online".into(), allowed: has("shared", "network"), off: "--unshare=network".into() });
    let files = if fs.iter().any(|f| f == "host" || f == "host:rw") {
        ("All your files", "and the rest of this PC's", "--nofilesystem=host")
    } else if fs.iter().any(|f| f.starts_with("home")) {
        ("Your home folder", "everything in it", "--nofilesystem=home")
    } else if let Some(f) = fs.iter().find(|f| f.starts_with("xdg-")) {
        ("Some of your folders", match f.trim_end_matches(":ro").trim_end_matches(":rw") { "xdg-download" => "your Downloads", "xdg-pictures" => "your Pictures", "xdg-music" => "your Music", "xdg-videos" => "your Videos", "xdg-documents" => "your Documents", _ => "one of your folders" }, "")
    } else {
        ("Your files", "only what you open with it", "")
    };
    out.push(Reach { what: files.0, why: files.1.to_string(), allowed: !files.2.is_empty() || files.0 == "Some of your folders", off: files.2.to_string() });
    if has("devices", "all") || has("devices", "input") {
        out.push(Reach { what: "Controllers and devices", why: "to play with controllers and use plugged-in devices".into(), allowed: true, off: "--nodevice=all".into() });
    }
    if has("devices", "dri") || has("devices", "all") {
        out.push(Reach { what: "Graphics card", why: "to draw fast".into(), allowed: true, off: "--nodevice=dri".into() });
    }
    if has("sockets", "pulseaudio") {
        out.push(Reach { what: "Sound and microphone", why: "to play sound; the microphone only if you say yes when it asks".into(), allowed: true, off: "--nosocket=pulseaudio".into() });
    }
    out
}

// ------------------------------------------------------------------ this PC: the flatpak command

/// One installed Flatpak (`flatpak list --app --columns=application,name,version,origin,installation,size`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub origin: String,
    /// "user" (just you) or "system" (everyone on this PC).
    pub installation: String,
    pub size: String,
}

pub fn parse_list(out: &str) -> Vec<Installed> {
    out.lines().filter_map(|l| {
        let c: Vec<&str> = l.split('\t').collect();
        let id = c.first()?.trim();
        valid_id(id).then(|| Installed {
            id: id.to_string(),
            name: c.get(1).unwrap_or(&"").trim().to_string(),
            version: c.get(2).unwrap_or(&"").trim().to_string(),
            origin: c.get(3).unwrap_or(&"").trim().to_string(),
            installation: c.get(4).unwrap_or(&"").trim().to_string(),
            size: c.get(5).unwrap_or(&"").trim().to_string(),
        })
    }).collect()
}

/// One update waiting (`flatpak remote-ls --updates --columns=application,version,download-size,installation`),
/// apps and the shared parts (runtimes) alike.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Update {
    pub id: String,
    pub version: String,
    pub size: String,
    pub installation: String,
    /// A shared part (org.gnome.Platform, org.freedesktop.Platform.GL.default...), not an app.
    pub shared: bool,
}

pub fn parse_updates(out: &str) -> Vec<Update> {
    out.lines().filter_map(|l| {
        let c: Vec<&str> = l.split('\t').collect();
        let id = c.first()?.trim();
        valid_id(id).then(|| Update {
            id: id.to_string(),
            version: c.get(1).unwrap_or(&"").trim().to_string(),
            size: c.get(2).unwrap_or(&"").trim().to_string(),
            installation: c.get(3).unwrap_or(&"").trim().to_string(),
            shared: is_shared(id),
        })
    }).collect()
}

/// A shared part rather than an app: runtimes, their extensions, GL drivers, themes.
pub fn is_shared(id: &str) -> bool {
    id.contains(".Platform") || id.contains(".Sdk") || id.contains(".GL.") || id.contains(".GL32.") || id.contains(".Gtk3theme.")
        || id.ends_with(".Locale") || id.ends_with(".Debug") || id.contains(".Codecs") || id.contains(".openh264")
}

/// "For me" or "For everyone on this PC" (the second asks for the admin password: flatpak's own polkit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Me,
    Everyone,
}

impl Scope {
    fn flag(self) -> &'static str {
        match self { Scope::Me => "--user", Scope::Everyone => "--system" }
    }
}

/// The commands, as argument lists (never a shell): adding Flathub for you if it isn't there yet, installing, updating,
/// removing (its data kept unless asked), clearing unused shared parts, and taking a permission away or giving it back.
pub fn add_remote_cmd(scope: Scope) -> Vec<String> {
    v(&["flatpak", "remote-add", scope.flag(), "--if-not-exists", "flathub", REPO])
}
pub fn install_cmd(id: &str, scope: Scope) -> Option<Vec<String>> {
    valid_id(id).then(|| v(&["flatpak", "install", scope.flag(), "-y", "--noninteractive", "flathub", id]))
}
/// Flathub's test versions (flathub-beta), only when Store settings › Flathub test versions is on and the person picks
/// one on its page.
pub const BETA_REPO: &str = "https://flathub.org/beta-repo/flathub-beta.flatpakrepo";
pub fn add_beta_cmd(scope: Scope) -> Vec<String> {
    v(&["flatpak", "remote-add", scope.flag(), "--if-not-exists", "flathub-beta", BETA_REPO])
}
pub fn install_beta_cmd(id: &str, scope: Scope) -> Option<Vec<String>> {
    valid_id(id).then(|| v(&["flatpak", "install", scope.flag(), "-y", "--noninteractive", "flathub-beta", id]))
}
pub fn update_cmd(id: Option<&str>, scope: Scope) -> Option<Vec<String>> {
    match id {
        Some(id) if valid_id(id) => Some(v(&["flatpak", "update", scope.flag(), "-y", "--noninteractive", id])),
        Some(_) => None,
        None => Some(v(&["flatpak", "update", scope.flag(), "-y", "--noninteractive"])),
    }
}
pub fn uninstall_cmd(id: &str, scope: Scope, delete_data: bool) -> Option<Vec<String>> {
    valid_id(id).then(|| {
        let mut c = v(&["flatpak", "uninstall", scope.flag(), "-y", "--noninteractive"]);
        if delete_data {
            c.push("--delete-data".into());
        }
        c.push(id.into());
        c
    })
}
pub fn unused_cmd(scope: Scope) -> Vec<String> {
    v(&["flatpak", "uninstall", scope.flag(), "--unused", "-y", "--noninteractive"])
}
/// Takes a permission away (`off`, e.g. "--unshare=network") or gives it back (its opposite), for you only.
pub fn override_cmd(id: &str, off: &str, allow: bool) -> Option<Vec<String>> {
    if !valid_id(id) || !OVERRIDES.iter().any(|(o, _)| *o == off) {
        return None;
    }
    let flag = if allow { OVERRIDES.iter().find(|(o, _)| *o == off).map(|(_, on)| *on)? } else { off };
    Some(v(&["flatpak", "override", "--user", flag, id]))
}

/// Each permission the Store changes and the option that gives it back.
pub const OVERRIDES: &[(&str, &str)] = &[
    ("--unshare=network", "--share=network"),
    ("--nofilesystem=host", "--filesystem=host"),
    ("--nofilesystem=home", "--filesystem=home"),
    ("--nodevice=all", "--device=all"),
    ("--nodevice=dri", "--device=dri"),
    ("--nosocket=pulseaudio", "--socket=pulseaudio"),
];

fn v(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

/// flatpak's progress lines while installing ("Installing 2/3… ███ 45%  3.1 MB/s") as a fraction 0..1.
pub fn progress_of(line: &str) -> Option<f32> {
    let i = line.rfind('%')?;
    let digits: String = line[..i].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
    digits.parse::<f32>().ok().filter(|p| *p <= 100.0).map(|p| p / 100.0)
}

// ------------------------------------------------------------------ Flathub's API

fn get(path: &str) -> Option<Value> {
    if let Some(f) = crate::paths::fixture() {
        let name = format!("flathub-{}.json", path.trim_start_matches('/').replace(['/', '?', '&', '='], "-"));
        return std::fs::read(f.join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    }
    crate::net::fetch(&format!("{API}{path}"), 8_000_000, 25).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Searches Flathub (its search takes a POST with the words; nothing else is sent).
pub fn search(words: &str) -> Vec<FlatApp> {
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read(f.join("flathub-search.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| parse_hits(&v)).unwrap_or_default();
    }
    let body = serde_json::json!({"query": words.trim().chars().take(100).collect::<String>()}).to_string();
    crate::net::post_json(&format!("{API}/search"), &body, 2_000_000, 20).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| parse_hits(&v)).unwrap_or_default()
}

/// The most installed apps, or one of the Store's categories (its Flathub categories together, most installed first).
pub fn popular() -> Vec<FlatApp> {
    get("/collection/popular?page=1&per_page=48").map(|v| parse_hits(&v)).unwrap_or_default()
}
pub fn category(name: &str) -> Vec<FlatApp> {
    let Some((_, cats)) = CATEGORIES.iter().find(|(n, _)| *n == name) else { return popular() };
    let mut all: Vec<FlatApp> = cats.iter().flat_map(|c| get(&format!("/collection/category/{c}?page=1&per_page=48")).map(|v| parse_hits(&v)).unwrap_or_default()).collect();
    all.sort_by(|a, b| b.installs_month.cmp(&a.installs_month));
    all.dedup_by(|a, b| a.id == b.id);
    all
}
/// One page of a category, and how many apps Flathub has in it altogether (one of the Store's may be two of Flathub's).
pub fn category_page(name: &str, page: u32) -> (Vec<FlatApp>, u64) {
    let paths: Vec<String> = match CATEGORIES.iter().find(|(n, _)| *n == name) {
        Some((_, cats)) => cats.iter().map(|c| format!("/collection/category/{c}?page={page}&per_page=48")).collect(),
        None => vec![format!("/collection/popular?page={page}&per_page=48")],
    };
    let (mut all, mut total) = (Vec::new(), 0);
    for v in paths.iter().filter_map(|p| get(p)) {
        let l = parse_hits(&v);
        total += v["totalHits"].as_u64().unwrap_or(l.len() as u64);
        all.extend(l);
    }
    all.sort_by(|a, b| b.installs_month.cmp(&a.installs_month));
    (all, total)
}
pub fn details(id: &str) -> Option<Details> {
    let mut d = valid_id(id).then(|| get(&format!("/appstream/{id}")).map(|v| parse_details(&v))).flatten()?;
    if let Some(sm) = get(&format!("/summary/{id}")) {
        d.download_size = sm["download_size"].as_u64().unwrap_or(0);
        d.installed_size = sm["installed_size"].as_u64().unwrap_or(0);
    }
    Some(d)
}
/// What it will be able to reach (Flathub's copy of its metadata, before it's installed).
pub fn reach_before(id: &str) -> Vec<Reach> {
    if !valid_id(id) {
        return Vec::new();
    }
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read_to_string(f.join(format!("flatpak-metadata-{id}.txt"))).map(|m| parse_reach(&m)).unwrap_or_default();
    }
    crate::net::run_short(20, &["flatpak", "remote-info", "--show-metadata", "flathub", id]).map(|m| parse_reach(&m)).unwrap_or_default()
}

/// What's installed here (both yours and everyone's) and what's waiting to update.
pub fn installed() -> Vec<Installed> {
    installed_checked().unwrap_or_default()
}

/// What's installed here, asked of flatpak now (red flag 18: never a saved list). None: flatpak is on this PC but
/// didn't answer, so the Store can't tell which Flatpaks are here (it says so, with Check again). No flatpak at all:
/// none are (an empty list, known).
pub fn installed_checked() -> Option<Vec<Installed>> {
    if let Some(f) = crate::paths::fixture() {
        if f.join("flatpak-list-fails").exists() {
            return None;
        }
        return Some(std::fs::read_to_string(f.join("flatpak-list.txt")).map(|o| parse_list(&o)).unwrap_or_default());
    }
    if !on_path("flatpak") {
        return Some(Vec::new());
    }
    crate::net::run_short(15, &["flatpak", "list", "--app", "--columns=application,name,version,origin,installation,size"]).map(|o| parse_list(&o))
}

/// This Hearth beside the one from before (os-bases/scratch/MOVE-FROM-DEBIAN.md): the apps from Flathub whose updates wait until the person has
/// chosen which of the two to keep. An older version of an app may not open what a newer one saved, and both use the same files. Asked of
/// hearth-move now. None: there are two, but it didn't answer. On every other PC the first file isn't there, and nothing is asked.
pub fn held() -> Option<Vec<String>> {
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read_to_string(f.join("hearth-move-status.json")).map_or(Some(Vec::new()), |t| parse_held(&t));
    }
    if !std::path::Path::new("/data/system/home.json").is_file() {
        return Some(Vec::new());
    }
    crate::net::run_short(15, &["pkexec", "/bin/hearth-move", "status"]).and_then(|t| parse_held(&t))
}

fn parse_held(t: &str) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(t.trim()).ok()?;
    if v["beside"].as_bool()? {
        return Some(v["heldApps"].as_array()?.iter().filter_map(|x| x.as_str()).filter(|x| valid_id(x)).map(str::to_string).collect());
    }
    Some(Vec::new())
}

/// The words for them: a title and a line under it. None: nothing waits.
pub fn held_words(held: &Option<Vec<String>>) -> Option<(String, &'static str)> {
    match held {
        None => Some(("Flatpak updates may be waiting".into(), "There are two Hearths on this PC, and this one can't tell whether you've chosen which to keep.")),
        Some(v) if v.is_empty() => None,
        Some(v) => Some((
            if v.len() == 1 { "1 Flatpak app waits with its updates".into() } else { format!("{} Flatpak apps wait with their updates", v.len()) },
            "Until you've chosen which Hearth to keep. The one from before may not open what newer apps saved.",
        )),
    }
}

/// Which build of an app is here now (its commit), so it can come back after an update.
pub fn commit_of(id: &str, scope: Scope) -> Option<String> {
    if !valid_id(id) || crate::paths::fixture().is_some() {
        return None;
    }
    let c = crate::net::run_short(10, &["flatpak", "info", scope.flag(), "--show-commit", id])?.trim().to_string();
    is_commit(&c).then_some(c)
}
fn is_commit(c: &str) -> bool {
    c.len() == 64 && c.bytes().all(|b| b.is_ascii_hexdigit())
}
/// That build again (Flathub keeps the ones before).
pub fn back_cmd(id: &str, commit: &str, scope: Scope) -> Option<Vec<String>> {
    (valid_id(id) && is_commit(commit)).then(|| v(&["flatpak", "update", scope.flag(), "--noninteractive", "-y", &format!("--commit={commit}"), id]))
}
/// Its files put in again from where it came from; what you made in it stays.
pub fn mend_cmd(id: &str, origin: &str, scope: Scope) -> Option<Vec<String>> {
    let from = if origin.is_empty() || !origin.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || origin.starts_with('-') { "flathub" } else { origin };
    valid_id(id).then(|| v(&["flatpak", "install", scope.flag(), "--noninteractive", "-y", "--reinstall", from, id]))
}
/// The shared parts on this PC, with what each takes.
pub fn shared_here() -> Vec<(String, String)> {
    let t = match crate::paths::fixture() {
        Some(f) => std::fs::read_to_string(f.join("flatpak-shared.txt")).ok(),
        None => on_path("flatpak").then(|| crate::net::run_short(15, &["flatpak", "list", "--runtime", "--columns=application,size"])).flatten(),
    };
    t.unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect()
}
/// The shared parts no app uses any more. flatpak lists them before it asks whether to clear them out; without a terminal it answers no itself,
/// so nothing goes here.
pub fn unused() -> Vec<String> {
    if let Some(f) = crate::paths::fixture() {
        return parse_unused(&std::fs::read_to_string(f.join("flatpak-unused.txt")).unwrap_or_default());
    }
    if !on_path("flatpak") {
        return Vec::new();
    }
    let o = std::process::Command::new("timeout").args(["20", "flatpak", "uninstall", "--user", "--unused"]).env("LC_ALL", "C").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    o.map(|o| parse_unused(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}
fn parse_unused(t: &str) -> Vec<String> {
    t.lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        let n = w.next()?.strip_suffix('.')?;
        let id = w.find(|x| !x.starts_with('['))?;
        (n.bytes().all(|b| b.is_ascii_digit()) && valid_id(id)).then(|| id.to_string())
    }).collect()
}

/// A program on the PATH (a file).
fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file())).unwrap_or(false)
}
pub fn updates() -> Vec<Update> {
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read_to_string(f.join("flatpak-updates.txt")).map(|o| parse_updates(&o)).unwrap_or_default();
    }
    crate::net::run_short(60, &["flatpak", "remote-ls", "--updates", "--columns=application,version,download-size,installation"]).map(|o| parse_updates(&o)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_build_comes_back_only_by_its_whole_number() {
        let c = "a".repeat(64);
        assert_eq!(back_cmd("org.a.B", &c, Scope::Me).unwrap().last().unwrap(), "org.a.B");
        assert!(back_cmd("org.a.B", "abc", Scope::Me).is_none() && back_cmd("--evil", &c, Scope::Me).is_none());
        assert!(mend_cmd("org.a.B", "--evil", Scope::Me).unwrap().contains(&"flathub".to_string()));
        assert_eq!(parse_unused("\nThese runtimes in installation 'user' are pinned:\n        ID        Branch  Op\n 1.  org.gnome.Platform   47   r\n 2. [-] org.kde.Platform 6.7 r\nProceed with these changes? [Y/n]: n\n"), ["org.gnome.Platform", "org.kde.Platform"]);
    }

    #[test]
    fn updates_that_wait_are_said_until_somebody_has_chosen() {
        let two = parse_held(r#"{"beside": true, "first": false, "homes": true, "heldApps": ["org.libretro.RetroArch", "--evil", "com.obsproject.Studio"]}"#);
        assert_eq!(two, Some(vec!["org.libretro.RetroArch".to_string(), "com.obsproject.Studio".to_string()]));
        assert!(held_words(&two).unwrap().0.starts_with("2 Flatpak apps wait"));
        assert!(held_words(&Some(vec!["a.b.c".into()])).unwrap().0.starts_with("1 Flatpak app waits"));
        // chosen, or one Hearth only: nothing is said
        for t in [r#"{"beside": true, "first": true, "heldApps": []}"#, r#"{"beside": false, "first": null, "heldApps": []}"#] {
            assert_eq!(held_words(&parse_held(t)), None);
        }
        // it didn't answer: said, never "nothing waits"
        for t in ["", "error: x", r#"{"beside": true}"#] {
            assert!(held_words(&parse_held(t)).unwrap().0.contains("may be waiting"), "{t}");
        }
    }

    #[test]
    fn flathubs_hits_become_apps() {
        let v = json!({"hits": [
            {"app_id": "com.heroicgameslauncher.hgl", "name": "Heroic Games Launcher", "summary": "Epic, GOG and Amazon", "icon": "https://dl.flathub.org/x.png",
             "developer_name": "Heroic team", "verification_verified": true, "installs_last_month": 1200000, "project_license": "GPL-3.0", "is_free_license": true, "main_categories": "Game"},
            {"app_id": "--evil", "name": "no"}]});
        let a = parse_hits(&v);
        assert_eq!(a.len(), 1, "an id that could be read as an option is dropped");
        assert!(a[0].verified && a[0].free && a[0].categories == vec!["Game"]);
        assert_eq!(installs_words(a[0].installs_month), "1.2M installs");
        assert_eq!(installs_words(640_000), "640K installs");
    }

    #[test]
    fn what_an_app_can_reach_in_plain_words() {
        let m = "[Application]\nname=com.heroicgameslauncher.hgl\n\n[Context]\nshared=network;ipc;\nsockets=x11;pulseaudio;\ndevices=all;\nfilesystems=xdg-download;~/Games;\n";
        let r = parse_reach(m);
        assert_eq!(r[0].what, "The internet");
        assert!(r[0].allowed);
        assert_eq!(r[1].what, "Some of your folders");
        assert!(r.iter().any(|x| x.what == "Graphics card"));
        assert!(r.iter().any(|x| x.what == "Sound and microphone"));
        // a sandboxed one with nothing extra
        let r = parse_reach("[Context]\nsockets=wayland;\n");
        assert!(!r[0].allowed && r[1].what == "Your files");
    }

    #[test]
    fn installed_apps_updates_and_shared_parts() {
        let l = parse_list("org.kde.krita\tKrita\t5.2.6\tflathub\tuser\t420 MB\nbad id\n");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].installation, "user");
        let u = parse_updates("com.obsproject.Studio\t31.2\t64 MB\tsystem\norg.gnome.Platform\t48\t38 MB\tuser\n");
        assert!(!u[0].shared && u[1].shared);
    }

    #[test]
    fn commands_are_argument_lists_and_ids_are_checked() {
        assert_eq!(install_cmd("org.kde.krita", Scope::Me).unwrap(), ["flatpak", "install", "--user", "-y", "--noninteractive", "flathub", "org.kde.krita"]);
        assert!(install_cmd("--system", Scope::Me).is_none());
        assert!(install_cmd("krita", Scope::Me).is_none(), "not a reverse-DNS id");
        assert_eq!(uninstall_cmd("org.kde.krita", Scope::Everyone, false).unwrap().last().unwrap(), "org.kde.krita");
        assert_eq!(override_cmd("org.kde.krita", "--unshare=network", false).unwrap()[3], "--unshare=network");
        assert_eq!(override_cmd("org.kde.krita", "--unshare=network", true).unwrap()[3], "--share=network");
        assert!(override_cmd("org.kde.krita", "--filesystem=/", true).is_none(), "only the permissions the Store shows");
    }

    #[test]
    fn progress_and_descriptions() {
        assert_eq!(progress_of("Installing 2/3… ████████▌ 45%  3.1 MB/s"), Some(0.45));
        assert_eq!(progress_of("Looking for matches…"), None);
        assert_eq!(plain("<p>Play your games.</p><ul><li>Epic</li><li>GOG &amp; Amazon</li></ul>"), "Play your games.\n• Epic\n• GOG & Amazon");
    }

    /// flatpak didn't answer: the Store can't tell (None), never "none installed" (red flag 18).
    #[test]
    fn when_flatpak_doesnt_answer_the_store_cant_tell() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("HEARTH_STORE_FIXTURE", d.path());
        std::fs::write(d.path().join("flatpak-list.txt"), "com.heroicgameslauncher.hgl\tHeroic\t2.15.2\tflathub\tuser\t512 MB\n").unwrap();
        let got = installed_checked().expect("it answered");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].id, "com.heroicgameslauncher.hgl");
        std::fs::write(d.path().join("flatpak-list-fails"), "").unwrap();
        assert!(installed_checked().is_none(), "it didn't answer: can't tell");
        assert!(installed().is_empty());
        std::env::remove_var("HEARTH_STORE_FIXTURE");
    }
}
