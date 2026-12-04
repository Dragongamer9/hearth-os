//! The Hearth Store as the only store on the PC (mockup hearth-store-one-store/store-8, "The only store on this PC"):
//! .flatpakref files, .AppImage files, flathub.org links and appimage.github.io links open here (`--open <file or link>`,
//! or pasted into the search box), at that app's page.
//!
//! For files, the Store's own menu entry for opening them (~/.local/share/applications/hearth-store-opens.desktop) is
//! written when the Store opens, and it's made the default only for these file types and only where nothing is picked
//! for them yet or what's picked is another app store (Discover, GNOME Software, Gear Lever, AppImageLauncher): your
//! own choice for a file type is never changed (red flag 9). Links in a browser stay with the browser; a Flathub or
//! AppImageHub link pasted into the Store's search (or given to --open) goes to that app.

use std::path::{Path, PathBuf};

pub const MIME: &[&str] = &["application/vnd.flatpak.ref", "application/vnd.flatpak.repo", "application/vnd.appimage", "application/x-iso9660-appimage"];
/// Other stores whose place the Hearth Store takes for these files.
const OTHER_STORES: &[&str] = &["org.kde.discover", "plasma-discover", "org.gnome.Software", "gnome-software", "it.mijorus.gearlever", "appimagelauncher", "flatpak-install"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A Flatpak's page (its Flathub id).
    Flat(String),
    /// An AppImage's page on AppImageHub (its name there).
    Hub(String),
    /// An AppImage file on this PC: offer to keep it in the Applications folder.
    File(PathBuf),
}

/// What a file or link points at, if it's something the Store opens.
pub fn target(s: &str) -> Option<Target> {
    let s = s.trim();
    let low = s.to_lowercase();
    for pre in ["https://flathub.org/apps/details/", "https://flathub.org/apps/", "https://www.flathub.org/apps/", "appstream://", "flathub.org/apps/"] {
        if let Some(rest) = low.strip_prefix(pre) {
            let id = s.get(s.len() - rest.len()..).unwrap_or("");
            let id = id.split(['/', '?', '#']).next().unwrap_or("");
            return crate::flathub::valid_id(id).then(|| Target::Flat(id.to_string()));
        }
    }
    for pre in ["https://appimage.github.io/", "appimage.github.io/"] {
        if let Some(rest) = low.strip_prefix(pre) {
            let name = s.get(s.len() - rest.len()..).unwrap_or("");
            let name = name.split(['/', '?', '#']).next().unwrap_or("").replace("%20", " ");
            return (!name.is_empty() && name.len() < 100).then(|| Target::Hub(name));
        }
    }
    let path = s.strip_prefix("file://").unwrap_or(s);
    let p = Path::new(path);
    if low.ends_with(".flatpakref") && p.is_file() {
        let t = std::fs::read_to_string(p).ok()?;
        let id = t.lines().find_map(|l| l.strip_prefix("Name=")).unwrap_or("").trim().to_string();
        return crate::flathub::valid_id(&id).then_some(Target::Flat(id));
    }
    if low.ends_with(".appimage") && p.is_file() {
        return Some(Target::File(p.to_path_buf()));
    }
    None
}

fn apps_dir() -> PathBuf {
    crate::paths::data().join("applications")
}

/// The menu entry for opening these files (hidden from the app list), then the default for them where nothing else
/// was chosen. `exe` is the Store that's running (its Store copy when that's what's open).
pub fn register(exe: &str) -> std::io::Result<()> {
    let d = apps_dir();
    std::fs::create_dir_all(&d)?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Hearth Store\nComment=Opens Flatpak and AppImage files in the Hearth Store\nExec=\"{}\" --open %u\nIcon=hearth-store\nNoDisplay=true\nMimeType={};\nX-Hearth-Store=opens\n",
        exe.replace('"', ""),
        MIME.join(";")
    );
    let p = d.join("hearth-store-opens.desktop");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(entry.as_str()) {
        crate::files::write_atomic(&p, entry.as_bytes())?;
    }
    let list = crate::paths::config().join("mimeapps.list");
    let old = std::fs::read_to_string(&list).unwrap_or_default();
    let new = with_defaults(&old);
    if new != old {
        if let Some(dir) = list.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::files::write_atomic(&list, new.as_bytes())?;
    }
    Ok(())
}

/// mimeapps.list with the Store as the default for its file types, only where none is set or another store is.
pub fn with_defaults(old: &str) -> String {
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    let start = lines.iter().position(|l| l.trim() == "[Default Applications]");
    let start = match start {
        Some(i) => i,
        None => {
            if !lines.is_empty() && !lines.last().map(|l| l.is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            lines.push("[Default Applications]".into());
            lines.len() - 1
        }
    };
    let end = lines.iter().enumerate().skip(start + 1).find(|(_, l)| l.trim_start().starts_with('[')).map(|(i, _)| i).unwrap_or(lines.len());
    let mut insert = Vec::new();
    for m in MIME {
        let at = (start + 1..end).find(|&i| lines[i].split('=').next().map(str::trim) == Some(*m));
        match at {
            Some(i) => {
                let cur = lines[i].split_once('=').map(|x| x.1).unwrap_or("").trim().to_string();
                let first = cur.split(';').next().unwrap_or("").trim_end_matches(".desktop").to_string();
                if cur.is_empty() || OTHER_STORES.iter().any(|o| first.eq_ignore_ascii_case(o)) {
                    lines[i] = format!("{m}=hearth-store-opens.desktop;");
                }
            }
            None => insert.push(format!("{m}=hearth-store-opens.desktop;")),
        }
    }
    for (k, l) in insert.into_iter().enumerate() {
        lines.insert(end + k, l);
    }
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_point_at_apps() {
        assert_eq!(target("https://flathub.org/apps/com.heroicgameslauncher.hgl"), Some(Target::Flat("com.heroicgameslauncher.hgl".into())));
        assert_eq!(target("https://flathub.org/apps/details/org.kde.krita?x=1"), Some(Target::Flat("org.kde.krita".into())));
        assert_eq!(target("https://flathub.org/apps/--evil"), None);
        assert_eq!(target("https://appimage.github.io/Kdenlive/"), Some(Target::Hub("Kdenlive".into())));
        assert_eq!(target("just words"), None);
    }

    #[test]
    fn your_own_choice_for_a_file_type_is_kept() {
        let old = "[Default Applications]\napplication/vnd.flatpak.ref=org.kde.discover.desktop;\napplication/vnd.appimage=my-own-thing.desktop;\n\n[Added Associations]\ntext/plain=gedit.desktop;\n";
        let new = with_defaults(old);
        assert!(new.contains("application/vnd.flatpak.ref=hearth-store-opens.desktop;"), "another store's place is taken");
        assert!(new.contains("application/vnd.appimage=my-own-thing.desktop;"), "the person's own choice stays");
        assert!(new.contains("application/x-iso9660-appimage=hearth-store-opens.desktop;"));
        assert!(new.contains("[Added Associations]\ntext/plain=gedit.desktop;"));
        let i_def = new.find("[Default Applications]").unwrap();
        let i_added = new.find("[Added Associations]").unwrap();
        let i_new = new.find("application/x-iso9660-appimage").unwrap();
        assert!(i_def < i_new && i_new < i_added, "new defaults go in the right group");
        assert_eq!(with_defaults(&new), new, "nothing changes the second time");
        assert!(with_defaults("").starts_with("[Default Applications]\n"));
    }
}
