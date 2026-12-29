//! Where choices are kept: /etc (hearth-init keeps its changes on the data partition) and /var/lib/hearth/system. Written to a new file, put on the disk, then swapped in; the one
//! before stays as .bak. Tests use a folder of their own (HEARTH_SYS_ROOT stands in for /).

use std::io::Write;
use std::path::{Path, PathBuf};

pub const DIR: &str = "/var/lib/hearth/system";

/// A path in the system (under HEARTH_SYS_ROOT in tests).
pub fn at(path: &str) -> PathBuf {
    match std::env::var_os("HEARTH_SYS_ROOT") {
        Some(r) if cfg!(test) || cfg!(debug_assertions) => PathBuf::from(r).join(path.trim_start_matches('/')),
        _ => PathBuf::from(path),
    }
}

/// Where a choice is kept: what other programs read in /etc is there (one place, which the installer writes too), the rest
/// in DIR.
pub fn file(name: &str) -> PathBuf {
    at(if ETC.contains(&name) { "/etc" } else { DIR }).join(name)
}
const ETC: [&str; 5] = ["localtime", "hostname", "locale.conf", "vconsole.conf", "machine-info"];

pub fn write(path: &Path, text: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = path.parent().ok_or("no folder")?;
    let say = |e: std::io::Error| format!("couldn't save {}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(say)?;
    let was = std::fs::read_to_string(path).unwrap_or_default();
    let tmp = path.with_extension("hearth-new");
    {
        let mut f = std::fs::File::create(&tmp).map_err(say)?;
        f.write_all(text.as_bytes()).map_err(say)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o644)).map_err(say)?;
        f.sync_all().map_err(say)?;
    }
    if path.is_file() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        let _ = std::fs::copy(path, PathBuf::from(bak));
    }
    std::fs::rename(&tmp, path).map_err(say)?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    if let Some(how) = changed(&was, text) {
        hearth_log::event(hearth_log::Event::new("hearth-sys", hearth_log::Level::Info, &format!("a setting is saved: {}", path.display())).ended(&how));
    }
    Ok(())
}

/// What's different, for the log: the lines that went and the ones that came, a few of each. None: nothing is.
fn changed(was: &str, now: &str) -> Option<String> {
    let only = |a: &str, b: &str| {
        let v: Vec<&str> = a.lines().map(str::trim).filter(|l| l.len() > 1 && !b.lines().any(|x| x.trim() == *l)).collect();
        match v.len() {
            0 => "nothing".to_string(),
            1..=4 => v.join(", "),
            n => format!("{} and {} more", v[..4].join(", "), n - 4),
        }
    };
    (was != now).then(|| format!("was {}, now {}", only(was, now), only(now, was)))
}

#[cfg(test)]
mod changes {
    #[test]
    fn a_change_is_said_with_what_it_was() {
        assert_eq!(super::changed("LANG=a\nLC_TIME=b\n", "LANG=c\nLC_TIME=b\n").unwrap(), "was LANG=a, now LANG=c");
        assert_eq!(super::changed("", "balanced\n").unwrap(), "was nothing, now balanced");
        assert_eq!(super::changed("x", "x"), None);
    }
}

/// A file's text: from its .bak when it's gone or `good` says it's damaged. Ok(None): there's none at all, so defaults
/// are right. Err: there's one and neither it nor its .bak can be used, so nothing may be saved over it.
pub fn read_checked(path: &Path, good: impl Fn(&str) -> bool) -> Result<Option<String>, String> {
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    let bak = PathBuf::from(bak);
    let mut there = false;
    for p in [path, bak.as_path()] {
        match std::fs::read_to_string(p) {
            Ok(t) if good(&t) => return Ok(Some(t)),
            Ok(_) => there = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => there = true,
        }
    }
    if there {
        Err(format!("{} can't be read (it's left as it is)", path.display()))
    } else {
        Ok(None)
    }
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// KEY=value lines (quotes taken off).
pub fn pairs(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches(|c| c == '"' || c == '\'').to_string()))
        .collect()
}

/// The pairs with these changed (an empty value takes one out); lines for other keys are kept.
pub fn with(text: &str, changes: &[(&str, &str)]) -> String {
    let mut all = pairs(text);
    for (k, v) in changes {
        all.retain(|(a, _)| a != k);
        if !v.is_empty() {
            all.push((k.to_string(), v.to_string()));
        }
    }
    all.iter().map(|(k, v)| if v.contains(' ') { format!("{k}=\"{v}\"\n") } else { format!("{k}={v}\n") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_comes_back_and_is_never_replaced() {
        let d = std::env::temp_dir().join(format!("hearth-sys-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("a.json");
        let good = |t: &str| t.starts_with("ok");
        assert_eq!(read_checked(&f, good), Ok(None));
        write(&f, "ok 1").unwrap();
        write(&f, "ok 2").unwrap();
        assert_eq!(read_checked(&f, good).unwrap().unwrap(), "ok 2");
        std::fs::write(&f, "\0\0").unwrap();
        assert_eq!(read_checked(&f, good).unwrap().unwrap(), "ok 1", "the one before");
        std::fs::write(d.join("a.json.bak"), "").unwrap();
        assert!(read_checked(&f, good).is_err(), "both damaged: said, not replaced by defaults");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn pairs_change_one_and_keep_the_rest() {
        let t = with("# note\nLANG=en_US.UTF-8\nLC_TIME='en_GB.UTF-8'\n", &[("LANG", "es_US.UTF-8"), ("PRETTY", "My PC")]);
        assert_eq!(t, "LC_TIME=en_GB.UTF-8\nLANG=es_US.UTF-8\nPRETTY=\"My PC\"\n");
        assert_eq!(with("A=1\nB=2\n", &[("A", "")]), "B=2\n");
    }
}
