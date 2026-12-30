//! Directory listing, navigation and file operations.

use std::{
    cmp::Ordering,
    collections::HashMap,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{
    kind::{Kind, classify},
    thumbs::mtime_secs,
};

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: u64,
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Modified,
    Size,
    Type,
}

/// Compares names the way people expect: "file2" before "file10".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(*c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(*c);
                    bi.next();
                }
                let ord = na.trim_start_matches('0').len().cmp(&nb.trim_start_matches('0').len()).then(na.cmp(&nb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

pub fn list(dir: &Path, show_hidden: bool, sort: SortBy) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let hidden = name.starts_with('.');
        if hidden && !show_hidden {
            continue;
        }
        let path = entry.path();
        // Follow symlinks for type and size, but don't fail on broken ones.
        let meta = std::fs::metadata(&path).or_else(|_| entry.metadata());
        let Ok(meta) = meta else { continue };
        let is_dir = meta.is_dir();
        let executable = !is_dir && meta.permissions().mode() & 0o111 != 0;
        out.push(Entry {
            kind: classify(&path, is_dir, executable),
            path,
            name,
            is_dir,
            size: if is_dir { 0 } else { meta.len() },
            mtime: mtime_secs(&meta),
            hidden,
        });
    }
    out.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| match sort {
            SortBy::Name => natural_cmp(&a.name, &b.name),
            SortBy::Modified => b.mtime.cmp(&a.mtime),
            SortBy::Size => b.size.cmp(&a.size),
            SortBy::Type => a.kind.label().cmp(b.kind.label()).then_with(|| natural_cmp(&a.name, &b.name)),
        })
    });
    Ok(out)
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()))
}

/// XDG user directories (Desktop, Documents…) from `user-dirs.dirs`.
pub fn user_dirs() -> Vec<(String, PathBuf)> {
    let home = home();
    let text = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let mut found: HashMap<String, PathBuf> = HashMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim_matches('"').replace("$HOME", &home.to_string_lossy());
        found.insert(key.trim().to_string(), PathBuf::from(value));
    }
    let pick = |key: &str, fallback: &str| {
        found.get(key).cloned().unwrap_or_else(|| home.join(fallback))
    };
    [
        ("Desktop", pick("XDG_DESKTOP_DIR", "Desktop")),
        ("Documents", pick("XDG_DOCUMENTS_DIR", "Documents")),
        ("Downloads", pick("XDG_DOWNLOAD_DIR", "Downloads")),
        ("Pictures", pick("XDG_PICTURES_DIR", "Pictures")),
        ("Music", pick("XDG_MUSIC_DIR", "Music")),
        ("Videos", pick("XDG_VIDEOS_DIR", "Videos")),
    ]
    .into_iter()
    .filter(|(_, p)| p.is_dir() && *p != home)
    .map(|(n, p)| (n.to_string(), p))
    .collect()
}

/// Removable and extra drives mounted under the usual places.
pub fn drives() -> Vec<(String, PathBuf)> {
    let text = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(_dev), Some(mount)) = (parts.next(), parts.next()) else { continue };
        let mount = mount.replace("\\040", " ");
        if mount.starts_with(&format!("/run/media/{user}/")) || mount.starts_with("/media/") || mount.starts_with("/mnt/") {
            let name = Path::new(&mount)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| mount.clone());
            out.push((name, PathBuf::from(mount)));
        }
    }
    out
}

pub fn trash_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
        .join("Trash")
}

/// Moves `path` to the freedesktop trash (restorable by any desktop).
pub fn trash(path: &Path) -> std::io::Result<()> {
    let trash = trash_dir();
    let files = trash.join("files");
    let info = trash.join("info");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut target = name.clone();
    let mut n = 1;
    while files.join(&target).exists() || info.join(format!("{target}.trashinfo")).exists() {
        n += 1;
        target = format!("{name}.{n}");
    }
    let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    std::fs::write(
        info.join(format!("{target}.trashinfo")),
        format!("[Trash Info]\nPath={}\nDeletionDate={stamp}\n", path.display()),
    )?;
    if std::fs::rename(path, files.join(&target)).is_err() {
        // Different filesystem: copy then delete.
        copy_recursive(path, &files.join(&target))?;
        remove_recursive(path)?;
    }
    Ok(())
}

// Open each container without following symlinks, and retain directory handles while
// deleting. Linux /proc/self/fd paths keep operations anchored even if a container
// is renamed or replaced after validation. remove_dir_all does not follow symlinks.
fn trash_handles(root: &Path) -> std::io::Result<(std::fs::File, std::fs::File, std::fs::File)> {
    use std::os::unix::fs::OpenOptionsExt;
    fn directory(path: &Path) -> std::io::Result<std::fs::File> {
        // Linux O_DIRECTORY | O_NOFOLLOW (Files is a Linux/Wayland application).
        std::fs::OpenOptions::new().read(true).custom_flags(0x10000 | 0x20000).open(path)
    }
    let root = directory(root)?;
    let files = directory(&fd_path(&root).join("files"))?;
    let info = directory(&fd_path(&root).join("info"))?;
    Ok((root, files, info))
}

fn fd_path(file: &std::fs::File) -> PathBuf {
    use std::os::fd::AsRawFd;
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

/// Snapshot every top-level item, including hidden entries and dangling links.
pub fn trash_items(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let (_root, files, _info) = trash_handles(root)?;
    std::fs::read_dir(fd_path(&files))?
        .map(|entry| entry.map(|entry| root.join("files").join(entry.file_name())))
        .collect()
}

/// Permanently remove one top-level trash item and its matching metadata.
/// Never canonicalize an item: a symlink in Trash must be unlinked, not followed.
pub fn delete_trash_item(root: &Path, path: &Path) -> std::io::Result<()> {
    let name = path.file_name().filter(|_| path.parent() == Some(root.join("files").as_path()))
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a top-level trash item"))?;
    // Reject lexical aliases such as files/sub/../item, as well as roots themselves.
    if path != root.join("files").join(name) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid trash path"));
    }
    let (_root, files, info) = trash_handles(root)?;
    remove_recursive(&fd_path(&files).join(name))?;
    let mut metadata = name.to_os_string();
    metadata.push(".trashinfo");
    match std::fs::remove_file(fd_path(&info).join(metadata)) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn remove_recursive(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

pub fn copy_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(from)?;
        std::os::unix::fs::symlink(target, to)?;
    } else if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)?.flatten() {
            copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// A free name in `dir` based on `name` ("file (2).txt" style).
pub fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

/// Create exactly the entered name, without overwriting or silently renaming it.
pub fn create_folder(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    let name = text.trim();
    if name.is_empty() || matches!(name, "." | "..") || name.contains('/') || name.contains('\0') {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Enter a valid folder name"));
    }
    let path = dir.join(name);
    std::fs::create_dir(&path)?;
    Ok(path)
}

/// Copies or moves `paths` into `dest` on a background thread.
pub fn paste(paths: Vec<PathBuf>, dest: PathBuf, cut: bool, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    std::thread::spawn(move || {
        let mut result = Ok(());
        for p in &paths {
            let Some(name) = p.file_name() else { continue };
            if p.parent() == Some(dest.as_path()) && cut {
                continue;
            }
            let target = unique_name(&dest, &name.to_string_lossy());
            let r = if cut {
                std::fs::rename(p, &target).or_else(|_| copy_recursive(p, &target).and_then(|_| remove_recursive(p)))
            } else {
                copy_recursive(p, &target)
            };
            if let Err(e) = r {
                result = Err(format!("{}: {e}", p.display()));
                break;
            }
        }
        done(result);
    });
}

// ---- default applications ---------------------------------------------------

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub mimes: Vec<String>,
}

fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share")),
    ];
    dirs.extend(
        std::env::var("XDG_DATA_DIRS")
            .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    );
    for extra in [home().join(".local/share/flatpak/exports/share"), PathBuf::from("/var/lib/flatpak/exports/share")] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs
}

pub fn load_apps() -> Vec<AppEntry> {
    let mut seen = HashMap::new();
    let mut out = Vec::new();
    for dir in data_dirs() {
        let Ok(read) = std::fs::read_dir(dir.join("applications")) else { continue };
        for e in read.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("desktop") {
                continue;
            }
            let id = e.file_name().to_string_lossy().into_owned();
            if seen.insert(id.clone(), ()).is_some() {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let mut in_entry = false;
            let (mut name, mut exec, mut mimes, mut nodisplay) = (None, None, Vec::new(), false);
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    in_entry = line == "[Desktop Entry]";
                    continue;
                }
                if !in_entry {
                    continue;
                }
                if let Some(v) = line.strip_prefix("Name=") {
                    name = Some(v.to_string());
                } else if let Some(v) = line.strip_prefix("Exec=") {
                    exec = Some(v.to_string());
                } else if let Some(v) = line.strip_prefix("MimeType=") {
                    mimes = v.split(';').filter(|s| !s.is_empty()).map(String::from).collect();
                } else if line == "NoDisplay=true" {
                    nodisplay = true;
                }
            }
            if let (Some(name), Some(exec)) = (name, exec)
                && (!mimes.is_empty() || !nodisplay)
            {
                out.push(AppEntry { id, name, exec, mimes });
            }
        }
    }
    out
}

/// Handlers from the given sections of every `mimeapps.list`, highest priority
/// first. Within a file, earlier sections outrank later ones wherever they sit.
fn associations(sections: &[&str]) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    let mut files = vec![config.join("mimeapps.list")];
    for d in data_dirs() {
        files.push(d.join("applications/mimeapps.list"));
    }
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for wanted in sections {
            let mut section = String::new();
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    section = line.to_string();
                    continue;
                }
                if section != *wanted {
                    continue;
                }
                if let Some((mime, apps)) = line.split_once('=') {
                    let entry = map.entry(mime.trim().to_string()).or_default();
                    for a in apps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                        if !entry.iter().any(|x| x == a) {
                            entry.push(a.to_string());
                        }
                    }
                }
            }
        }
    }
    map
}

/// The app explicitly set as default for `mime`, as Settings > Default apps
/// writes it. Associations other programs merely add don't count.
pub fn chosen_default(apps: &[AppEntry], mime: &str) -> Option<AppEntry> {
    let defaults = associations(&["[Default Applications]"]);
    let wildcard = format!("{}/*", mime.split('/').next().unwrap_or(""));
    [mime, wildcard.as_str()]
        .into_iter()
        .flat_map(|key| defaults.get(key).into_iter().flatten())
        .find_map(|id| apps.iter().find(|a| &a.id == id).cloned())
}

/// Apps that can open `mime`, the user's default first.
pub fn apps_for(apps: &[AppEntry], mime: &str) -> Vec<AppEntry> {
    let defaults = associations(&["[Default Applications]", "[Added Associations]"]);
    let family = mime.split('/').next().unwrap_or("");
    let wildcard = format!("{family}/*");
    let mut out: Vec<AppEntry> = Vec::new();
    for key in [mime, wildcard.as_str()] {
        for id in defaults.get(key).into_iter().flatten() {
            if let Some(a) = apps.iter().find(|a| &a.id == id)
                && !out.iter().any(|x| x.id == a.id)
            {
                out.push(a.clone());
            }
        }
    }
    for a in apps {
        let handles = a
            .mimes
            .iter()
            .any(|m| m == mime || (mime.ends_with("/*") && m.starts_with(&mime[..mime.len() - 1])));
        if handles && !out.iter().any(|x| x.id == a.id) {
            out.push(a.clone());
        }
    }
    out
}

/// Launches `app` on `path`, substituting desktop-entry field codes.
pub fn launch(app: &AppEntry, path: &Path) {
    let file = shell_quote(&path.to_string_lossy());
    let uri = shell_quote(&format!("file://{}", path.display()));
    let mut used = false;
    let mut cmd = String::new();
    let mut chars = app.exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('f' | 'F') => {
                    cmd.push_str(&file);
                    used = true;
                }
                Some('u' | 'U') => {
                    cmd.push_str(&uri);
                    used = true;
                }
                Some('%') => cmd.push('%'),
                _ => {}
            }
        } else {
            cmd.push(c);
        }
    }
    if !used {
        cmd.push(' ');
        cmd.push_str(&file);
    }
    spawn(&cmd);
}

pub fn spawn(cmd: &str) {
    use std::os::unix::process::CommandExt;
    if let Ok(mut child) = Command::new("/bin/sh")
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
    {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod trash_tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink, sync::atomic::{AtomicU64, Ordering}};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("lumen-disposable-trash-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&root).unwrap();
            fs::create_dir(root.join("files")).unwrap();
            fs::create_dir(root.join("info")).unwrap();
            Self(root)
        }
        fn item(&self, name: &str) -> PathBuf { self.0.join("files").join(name) }
        fn info(&self, name: &str) -> PathBuf { self.0.join("info").join(format!("{name}.trashinfo")) }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
    }

    #[test]
    fn folder_creation_uses_entered_name_and_refuses_collisions() {
        let fixture = Fixture::new();
        let dir = fixture.0.join("files");
        let path = create_folder(&dir, "  My folder  ").unwrap();
        assert_eq!(path, dir.join("My folder"));
        assert!(path.is_dir());
        fs::write(path.join("keep"), "contents").unwrap();
        assert_eq!(create_folder(&dir, "My folder").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(path.join("keep")).unwrap(), "contents");
        assert!(!dir.join("My folder (2)").exists());
    }

    #[test]
    fn folder_creation_rejects_empty_and_non_child_names() {
        let fixture = Fixture::new();
        let dir = fixture.0.join("files");
        for name in ["", "   ", ".", "..", "../escape", "/absolute", "nested/folder", "bad\0name"] {
            assert_eq!(create_folder(&dir, name).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
        }
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn new_folder_draft_is_visible_without_creating_it() {
        let fixture = Fixture::new();
        let dir = fixture.0.join("files");
        let mut edit = crate::ui::Edit::new_folder(&dir);
        let draft = edit.pending_folder().unwrap();
        assert!(draft.is_dir);
        assert_eq!(draft.kind, Kind::Folder);
        assert_eq!(draft.name, "New folder");
        assert!(edit.select_all);
        assert!(!draft.path.exists());
        edit.text = "Renamed folder".into();
        assert_eq!(edit.pending_folder().unwrap().path, draft.path);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let created = create_folder(&dir, &edit.text).unwrap();
        assert_eq!(created, dir.join("Renamed folder"));
        assert!(!draft.path.exists());
        let next = crate::ui::Edit::new_folder(&dir);
        let default = create_folder(&dir, &next.text).unwrap();
        assert_eq!(default, dir.join("New folder"));
        let another = crate::ui::Edit::new_folder(&dir);
        assert_eq!(another.text, "New folder (2)");
        assert!(!another.pending_folder().unwrap().path.exists());
    }

    #[test]
    fn selected_delete_removes_only_item_and_matching_metadata() {
        let f = Fixture::new();
        for name in ["selected", "keep"] {
            fs::write(f.item(name), name).unwrap();
            fs::write(f.info(name), "metadata").unwrap();
        }
        delete_trash_item(&f.0, &f.item("selected")).unwrap();
        assert!(!f.item("selected").exists());
        assert!(!f.info("selected").exists());
        assert!(f.item("keep").exists());
        assert!(f.info("keep").exists());
    }

    #[test]
    fn empty_snapshot_includes_hidden_and_dangling_links_but_not_later_arrivals() {
        let f = Fixture::new();
        fs::write(f.item(".hidden"), "hidden").unwrap();
        symlink("missing", f.item("broken")).unwrap();
        let paths = trash_items(&f.0).unwrap();
        assert_eq!(paths.len(), 2);
        fs::write(f.item("later"), "keep").unwrap();
        for path in paths { delete_trash_item(&f.0, &path).unwrap(); }
        assert_eq!(trash_items(&f.0).unwrap(), vec![f.item("later")]);
    }

    #[test]
    fn directory_and_metadata_symlinks_never_delete_their_targets() {
        let f = Fixture::new();
        let outside = f.0.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep"), "safe").unwrap();
        symlink(&outside, f.item("link")).unwrap();
        symlink(outside.join("keep"), f.info("link")).unwrap();
        delete_trash_item(&f.0, &f.item("link")).unwrap();
        fs::create_dir(f.item("folder")).unwrap();
        symlink(&outside, f.item("folder/nested")).unwrap();
        delete_trash_item(&f.0, &f.item("folder")).unwrap();
        assert_eq!(fs::read_to_string(outside.join("keep")).unwrap(), "safe");
    }

    #[test]
    fn rejects_non_top_level_paths_without_deleting_anything() {
        let f = Fixture::new();
        fs::create_dir(f.item("folder")).unwrap();
        fs::write(f.item("folder/keep"), "safe").unwrap();
        for path in [f.0.clone(), f.item(""), f.item("folder/keep"), f.item("folder/../folder")] {
            assert!(delete_trash_item(&f.0, &path).is_err());
        }
        assert!(f.item("folder/keep").exists());
    }

    #[test]
    fn rejects_symlinked_trash_containers() {
        for container in ["files", "info"] {
            let f = Fixture::new();
            fs::write(f.item("keep"), "safe").unwrap();
            fs::rename(f.0.join(container), f.0.join("real")).unwrap();
            symlink(f.0.join("real"), f.0.join(container)).unwrap();
            assert!(delete_trash_item(&f.0, &f.item("keep")).is_err());
            assert!(trash_items(&f.0).is_err());
            assert!(f.item("keep").exists());
        }
        let f = Fixture::new();
        symlink(&f.0, f.0.join("alias")).unwrap();
        assert!(trash_items(&f.0.join("alias")).is_err());
    }

    #[test]
    fn failed_removal_preserves_metadata() {
        let f = Fixture::new();
        fs::write(f.info("missing"), "keep").unwrap();
        assert!(delete_trash_item(&f.0, &f.item("missing")).is_err());
        assert!(f.info("missing").exists());
    }
}
