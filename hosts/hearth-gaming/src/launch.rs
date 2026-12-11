//! Playing a game with its mods, the same way from every door: Hearth Mods' Play modded, Game Mode's Mods screens
//! (through the worker), and the Steam shortcuts "Add to Steam" makes (`hearth-mods --play-modded <game>`,
//! `--run-mo2 <instance>`, `--organizer <instance> run`).
//!
//! - A game with a Hearth Mod Organizer instance: the organizer lays the mods over the game while it runs (vfs::run).
//! - Otherwise (Hearth Mods' own list: the mods are already in the game's folder): the game's script extender when
//!   it's there (skse64_loader.exe for Skyrim SE...), else the game itself through Hearth (`nimbus --play-now`, the
//!   library's Play). Asking Steam to start the game (1.0) only ever started its own launcher, never the extender.
//! - Windows programs run with Proton through hearth-proton-run (Hearth OS's offline launcher, hearth-core
//!   proton_run.rs: no download, no Steam Runtime, Proton's own downloads off; umu-run only where it isn't installed),
//!   in the game's own Steam prefix, with the Proton that prefix was made with, and Steam's app id so Steam games
//!   (Steam DRM) find the running Steam client.
//!
//! Every step goes to Hearth's log (bridge.log, which Send logs includes) and to mods/logs/launch.log with the
//! program's own output; Proton's log of the last modded start is mods/logs/steam-<app>.log (PROTON_LOG). Send logs
//! has both (hearth-core logs.rs).

use crate::games::GameEntry;
use crate::util;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn logs_dir() -> PathBuf { util::data_dir().join("mods").join("logs") }
pub fn log_file() -> PathBuf { logs_dir().join("launch.log") }

/// One step: Hearth's log and the launch log.
pub fn log(line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(logs_dir());
    let f = log_file();
    if std::fs::metadata(&f).map(|m| m.len() > 2_000_000).unwrap_or(false) { let _ = std::fs::rename(&f, logs_dir().join("launch.log.old")); }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = file.write_all(format!("{} {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), line).as_bytes());
    }
    #[cfg(target_os = "linux")]
    hearth_core::bridge::log(&format!("hearth mods: {line}"));
}

/// The last lines of the launch log (what a failed start says).
pub fn log_tail(n: usize) -> String {
    let t = std::fs::read_to_string(log_file()).unwrap_or_default();
    let lines: Vec<&str> = t.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

fn on_path(cmd: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(cmd)).find(|f| f.is_file()))
}

/// What starts Windows programs with Proton: hearth-proton-run (Hearth OS: offline, without Steam), else where it
/// isn't installed, the system's umu-run, else Hearth's own umu-run (downloaded the first time).
pub fn proton_runner() -> Result<String, String> {
    if let Some(p) = offline_runner() { return Ok(p); }
    if let Some(p) = on_path("umu-run") { return Ok(p.to_string_lossy().to_string()); }
    own_umu()
}
#[cfg(target_os = "linux")]
fn offline_runner() -> Option<String> { hearth_core::proton_run::offline() }
#[cfg(not(target_os = "linux"))]
fn offline_runner() -> Option<String> { None }
#[cfg(target_os = "linux")]
fn own_umu() -> Result<String, String> {
    hearth_core::tools::ensure(&hearth_core::tools::UMU).map_err(|e| format!("umu-launcher (which runs Windows programs with Proton) isn't here and couldn't be fetched: {e}"))
}
#[cfg(not(target_os = "linux"))]
fn own_umu() -> Result<String, String> { Err("Windows programs can't be started from here.".into()) }

/// Steam's folder and its libraries (for a Windows program run in a game's prefix: the Mod Manager's conversions).
pub fn steam_folders() -> (Option<PathBuf>, Vec<PathBuf>) { steam_dirs() }

/// Steam's folder and its libraries.
#[cfg(target_os = "linux")]
fn steam_dirs() -> (Option<PathBuf>, Vec<PathBuf>) {
    let s = native_steam_dir(&util::home()).or_else(|| hearth_core::steam::steam_path(&util::home()));
    let libs = s.as_deref().map(hearth_core::steam::libraries).unwrap_or_default();
    (s, libs)
}
#[cfg(not(target_os = "linux"))]
fn steam_dirs() -> (Option<PathBuf>, Vec<PathBuf>) { (None, Vec::new()) }

// ------------------------------------------------------------------ the Steam a modded game can reach
//
// A Steam game (Skyrim SE...) started with Proton from here only starts when it can reach a running Steam client
// (Steam DRM): the regular Steam, never the Flathub one, whose sandbox a program started outside it can't reach.
// Hearth used the most recently used Steam folder, so on a PC with both (Nvidia PC, Tuxborn, 1.6) the Proton and
// the Steam it looked at were the Flatpak's, Steam often wasn't running at all, and SKSE was gone 3 s after Play,
// with nothing said. Now: the regular Steam's folder and Proton, that Steam started hidden when it isn't running,
// and when only the Flatpak's is open, Play says what to do instead of failing silently.

/// The regular (not Flatpak) Steam's folder, when it's on this PC.
pub fn native_steam_dir(home: &Path) -> Option<PathBuf> {
    for d in [home.join(".local/share/Steam"), home.join(".steam/steam"), home.join(".steam/debian-installation")] {
        let real = std::fs::canonicalize(&d).unwrap_or(d.clone());
        if real.to_string_lossy().contains("/.var/app/") { continue; }
        if real.join("steamapps").is_dir() || real.join("ubuntu12_32").is_dir() { return Some(real); }
    }
    None
}

/// Which Steam a process is: "native" (the regular Steam client), "flatpak" (the Flathub one) or neither. From its
/// /proc cgroup, argv[0] and comm (pure, for the tests).
pub fn steam_process_kind(cgroup: &str, argv0: &str, comm: &str) -> Option<&'static str> {
    let is_client = comm.trim() == "steam" || argv0.ends_with("ubuntu12_32/steam");
    if !is_client { return None; }
    if cgroup.contains("flatpak") || argv0.starts_with("/app/") || argv0.contains("/.var/app/") { return Some("flatpak"); }
    Some("native")
}

/// The Steam clients running now: (regular, Flatpak).
pub fn steam_clients() -> (bool, bool) {
    let (mut native, mut flatpak) = (false, false);
    let Ok(rd) = std::fs::read_dir("/proc") else { return (false, false) };
    for e in rd.flatten() {
        if !e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()) { continue; }
        let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        let cmd = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
        let argv0 = String::from_utf8_lossy(cmd.split(|c| *c == 0).next().unwrap_or(&[])).to_string();
        let cg = std::fs::read_to_string(e.path().join("cgroup")).unwrap_or_default();
        match steam_process_kind(&cg, &argv0, &comm) { Some("native") => native = true, Some("flatpak") => flatpak = true, _ => {} }
    }
    (native, flatpak)
}

/// What to do before a Steam game starts with Proton (pure, for the tests): "go" (the regular Steam is running),
/// "start" (start it hidden), or why it can't start.
pub fn steam_plan(native_running: bool, flatpak_running: bool, native_installed: bool) -> Result<&'static str, String> {
    if native_running { return Ok("go"); }
    if flatpak_running {
        return Err("Steam is open as its Flatpak version, which a modded game can't reach. Close Steam (Steam › Exit), then press Play again: Hearth opens the regular Steam for you.".into());
    }
    if native_installed { return Ok("start"); }
    Err("This game needs Steam running, and only the Flatpak Steam is on this PC, which a modded game can't reach. Open the regular Steam once (it's part of Hearth OS) and sign in, then press Play again.".into())
}

/// Makes sure the regular Steam is running before a Steam game starts with Proton: starts it hidden (-silent) and
/// waits for it (up to 90 s). Err says what to do.
pub fn ensure_reachable_steam(title: &str) -> Result<(), String> {
    let home = util::home();
    let (native, flatpak) = steam_clients();
    let installed = native_steam_dir(&home).is_some() && on_path("steam").is_some();
    match steam_plan(native, flatpak, installed) {
        Ok("go") => { log(&format!("{title}: Steam is running (the regular Steam, which the game can reach)")); Ok(()) }
        Ok(_) => {
            log(&format!("{title}: Steam isn't running: starting the regular Steam hidden (steam -silent) and waiting for it"));
            let steam = on_path("steam").unwrap_or_else(|| PathBuf::from("steam"));
            std::process::Command::new(steam).arg("-silent").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .env_remove("LD_LIBRARY_PATH").spawn().map_err(|e| { let m = format!("Couldn't start Steam ({e})."); log(&format!("{title}: {m}")); m })?;
            let t0 = std::time::Instant::now();
            while t0.elapsed().as_secs() < 90 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if steam_clients().0 {
                    // Signed in and ready to answer the game (its first seconds are updates and the sign-in).
                    std::thread::sleep(std::time::Duration::from_secs(8));
                    log(&format!("{title}: Steam is up after {}s", t0.elapsed().as_secs()));
                    return Ok(());
                }
            }
            let m = "Steam didn't start within 90 seconds. Open Steam, check it's signed in, then press Play again.".to_string();
            log(&format!("{title}: {m}"));
            Err(m)
        }
        Err(m) => { log(&format!("{title}: {m}")); Err(m) }
    }
}

/// Proton's version from a prefix's own note ("10.0-100" in compatdata/<app>/version) → "10.0"; a GE-Proton's
/// note is its whole name ("GE-Proton11-3").
pub fn prefix_proton(compat: &Path) -> Option<String> {
    let v = std::fs::read_to_string(compat.join("version")).ok()?;
    let v = v.trim();
    if v.is_empty() { return None; }
    if v.starts_with("experimental") { return Some("Experimental".into()); }
    if v.starts_with("GE-Proton") { return Some(v.split_whitespace().next().unwrap_or(v).to_string()); }
    Some(v.split(['-', ' ']).next().unwrap_or(v).to_string())
}

/// Hearth's note of the Proton it starts one of its own prefixes with (a Wabbajack list's, an organizer instance's).
const PROTON_NOTE: &str = "hearth-proton.txt";

/// A prefix Hearth made (not one of Steam's compatdata folders, whose Proton Steam chooses).
pub fn hearths_own_prefix(compat: &Path) -> bool { !compat.to_string_lossy().replace('\\', "/").contains("/steamapps/compatdata/") }

/// The Proton to use (PROTONPATH), first that applies:
/// 1. $HEARTH_PROTON;
/// 2. for Hearth's own prefixes, the Proton Hearth used last for it (hearth-proton.txt), so it's never switched;
/// 3. the Proton the prefix was made with (compatdata/<app>/version): the same Steam Proton, the same GE-Proton, or
///    Proton - Experimental for a Valve-made prefix with no matching numbered Proton (as before 1.7);
/// 4. the Proton detector (hearth-core proton_pick, the same as Hearth Games and Windows apps): the Proton the game
///    last worked with, Hearth's table, the GE-Proton built into Hearth OS (offline), Valve's newest;
/// 5. the newest Valve Proton in Steam's libraries; else "GE-Proton" (hearth-proton-run: the newest GE-Proton on this
///    device, never a download).
pub fn proton_for(compat: Option<&Path>, libraries: &[PathBuf]) -> String { proton_for_game(compat, libraries, None) }

pub fn proton_for_game(compat: Option<&Path>, libraries: &[PathBuf], app: Option<u64>) -> String {
    if let Some(p) = std::env::var("HEARTH_PROTON").ok().filter(|p| !p.is_empty()) { return p; }
    if let Some(c) = compat.filter(|c| hearths_own_prefix(c)) {
        if let Some(p) = std::fs::read_to_string(c.join(PROTON_NOTE)).ok().map(|s| PathBuf::from(s.trim())).filter(|p| p.is_absolute() && p.join("proton").is_file()) {
            return p.to_string_lossy().to_string();
        }
    }
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for l in libraries {
        let Ok(rd) = std::fs::read_dir(l.join("steamapps/common")) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("Proton") && e.path().join("proton").is_file() { found.push((n, e.path())); }
        }
    }
    let experimental = found.iter().find(|(n, _)| n == "Proton - Experimental").map(|(_, p)| p.to_string_lossy().to_string());
    if let Some(w) = compat.and_then(prefix_proton) {
        if w.starts_with("GE-Proton") {
            if let Some(p) = named_proton(&w) { return p.to_string_lossy().to_string(); }
        } else {
            if let Some((_, p)) = found.iter().find(|(n, _)| n.trim_start_matches("Proton").trim_start_matches(" - ").trim() == w) { return p.to_string_lossy().to_string(); }
            if let Some(p) = &experimental { return p.clone(); }
        }
    }
    if let Some(p) = detected_proton(app) { return p.to_string_lossy().to_string(); }
    if let Some(p) = experimental { return p; }
    let ver = |n: &str| -> Vec<u32> { n.trim_start_matches("Proton").trim().split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    found.sort_by_key(|(n, _)| ver(n));
    found.last().map(|(_, p)| p.to_string_lossy().to_string()).unwrap_or_else(|| "GE-Proton".into())
}
#[cfg(target_os = "linux")]
fn named_proton(name: &str) -> Option<PathBuf> { hearth_core::proton_pick::named(name) }
#[cfg(not(target_os = "linux"))]
fn named_proton(_: &str) -> Option<PathBuf> { None }
#[cfg(target_os = "linux")]
fn detected_proton(app: Option<u64>) -> Option<PathBuf> { hearth_core::proton_pick::auto_for("steam", &app.map(|a| a.to_string()).unwrap_or_default()) }
#[cfg(not(target_os = "linux"))]
fn detected_proton(_: Option<u64>) -> Option<PathBuf> { None }

/// The switch for "write a debug log next start": a file beside the logs, taken away once a start has used it.
pub fn debug_flag() -> PathBuf { logs_dir().join("debug-next-start") }
pub fn debug_log_wanted() -> bool { debug_flag().is_file() }
pub fn set_debug_log(on: bool) -> Result<(), String> {
    if on { std::fs::create_dir_all(logs_dir()).map_err(|e| e.to_string())?; util::write_atomic(&debug_flag(), b"on\n").map_err(|e| e.to_string()) }
    else { match std::fs::remove_file(debug_flag()) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.to_string()) } }
}

/// Proton's log for a modded start without its heaviest channels (+unwind, +debugstr): those slow a game with many
/// script-extender plugins down and fill the disk over a long session. Your own WINEDEBUG wins.
pub const PROTON_LOG_CHANNELS: &str = "+timestamp,+pid,+tid,+seh,+loaddll,+mscoree,+threadname";

/// The environment for a Windows program under hearth-proton-run (umu-run's variables): its prefix, Steam's app id (Steam DRM games ask the running Steam
/// client through Proton's bridge), Steam's folder for that bridge, the Proton, and Proton's log for the last start.
/// For Hearth's own prefixes the Proton used is noted in the prefix, so the next start uses the same one.
pub fn umu_env(prefix: &Path, app: Option<u64>, steam: Option<&Path>, libraries: &[PathBuf]) -> Vec<(String, String)> {
    let compat = if prefix.file_name().map(|n| n == "pfx").unwrap_or(false) { prefix.parent().map(Path::to_path_buf).unwrap_or_else(|| prefix.to_path_buf()) } else { prefix.to_path_buf() };
    let proton = proton_for_game(Some(&compat), libraries, app);
    if hearths_own_prefix(&compat) && Path::new(&proton).is_absolute() && std::env::var("HEARTH_PROTON").map(|p| p.is_empty()).unwrap_or(true) {
        let _ = std::fs::create_dir_all(&compat);
        let _ = util::write_atomic(&compat.join(PROTON_NOTE), proton.as_bytes());
    }
    let mut env = vec![
        ("WINEPREFIX".to_string(), prefix.to_string_lossy().to_string()),
        ("STEAM_COMPAT_DATA_PATH".to_string(), compat.to_string_lossy().to_string()),
        ("GAMEID".to_string(), app.map(|a| format!("umu-{a}")).unwrap_or_else(|| "umu-default".into())),
        ("PROTONPATH".to_string(), proton),
    ];
    // Proton's debug log is off unless it was asked for (the owner's Tuxborn test, Dec 8, 2026: it was always on,
    // and one run wrote a 16 MB log): `hearth-mods --organizer debug-log on` turns it on for the next start only.
    if debug_log_wanted() {
        env.push(("PROTON_LOG".into(), "1".into()));
        env.push(("PROTON_LOG_DIR".into(), logs_dir().to_string_lossy().to_string()));
        if std::env::var_os("WINEDEBUG").is_none() { env.push(("WINEDEBUG".into(), PROTON_LOG_CHANNELS.into())); }
    } else if std::env::var_os("WINEDEBUG").is_none() {
        // errors only (a crash still says why in the launch log), none of the "fixme" chatter
        env.push(("WINEDEBUG".into(), "fixme-all".into()));
    }
    if let Some(a) = app {
        env.push(("STORE".into(), "steam".into()));
        env.push(("SteamAppId".into(), a.to_string()));
        env.push(("SteamGameId".into(), a.to_string()));
    }
    if let Some(s) = steam { env.push(("STEAM_COMPAT_CLIENT_INSTALL_PATH".into(), s.to_string_lossy().to_string())); }
    env
}

/// Helpers that work in a game's folder without being the game: the overlay's own fuse-overlayfs (its command line
/// names the game's Data folder for as long as the mods are laid over it, so waiting for it never ended and the
/// mods stayed on: "The game is running through the organizer" at every later Play) and Hearth Mods itself.
pub fn not_the_game(comm: &str, cmdline: &str) -> bool {
    let argv0 = cmdline.split('\0').next().unwrap_or("");
    let exe = Path::new(argv0).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let c = comm.trim();
    ["fuse-overlayfs", "fusermount", "fusermount3"].iter().any(|h| c == *h || exe == *h) || c == "hearth-mods" || exe == "hearth-mods"
}

/// Wine's and Proton's own background programs: they are there for as long as the prefix is in use and are not the
/// game. After a crash they can stay behind for good (the owner's Tuxborn test, Dec 8, 2026: SkyrimSE.exe was gone,
/// they weren't, and the mods stayed laid over the game).
const WINE_HELPERS: &[&str] = &["services.exe", "winedevice.exe", "plugplay.exe", "svchost.exe", "explorer.exe", "rpcss.exe", "tabtip.exe", "conhost.exe", "steam.exe", "start.exe",
    "wineboot.exe", "xalia.exe", "winemenubuilder.exe", "crashpad_handler.exe", "unitycrashhandler64.exe", "unitycrashhandler32.exe", "werfault.exe", "winedbg.exe", "cmd.exe"];

/// Is this process a Windows program that is the game (or its loader), and not one of Wine's own helpers? `comm` is
/// the kernel's short name (15 letters at most), `cmdline` /proc's command line.
pub fn game_program(comm: &str, cmdline: &str) -> bool {
    // Wine sets a Windows program's command line to its Windows path (Z:\\…\\SkyrimSE.exe)
    let argv0 = cmdline.split('\0').next().unwrap_or("").replace('\\', "/");
    let exe = argv0.rsplit('/').next().unwrap_or("").to_lowercase();
    let c = comm.trim().to_lowercase();
    let name = if exe.ends_with(".exe") { exe } else if c.ends_with(".exe") { c } else { return false };
    !WINE_HELPERS.contains(&name.as_str())
}

/// The game's own programs among the processes working in a folder.
pub fn game_programs_in(dir: &Path) -> Vec<u32> {
    processes_in(dir).into_iter().filter(|p| {
        let cmdline = std::fs::read(format!("/proc/{p}/cmdline")).map(|c| String::from_utf8_lossy(&c).to_string()).unwrap_or_default();
        let comm = std::fs::read_to_string(format!("/proc/{p}/comm")).unwrap_or_default();
        game_program(&comm, &cmdline)
    }).collect()
}

/// How long only Wine's helpers may stay after the game's own programs have gone, before they are stopped.
pub const LEFT_BEHIND_GRACE: std::time::Duration = std::time::Duration::from_secs(30);

/// What a watch over the game's folder should do now. `seen_game`: one of the game's programs has been seen since
/// the start; `games` and `all`: how many of the game's programs and of all processes are in the folder now;
/// `helpers_alone`: for how long only helpers have been there. Pure, for the tests.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Watch { Wait, Ended, StopLeftovers }
pub fn watch_step(seen_game: bool, games: usize, all: usize, helpers_alone: std::time::Duration) -> Watch {
    if all == 0 { return Watch::Ended; }
    // Before the game has shown itself, helpers alone are Proton getting the prefix ready: that can take minutes.
    if !seen_game || games > 0 { return Watch::Wait; }
    if helpers_alone >= LEFT_BEHIND_GRACE { Watch::StopLeftovers } else { Watch::Wait }
}

/// Stops what is left of a prefix after its game has gone: `wineserver -k` from the Proton it ran with, then, for
/// what still hasn't gone ten seconds later, the processes in the game's folder themselves.
pub fn stop_leftovers(env: &[(String, String)], game_dir: &Path) {
    let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let (prefix, proton) = (get("WINEPREFIX"), get("PROTONPATH"));
    if !prefix.is_empty() {
        let server = ["files/bin/wineserver", "dist/bin/wineserver"].iter().map(|r| Path::new(&proton).join(r)).find(|p| p.is_file()).or_else(|| on_path("wineserver"));
        if let Some(ws) = server {
            let _ = std::process::Command::new(ws).arg("-k").env("WINEPREFIX", &prefix).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .spawn().and_then(|mut c| { let t = std::time::Instant::now(); loop { if c.try_wait()?.is_some() || t.elapsed().as_secs() > 8 { let _ = c.kill(); break; } std::thread::sleep(std::time::Duration::from_millis(200)); } Ok(()) });
        }
    }
    let t = std::time::Instant::now();
    while !processes_in(game_dir).is_empty() && t.elapsed().as_secs() < 10 { std::thread::sleep(std::time::Duration::from_millis(500)); }
    #[cfg(target_os = "linux")]
    for p in processes_in(game_dir) {
        // SAFETY: a plain signal to a process found working in the game's folder; no memory is touched.
        unsafe { libc::kill(p as i32, libc::SIGKILL); }
    }
}

/// Processes (other than this one) working in a folder: their working folder or command line is in it.
pub fn processes_in(dir: &Path) -> Vec<u32> {
    let me = std::process::id();
    let want = dir.to_string_lossy().to_string();
    let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
    rd.flatten().filter_map(|e| e.file_name().to_string_lossy().parse::<u32>().ok()).filter(|&p| p != me).filter(|p| {
        let cmdline = std::fs::read(format!("/proc/{p}/cmdline")).map(|c| String::from_utf8_lossy(&c).to_string()).unwrap_or_default();
        let comm = std::fs::read_to_string(format!("/proc/{p}/comm")).unwrap_or_default();
        if not_the_game(&comm, &cmdline) { return false; }
        let cwd = std::fs::read_link(format!("/proc/{p}/cwd")).map(|c| c.starts_with(dir)).unwrap_or(false);
        cwd || cmdline.replace('\\', "/").contains(&want)
    }).collect()
}

/// Runs a program (its output into the launch log) and waits for it, then for anything still working in `game_dir`
/// (a script extender's loader ends once the game has started). Returns its exit code.
pub fn run_logged(title: &str, cmd: &str, args: &[String], env: &[(String, String)], cwd: &Path, game_dir: Option<&Path>) -> Result<Option<i32>, String> {
    run_watched(title, cmd, args, env, cwd, game_dir, false).map(|(code, _)| code)
}

/// A game Mods started is running: $XDG_RUNTIME_DIR/hearth/game-running/<pid>.json while it does (gone when this is
/// dropped; a file whose pid is gone counts for nothing). hearth-pad (Desktop Mode's controller helper) reads it: a
/// window whose app id is one of `names` is the game, so Hearth's controller controls stand aside for it (the owner,
/// Dec 11, 2026: the controller drove Hearth and NEFARAM at the same time).
pub struct GameRunning(Option<PathBuf>);

pub fn game_running_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", libc_getuid()))).join("hearth").join("game-running")
}
fn libc_getuid() -> u32 {
    std::fs::metadata("/proc/self").map(|m| { use std::os::unix::fs::MetadataExt; m.uid() }).unwrap_or(1000)
}

/// The window names a game started this way can have: Wine names a window after its program (skyrimse.exe), so every
/// program in the game's folder and the ones on the command line, lowercase.
pub fn game_window_names(cmd: &str, args: &[String], game_dir: Option<&Path>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut add = |n: &str| { let n = n.to_ascii_lowercase(); if !n.is_empty() && !v.contains(&n) { v.push(n); } };
    for a in std::iter::once(cmd).chain(args.iter().map(|s| s.as_str())) {
        let n = a.rsplit(['/', '\\']).next().unwrap_or("");
        if n.to_ascii_lowercase().ends_with(".exe") { add(n); }
    }
    if let Some(d) = game_dir {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.to_ascii_lowercase().ends_with(".exe") { add(&n); }
            }
        }
    }
    v
}

impl GameRunning {
    pub fn start(title: &str, cmd: &str, args: &[String], game_dir: Option<&Path>) -> GameRunning {
        GameRunning::start_in(&game_running_dir(), title, cmd, args, game_dir)
    }
    pub fn start_in(dir: &Path, title: &str, cmd: &str, args: &[String], game_dir: Option<&Path>) -> GameRunning {
        let f = dir.join(format!("{}.json", std::process::id()));
        let v = json!({"pid": std::process::id(), "title": title, "names": game_window_names(cmd, args, game_dir), "since": util::now_ms()});
        if std::fs::create_dir_all(dir).is_err() || util::write_atomic(&f, v.to_string().as_bytes()).is_err() { return GameRunning(None); }
        GameRunning(Some(f))
    }
}
impl Drop for GameRunning {
    fn drop(&mut self) { if let Some(f) = self.0.take() { let _ = std::fs::remove_file(f); } }
}

/// The same, and whether the game left Wine's helpers behind that had to be stopped (it crashed, or was closed
/// without the prefix closing): once the game's own programs have been seen and are gone, helpers that stay longer
/// than [`LEFT_BEHIND_GRACE`] are stopped, so the wait always ends and the mods come off.
/// `tidy`: stop them (the organizer, whose games run from the game's own folder); false only waits, as before.
pub fn run_watched(title: &str, cmd: &str, args: &[String], env: &[(String, String)], cwd: &Path, game_dir: Option<&Path>, tidy: bool) -> Result<(Option<i32>, bool), String> {
    let shown: Vec<String> = env.iter().filter(|(k, _)| matches!(k.as_str(), "WINEPREFIX" | "GAMEID" | "PROTONPATH" | "SteamAppId")).map(|(k, v)| format!("{k}={v}")).collect();
    log(&format!("{title}: running {} {} {} (in {})", shown.join(" "), cmd, args.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>().join(" "), cwd.display()));
    let _ = std::fs::create_dir_all(logs_dir());
    let out = std::fs::OpenOptions::new().create(true).append(true).open(log_file()).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(cmd);
    c.args(args).current_dir(cwd).stdin(std::process::Stdio::null()).stdout(out).stderr(err);
    for (k, v) in env { c.env(k, v); }
    // Steam's runtime libraries (a Steam shortcut starts us with them) break the system's programs; its overlay is kept.
    c.env_remove("LD_LIBRARY_PATH");
    let t0 = std::time::Instant::now();
    let mut child = c.spawn().map_err(|e| { let m = format!("Couldn't start {title} ({e})"); log(&format!("{title}: {m}")); m })?;
    // While it runs, Hearth's desktop knows a game is playing (hearth-pad: its window in front gets the controller alone).
    let _playing = GameRunning::start(title, cmd, args, game_dir);
    let name = Path::new(cmd).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let Some(d) = game_dir else {
        let code = child.wait().ok().and_then(|s| s.code());
        log(&format!("{title}: {name} ended with exit code {} after {}s", code.map(|c| c.to_string()).unwrap_or_else(|| "none (killed)".into()), t0.elapsed().as_secs()));
        return Ok((code, false));
    };
    let (mut code, mut ended, mut seen_game, mut stopped) = (None, false, false, false);
    let mut alone_since: Option<std::time::Instant> = None;
    loop {
        if !ended {
            if let Ok(Some(st)) = child.try_wait() {
                ended = true;
                code = st.code();
                log(&format!("{title}: {name} ended with exit code {} after {}s", code.map(|c| c.to_string()).unwrap_or_else(|| "none (killed)".into()), t0.elapsed().as_secs()));
            }
        }
        let all = processes_in(d).len();
        let games = game_programs_in(d).len();
        if games > 0 { seen_game = true; alone_since = None; } else if all > 0 && alone_since.is_none() { alone_since = Some(std::time::Instant::now()); }
        // the launcher itself still running with nothing in the folder yet is the start, not the end
        let step = if all == 0 && !ended { Watch::Wait } else if all == 0 && !seen_game && t0.elapsed().as_secs() < 20 { Watch::Wait } else { watch_step(seen_game, games, all, alone_since.map(|t| t.elapsed()).unwrap_or_default()) };
        match step {
            Watch::Ended => break,
            Watch::StopLeftovers if !tidy => {}
            Watch::StopLeftovers => {
                log(&format!("{title}: the game is gone but Wine's helpers stayed for {}s: stopping them so the mods can come off", LEFT_BEHIND_GRACE.as_secs()));
                stop_leftovers(env, d);
                stopped = true;
                if !ended { let _ = child.kill(); code = child.wait().ok().and_then(|s| s.code()); }
                break;
            }
            Watch::Wait => {}
        }
        if t0.elapsed().as_secs() > 24 * 3600 { break; }
        std::thread::sleep(std::time::Duration::from_secs(if seen_game { 2 } else { 1 }));
    }
    log(&format!("{title}: the game's processes are gone ({}s in all)", t0.elapsed().as_secs()));
    Ok((code, stopped))
}

/// The Hearth app (for `--play-now`): the session's NIMBUS_APP, /usr/bin/nimbus or nimbus on the PATH.
pub fn hearth_app() -> Option<PathBuf> {
    std::env::var_os("NIMBUS_APP").map(PathBuf::from).filter(|p| p.is_file()).or_else(|| Some(PathBuf::from("/usr/bin/nimbus")).filter(|p| p.is_file())).or_else(|| on_path("nimbus"))
}

/// What Play modded starts for a game on Hearth Mods' own list (pure, for the tests): ("extender", loader) when the
/// game's script extender is in its folder, else ("hearth", none): the game through Hearth's library.
pub fn simple_plan(g: &GameEntry) -> (&'static str, Option<PathBuf>) {
    let kind = g.steam_app.and_then(crate::organizer::kinds::Kind::by_steam);
    if let (Some(k), Some(dir)) = (kind, g.install.as_deref()) {
        if !k.extender.is_empty() {
            if let Some(p) = crate::organizer::vfs::ci_find(dir, k.extender).filter(|p| p.is_file()) { return ("extender", Some(p)); }
        }
    }
    ("hearth", None)
}

/// How a game's own mod loader starts it (the Mod Manager's frameworks): SMAPI (Stardew Valley), BepInEx (Valheim),
/// REDmod (Cyberpunk 2077). (what, the program, its arguments, extra environment, run first (REDmod's deploy))
pub struct LoaderPlan { pub what: &'static str, pub exe: PathBuf, pub args: Vec<String>, pub env: Vec<(String, String)>, pub first: Option<(PathBuf, Vec<String>)>, pub windows: bool }

pub fn loader_plan(g: &GameEntry) -> Option<LoaderPlan> {
    let dir = g.install.as_deref()?;
    let f = |n: &str| crate::organizer::vfs::ci_resolve(dir, n).filter(|p| p.is_file());
    let app = g.steam_app.map(|a| a.to_string()).unwrap_or_default();
    let steam_env = vec![("SteamAppId".to_string(), app.clone()), ("SteamGameId".to_string(), app)];
    match g.steam_app {
        // Stardew Valley: SMAPI next to the game (Linux build: StardewModdingAPI; Windows build: StardewModdingAPI.exe)
        Some(413150) => f("StardewModdingAPI").map(|e| LoaderPlan { what: "SMAPI", exe: e, args: vec![], env: steam_env.clone(), first: None, windows: false })
            .or_else(|| f("StardewModdingAPI.exe").map(|e| LoaderPlan { what: "SMAPI", exe: e, args: vec![], env: vec![], first: None, windows: true })),
        // Valheim: BepInEx's own start script (Linux build), or winhttp.dll's doorstop under Proton (Windows build)
        Some(892970) => match f("start_game_bepinex.sh") {
            Some(sh) if f("BepInEx/core/BepInEx.dll").or_else(|| f("BepInEx/core/BepInEx.Preloader.dll")).is_some() => {
                let game = f("valheim.x86_64").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "./valheim.x86_64".into());
                Some(LoaderPlan { what: "BepInEx", exe: PathBuf::from("/bin/sh"), args: vec![sh.to_string_lossy().to_string(), game], env: steam_env, first: None, windows: false })
            }
            _ => match (f("winhttp.dll"), f("valheim.exe")) {
                (Some(_), Some(exe)) => Some(LoaderPlan { what: "BepInEx", exe, args: vec![], env: vec![("WINEDLLOVERRIDES".into(), "winhttp=n,b".into())], first: None, windows: true }),
                _ => None,
            },
        },
        // Cyberpunk 2077: REDmod's deploy (its mods/ folder into the game), then the game with -modded
        Some(1091500) => {
            let redmod = f("tools/redmod/bin/redMod.exe")?;
            let exe = f("bin/x64/Cyberpunk2077.exe")?;
            Some(LoaderPlan { what: "REDmod", exe, args: vec!["-modded".into()], env: vec![], first: Some((redmod, vec!["deploy".into(), format!("-root={}", crate::organizer::mo2::linux_to_win(dir))])), windows: true })
        }
        _ => None,
    }
}

/// Plays a game with its mods and returns when it has closed (`hearth-mods --play-modded`).
pub fn play_modded(g: &GameEntry) -> Result<Value, String> {
    log(&format!("play modded: {} ({}) asked", g.title, g.id));
    if g.beacon { return Err("Beacon starts this game with its mods.".into()); }
    let ctx = crate::organizer::Ctx::system(vec![g.clone()]);
    if let Some(inst) = crate::organizer::gamemode::for_game(&ctx, &g.id) {
        log(&format!("play modded: {} has the organizer instance {}: the organizer lays its mods over the game while it runs", g.title, inst.rec.id));
        crate::organizer::refuse_simple_list(&ctx, &inst).map_err(|e| { log(&format!("play modded: {e}")); e })?;
        let ex = inst.executable(None).map_err(|e| { log(&format!("play modded: {e}")); e })?;
        let r = crate::organizer::vfs::run(&inst, &ex);
        log(&format!("play modded: organizer run ended: {}", match &r { Ok(v) => v.to_string(), Err(e) => e.clone() }));
        return r;
    }
    let install = g.install.clone().ok_or("The game's folder isn't known.")?;
    if let Some(lp) = loader_plan(g) {
        log(&format!("play modded: {} starts through {}", g.title, lp.what));
        let mut env = lp.env.clone();
        let (cmd, mut args) = if lp.windows {
            let prefix = g.prefix.clone().ok_or_else(|| "The game's Proton folder isn't there yet: start the game once without mods, then Play modded again.".to_string())?;
            let (steam, libs) = steam_dirs();
            let runner = proton_runner()?;
            let mut e2 = umu_env(&prefix, g.steam_app, steam.as_deref(), &libs);
            e2.extend(env.drain(..));
            env = e2;
            (runner, vec![lp.exe.to_string_lossy().to_string()])
        } else {
            (lp.exe.to_string_lossy().to_string(), Vec::new())
        };
        if let Some((first, fargs)) = &lp.first {
            let mut a1 = if lp.windows { vec![first.to_string_lossy().to_string()] } else { Vec::new() };
            a1.extend(fargs.iter().cloned());
            let c1 = if lp.windows { cmd.clone() } else { first.to_string_lossy().to_string() };
            let code = run_logged(&format!("{} for {}", lp.what, g.title), &c1, &a1, &env, &install, None)?;
            if code.unwrap_or(1) != 0 { return Err(format!("{}'s deploy didn't finish (exit code {}): its log is in Hearth's logs.", lp.what, code.map(|c| c.to_string()).unwrap_or_default())); }
        }
        args.extend(lp.args.iter().cloned());
        let code = run_logged(&format!("play modded {}", g.title), &cmd, &args, &env, &install, Some(&install))?;
        return Ok(json!({"ok": true, "how": lp.what, "exit": code}));
    }
    match simple_plan(g) {
        ("extender", Some(loader)) => {
            let prefix = g.prefix.clone().ok_or_else(|| { let m = "The game's Proton folder isn't there yet: start the game once without mods, then Play modded again.".to_string(); log(&format!("play modded: {m}")); m })?;
            let (steam, libs) = steam_dirs();
            #[cfg(target_os = "linux")]
            if g.store == "steam" { ensure_reachable_steam(&format!("play modded {}", g.title))?; }
            let runner = proton_runner().map_err(|e| { log(&format!("play modded: {e}")); e })?;
            let env = umu_env(&prefix, g.steam_app, steam.as_deref(), &libs);
            let code = run_logged(&format!("play modded {}", g.title), &runner, &[loader.to_string_lossy().to_string()], &env, &install, Some(&install))?;
            Ok(json!({"ok": true, "how": "extender", "exit": code}))
        }
        _ => {
            let app = hearth_app().ok_or_else(|| { let m = "Hearth's app (nimbus) isn't installed, so the game can't be started from here.".to_string(); log(&format!("play modded: {m}")); m })?;
            let code = run_logged(&format!("play modded {}", g.title), &app.to_string_lossy(), &["--play-now".to_string(), g.id.clone()], &[], &util::home(), None)?;
            if code.unwrap_or(1) != 0 { return Err(format!("Hearth couldn't start {} (exit code {}). Its log says why: Settings › System › Send logs.", g.title, code.map(|c| c.to_string()).unwrap_or_default())); }
            Ok(json!({"ok": true, "how": "hearth", "exit": code}))
        }
    }
}

/// Mod Organizer 2 itself (Windows, under Proton) for an instance that has it (a Wabbajack list, an MO2 folder).
pub fn mo2_exe(inst: &crate::organizer::Instance) -> Option<PathBuf> { crate::organizer::vfs::ci_find(&inst.dir, "ModOrganizer.exe").filter(|p| p.is_file()) }

pub fn run_mo2(inst: &crate::organizer::Instance) -> Result<Value, String> {
    log(&format!("mod organizer 2: {} asked", inst.rec.title));
    let exe = mo2_exe(inst).ok_or_else(|| { let m = format!("{} has no ModOrganizer.exe in its folder.", inst.rec.title); log(&format!("mod organizer 2: {m}")); m })?;
    let (steam, libs) = steam_dirs();
    let runner = proton_runner().map_err(|e| { log(&format!("mod organizer 2: {e}")); e })?;
    let app = inst.steam_app.or(if inst.kind.steam > 0 { Some(inst.kind.steam) } else { None });
    let env = umu_env(&inst.wine_prefix(), app, steam.as_deref(), &libs);
    let code = run_logged(&format!("mod organizer 2 {}", inst.rec.title), &runner, &[exe.to_string_lossy().to_string()], &env, &inst.dir, inst.game_dir.as_deref())?;
    Ok(json!({"ok": true, "exit": code}))
}

/// Starts `hearth-mods <args>` on its own (the window's Play, Game Mode's): its steps go to the logs; when it ends
/// within a few seconds with a problem, that problem is the answer, so a start that fails is never silent.
/// Why a start failed, in plain words. When Mods itself was updated underneath this window, it says so first (the
/// window shows Restart Mods for that: util::UPDATED_UNDERNEATH).
pub fn started_error(e: &str, updated: bool) -> String {
    if updated {
        format!("{}. Restart Mods to finish the update, then press Play modded again. ({e})", util::UPDATED_UNDERNEATH)
    } else {
        format!("Couldn't start it ({e})")
    }
}

pub fn spawn_watched(what: &str, args: &[String]) -> Result<Value, String> {
    // Found now, not where this window started from: the Store may have replaced Mods since (util::app_exe).
    let found = util::app_exe("hearth-mods");
    let me = found.path.clone();
    log(&format!("{what}: starting {} {}{}", me.display(), args.join(" "), if found.updated { " (Mods was updated since this window opened)" } else { "" }));
    let mut c = std::process::Command::new(me);
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    c.env_remove("LD_LIBRARY_PATH");
    let mut child = c.spawn().map_err(|e| started_error(&e.to_string(), found.updated))?;
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs() < 6 {
        if let Ok(Some(st)) = child.try_wait() {
            let mut s = String::new();
            if let Some(mut o) = child.stdout.take() { use std::io::Read; let _ = o.read_to_string(&mut s); }
            let v: Value = serde_json::from_str(s.trim()).ok().or_else(|| s.lines().rev().find_map(|l| serde_json::from_str(l).ok())).unwrap_or(Value::Null);
            let err = v["error"].as_str().map(str::to_string).or_else(|| if !st.success() { Some(format!("It stopped at once (exit code {}).\n{}", st.code().unwrap_or(-1), log_tail(6))) } else { None });
            if let Some(e) = err { log(&format!("{what}: failed: {e}")); return Err(if found.updated { started_error(&e, true) } else { e }); }
            return Ok(json!({"started": true, "ended": true}));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(json!({"started": true}))
}

// ------------------------------------------------------------------ Add to Steam
// Hearth Mods doesn't write Steam's files. It keeps the entries asked for in mods/steam-shortcuts.json, and Hearth Sync
// (hosts/decky-hearth-sync, in Steam's Game Mode) adds, updates and removes them as non-Steam shortcuts with the
// game's art, the same way it does Hearth's own games: one shortcut per entry id, so adding again updates it.

pub fn shortcuts_file() -> PathBuf { util::data_dir().join("mods").join("steam-shortcuts.json") }

/// The three ways in: (kind, title suffix, arguments for hearth-mods).
pub fn entry_for(kind: &str, game_id: &str, inst: Option<&str>) -> Option<(String, Vec<String>)> {
    match (kind, inst) {
        ("modded", _) => Some((" (Modded)".into(), vec!["--play-modded".into(), game_id.into()])),
        ("mo2", Some(i)) => Some((" — Mod Organizer 2".into(), vec!["--run-mo2".into(), i.into()])),
        ("hearth", Some(i)) => Some((" — Hearth Mod Organizer".into(), vec!["--organizer".into(), i.into(), "run".into()])),
        _ => None,
    }
}

/// Adds (or updates) a game's entries; `kinds` from modded, mo2, hearth. Returns the whole list.
pub fn add_to_steam(file: &Path, exe: &Path, g: &GameEntry, inst: Option<&str>, kinds: &[&str]) -> Result<Value, String> {
    let mut list: Vec<Value> = util::read_json(file).as_array().cloned().unwrap_or_default();
    let mut added = Vec::new();
    for k in kinds {
        let Some((suffix, args)) = entry_for(k, &g.id, inst) else { continue };
        let id = format!("hearth-mods:{k}:{}", g.id);
        let mut launch = vec![exe.to_string_lossy().to_string()];
        launch.extend(args);
        let e = json!({"id": id, "title": format!("{}{suffix}", g.title), "game": g.id, "kind": k, "launch": launch, "cwd": util::home(),
                       "cover": g.art.get("cover"), "wide": g.art.get("wide").or(g.art.get("hero")), "hero": g.art.get("hero").or(g.art.get("wide")),
                       "logo": g.art.get("logo"), "icon": g.art.get("icon"), "added": util::now_ms()});
        if let Some(i) = list.iter().position(|x| x["id"] == json!(id)) { list[i] = e; } else { list.push(e); }
        added.push(id);
    }
    if added.is_empty() { return Err("Nothing to add for this game.".into()); }
    util::write_json(file, &Value::Array(list.clone()))?;
    log(&format!("add to steam: {} ({})", g.title, added.join(", ")));
    Ok(json!({"added": added, "entries": list}))
}

/// Takes a game's entries out (Hearth Sync removes their shortcuts).
pub fn remove_from_steam(file: &Path, game_id: &str) -> Result<Value, String> {
    let list: Vec<Value> = util::read_json(file).as_array().cloned().unwrap_or_default();
    let keep: Vec<Value> = list.iter().filter(|x| x["game"] != json!(game_id)).cloned().collect();
    util::write_json(file, &Value::Array(keep.clone()))?;
    Ok(json!({"removed": list.len() - keep.len()}))
}

/// The entries a game has in Steam (kinds).
pub fn in_steam(file: &Path, game_id: &str) -> Vec<String> {
    util::read_json(file).as_array().cloned().unwrap_or_default().iter().filter(|x| x["game"] == json!(game_id)).filter_map(|x| x["kind"].as_str().map(str::to_string)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_running_game_is_marked_for_the_desktop_while_it_runs() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Skyrim Special Edition");
        std::fs::create_dir_all(&game).unwrap();
        for n in ["SkyrimSE.exe", "skse64_loader.exe", "readme.txt"] { std::fs::write(game.join(n), b"x").unwrap(); }
        let names = super::game_window_names("/usr/bin/umu-run", &["Z:\\games\\SKSE64_Loader.exe".to_string()], Some(&game));
        assert!(names.contains(&"skyrimse.exe".to_string()) && names.contains(&"skse64_loader.exe".to_string()), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("readme")));
        let dir = t.path().join("run/hearth/game-running");
        let f = dir.join(format!("{}.json", std::process::id()));
        {
            let _g = super::GameRunning::start_in(&dir, "organizer NEFARAM: SKSE", "umu-run", &[], Some(&game));
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
            assert_eq!(v["pid"], std::process::id());
            assert!(v["names"].as_array().unwrap().iter().any(|n| n == "skyrimse.exe"));
        }
        assert!(!f.exists(), "gone when the game ends");
    }

    #[test]
    fn a_start_after_mods_was_updated_says_so_in_plain_words() {
        let e = super::started_error("No such file or directory (os error 2)", true);
        assert!(e.starts_with(crate::util::UPDATED_UNDERNEATH), "{e}");
        assert!(e.contains("Restart Mods"), "{e}");
        assert_eq!(super::started_error("x", false), "Couldn't start it (x)");
    }

    #[test]
    fn which_steam_a_process_is() {
        assert_eq!(steam_process_kind("0::/user.slice/app.slice/app-steam.scope", "/home/s/.local/share/Steam/ubuntu12_32/steam", "steam"), Some("native"));
        assert_eq!(steam_process_kind("0::/user.slice/app.slice/app-flatpak-com.valvesoftware.Steam-123.scope", "/home/s/.var/app/com.valvesoftware.Steam/.local/share/Steam/ubuntu12_32/steam", "steam"), Some("flatpak"));
        assert_eq!(steam_process_kind("0::/x", "/app/bin/steam", "steam"), Some("flatpak"));
        assert_eq!(steam_process_kind("0::/x", "/usr/bin/bash", "bash"), None);
        assert_eq!(steam_process_kind("0::/x", "/s/ubuntu12_64/steamwebhelper", "steamwebhelper"), None, "only the client itself");
    }

    #[test]
    fn a_modded_steam_game_needs_the_regular_steam() {
        assert_eq!(steam_plan(true, true, true), Ok("go"));
        assert_eq!(steam_plan(false, false, true), Ok("start"));
        let flat = steam_plan(false, true, true).unwrap_err();
        assert!(flat.contains("Flatpak") && flat.contains("Close Steam"), "{flat}");
        assert!(steam_plan(false, false, false).unwrap_err().contains("only the Flatpak Steam"));
    }

    #[cfg(unix)]
    #[test]
    fn the_regular_steam_folder_never_the_flatpaks() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        assert_eq!(native_steam_dir(home), None);
        std::fs::create_dir_all(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps")).unwrap();
        std::fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"), home.join(".steam/steam")).unwrap();
        assert_eq!(native_steam_dir(home), None, "a link into the Flatpak's folder isn't the regular Steam");
        std::fs::create_dir_all(home.join(".local/share/Steam/steamapps")).unwrap();
        assert_eq!(native_steam_dir(home), Some(std::fs::canonicalize(home.join(".local/share/Steam")).unwrap()));
    }

    use super::*;

    /// Runs `f` with HOME and the built-in Proton folder pointed at empty test folders (no Steam, no GE-Proton).
    fn bare<T>(t: &Path, f: impl FnOnce() -> T) -> T {
        let (home, builtin) = (std::env::var_os("HOME"), std::env::var_os("HEARTH_BUILTIN_PROTON_DIR"));
        std::fs::create_dir_all(t.join("home")).unwrap();
        std::fs::create_dir_all(t.join("builtin")).unwrap();
        std::env::set_var("HOME", t.join("home"));
        std::env::set_var("HEARTH_BUILTIN_PROTON_DIR", t.join("builtin"));
        std::env::remove_var("HEARTH_PROTON");
        std::env::remove_var("WINEDEBUG");
        let r = f();
        match home { Some(h) => std::env::set_var("HOME", h), None => std::env::remove_var("HOME") }
        match builtin { Some(b) => std::env::set_var("HEARTH_BUILTIN_PROTON_DIR", b), None => std::env::remove_var("HEARTH_BUILTIN_PROTON_DIR") }
        r
    }

    #[test]
    fn the_proton_the_prefix_was_made_with() {
        let t = tempfile::tempdir().unwrap();
        bare(t.path(), || {
            let lib = t.path().join("lib");
            for n in ["Proton 9.0 (Beta)", "Proton 10.0", "Proton - Experimental"] { std::fs::create_dir_all(lib.join("steamapps/common").join(n)).unwrap(); std::fs::write(lib.join("steamapps/common").join(n).join("proton"), "").unwrap(); }
            let compat = lib.join("steamapps/compatdata/489830");
            std::fs::create_dir_all(&compat).unwrap();
            std::fs::write(compat.join("version"), "10.0-100\n").unwrap();
            assert_eq!(proton_for(Some(&compat), &[lib.clone()]), lib.join("steamapps/common/Proton 10.0").to_string_lossy());
            std::fs::write(compat.join("version"), "8.0-5\n").unwrap();
            assert_eq!(proton_for(Some(&compat), &[lib.clone()]), lib.join("steamapps/common/Proton - Experimental").to_string_lossy(), "no matching one: Experimental");
            assert_eq!(proton_for(None, &[]), "GE-Proton");
            let env = umu_env(&compat.join("pfx"), Some(489830), Some(Path::new("/s")), &[lib.clone()]);
            let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
            assert_eq!((get("STEAM_COMPAT_DATA_PATH"), get("SteamAppId"), get("GAMEID"), get("STEAM_COMPAT_CLIENT_INSTALL_PATH")), (compat.to_string_lossy().to_string(), "489830".into(), "umu-489830".into(), "/s".into()));
            // the owner's Tuxborn test (Dec 8, 2026): debug tracing was always on. Off unless asked for, for one start.
            assert_eq!(get("PROTON_LOG"), "", "Proton's debug log is off by default");
            assert_eq!(get("WINEDEBUG"), "fixme-all");
            set_debug_log(true).unwrap();
            let env = umu_env(&compat.join("pfx"), Some(489830), Some(Path::new("/s")), &[lib.clone()]);
            let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
            assert_eq!(get("PROTON_LOG"), "1");
            assert_eq!(get("WINEDEBUG"), PROTON_LOG_CHANNELS);
            set_debug_log(false).unwrap();
            assert!(!debug_log_wanted());
            assert!(!PROTON_LOG_CHANNELS.contains("unwind"), "the heaviest log channel stays off");
            assert!(!compat.join(PROTON_NOTE).exists(), "Steam's own prefixes get no note of Hearth's");
        });
    }

    #[test]
    fn hearths_own_prefixes_use_the_builtin_ge_proton_and_keep_it() {
        let t = tempfile::tempdir().unwrap();
        bare(t.path(), || {
            let ge = t.path().join("builtin/GE-Proton11-3");
            std::fs::create_dir_all(&ge).unwrap();
            std::fs::write(ge.join("proton"), "").unwrap();
            let lib = t.path().join("lib");
            std::fs::create_dir_all(lib.join("steamapps/common/Proton - Experimental")).unwrap();
            std::fs::write(lib.join("steamapps/common/Proton - Experimental/proton"), "").unwrap();
            // A new Wabbajack list's prefix: the GE-Proton built into Hearth OS, noted for next time.
            let fresh = t.path().join("data/prefixes/wabbajack-w1");
            let env = umu_env(&fresh.join("pfx"), Some(489830), None, &[lib.clone()]);
            assert_eq!(env.iter().find(|(k, _)| k == "PROTONPATH").unwrap().1, ge.to_string_lossy());
            assert_eq!(std::fs::read_to_string(fresh.join(PROTON_NOTE)).unwrap(), ge.to_string_lossy());
            // Experimental is installed later: the noted one stays.
            assert_eq!(proton_for(Some(&fresh), &[lib.clone()]), ge.to_string_lossy());
            // A prefix made before 1.7 by Proton - Experimental keeps Experimental.
            let old = t.path().join("data/prefixes/wabbajack-w0");
            std::fs::create_dir_all(&old).unwrap();
            std::fs::write(old.join("version"), "11.0-100\n").unwrap();
            assert_eq!(proton_for(Some(&old), &[lib.clone()]), lib.join("steamapps/common/Proton - Experimental").to_string_lossy());
            // A prefix GE-Proton made is started with that GE-Proton, by its name.
            let by_ge = t.path().join("data/prefixes/wabbajack-w2");
            std::fs::create_dir_all(&by_ge).unwrap();
            std::fs::write(by_ge.join("version"), "GE-Proton11-3\n").unwrap();
            assert_eq!(prefix_proton(&by_ge).as_deref(), Some("GE-Proton11-3"));
            assert_eq!(proton_for(Some(&by_ge), &[]), ge.to_string_lossy());
            assert!(hearths_own_prefix(&fresh) && !hearths_own_prefix(Path::new("/h/.local/share/Steam/steamapps/compatdata/489830")));
        });
    }

    #[test]
    fn the_overlay_and_hearth_mods_are_not_the_game() {
        let data = "/home/me/Modlists/Tuxborn/Game Root/Data";
        assert!(not_the_game("fuse-overlayfs\n", &format!("fuse-overlayfs\0-o\0lowerdir=/x/.hearth/layer:{data},upperdir=/x/overwrite,workdir=/x/.hearth/work\0{data}\0")));
        assert!(not_the_game("fusermount3", "fusermount3\0-u\0/g\0"));
        assert!(not_the_game("hearth-mods", "/usr/bin/hearth-mods\0--organizer\0tuxborn\0run\0"));
        assert!(!not_the_game("SkyrimSE.exe", "Z:\\home\\me\\Modlists\\Tuxborn\\Game Root\\SkyrimSE.exe\0"));
        assert!(!not_the_game("umu-run", "/usr/bin/python3\0/usr/bin/umu-run\0/g/skse64_loader.exe\0"));
    }

    #[test]
    fn skyrim_plays_through_skse_when_it_is_there() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Skyrim Special Edition");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("SkyrimSE.exe"), "").unwrap();
        let g = GameEntry { id: "steam:489830".into(), title: "Skyrim".into(), source: "steam".into(), store: "steam".into(), steam_app: Some(489830), install: Some(game.clone()), kind: "game".into(), ..Default::default() };
        assert_eq!(simple_plan(&g).0, "hearth", "no SKSE: the game through Hearth");
        std::fs::write(game.join("skse64_loader.exe"), "").unwrap();
        assert_eq!(simple_plan(&g), ("extender", Some(game.join("skse64_loader.exe"))));
        let other = GameEntry { steam_app: Some(1), ..g.clone() };
        assert_eq!(simple_plan(&other).0, "hearth");
    }

    #[test]
    fn steam_entries_are_added_once_and_updated() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("steam-shortcuts.json");
        let mut g = GameEntry { id: "steam:489830".into(), title: "Skyrim Special Edition".into(), ..Default::default() };
        g.art.insert("cover".into(), "/art/c.jpg".into());
        let exe = Path::new("/usr/bin/hearth-mods");
        let r = add_to_steam(&f, exe, &g, Some("skyrimse"), &["modded", "mo2", "hearth"]).unwrap();
        assert_eq!(r["entries"].as_array().unwrap().len(), 3);
        let e = &r["entries"][0];
        assert_eq!((e["title"].as_str(), e["launch"][1].as_str(), e["cover"].as_str()), (Some("Skyrim Special Edition (Modded)"), Some("--play-modded"), Some("/art/c.jpg")));
        assert_eq!(r["entries"][1]["title"], "Skyrim Special Edition — Mod Organizer 2");
        assert_eq!(r["entries"][2]["launch"], json!(["/usr/bin/hearth-mods", "--organizer", "skyrimse", "run"]));
        g.title = "Skyrim SE".into();
        let r = add_to_steam(&f, exe, &g, Some("skyrimse"), &["modded"]).unwrap();
        assert_eq!(r["entries"].as_array().unwrap().len(), 3, "adding again updates");
        assert_eq!(r["entries"][0]["title"], "Skyrim SE (Modded)");
        assert!(add_to_steam(&f, exe, &g, None, &["mo2", "hearth"]).is_err(), "no instance: no organizer entries");
        assert_eq!(in_steam(&f, "steam:489830").len(), 3);
        assert_eq!(remove_from_steam(&f, "steam:489830").unwrap()["removed"], 3);
        assert!(in_steam(&f, "steam:489830").is_empty());
    }
    #[test]
    fn the_game_is_told_from_wines_own_helpers() {
        // the owner's Tuxborn crash (Dec 8, 2026): SkyrimSE.exe gone, these stayed, the mods stayed on
        assert!(game_program("SkyrimSE.exe\n", "Z:\\home\\chris\\Modlists\\Tuxborn\\Game Root\\SkyrimSE.exe\0"));
        assert!(game_program("skse64_loader.e\n", "Z:\\home\\chris\\Modlists\\Tuxborn\\Game Root\\skse64_loader.exe\0"));
        assert!(game_program("Fallout4.exe", "Fallout4.exe\0-windowed\0"));
        for (comm, cmd) in [("services.exe", "C:\\windows\\system32\\services.exe\0"), ("winedevice.exe", "C:\\windows\\system32\\winedevice.exe\0"), ("explorer.exe", "C:\\windows\\system32\\explorer.exe\0/desktop\0"),
                            ("wineserver", "/home/chris/.local/share/Steam/compatibilitytools.d/GE-Proton11-3/files/bin/wineserver\0"), ("python3", "python3\0/x/GE-Proton11-3/proton\0waitforexitandrun\0/home/chris/Modlists/Tuxborn/Game Root/skse64_loader.exe\0"),
                            ("steam.exe", "c:\\windows\\system32\\steam.exe\0Z:\\g\\SkyrimSE.exe\0"), ("hearth-proton-r", "/usr/libexec/hearth/hearth-proton-run\0/g/SkyrimSE.exe\0")] {
            assert!(!game_program(comm, cmd), "{comm} is not the game");
        }
    }

    #[test]
    fn helpers_left_after_the_game_are_stopped_but_never_before_it_has_started() {
        use std::time::Duration as D;
        // Proton getting the prefix ready: helpers alone for minutes, the game not seen yet: wait
        assert_eq!(watch_step(false, 0, 4, D::from_secs(600)), Watch::Wait);
        // the game running
        assert_eq!(watch_step(true, 1, 6, D::ZERO), Watch::Wait);
        // the game gone, helpers still there: a short grace, then they're stopped
        assert_eq!(watch_step(true, 0, 5, D::from_secs(5)), Watch::Wait);
        assert_eq!(watch_step(true, 0, 5, LEFT_BEHIND_GRACE), Watch::StopLeftovers);
        // everything gone: a clean end
        assert_eq!(watch_step(true, 0, 0, D::ZERO), Watch::Ended);
        assert_eq!(watch_step(false, 0, 0, D::ZERO), Watch::Ended);
    }
}
