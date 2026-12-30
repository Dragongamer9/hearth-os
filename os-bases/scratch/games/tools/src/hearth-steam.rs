//! hearth-steam: Steam, from Valve, for people who Get it in the Hearth Store (never built in, never installed by itself).
//!
//!   hearth-steam get          downloads Valve's launcher from Valve, checks it, and sets Steam up in your own folder
//!   hearth-steam run [...]    starts Steam (what its menu entry and the command `steam` do); Steam updates itself
//!   hearth-steam status       {"installed": true, "running": false, "ready": true, "missing": []}
//!   hearth-steam remove       takes Steam off; your games, saves and sign-in settings in its folder stay
//!   hearth-steam here         at each sign-in: a Steam that's in your folder already (from Hearth OS on Debian) gets its menu entry
//!                             and the command `steam`. Nothing is downloaded, and nothing of yours is replaced
//!   hearth-steam check        what this system needs for Steam, one line each; 0 when it's all there
//!
//! Hearth never signs in to Steam and never reads Steam's sign-in. Steam itself shows Valve's agreement.

use hearth_games_tools::{download, escape, progress, setting, write_whole};
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VERSIONS: &str = include_str!("../../versions.conf");
/// In Steam's folder and yours: never removed.
const YOURS: [&str; 6] = ["steamapps", "userdata", "config", "compatibilitytools.d", "music", "local.vdf"];

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/hearth".into()))
}

fn steam_dir() -> PathBuf {
    steam_in(&home())
}

/// Where Steam is in this folder, or where it goes. A PC that came from Hearth OS on Debian has it in ~/.steam/debian-installation (Debian's
/// own place for it), with the games and saves: that one is used, never a second one beside it. Debian's Steam goes by the links
/// ~/.steam/steam and ~/.steam/root, so another folder behind them would be a Steam without games there too. (The Store looks the same way:
/// hosts/hearth-ui/apps/store/src/steam.rs.)
fn steam_in(home: &Path) -> PathBuf {
    let usual = home.join(".local/share/Steam");
    let known = [home.join(".steam/debian-installation"), usual.clone()];
    let has = |p: &Path| p.join("steam.sh").is_file() || p.join("steamapps").is_dir();
    let links = [home.join(".steam/steam"), home.join(".steam/root")];
    let all: Vec<PathBuf> = links.iter().chain([&known[1], &known[0]]).filter(|p| has(p)).cloned().collect();
    let Some(p) = all.iter().find(|p| p.join("steam.sh").is_file()).or(all.first()) else { return usual };
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    // (by the name both systems know it by)
    known.into_iter().find(|k| real(k) == real(p)).unwrap_or_else(|| real(p))
}

/// What Steam and its games' box need, and whether each is here. Checked live, every time.
fn needs() -> Vec<(&'static str, bool)> {
    let box_works = ["/usr/bin/bwrap", "/bin/bwrap"].iter().find(|p| Path::new(p).exists()).is_some_and(|p| {
        Command::new(p)
            .args(["--unshare-user", "--unshare-pid", "--ro-bind", "/", "/", "--proc", "/proc", "/bin/true"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    });
    vec![
        ("32-bit programs", Path::new("/lib/ld-linux.so.2").exists() && Path::new("/usr/lib32/libc.so.6").exists()),
        (
            "32-bit OpenGL and Vulkan",
            Path::new("/usr/lib32/libGL.so.1").exists() && Path::new("/usr/lib32/libvulkan.so.1").exists(),
        ),
        (
            "bash",
            Command::new("/bin/bash")
                .arg("--version")
                .output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).starts_with("GNU bash")),
        ),
        ("the box games run in (bubblewrap, user namespaces)", box_works),
    ]
}

fn installed() -> bool {
    steam_dir().join("steam.sh").is_file()
}

/// Whether Steam is open now: the process whose number Steam itself keeps in ~/.steam/steam.pid is there, is this person's and
/// is Steam (the number may be somebody else's since).
fn running() -> bool {
    running_at(&home().join(".steam/steam.pid"), Path::new("/proc"), unsafe { libc::getuid() })
}

fn running_at(pid: &Path, proc: &Path, me: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(n) = std::fs::read_to_string(pid).ok().and_then(|t| t.trim().parse::<u32>().ok()) else { return false };
    let p = proc.join(n.to_string());
    std::fs::metadata(&p).is_ok_and(|m| m.uid() == me) && std::fs::read_to_string(p.join("comm")).is_ok_and(|c| c.trim().starts_with("steam"))
}

const OPEN: &str = "Steam is open. Close it (Steam › Exit), then try again.";

fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d)?;
    }
    match std::fs::symlink_metadata(at) {
        // a real folder or file of yours in the way stays
        Ok(m) if !m.file_type().is_symlink() => return Ok(()),
        Ok(_) => std::fs::remove_file(at)?,
        Err(_) => {}
    }
    symlink(to, at)
}

fn tar(archive: &Path, into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| format!("Steam couldn't be set up in your folder: {e}"))?;
    let s = Command::new("tar").arg("-xf").arg(archive).arg("-C").arg(into).arg("--no-same-owner").status();
    if s.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("Steam's download couldn't be unpacked (is the disk full?). Try again.".into())
    }
}

const ICON: &str = ".local/share/icons/hicolor/256x256/apps/steam.png";

/// Every file of this name in a folder and the ones in it, with its size.
fn find_all(dir: &Path, name: &str, into: &mut Vec<(u64, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.metadata() {
            Ok(m) if m.is_dir() => find_all(&e.path(), name, into),
            Ok(m) if m.is_file() && e.file_name().to_string_lossy() == name => into.push((m.len(), e.path())),
            _ => {}
        }
    }
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy() == name {
            return Some(p);
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if let Some(f) = find(&p, name) {
                return Some(f);
            }
        }
    }
    None
}

fn get() -> Result<(), String> {
    if unsafe { libc::getuid() } == 0 {
        return Err("Steam goes in your own folder: get it signed in as yourself, not as the administrator.".into());
    }
    if installed() && running() {
        return Err(OPEN.into());
    }
    let sha = std::env::var("HEARTH_STEAM_SHA256").ok().or_else(|| setting(VERSIONS, "steam.sha256")).unwrap_or_default();
    if sha.len() != 64 {
        return Err("This Hearth hasn't got the checksum of Valve's launcher yet, so it can't check the download. Update Hearth, then try again.".into());
    }
    let url = setting(VERSIONS, "steam.url").unwrap_or_default();
    let work = home().join(".cache/hearth/steam");
    std::fs::create_dir_all(&work).map_err(|e| format!("Steam couldn't be downloaded into your folder: {e}"))?;
    progress(5, "Downloading Steam's launcher from Valve");
    let file = work.join("steam-launcher.tar.gz");
    let size = setting(VERSIONS, "steam.size").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    download(&url, &file, &sha, "Steam", |here| {
        if size > 0 {
            let here = here.min(size);
            progress(5 + (35 * here / size) as u32, &format!("Downloading Steam's launcher from Valve · {} of {} MB", here / 1_000_000, size / 1_000_000));
        }
    })?;
    progress(40, "Unpacking");
    let un = work.join("unpacked");
    let _ = std::fs::remove_dir_all(&un);
    tar(&file, &un)?;
    let boot = find(&un, "bootstraplinux_ubuntu12_32.tar.xz").ok_or("Valve's launcher has changed: Hearth can't find Steam in it. Update Hearth, then try again.")?;
    let dir = steam_dir();
    progress(60, "Setting Steam up");
    // Unpacked beside it first, and steam.sh (what says Steam is here) goes in last, whole: a PC turned off or a full disk halfway
    // leaves "not installed", never a Steam that can't start.
    let new = work.join("steam");
    let _ = std::fs::remove_dir_all(&new);
    tar(&boot, &new)?;
    let start = new.join("steam.sh");
    if !start.is_file() {
        return Err("Valve's launcher has changed: Steam's own start (steam.sh) isn't in it. Update Hearth, then try again.".into());
    }
    let aside = work.join("steam.sh");
    let full = |e: std::io::Error| format!("Steam couldn't be set up in your folder (is the disk full?): {e}");
    std::fs::rename(&start, &aside).and_then(|_| std::fs::create_dir_all(&dir)).map_err(full)?;
    progress(75, "Setting Steam up");
    let put = Command::new("cp").arg("-a").arg(new.join(".")).arg(&dir).stdin(Stdio::null()).status();
    if !put.is_ok_and(|s| s.success()) {
        return Err("Steam couldn't be put in your folder (is the disk full?). Free some space up, then try again.".into());
    }
    std::fs::rename(&aside, dir.join("steam.sh")).map_err(full)?;
    let _ = std::fs::remove_dir_all(&new);
    // Where Steam and games look for it.
    let dot = home().join(".steam");
    let e = |e: std::io::Error| format!("Steam couldn't be set up in your folder: {e}");
    link(&dir, &dot.join("steam")).map_err(e)?;
    link(&dir, &dot.join("root")).map_err(e)?;
    // The Hearth built-in Proton in Steam's list too, as on Brackhorn (/usr/share/steam/compatibilitytools.d is Steam's own
    // place for the system's; nothing in Steam's settings is changed).
    link(Path::new(ME), &home().join(".local/bin/steam")).map_err(e)?;
    // (the launcher has its picture in several sizes, all of one name)
    let mut pictures = Vec::new();
    find_all(&un, "steam.png", &mut pictures);
    if let Some((_, p)) = pictures.into_iter().max() {
        let to = home().join(ICON);
        let _ = std::fs::create_dir_all(to.parent().unwrap());
        let _ = std::fs::copy(&p, &to);
    }
    write_whole(&home().join(ENTRY), &entry(&home())).map_err(e)?;
    let _ = std::fs::remove_dir_all(&un);
    let _ = std::fs::remove_file(&file);
    progress(100, "Steam is ready. It finishes updating itself the first time you open it.");
    Ok(())
}

const ME: &str = "/bin/hearth-steam";
const ENTRY: &str = ".local/share/applications/steam.desktop";

/// Steam's menu entry. It starts `steam`, not this program: the folder may be shared with Hearth OS on Debian, where this program isn't, and
/// an entry in your folder goes before Debian's own.
fn entry(home: &Path) -> String {
    let icon = home.join(ICON);
    let icon = if icon.is_file() { icon.display().to_string() } else { "steam".into() };
    format!("[Desktop Entry]\nType=Application\nName=Steam\nComment=Valve's game store and library\nExec=steam %U\nIcon={icon}\nCategories=Game;\nMimeType=x-scheme-handler/steam;x-scheme-handler/steamlink;\nStartupWMClass=steam\nPrefersNonDefaultGPU=true\n")
}

/// Steam came with your folder (from Hearth OS on Debian): the command, and a menu entry when there's none. What's there already stays as it
/// is: Debian's Steam makes its own entry there, which starts /usr/games/steam. That's this program on this system (parts.d/40-games.sh).
fn here(home: &Path) -> std::io::Result<()> {
    if !steam_in(home).join("steam.sh").is_file() {
        return Ok(());
    }
    let (command, menu) = (home.join(".local/bin/steam"), home.join(ENTRY));
    if std::fs::symlink_metadata(&command).is_err() {
        link(Path::new(ME), &command)?;
    }
    if std::fs::symlink_metadata(&menu).is_err() {
        write_whole(&menu, &entry(home))?;
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    if !installed() {
        return Err("Steam isn't on this PC yet: get it in the Hearth Store.".into());
    }
    let missing: Vec<&str> = needs().into_iter().filter(|(_, ok)| !ok).map(|(n, _)| n).collect();
    if !missing.is_empty() {
        eprintln!("hearth-steam: missing here: {} (Steam is started anyway)", missing.join(", "));
    }
    let mut c = Command::new(steam_dir().join("steam.sh"));
    c.args(args);
    for (k, v) in [("LANG", "en_US.UTF-8"), ("STEAMSCRIPT", "/bin/hearth-steam"), ("XDG_DATA_DIRS", "/usr/local/share:/usr/share")] {
        if std::env::var_os(k).is_none() {
            c.env(k, v);
        }
    }
    Err(format!("Steam couldn't be started: {}", c.exec()))
}

fn remove() -> Result<(), String> {
    let dir = steam_dir();
    // Steam closes first, on its own terms. While it's open nothing is taken away from under it.
    if installed() && running() {
        let _ = Command::new(dir.join("steam.sh")).arg("-shutdown").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|mut c| {
            for _ in 0..120 {
                if !running() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            let _ = c.kill();
            let _ = c.wait();
        });
        if running() {
            return Err(OPEN.into());
        }
    }
    // What says Steam is here goes first, so one that's half gone is never shown as installed.
    let _ = std::fs::remove_file(dir.join("steam.sh"));
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if YOURS.contains(&e.file_name().to_string_lossy().as_ref()) {
            continue;
        }
        let p = e.path();
        let r = if e.file_type().is_ok_and(|t| t.is_dir()) {
            std::fs::remove_dir_all(&p)
        } else {
            std::fs::remove_file(&p)
        };
        r.map_err(|x| format!("{} couldn't be removed: {x}", p.display()))?;
    }
    for f in [".local/share/applications/steam.desktop", ".local/bin/steam", ".steam/steam", ".steam/root"] {
        let p = home().join(f);
        let ours = !f.ends_with("steam") && !f.ends_with("root") || std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
        if ours {
            let _ = std::fs::remove_file(p);
        }
    }
    println!("Steam is off this PC. Your games and saves are still in {}.", dir.display());
    Ok(())
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    // Started by its name `steam` (~/.local/bin/steam): everything is for Steam.
    let as_steam = argv.first().and_then(|a| Path::new(a).file_name()).is_some_and(|n| n == "steam");
    let (word, rest) = if as_steam {
        ("run", &argv[1..])
    } else {
        (argv.get(1).map(String::as_str).unwrap_or(""), argv.get(2..).unwrap_or(&[]))
    };
    let r = match word {
        "get" => get(),
        "run" => run(rest),
        "here" => here(&home()).map_err(|e| format!("Steam's menu entry couldn't be made: {e}")),
        "remove" => remove(),
        "check" => {
            let n = needs();
            for (what, ok) in &n {
                println!("{} {what}", if *ok { "ok     " } else { "missing" });
            }
            std::process::exit(if n.iter().all(|(_, ok)| *ok) { 0 } else { 1 });
        }
        "status" => {
            let miss: Vec<String> = needs().into_iter().filter(|(_, ok)| !ok).map(|(n, _)| format!("\"{}\"", escape(n))).collect();
            println!("{{\"installed\": {}, \"running\": {}, \"ready\": {}, \"missing\": [{}]}}", installed(), running(), miss.is_empty(), miss.join(", "));
            Ok(())
        }
        _ => {
            println!("hearth-steam get | run [options] | here | status | check | remove");
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        if matches!(word, "get" | "remove") {
            println!("{{\"error\": \"{}\"}}", escape(&e));
        }
        eprintln!("hearth-steam: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_biggest_of_the_launchers_pictures_is_taken() {
        let d = std::env::temp_dir().join(format!("hearth-steam-icons-{}", std::process::id()));
        for (f, n) in [("icons/16", 10), ("icons/256", 900), ("icons/48", 90)] {
            std::fs::create_dir_all(d.join(f)).unwrap();
            std::fs::write(d.join(f).join("steam.png"), vec![0; n]).unwrap();
        }
        std::fs::write(d.join("icons/other.png"), [0; 5000]).unwrap();
        let mut v = Vec::new();
        super::find_all(&d, "steam.png", &mut v);
        assert_eq!(v.len(), 3);
        assert!(v.into_iter().max().unwrap().1.ends_with("256/steam.png"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn open_is_steams_own_process_only() {
        let d = std::env::temp_dir().join(format!("hearth-steam-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("proc/41")).unwrap();
        std::fs::create_dir_all(d.join("proc/42")).unwrap();
        std::fs::write(d.join("proc/41/comm"), "steam\n").unwrap();
        std::fs::write(d.join("proc/42/comm"), "bash\n").unwrap();
        let me = unsafe { libc::getuid() };
        let is = |text: &str, who: u32| {
            std::fs::write(d.join("steam.pid"), text).unwrap();
            running_at(&d.join("steam.pid"), &d.join("proc"), who)
        };
        assert!(is("41\n", me));
        assert!(!is("41\n", me + 1), "somebody else's");
        assert!(!is("42\n", me), "the number is another program's now");
        assert!(!is("43\n", me) && !is("", me) && !is("x", me));
        assert!(!running_at(&d.join("none"), &d.join("proc"), me));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A person's folder as Hearth OS on Debian leaves it: Steam in Debian's own place, with a game and a save.
    #[test]
    fn steam_from_debian_is_the_one_that_is_used() {
        let h = std::env::temp_dir().join(format!("hearth-steam-debian-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        let h = std::fs::canonicalize(&h).unwrap();
        let (deb, usual) = (h.join(".steam/debian-installation"), h.join(".local/share/Steam"));
        assert_eq!(steam_in(&h), usual, "no Steam yet: Valve's own place");
        here(&h).unwrap();
        assert!(!h.join(ENTRY).exists() && !h.join(".local/bin/steam").exists(), "no Steam, no entry");
        std::fs::create_dir_all(deb.join("steamapps")).unwrap();
        assert_eq!(steam_in(&h), deb, "its games are there: Steam goes where they are");
        std::fs::write(deb.join("steam.sh"), "").unwrap();
        for l in ["steam", "root"] {
            symlink(&deb, h.join(".steam").join(l)).unwrap();
        }
        assert_eq!(steam_in(&h), deb);
        here(&h).unwrap();
        let menu = std::fs::read_to_string(h.join(ENTRY)).unwrap();
        assert!(menu.contains("\nExec=steam %U\n"), "it has to start on Debian too: {menu}");
        assert_eq!(std::fs::read_link(h.join(".local/bin/steam")).unwrap(), Path::new(ME));
        assert_eq!(std::fs::read_link(h.join(".steam/steam")).unwrap(), deb, "Debian's links stay");
        // an empty folder left at Valve's place, or a second Steam there: the links say which one is used, as on Debian
        std::fs::create_dir_all(usual.join("steamapps")).unwrap();
        assert_eq!(steam_in(&h), deb);
        std::fs::write(usual.join("steam.sh"), "").unwrap();
        assert_eq!(steam_in(&h), deb);
        // what's yours isn't written over
        std::fs::write(h.join(ENTRY), "mine").unwrap();
        here(&h).unwrap();
        assert_eq!(std::fs::read_to_string(h.join(ENTRY)).unwrap(), "mine");
        std::fs::remove_dir_all(&h).unwrap();
    }

    #[test]
    fn a_link_never_replaces_your_own_folder() {
        let d = std::env::temp_dir().join(format!("hearth-steam-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("yours")).unwrap();
        link(Path::new("/x"), &d.join("yours")).unwrap();
        assert!(d.join("yours").is_dir());
        link(Path::new("/x"), &d.join("new")).unwrap();
        link(Path::new("/y"), &d.join("new")).unwrap();
        assert_eq!(std::fs::read_link(d.join("new")).unwrap(), Path::new("/y"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_valves_launcher_is_is_recorded_whole() {
        assert!(setting(VERSIONS, "steam.url").is_some_and(|u| u.starts_with("https://repo.steampowered.com/")));
        assert_eq!(setting(VERSIONS, "steam.sha256").map(|s| s.len()), Some(64));
        assert!(setting(VERSIONS, "steam.size").and_then(|s| s.parse::<u64>().ok()).is_some_and(|n| n > 1_000_000));
    }
}
