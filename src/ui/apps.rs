//! Desktop entry discovery (freedesktop `.desktop` files) for the launcher.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::config::home;

#[derive(Debug, Clone)]
pub struct App {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub terminal: bool,
    /// Lower-case `StartupWMClass`, used to match running windows to apps.
    pub wm_class: Option<String>,
}

pub fn data_dirs() -> Vec<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"));
    let mut dirs = vec![data_home.clone()];
    let system = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    dirs.extend(system.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    for extra in [
        data_home.join("flatpak/exports/share"),
        PathBuf::from("/var/lib/flatpak/exports/share"),
        PathBuf::from("/usr/local/share"),
        PathBuf::from("/usr/share"),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs
}

fn current_desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

/// Parses the `[Desktop Entry]` group, honouring the user's locale for names.
pub(super) fn parse_entry(path: &Path, locale: &[String]) -> Option<HashMap<String, String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut map = HashMap::new();
    let mut localized: HashMap<String, (usize, String)> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Some((base, lang)) = key.split_once('[') {
            let lang = lang.trim_end_matches(']');
            if let Some(rank) = locale.iter().position(|l| l == lang) {
                let better = localized.get(base).is_none_or(|(r, _)| rank < *r);
                if better {
                    localized.insert(base.to_string(), (rank, value.to_string()));
                }
            }
        } else {
            map.insert(key.to_string(), value.to_string());
        }
    }
    for (key, (_, value)) in localized {
        map.insert(key, value);
    }
    Some(map)
}

pub(super) fn locale_candidates() -> Vec<String> {
    let lang = std::env::var("LC_MESSAGES")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let lang = lang.split('.').next().unwrap_or("").to_string();
    let mut out = Vec::new();
    if !lang.is_empty() && lang != "C" {
        out.push(lang.clone());
        if let Some((short, _)) = lang.split_once('_') {
            out.push(short.to_string());
        }
    }
    out
}

/// Removes `%f`-style field codes from an `Exec` line.
pub fn clean_exec(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('%') => out.push('%'),
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lumen's own apps, always present in the start menu.
fn builtin() -> Vec<App> {
    let app = |id: &str, name: &str, generic: &str, keywords: &[&str]| App {
        id: id.into(),
        name: name.into(),
        generic_name: Some(generic.into()),
        keywords: keywords.iter().map(|k| k.to_string()).collect(),
        exec: format!("lumen:{id}"),
        icon: Some(format!("lumen:{id}")),
        terminal: false,
        wm_class: Some(id.into()),
    };
    vec![
        app("lumen-terminal", "Lumen Terminal", "Terminal", &["terminal", "shell", "console", "command"]),
        app("lumen-files", "Files", "File manager", &["files", "folders", "explorer", "browse"]),
        app("lumen-calculator", "Calculator", "Calculator", &["calculator", "math", "calc"]),
        app("lumen-notepad", "Notepad", "Text editor", &["notepad", "text", "editor", "notes", "write"]),
        app("lumen-viewer", "Photos", "Image and PDF viewer", &["photos", "images", "pictures", "pdf", "viewer"]),
        app("lumen-videos", "Videos", "Video player", &["videos", "movies", "player", "media"]),
        app("lumen-music", "Music", "Music player", &["music", "audio", "songs", "player", "mp3"]),
        app("lumen-cadence", "Cadence", "Music streaming", &["cadence", "music", "spotify", "youtube", "stream", "playlist"]),
        app("lumen-archives", "Archives", "Archive manager", &["archive", "zip", "tar", "extract", "compress", "7z"]),
        app("lumen-screenshot", "Screenshot", "Capture your screen", &["screenshot", "capture", "screen", "snip"]),
        app("lumen-recorder", "Recorder", "Desktop video recorder", &["record", "screen", "capture", "webm", "video"]),
        app("lumen-monitor", "Task Manager", "System monitor", &["task", "manager", "monitor", "processes", "cpu", "memory", "performance"]),
        app("lumen-network", "Network", "Wi-Fi and network connections", &["network", "wifi", "wi-fi", "internet", "wireless"]),
        app("lumen-bluetooth", "Bluetooth", "Bluetooth devices", &["bluetooth", "pair", "headphones", "wireless"]),
        app("lumen-settings", "Settings", "Lumen Settings", &["settings", "display", "hdr", "vrr", "wallpaper", "theme"]),
    ]
}

pub fn discover() -> Vec<App> {
    let locale = locale_candidates();
    let desktops = current_desktops();
    // Earlier data dirs take precedence for the same desktop-file id.
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut apps = Vec::new();

    for dir in data_dirs() {
        let apps_dir = dir.join("applications");
        let mut stack = vec![apps_dir.clone()];
        while let Some(d) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&d) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let id = path
                    .strip_prefix(&apps_dir)
                    .ok()
                    .and_then(|p| p.to_str())
                    .map(|p| p.replace('/', "-"))
                    .unwrap_or_default();
                if seen.contains_key(&id) {
                    continue;
                }
                seen.insert(id.clone(), ());

                let Some(map) = parse_entry(&path, &locale) else {
                    continue;
                };
                if map.get("Type").map(String::as_str) != Some("Application") {
                    continue;
                }
                let truthy = |k: &str| map.get(k).is_some_and(|v| v == "true");
                if truthy("NoDisplay") || truthy("Hidden") {
                    continue;
                }
                let list = |k: &str| -> Vec<String> {
                    map.get(k)
                        .map(|v| {
                            v.split(';')
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_ascii_lowercase())
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let only = list("OnlyShowIn");
                if !only.is_empty() && !only.iter().any(|d| desktops.contains(d)) {
                    continue;
                }
                let not = list("NotShowIn");
                if not.iter().any(|d| desktops.contains(d)) {
                    continue;
                }
                // Lumen is self-contained: KDE's apps and helpers stay out of the menu.
                if is_kde(&id, &list("Categories"), &only) {
                    continue;
                }
                let (Some(name), Some(exec)) = (map.get("Name"), map.get("Exec")) else {
                    continue;
                };
                apps.push(App {
                    id: id.trim_end_matches(".desktop").to_string(),
                    name: name.clone(),
                    generic_name: map.get("GenericName").cloned(),
                    keywords: list("Keywords"),
                    exec: clean_exec(exec),
                    icon: map.get("Icon").cloned(),
                    terminal: truthy("Terminal"),
                    wm_class: map.get("StartupWMClass").map(|s| s.to_ascii_lowercase()),
                });
            }
        }
    }
    merge_builtin(&mut apps);
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

// Native entries have canonical ids and built-in launch handling. Installed
// .desktop files register those same apps for other desktops, not extra menu
// entries inside Lumen. Keep the built-in metadata and merge by identity.
fn merge_builtin(apps: &mut Vec<App>) {
    let native = builtin();
    apps.retain(|app| !native.iter().any(|builtin| builtin.id == app.id));
    apps.extend(native);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_native_launchers_merge_with_builtins_without_losing_other_apps() {
        let mut apps = builtin();
        // Installed desktop files can use different names, icons and Exec paths.
        for app in &mut apps {
            app.name = format!("Installed {}", app.name);
            app.exec = format!("/usr/bin/{}", app.id);
            app.icon = Some("system-icon".into());
        }
        let mut firefox = apps[0].clone();
        firefox.id = "firefox".into(); firefox.name = "Firefox".into(); firefox.exec = "firefox".into();
        apps.push(firefox);
        merge_builtin(&mut apps);
        merge_builtin(&mut apps);
        for native in builtin() {
            let matches: Vec<_> = apps.iter().filter(|a| a.id == native.id).collect();
            assert_eq!(matches.len(), 1, "duplicate native app: {}", native.id);
            assert_eq!(matches[0].exec, native.exec);
            assert_eq!(matches[0].icon, native.icon);
        }
        assert_eq!(apps.iter().filter(|a| a.id == "firefox").count(), 1);
        assert_eq!(apps.len(), builtin().len() + 1);
    }
}

fn is_kde(id: &str, categories: &[String], only_show_in: &[String]) -> bool {
    let id = id.to_ascii_lowercase();
    id.starts_with("org.kde.")
        || id.starts_with("kde-")
        || id.starts_with("kcm_")
        || matches!(id.trim_end_matches(".desktop"), "systemsettings" | "kdesystemsettings" | "plasma-discover")
        || categories.iter().any(|c| c == "kde")
        || only_show_in.iter().any(|d| d == "kde")
}

/// Scores how well `app` matches `query`; `None` if it doesn't match.
pub fn match_score(app: &App, query: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let q = query.to_lowercase();
    let name = app.name.to_lowercase();
    if name.starts_with(&q) {
        return Some(100);
    }
    if name.split_whitespace().any(|w| w.starts_with(&q)) {
        return Some(80);
    }
    if name.contains(&q) {
        return Some(60);
    }
    if app.id.to_lowercase().contains(&q) {
        return Some(40);
    }
    if app
        .generic_name
        .as_ref()
        .is_some_and(|g| g.to_lowercase().contains(&q))
    {
        return Some(30);
    }
    if app.keywords.iter().any(|k| k.starts_with(&q)) {
        return Some(20);
    }
    // Subsequence match as a last resort ("ffx" → "Firefox").
    let mut it = name.chars();
    if q.chars().all(|c| it.any(|n| n == c)) {
        return Some(10);
    }
    None
}
