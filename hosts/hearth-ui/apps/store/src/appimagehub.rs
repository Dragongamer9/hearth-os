//! AppImages in the Hearth Store (the owner, Dec 3, 2026: "an Appimage section as well that seaches the online app image
//! store"; mockups docs/mockups/hearth-store-one-store, checklist docs/mockups/checklists/hearth-store-one-store.md).
//!
//! * What there is: AppImageHub's public list (appimage.github.io/feed.json, about 3 MB, kept a day in the Store's
//!   cache), searched here on the PC: nothing is sent but the download of the list.
//! * Getting one: most apps there point at their GitHub releases: the newest release's .AppImage for this PC's
//!   processor is picked (x86_64 over anything else; never arm on a PC), checked against the release's SHA256SUMS when
//!   there is one, and put in ~/Applications with its icon and a menu entry, so it shows in the app list and in Game
//!   Mode. Updating swaps the file in one step; removing deletes the file and its menu entry (its settings are kept).
//! * An app whose only link is a website: the Store says so and opens the page (never a dead button, red flag 17).

use serde_json::Value;
use std::path::{Path, PathBuf};

pub const FEED: &str = "https://appimage.github.io/feed.json";
pub const DATABASE: &str = "https://appimage.github.io/database";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HubApp {
    pub name: String,
    pub summary: String,
    pub categories: Vec<String>,
    pub authors: Vec<String>,
    pub license: String,
    /// "owner/repo" when its releases are on GitHub.
    pub github: String,
    /// A plain download page when it has no GitHub releases.
    pub download: String,
    pub icon: String,
    pub screenshots: Vec<String>,
}

impl HubApp {
    /// A safe file and menu name for it ("Kdenlive" → "kdenlive").
    pub fn slug(&self) -> String {
        slug(&self.name)
    }
}

pub fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(60).collect()
}

fn name(a: &Value) -> String {
    s(a, "name")
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// A picture path in the feed (relative to AppImageHub's database) as a full https address.
fn full(p: &str) -> String {
    if p.starts_with("https://") { p.to_string() } else if p.is_empty() || p.contains("..") || p.contains("://") { String::new() } else { format!("{DATABASE}/{}", p.trim_start_matches('/')) }
}

/// "owner/repo", only when it looks like one (letters, digits, - _ .).
pub fn github_repo(u: &str) -> Option<String> {
    let u = u.trim().trim_start_matches("https://github.com/").trim_end_matches('/').trim_end_matches(".git");
    let mut p = u.split('/');
    let (o, r) = (p.next()?, p.next()?);
    let ok = |x: &str| !x.is_empty() && !x.starts_with('.') && x.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (p.next().is_none() && ok(o) && ok(r)).then(|| format!("{o}/{r}"))
}

pub fn parse_feed(v: &Value) -> Vec<HubApp> {
    let Some(items) = v["items"].as_array() else { return Vec::new() };
    let mut out: Vec<HubApp> = items.iter().filter_map(|it| {
        let name = s(it, "name");
        if name.is_empty() {
            return None;
        }
        let links = it["links"].as_array().cloned().unwrap_or_default();
        let link = |t: &str| links.iter().find(|l| s(l, "type").eq_ignore_ascii_case(t)).map(|l| s(l, "url")).unwrap_or_default();
        let github = github_repo(&link("GitHub")).unwrap_or_default();
        let download = { let d = link("Download"); if d.starts_with("https://") { d } else { String::new() } };
        if github.is_empty() && download.is_empty() {
            return None;
        }
        let authors = it["authors"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().or(x.as_str()).map(str::to_string)).collect()).unwrap_or_default();
        Some(HubApp {
            summary: crate::flathub::plain(&s(it, "description")).lines().next().unwrap_or("").chars().take(200).collect(),
            categories: strs(&it["categories"]),
            authors,
            license: it["license"].as_str().unwrap_or("").to_string(),
            icon: strs(&it["icons"]).first().map(|p| full(p)).unwrap_or_default(),
            screenshots: strs(&it["screenshots"]).iter().map(|p| full(p)).filter(|u| !u.is_empty()).take(6).collect(),
            github,
            download,
            name,
        })
    }).collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

/// Searches the list: name first, then its line, its makers and its categories; every word has to match.
pub fn search<'a>(all: &'a [HubApp], words: &str) -> Vec<&'a HubApp> {
    let w: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if w.is_empty() {
        return all.iter().collect();
    }
    let mut hits: Vec<(u32, &HubApp)> = all.iter().filter_map(|a| {
        let name = a.name.to_lowercase();
        let rest = format!("{} {} {}", a.summary, a.authors.join(" "), a.categories.join(" ")).to_lowercase();
        let mut score = 0;
        for x in &w {
            if name == *x { score += 100 } else if name.starts_with(x.as_str()) { score += 50 } else if name.contains(x.as_str()) { score += 20 } else if rest.contains(x.as_str()) { score += 5 } else { return None }
        }
        Some((score, a))
    }).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
    hits.into_iter().map(|(_, a)| a).collect()
}

/// The Store's categories (the mockup's) and the freedesktop ones each takes in.
pub const CATEGORIES: &[(&str, &[&str])] = &[
    ("Games", &["Game"]),
    ("Make things", &["Graphics", "2DGraphics", "3DGraphics"]),
    ("Work", &["Office"]),
    ("Internet", &["Network", "WebBrowser", "Chat"]),
    ("Watch and listen", &["AudioVideo", "Audio", "Video"]),
    ("Learn", &["Education", "Science"]),
    ("For developers", &["Development"]),
    ("Tools", &["Utility", "System"]),
];

pub fn in_category<'a>(all: &'a [HubApp], name: &str) -> Vec<&'a HubApp> {
    let cats = CATEGORIES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c).unwrap_or(&[]);
    all.iter().filter(|a| a.categories.iter().any(|c| cats.contains(&c.as_str()))).collect()
}

// ------------------------------------------------------------------ the newest AppImage on GitHub

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pick {
    pub version: String,
    pub name: String,
    pub url: String,
    pub size: u64,
    /// The release's sums file, when it has one (SHA256SUMS, *.sha256sum, checksums.txt...).
    pub sums_url: String,
    /// It updates itself: its maker publishes the .zsync beside it (AppImageUpdate fetches only the changed parts).
    pub self_updates: bool,
    /// What its maker wrote about this version.
    pub notes: String,
    /// A newer test version (a pre-release with an AppImage for this PC), when there is one.
    pub test: Option<Box<Pick>>,
    /// When it was published (GitHub's date, 2026-11-30).
    pub released: String,
}

/// The first lines of a release's words, without the marks they're written with.
fn notes_of(body: &str) -> String {
    let l: Vec<String> = body.lines().map(|l| l.trim().trim_start_matches(['#', '*', '-', '>', ' ']).replace(['`', '*'], "")).filter(|l| !l.is_empty() && !l.starts_with('<') && !l.starts_with("http") && !l.contains("](")).take(8).collect();
    l.join("\n").chars().take(700).collect()
}

/// From a GitHub release's JSON: its .AppImage for this PC (x86_64 / amd64, or one with no processor named; never
/// arm, i386 or a .zsync), preferring x86_64 by name.
pub fn pick_asset(rel: &Value) -> Option<Pick> {
    if rel["draft"] == true {
        return None;
    }
    let assets = rel["assets"].as_array()?;
    let bad = ["arm64", "aarch64", "armhf", "armv7", "arm32", "i386", "i686", "-x86.", "ppc64", "riscv", "s390x"];
    let mut good: Vec<&Value> = assets.iter().filter(|a| {
        let n = name(a).to_lowercase();
        n.ends_with(".appimage") && !bad.iter().any(|b| n.contains(b)) && s(a, "browser_download_url").starts_with("https://")
    }).collect();
    good.sort_by_key(|a| { let n = name(a).to_lowercase(); if n.contains("x86_64") || n.contains("amd64") || n.contains("x64") { 0 } else { 1 } });
    let a = good.first()?;
    let sums = assets.iter().find(|x| {
        let n = name(x).to_lowercase();
        n.contains("sha256") || n == "checksums.txt" || n.ends_with("sums.txt")
    });
    let zsync = format!("{}.zsync", name(a)).to_lowercase();
    Some(Pick {
        self_updates: assets.iter().any(|x| name(x).to_lowercase() == zsync),
        test: None,
        notes: notes_of(&s(rel, "body")),
        released: s(rel, "published_at").chars().take(10).collect(),
        version: s(rel, "tag_name").trim_start_matches('v').to_string(),
        name: name(a),
        url: s(a, "browser_download_url"),
        size: a["size"].as_u64().unwrap_or(0),
        sums_url: sums.map(|x| s(x, "browser_download_url")).unwrap_or_default(),
    })
}

/// Newest first, test versions left out; the first release with an AppImage for this PC.
pub fn pick_from_list(list: &Value) -> Option<Pick> {
    let all = list.as_array()?;
    let stable_at = all.iter().position(|r| r["prerelease"] != true && pick_asset(r).is_some())?;
    let mut p = pick_asset(&all[stable_at])?;
    // a test version newer than it (GitHub lists the newest first)
    p.test = all[..stable_at].iter().filter(|r| r["prerelease"] == true).find_map(pick_asset).map(Box::new);
    Some(p)
}

pub fn releases_url(repo: &str) -> Option<String> {
    github_repo(repo).map(|r| format!("https://api.github.com/repos/{r}/releases?per_page=10"))
}

// ------------------------------------------------------------------ on this PC

/// ~/Applications (where AppImages live by custom; Gear Lever and AppImageLauncher use it too), or the folder picked in
/// Store settings › AppImages › Keep them in.
pub fn folder() -> PathBuf {
    let d = crate::prefs::sources().appimage_dir;
    if d.is_empty() { hearth_ui::paths::home().join("Applications") } else { PathBuf::from(d) }
}

/// Where an installed one is (its menu entry says; else the folder it would be in now).
pub fn installed_file(slug: &str) -> PathBuf {
    std::fs::read_to_string(desktop_path(slug)).ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("Exec=").map(|x| x.trim_end_matches(" %U").trim_matches('"').to_string())))
        .map(PathBuf::from)
        .filter(|p| p.extension().map(|e| e == "AppImage").unwrap_or(false))
        .unwrap_or_else(|| file_for(slug))
}

/// AppImages waiting to go into Game Mode (Steam was open when they were got): added when the Store next sees Steam
/// closed. Kept in the Store's own data folder.
fn waiting_path() -> PathBuf {
    crate::paths::data().join("hearth/store/appimage-game-mode-waiting.json")
}

pub fn waiting() -> Vec<String> {
    std::fs::read(waiting_path()).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()).unwrap_or_default()
}

fn set_waiting(v: &[String]) {
    let p = waiting_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = crate::files::write_atomic(&p, serde_json::to_string(v).unwrap_or_else(|_| "[]".into()).as_bytes());
}

/// Puts one in Game Mode now, or keeps it waiting while Steam is open. What happened, in words.
pub fn to_game_mode(name: &str, slug: &str, file: &Path, icon: &Path) -> String {
    match hearth_ui::steam_games::add(name, &file.display().to_string(), &icon.display().to_string()) {
        Ok(hearth_ui::steam_games::Added::Done(_)) => {
            let mut w = waiting();
            w.retain(|s| s != slug);
            set_waiting(&w);
            "In Game Mode".into()
        }
        Ok(hearth_ui::steam_games::Added::Waiting) => {
            let mut w = waiting();
            if !w.iter().any(|s| s == slug) {
                w.push(slug.to_string());
            }
            set_waiting(&w);
            "Goes into Game Mode the next time Steam is closed".into()
        }
        Ok(hearth_ui::steam_games::Added::NoSteam) => "Steam isn't on this PC, so it's in your apps only".into(),
        Err(e) => e,
    }
}

/// The ones waiting, now that Steam may be closed (when the Store opens).
pub fn add_waiting() {
    for slug in waiting() {
        let entry = desktop_path(&slug);
        let Ok(t) = std::fs::read_to_string(&entry) else { continue };
        let name = t.lines().find_map(|l| l.strip_prefix("Name=")).unwrap_or(&slug).to_string();
        let icon = t.lines().find_map(|l| l.strip_prefix("Icon=")).unwrap_or("").to_string();
        let _ = to_game_mode(&name, &slug, &installed_file(&slug), Path::new(&icon));
    }
}

pub fn file_for(slug: &str) -> PathBuf {
    folder().join(format!("{slug}.AppImage"))
}

/// Its menu entry: shown in the app list and in Game Mode's non-Steam list like any app. The name has nothing that
/// could break the file (one line, no '='-led tricks), and Exec quotes the path.
pub fn desktop_entry(app: &HubApp, file: &Path, icon: &Path, version: &str) -> String {
    let clean = |x: &str| x.replace(['\n', '\r'], " ").trim().to_string();
    let cats: Vec<String> = app.categories.iter().filter(|c| c.chars().all(|x| x.is_ascii_alphanumeric())).cloned().collect();
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=\"{}\" %U\nIcon={}\nTerminal=false\nCategories={};\nX-Hearth-Store=appimage\nX-Hearth-Store-Version={}\nX-AppImage-Version={}\n",
        clean(&app.name), clean(&app.summary), file.display().to_string().replace('"', ""), icon.display(), cats.join(";"), clean(version), clean(version),
    )
}

pub fn desktop_path(slug: &str) -> PathBuf {
    hearth_ui::paths::home().join(".local/share/applications").join(format!("hearth-appimage-{slug}.desktop"))
}

/// What's installed from here: every menu entry the Store wrote whose AppImage is really on this PC, with its version
/// (red flag 18: a menu entry left behind by a deleted AppImage isn't an installed app).
pub fn installed() -> Vec<(String, String)> {
    let dir = hearth_ui::paths::home().join(".local/share/applications");
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        let slug = n.strip_prefix("hearth-appimage-")?.strip_suffix(".desktop")?.to_string();
        if !installed_file(&slug).is_file() {
            return None;
        }
        let text = std::fs::read_to_string(e.path()).ok()?;
        let v = text.lines().find_map(|l| l.strip_prefix("X-Hearth-Store-Version=")).unwrap_or("").to_string();
        Some((slug, v))
    }).collect();
    out.sort();
    out
}

/// Installs or updates: download beside it, check its sum when the release has one, make it runnable, swap it in in
/// one step, then its menu entry. A failed or cancelled download leaves the old one as it was.
pub fn install(app: &HubApp, pick: &Pick, c: &crate::net::Cancel) -> Result<PathBuf, String> {
    let slug = app.slug();
    if slug.is_empty() {
        return Err("This app's name can't be used for a file".into());
    }
    std::fs::create_dir_all(folder()).map_err(|e| format!("Couldn't make ~/Applications: {e}"))?;
    let dest = file_for(&slug);
    let part = folder().join(format!(".{slug}.AppImage.part"));
    crate::net::download(&pick.url, &part, c).map_err(|e| e.words())?;
    if !pick.sums_url.is_empty() {
        if let Ok(b) = crate::net::fetch(&pick.sums_url, 1_000_000, 20) {
            let sums = String::from_utf8_lossy(&b);
            if let Some(want) = crate::release::sum_for(&sums, &pick.name) {
                let got = crate::files::sha256_file(&part).unwrap_or_default();
                if !got.eq_ignore_ascii_case(&want) {
                    let _ = std::fs::remove_file(&part);
                    return Err("The download didn't match its checksum, so it wasn't installed. Try again.".into());
                }
            }
        }
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    let was = version_here(&slug);
    if dest.is_file() && !was.is_empty() && was != pick.version {
        // the one before stays beside it, so it can come back
        let (old, v) = before_files(&slug);
        let _ = std::fs::remove_file(&old);
        if std::fs::rename(&dest, &old).is_ok() {
            let _ = std::fs::write(v, &was);
        }
    }
    if let Err(e) = std::fs::rename(&part, &dest) {
        let _ = std::fs::rename(before_files(&slug).0, &dest);
        return Err(format!("Couldn't put it in ~/Applications: {e}"));
    }
    let icon = crate::paths::cache().join("appimage-icons").join(format!("{slug}.png"));
    if !app.icon.is_empty() {
        let _ = std::fs::create_dir_all(icon.parent().unwrap_or(Path::new("/")));
        let _ = crate::net::download(&app.icon, &icon, &crate::net::Cancel::default());
    }
    let entry = desktop_path(&slug);
    let _ = std::fs::create_dir_all(entry.parent().unwrap_or(Path::new("/")));
    let tmp = entry.with_extension("desktop.tmp");
    std::fs::write(&tmp, desktop_entry(app, &dest, &icon, &pick.version)).and_then(|_| std::fs::rename(&tmp, &entry)).map_err(|e| e.to_string())?;
    if crate::prefs::sources().appimage_game_mode {
        let _ = to_game_mode(&app.name, &slug, &dest, &icon);
    }
    Ok(dest)
}

fn version_here(slug: &str) -> String {
    std::fs::read_to_string(desktop_path(slug)).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("X-Hearth-Store-Version=").map(|v| v.trim().to_string()))).unwrap_or_default()
}
/// The AppImage before this one, and the note that says its version.
fn before_files(slug: &str) -> (PathBuf, PathBuf) {
    (folder().join(format!(".{slug}.before.AppImage")), folder().join(format!(".{slug}.before.version")))
}
/// The version before that's kept, if there's one.
pub fn before(slug: &str) -> Option<String> {
    let (f, v) = before_files(slug);
    f.is_file().then(|| std::fs::read_to_string(v).ok()).flatten().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
/// The one before takes its place again, and this one is kept in turn.
pub fn back(slug: &str) -> Result<String, String> {
    let was = before(slug).ok_or("The one before isn't on this PC any more.")?;
    let now = version_here(slug);
    let (old, v) = before_files(slug);
    let dest = installed_file(slug);
    let swap = folder().join(format!(".{slug}.swap"));
    std::fs::rename(&dest, &swap).and_then(|_| std::fs::rename(&old, &dest)).map_err(|e| {
        let _ = std::fs::rename(&swap, &dest);
        format!("It couldn't be put back: {e}")
    })?;
    let _ = std::fs::rename(&swap, &old);
    let _ = std::fs::write(v, now);
    if let Ok(t) = std::fs::read_to_string(desktop_path(slug)) {
        let t: String = t.lines().map(|l| if l.starts_with("X-Hearth-Store-Version=") { format!("X-Hearth-Store-Version={was}\n") } else if l.starts_with("X-AppImage-Version=") { format!("X-AppImage-Version={was}\n") } else { format!("{l}\n") }).collect();
        crate::files::write_atomic(&desktop_path(slug), t.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(was)
}
/// Starts it.
pub fn open(slug: &str) -> bool {
    let f = installed_file(slug);
    f.is_file() && std::process::Command::new(f).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(hearth_ui::run::reap).is_ok()
}
/// AppImages in the folder whose menu entry is gone.
pub fn lost_entries() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        let s = n.strip_suffix(".AppImage")?.to_string();
        (!s.starts_with('.') && !s.is_empty() && slug(&s) == s && !desktop_path(&s).exists()).then_some(s)
    }).collect();
    v.sort();
    v
}
/// Its menu entry written again.
pub fn mend_entry(slug: &str, app: Option<&HubApp>) -> Result<(), String> {
    let file = file_for(slug);
    if !file.is_file() {
        return Err("Its file isn't on this PC any more: get it again.".into());
    }
    let plain = HubApp { name: slug.replace('-', " "), ..Default::default() };
    let e = desktop_path(slug);
    let _ = std::fs::create_dir_all(e.parent().unwrap_or(Path::new("/")));
    crate::files::write_atomic(&e, desktop_entry(app.unwrap_or(&plain), &file, &crate::paths::cache().join("appimage-icons").join(format!("{slug}.png")), "").as_bytes()).map_err(|e| e.to_string())
}

/// Removes it: the AppImage and its menu entry. Its settings (in ~/.config) are left for if it comes back.
pub fn remove(slug: &str) -> Result<(), String> {
    if slug.is_empty() || slug.contains('/') || slug.contains("..") {
        return Err("Not an app from here".into());
    }
    let file = installed_file(slug);
    let name = std::fs::read_to_string(desktop_path(slug)).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("Name=").map(str::to_string)));
    if let Some(n) = name {
        let _ = hearth_ui::steam_games::remove(&n, &file.display().to_string());
    }
    let mut w = waiting();
    w.retain(|s| s != slug);
    set_waiting(&w);
    let _ = std::fs::remove_file(desktop_path(slug));
    let (old, v) = before_files(slug);
    let _ = std::fs::remove_file(old).and_then(|_| std::fs::remove_file(v));
    match std::fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// The list, from the Store's cache when it's less than a day old (or when offline, however old), else downloaded.
pub fn load() -> Vec<HubApp> {
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read(f.join("appimagehub-feed.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| parse_feed(&v)).unwrap_or_default();
    }
    let cache = crate::paths::cache().join("appimagehub-feed.json");
    let fresh = std::fs::metadata(&cache).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() < 86_400).unwrap_or(false);
    if !fresh {
        if let Ok(b) = crate::net::fetch(FEED, 12_000_000, 60) {
            if serde_json::from_slice::<Value>(&b).is_ok() {
                let _ = std::fs::create_dir_all(crate::paths::cache());
                let tmp = cache.with_extension("json.tmp");
                if std::fs::write(&tmp, &b).is_ok() {
                    let _ = std::fs::rename(&tmp, &cache);
                }
            }
        }
    }
    std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| parse_feed(&v)).unwrap_or_default()
}

/// The newest AppImage for one app (GitHub's public API; no account).
pub fn newest(app: &HubApp) -> Option<Pick> {
    if let Some(f) = crate::paths::fixture() {
        return std::fs::read(f.join(format!("appimage-releases-{}.json", app.slug()))).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| pick_from_list(&v));
    }
    let url = releases_url(&app.github)?;
    // kept 12 hours in the Store's cache: GitHub answers 60 lookups an hour without an account
    let cache = crate::paths::cache().join("appimage-releases").join(format!("{}.json", app.slug()));
    let fresh = std::fs::metadata(&cache).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() < 12 * 3600).unwrap_or(false);
    if !fresh {
        if let Ok(b) = crate::net::fetch(&url, 4_000_000, 25) {
            if serde_json::from_slice::<Value>(&b).map(|v| v.is_array()).unwrap_or(false) {
                let _ = std::fs::create_dir_all(cache.parent().unwrap_or(Path::new("/")));
                let _ = crate::files::write_atomic(&cache, &b);
            }
        }
    }
    std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| pick_from_list(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn feed() -> Value {
        json!({"items": [
            {"name": "Kdenlive", "description": "<p>Video editor</p>", "categories": ["AudioVideo", "Video"], "authors": [{"name": "KDE", "url": "https://kde.org"}],
             "license": "GPL-3.0", "links": [{"type": "GitHub", "url": "KDE/kdenlive"}, {"type": "Download", "url": "https://github.com/KDE/kdenlive/releases"}],
             "icons": ["Kdenlive/icons/128x128/kdenlive.png"], "screenshots": ["Kdenlive/screenshot.png", "../../etc/passwd"]},
            {"name": "Site Only", "description": "x", "links": [{"type": "Download", "url": "https://example.org/get"}]},
            {"name": "No Links", "links": []},
            {"name": "Bad Repo", "links": [{"type": "GitHub", "url": "a/b/../../c"}]}]})
    }

    #[test]
    fn the_feed_becomes_apps_and_paths_are_safe() {
        let a = parse_feed(&feed());
        assert_eq!(a.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Kdenlive", "Site Only"], "apps with no way to get them are left out");
        assert_eq!(a[0].github, "KDE/kdenlive");
        assert_eq!(a[0].icon, "https://appimage.github.io/database/Kdenlive/icons/128x128/kdenlive.png");
        assert_eq!(a[0].screenshots.len(), 1, "a path that climbs out is dropped");
        assert_eq!(a[0].summary, "Video editor");
        assert_eq!(a[1].download, "https://example.org/get");
    }

    #[test]
    fn search_puts_the_name_first_and_every_word_must_match() {
        let a = parse_feed(&feed());
        assert_eq!(search(&a, "kden")[0].name, "Kdenlive");
        assert_eq!(search(&a, "video kde").len(), 1);
        assert!(search(&a, "video nothing").is_empty());
        assert_eq!(in_category(&a, "Watch and listen").len(), 1);
    }

    #[test]
    fn the_right_appimage_for_this_pc_is_picked() {
        let rel = json!({"tag_name": "v24.12.0", "assets": [
            {"name": "kdenlive-24.12.0-aarch64.AppImage", "browser_download_url": "https://github.com/a", "size": 1},
            {"name": "kdenlive-24.12.0-x86_64.AppImage.zsync", "browser_download_url": "https://github.com/z", "size": 1},
            {"name": "kdenlive-24.12.0-x86_64.AppImage", "browser_download_url": "https://github.com/x", "size": 9},
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/s", "size": 1}]});
        let p = pick_asset(&rel).unwrap();
        assert_eq!((p.version.as_str(), p.name.as_str(), p.sums_url.as_str()), ("24.12.0", "kdenlive-24.12.0-x86_64.AppImage", "https://github.com/s"));
        let list = json!([{"tag_name": "v25.0-beta", "prerelease": true, "assets": [{"name": "k.AppImage", "browser_download_url": "https://github.com/b"}]}, rel]);
        assert_eq!(pick_from_list(&list).unwrap().version, "24.12.0", "test versions are left out");
        assert!(pick_asset(&json!({"tag_name": "1", "assets": [{"name": "k-arm64.AppImage", "browser_download_url": "https://github.com/a"}]})).is_none());
        // the .zsync beside it: it updates itself; a newer pre-release: its test version
        let p = pick_from_list(&list).unwrap();
        assert!(p.self_updates, "kdenlive publishes its .zsync");
        assert_eq!(p.test.as_ref().map(|t| t.version.as_str()), Some("25.0-beta"));
    }

    #[test]
    fn names_repos_and_menu_entries_are_safe() {
        assert_eq!(slug("Visual Studio Code!"), "visual-studio-code");
        assert_eq!(slug("../../x"), "x");
        assert_eq!(github_repo("https://github.com/KDE/kdenlive/"), Some("KDE/kdenlive".into()));
        assert!(github_repo("../etc").is_none() && github_repo("a/b/c").is_none());
        let app = HubApp { name: "Evil\nExec=rm -rf ~".into(), categories: vec!["Game".into(), "Bad;Cat".into()], ..Default::default() };
        let d = desktop_entry(&app, Path::new("/home/a/Applications/evil.AppImage"), Path::new("/i.png"), "1");
        assert_eq!(d.lines().filter(|l| l.starts_with("Exec=")).count(), 1, "a name can't add a line");
        assert!(d.contains("Categories=Game;\n"));
    }

    /// A menu entry left behind by an AppImage that was deleted isn't an installed app (red flag 18; the owner,
    /// Dec 10, 2026).
    #[test]
    fn an_appimage_whose_file_is_gone_is_not_installed() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", d.path());
        std::env::set_var("XDG_CONFIG_HOME", d.path().join(".config"));
        std::env::set_var("XDG_DATA_HOME", d.path().join(".local/share"));
        let apps = d.path().join(".local/share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::create_dir_all(d.path().join("Applications")).unwrap();
        for (slug, v) in [("kdenlive", "24.12.3"), ("ultimaker-cura", "5.8.0")] {
            let f = d.path().join("Applications").join(format!("{slug}.AppImage"));
            std::fs::write(apps.join(format!("hearth-appimage-{slug}.desktop")), format!("[Desktop Entry]\nType=Application\nName={slug}\nExec=\"{}\" %U\nX-Hearth-Store=appimage\nX-Hearth-Store-Version={v}\n", f.display())).unwrap();
        }
        assert!(installed().is_empty(), "two menu entries, no AppImages: nothing is installed");
        std::fs::write(d.path().join("Applications/kdenlive.AppImage"), b"x").unwrap();
        assert_eq!(installed(), vec![("kdenlive".to_string(), "24.12.3".to_string())]);
        std::env::remove_var("XDG_CONFIG_HOME");
        std::env::remove_var("XDG_DATA_HOME");
    }
}
