//! Windows' paths and the real ones. Your own folder (C:\Users\you) is the real one, and every drive has its letter; what programs put in Windows,
//! Program Files, ProgramData and AppData is in this program's own space, so no program can get in another's way or in the system's.

use std::{path::{Path, PathBuf}, sync::OnceLock};

pub struct Places { home: PathBuf, real_home: PathBuf, pub user: String, pub space: PathBuf, drives: Vec<(char, PathBuf)> }
static PLACES: OnceLock<Places> = OnceLock::new();

pub fn set_up(program: &Path) {
    let home = PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty()).unwrap_or_else(|| "/".into()));
    let space = std::env::var_os("BRACKHORN_SPACE").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share/brackhorn/windows").join(program.file_stem().unwrap_or_default()));
    for d in ["C/Windows/System32", "C/Windows/Temp", "C/Program Files/Common Files", "C/Program Files (x86)", "C/ProgramData", "AppData/Roaming", "AppData/Local/Temp", "AppData/LocalLow"] { let _ = std::fs::create_dir_all(space.join(d)); }
    crate::cmd::put_in(&space);
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let v: serde_json::Value = std::fs::read_to_string(config.join("hearth/drive-letters.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let drives = v["drives"].as_object().into_iter().flatten().filter_map(|(_, d)| Some((d["letter"].as_str()?.chars().next()?.to_ascii_uppercase(), PathBuf::from(d["path"].as_str().filter(|p| !p.is_empty())?)))).filter(|(l, p)| !matches!(l, 'C' | 'Z') && p.is_dir()).collect();
    let user = std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| home.file_name().map_or("you".into(), |n| n.to_string_lossy().into_owned()));
    let _ = PLACES.set(Places { real_home: std::fs::canonicalize(&home).unwrap_or(home.clone()), home, user, space: std::fs::canonicalize(&space).unwrap_or(space), drives });
}

pub fn places() -> &'static Places { PLACES.get().expect("set up at the start") }

impl Places {
    fn resolve(root: &Path, rest: &[&str]) -> PathBuf {
        let mut p = root.to_path_buf();
        for part in rest {
            let exact = p.join(part);
            p = if exact.symlink_metadata().is_ok() { exact } else {
                std::fs::read_dir(&p).ok().and_then(|d| d.flatten().find(|e| e.file_name().to_string_lossy().to_lowercase() == part.to_lowercase())).map_or(exact, |e| e.path())
            };
        }
        p
    }

    /// The whole Windows path of what a program said: "..\x", "\x", "D:x" and "C:/x" too.
    pub fn whole(&self, said: &str, here: &str) -> String {
        let said = said.strip_prefix("\\\\?\\").or_else(|| said.strip_prefix("\\\\.\\")).unwrap_or(said).replace('/', "\\");
        let b = said.as_bytes();
        let letter = b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic();
        let all = if letter && b.get(2) == Some(&b'\\') { said.clone() }
            else if letter { if here[..1].eq_ignore_ascii_case(&said[..1]) { format!("{here}\\{}", &said[2..]) } else { format!("{}\\{}", &said[..2], &said[2..]) } }
            else if said.starts_with('\\') { format!("{}{said}", &here[..2]) }
            else { format!("{here}\\{said}") };
        let mut out: Vec<&str> = Vec::new();
        for p in all[2..].split('\\') {
            // (Windows drops dots and blanks at the end of a name)
            match p { "" | "." => {} ".." => { out.pop(); } p => { let t = p.trim_end_matches(['.', ' ']); if !t.is_empty() { out.push(t); } } }
        }
        format!("{}:\\{}", all[..1].to_uppercase(), out.join("\\"))
    }

    pub fn real(&self, whole: &str) -> PathBuf {
        let rest: Vec<&str> = whole[3.min(whole.len())..].split('\\').filter(|s| !s.is_empty()).collect();
        let letter = whole.chars().next().unwrap_or('C');
        if letter == 'Z' { return Self::resolve(Path::new("/"), &rest) }
        if letter != 'C' {
            return self.drives.iter().find(|d| d.0 == letter).map_or_else(|| PathBuf::from("/nonexistent/no such drive"), |d| Self::resolve(&d.1, &rest));
        }
        let low: Vec<String> = rest.iter().map(|r| r.to_lowercase()).collect();
        let low: Vec<&str> = low.iter().map(String::as_str).collect();
        match low.as_slice() {
            ["users", me, more @ ..] if *me == self.user.to_lowercase() => if more.first() == Some(&"appdata") { Self::resolve(&self.space.join("AppData"), &rest[3..]) } else { Self::resolve(&self.home, &rest[2..]) },
            ["users", "public", ..] => { let p = self.space.join("Public"); let _ = std::fs::create_dir_all(&p); Self::resolve(&p, &rest[2..]) }
            ["users", ..] => Self::resolve(Path::new("/home"), &rest[1..]),
            _ => Self::resolve(&self.space.join("C"), &rest),
        }
    }

    pub fn show(&self, p: &Path) -> String {
        let under = |root: &Path, name: &str| p.strip_prefix(root).ok().map(|r| { let r = r.to_string_lossy().replace('/', "\\"); if r.is_empty() { name.to_string() } else { format!("{}\\{r}", name.trim_end_matches('\\')) } });
        let me = format!("C:\\Users\\{}", self.user);
        under(&self.space.join("C"), "C:\\").or_else(|| under(&self.space.join("AppData"), &format!("{me}\\AppData"))).or_else(|| under(&self.space.join("Public"), "C:\\Users\\Public"))
            .or_else(|| self.drives.iter().find_map(|(l, d)| under(d, &format!("{l}:\\"))))
            .or_else(|| under(&self.home, &me)).or_else(|| under(&self.real_home, &me))
            .or_else(|| under(Path::new("/"), "Z:\\")).unwrap_or_else(|| me)
    }

    /// Each drive's letter, as GetLogicalDrives counts them: A is 1, B is 2, C is 4.
    pub fn letters(&self) -> u32 { self.drives.iter().map(|d| 1 << (d.0 as u32 - 'A' as u32)).sum::<u32>() | 4 | 1 << 25 }
}

pub fn show(p: &Path) -> String { places().show(p) }
pub fn here() -> String { show(&std::env::current_dir().unwrap_or_else(|_| "/".into())) }
pub fn whole(said: &str) -> String { places().whole(said, &here()) }
pub fn real(said: &str) -> PathBuf {
    match said.trim_end_matches(':').rsplit(['\\', '/']).next().unwrap_or("").to_uppercase().as_str() {
        "NUL" => return "/dev/null".into(),
        "CON" | "CONIN$" | "CONOUT$" => return "/dev/tty".into(),
        _ => {}
    }
    places().real(&whole(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Places { Places { home: "/home/robin".into(), real_home: "/home/robin".into(), user: "robin".into(), space: "/home/robin/.local/share/brackhorn/windows/x".into(), drives: vec![('D', "/run/media/robin/D".into())] } }

    #[test]
    fn what_a_program_says_is_a_whole_path() {
        let p = p();
        for (said, whole) in [("a.txt", "C:\\x\\y\\a.txt"), ("..\\a", "C:\\x\\a"), ("\\a", "C:\\a"), ("c:/a//b/.", "C:\\a\\b"), ("D:a", "D:\\a"), ("C:a", "C:\\x\\y\\a"), ("\\\\?\\C:\\a", "C:\\a"), ("C:\\..\\..\\a. ", "C:\\a"), ("C:", "C:\\x\\y")] {
            assert_eq!(p.whole(said, "C:\\x\\y"), whole, "{said}");
        }
        assert_eq!(p.whole("a", "D:\\"), "D:\\a");
    }

    #[test]
    fn places_lead_there_and_back() {
        let p = p();
        for (w, r) in [("C:\\Users\\robin\\a", "/home/robin/a"), ("C:\\Windows\\x", "/home/robin/.local/share/brackhorn/windows/x/C/Windows/x"), ("C:\\Users\\robin\\AppData\\Roaming\\a", "/home/robin/.local/share/brackhorn/windows/x/AppData/Roaming/a"), ("D:\\a\\b", "/run/media/robin/D/a/b"), ("Z:\\no-such\\b", "/no-such/b"), ("C:\\", "/home/robin/.local/share/brackhorn/windows/x/C")] {
            assert_eq!(p.real(w), Path::new(r), "{w}");
            assert_eq!(p.show(Path::new(r)), w);
        }
        assert!(!p.real("Q:\\a").exists());
        assert_eq!(p.letters(), 4 | 8 | 1 << 25);
    }
}
