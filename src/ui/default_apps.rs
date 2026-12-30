//! Default applications by kind of file, stored in the freedesktop
//! `mimeapps.list` so Files and `xdg-open` both follow them.

use std::{
    collections::HashSet,
    io::{self, Write},
    path::{Path, PathBuf},
};

use super::apps;

const DEFAULTS_SECTION: &str = "[Default Applications]";

pub struct Category {
    pub label: &'static str,
    pub desc: &'static str,
    /// The first type decides which apps are offered and which is current.
    /// Every type is pointed at the chosen app.
    mimes: &'static [&'static str],
    /// What Files opens these with when nothing has been chosen.
    builtin: Option<&'static str>,
}

// No `text/*`: it would also claim HTML, which belongs to the browser.
pub const CATEGORIES: [Category; 4] = [
    Category {
        label: "Text editor",
        desc: "Text, Markdown and log files.",
        mimes: &["text/plain", "text/markdown", "text/x-log", "text/csv", "application/json"],
        builtin: None,
    },
    Category {
        label: "Videos",
        desc: "MP4, MKV, WebM and other videos.",
        mimes: &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/x-msvideo", "video/mpeg", "video/ogg", "video/*"],
        builtin: Some("lumen-videos.desktop"),
    },
    Category {
        label: "Music",
        desc: "MP3, FLAC, Ogg and other audio.",
        mimes: &["audio/mpeg", "audio/flac", "audio/x-flac", "audio/ogg", "audio/opus", "audio/mp4", "audio/x-wav", "audio/wav", "audio/aac", "audio/*"],
        builtin: Some("lumen-music.desktop"),
    },
    Category {
        label: "Photos",
        desc: "JPEG, PNG, WebP and other images.",
        mimes: &["image/jpeg", "image/png", "image/webp", "image/gif", "image/bmp", "image/tiff", "image/svg+xml", "image/avif", "image/heif", "image/jxl", "image/*"],
        builtin: Some("lumen-viewer.desktop"),
    },
];

#[derive(Debug, Clone, Hash)]
pub struct Choice {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Hash)]
pub struct CategoryApps {
    pub options: Vec<Choice>,
    pub current: Option<usize>,
}

struct Installed {
    id: String,
    name: String,
    mimes: Vec<String>,
}

impl Installed {
    fn handles(&self, mime: &str) -> bool {
        let family = mime.split('/').next().unwrap_or("");
        self.mimes.iter().any(|m| m == mime || m.strip_suffix("/*") == Some(family))
    }
}

fn list_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::config::home().join(".config"))
        .join("mimeapps.list")
}

fn installed() -> Vec<Installed> {
    let locale = apps::locale_candidates();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in apps::data_dirs() {
        let root = dir.join("applications");
        let mut stack = vec![root.clone()];
        while let Some(folder) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&folder) else { continue };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let id = path.strip_prefix(&root).ok().and_then(Path::to_str).map(|p| p.replace('/', "-")).unwrap_or_default();
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Some(map) = apps::parse_entry(&path, &locale) else { continue };
                let is = |key: &str, value: &str| map.get(key).is_some_and(|v| v == value);
                // Files can't start terminal programs, so they couldn't open anything.
                if !is("Type", "Application") || is("Hidden", "true") || is("Terminal", "true") {
                    continue;
                }
                let (Some(name), Some(mimes)) = (map.get("Name"), map.get("MimeType")) else { continue };
                out.push(Installed {
                    id,
                    name: name.clone(),
                    mimes: mimes.split(';').filter(|m| !m.is_empty()).map(String::from).collect(),
                });
            }
        }
    }
    out
}

/// The handlers listed for `mime` under `[Default Applications]`.
fn listed_defaults<'a>(text: &'a str, mime: &str) -> Vec<&'a str> {
    let mut in_section = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_section = line == DEFAULTS_SECTION;
        } else if in_section
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == mime
        {
            return value.split(';').map(str::trim).filter(|id| !id.is_empty()).collect();
        }
    }
    Vec::new()
}

/// Reads the apps on offer and the current choice for each category.
pub fn load() -> Vec<CategoryApps> {
    let text = std::fs::read_to_string(list_path()).unwrap_or_default();
    let installed = installed();
    CATEGORIES
        .iter()
        .map(|category| {
            let primary = category.mimes[0];
            let listed = listed_defaults(&text, primary);
            let chosen = listed.iter().copied().find(|id| installed.iter().any(|app| app.id == *id));
            let mut options: Vec<Choice> = installed
                .iter()
                .filter(|app| app.handles(primary) || Some(app.id.as_str()) == chosen)
                .map(|app| Choice { id: app.id.clone(), name: app.name.clone() })
                .collect();
            options.sort_by_key(|o| (Some(o.id.as_str()) != category.builtin, o.name.to_lowercase()));
            let current = chosen.or(category.builtin).and_then(|id| options.iter().position(|o| o.id == id));
            CategoryApps { options, current }
        })
        .collect()
}

/// `text` with every one of `mimes` pointed at `id`, all else left untouched.
fn with_default(text: &str, mimes: &[&str], id: &str) -> String {
    let entries: Vec<String> = mimes.iter().map(|mime| format!("{mime}={id};")).collect();
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut written = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == DEFAULTS_SECTION;
            out.push(line.to_string());
            if in_section && !written {
                out.extend(entries.iter().cloned());
                written = true;
            }
        } else if !(in_section && trimmed.split_once('=').is_some_and(|(key, _)| mimes.contains(&key.trim()))) {
            out.push(line.to_string());
        }
    }
    if !written {
        if out.last().is_some_and(|line| !line.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(DEFAULTS_SECTION.to_string());
        out.extend(entries);
    }
    out.join("\n") + "\n"
}

/// Makes `id` the default for a whole category.
pub fn save(category: &Category, id: &str) -> io::Result<()> {
    let path = list_path();
    // A dotfiles setup may symlink this file: replace what it points at.
    let target = std::fs::canonicalize(&path).unwrap_or(path);
    let text = match std::fs::read_to_string(&target) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        // Never rewrite a file we couldn't read: other apps' entries live there.
        Err(error) => return Err(error),
    };
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = target.with_extension("list.lumen-tmp");
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(with_default(&text, category.mimes, id).as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temp, &target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_replaces_only_the_category_and_keeps_other_handlers() {
        let before = "\n[Added Associations]\nvideo/mp4=other.desktop;\n\n[Default Applications]\nx-scheme-handler/claude-cli=claude.desktop\nvideo/mp4=old.desktop\n# note\n";
        let after = with_default(before, &["video/mp4", "video/*"], "new.desktop");
        assert_eq!(listed_defaults(&after, "video/mp4"), ["new.desktop"]);
        assert_eq!(listed_defaults(&after, "video/*"), ["new.desktop"]);
        assert_eq!(listed_defaults(&after, "x-scheme-handler/claude-cli"), ["claude.desktop"]);
        assert!(after.contains("[Added Associations]\nvideo/mp4=other.desktop;"));
        assert!(after.contains("# note"));
        assert!(!after.contains("old.desktop"));
    }

    #[test]
    fn saving_creates_the_section_when_missing() {
        assert_eq!(with_default("", &["text/plain"], "a.desktop"), "[Default Applications]\ntext/plain=a.desktop;\n");
        let after = with_default("[Added Associations]\na/b=c.desktop;\n", &["text/plain"], "a.desktop");
        assert_eq!(after, "[Added Associations]\na/b=c.desktop;\n\n[Default Applications]\ntext/plain=a.desktop;\n");
    }

    #[test]
    fn saving_twice_does_not_duplicate_entries() {
        let once = with_default("", &["text/plain"], "a.desktop");
        assert_eq!(with_default(&once, &["text/plain"], "b.desktop"), "[Default Applications]\ntext/plain=b.desktop;\n");
    }

    #[test]
    fn wildcard_declarations_count_as_handling_a_type() {
        let app = Installed { id: "a".into(), name: "A".into(), mimes: vec!["video/*".into()] };
        assert!(app.handles("video/mp4"));
        assert!(!app.handles("audio/mpeg"));
    }
}
