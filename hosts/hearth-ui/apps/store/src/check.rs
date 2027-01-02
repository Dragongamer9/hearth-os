//! Looking for updates (docs/HEARTH-STORE.md, "Finding updates"): only when the Store opens, and at most once a day
//! from the small user timer (hearth-store-check.timer runs `hearth-store-app --check`), which skips it while a game
//! runs or on a metered connection. A few small requests: each app's newest release on GitHub and its SHA256SUMS.txt,
//! and (only when Hearth OS has the owner's key built in) the signed list of apps from hearthos.fun.

use crate::catalog::{self, Catalog, Kind};
use crate::net::{self, Fail};
use crate::release::{self, Rel, Seen};
use serde_json::Value;

pub const CATALOG_URL: &str = "https://hearthos.fun/store/catalog.json";

/// The newest release for one app (and its SHA-256), from GitHub, the list's pin, or CI's pretend releases.
pub fn latest(e: &catalog::Entry, test: bool) -> Result<Option<Rel>, Fail> {
    if let Some(r) = release::from_pin(e) {
        return Ok(Some(r));
    }
    if e.github.is_empty() {
        return Ok(None);
    }
    let answer: Value = match crate::paths::fixture() {
        Some(f) => {
            if f.join("offline").exists() {
                return Err(Fail::Offline);
            }
            let all: Value = std::fs::read(f.join("releases.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            match all.get(&e.id) {
                Some(v) => v.clone(),
                None => return Ok(None),
            }
        }
        None => match net::fetch(&release::api_url(e, test), 2_000_000, 20) {
            Ok(b) => serde_json::from_slice(&b).map_err(|_| Fail::Other("GitHub's answer couldn't be read".into()))?,
            Err(Fail::Offline) => return Err(Fail::Offline),
            // GitHub answers a home's (or a dorm's) 61st question in an hour with a no, which looks like "there's none": asked
            // again the way a browser asks, which has no such limit.
            Err(x) => return from_site(e).unwrap_or(Err(match x { Fail::Missing => Fail::Other("GitHub didn't say".into()), x => x })),
        },
    };
    let Some(mut r) = release::pick(e, &answer, test) else { return Ok(None) };
    if r.sha256.is_empty() && !r.sums_url.is_empty() {
        if let Ok(b) = net::fetch(&r.sums_url, 64_000, 20) {
            r.sha256 = release::sum_for(&String::from_utf8_lossy(&b), &r.asset).unwrap_or_default();
        }
    }
    Ok(Some(r))
}

/// The newest release off its web page: its tag (where "latest" leads), its checksums' list, the file's size. No notes.
/// None: the page didn't answer; Ok(None): there's no release.
fn from_site(e: &catalog::Entry) -> Option<Result<Option<Rel>, Fail>> {
    // (all the way: an organization or an app with a new name leads to the new one first)
    let to = net::run_short(20, &["curl", "-sSIL", "-o", "/dev/null", "-w", "%{url_effective}", &format!("https://github.com/{}/releases/latest", e.github)])?;
    let tag = match where_latest_leads(to.trim()) { Latest::Tag(t) => t, Latest::None => return Some(Ok(None)), Latest::NoAnswer => return None };
    let base = format!("https://github.com/{}/releases/download/{tag}", e.github);
    let sums = String::from_utf8_lossy(&net::fetch(&format!("{base}/{}", e.sums), 64_000, 20).ok()?).to_string();
    let Some(mut r) = release::from_sums(e, &tag, &sums) else { return Some(Ok(None)) };
    r.size = net::run_short(20, &["curl", "-sSIL", "-o", "/dev/null", "-w", "%header{content-length}", &r.url]).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    Some(Ok(Some(r)))
}

#[derive(Debug, PartialEq)]
enum Latest { Tag(String), /// It has no release.
    None, NoAnswer }

fn where_latest_leads(to: &str) -> Latest {
    match to.split_once("/releases/tag/") {
        Some((_, t)) if !t.is_empty() => Latest::Tag(t.to_string()),
        _ if to.ends_with("/releases") => Latest::None,
        _ => Latest::NoAnswer,
    }
}

/// Every app's newest release, merged into what was seen before (an app that couldn't be asked keeps what was seen).
pub fn check_all(cat: &Catalog, test: bool) -> Seen {
    let mut seen = release::read_seen();
    let mut asked = 0;
    let mut offline = 0;
    // All at once: a slow answer about one app doesn't keep the others waiting.
    let ask: Vec<&catalog::Entry> = cat.apps.iter().filter(|e| e.kind == Kind::Install && !(e.github.is_empty() && e.pin.is_none())).collect();
    let said: Vec<Result<Option<Rel>, Fail>> = std::thread::scope(|s| {
        let all: Vec<_> = ask.iter().map(|e| s.spawn(move || latest(e, test))).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|_| Err(Fail::Other("looking stopped".into())))).collect()
    });
    for (e, said) in ask.into_iter().zip(said) {
        asked += 1;
        match said {
            // (off the web page there are no notes: the same version seen before, with them, stays)
            Ok(Some(r)) if r.notes.is_empty() && seen.rel_of(e).is_some_and(|o| o.version == r.version && o.sha256 == r.sha256) => {}
            Ok(Some(r)) => {
                seen.put(e, &r);
            }
            Ok(None) => {
                seen.forget(e);
            }
            Err(Fail::Offline) => offline += 1,
            Err(_) => {}
        }
    }
    seen.offline = asked > 0 && offline == asked;
    if !seen.offline {
        seen.checked = crate::files::now();
    }
    seen
}

pub const OFFLINE: &str = "The Hearth Store's list couldn't be looked at. Check that this PC is online and try again.";
/// The list and its signature are two files: for some minutes after a new one is put up, the website can hand out one of them old.
pub const RENEWED: &str = "The Hearth Store's list is being renewed right now, so it couldn't be looked at. Try again in a few minutes.";

/// The signed list from hearthos.fun, kept when it's the owner's and newer (catalog::accept_refresh). Asked only when
/// the image has the key. True: a newer list is in use from now on.
pub fn refresh_catalog(cat: &Catalog) -> bool {
    ask_catalog(cat).unwrap_or(false)
}

/// The same; an error, in words: it couldn't be looked at (so what's here may be old). A list that doesn't fit its signature is asked for once
/// more, past what the website's servers keep; it's never used, and never taken for "nothing newer".
pub fn ask_catalog(cat: &Catalog) -> Result<bool, &'static str> {
    if crate::paths::fixture().is_some() {
        return Ok(false);
    }
    let Some(key) = catalog::built_in_key(&crate::paths::signing_key()) else { return Ok(false) };
    let get = |past: &str| -> Result<(Vec<u8>, String), &'static str> {
        let text = net::fetch(&format!("{CATALOG_URL}{past}"), 1_000_000, 20).map_err(|_| OFFLINE)?;
        let sig = net::fetch(&format!("{CATALOG_URL}.sig{past}"), 1_000, 20).map_err(|_| OFFLINE)?;
        Ok((text, String::from_utf8_lossy(&sig).into_owned()))
    };
    let (text, sig) = get("")?;
    taken(&key, &text, &sig, cat.serial).or_else(|_| {
        let (text, sig) = get(&format!("?{}", crate::files::now()))?;
        taken(&key, &text, &sig, cat.serial)
    })
}

/// What was handed out, looked at: is it newer (and kept)? One that isn't whole and signed says nothing about what's new.
fn taken(key: &[u8; 32], text: &[u8], sig: &str, serial: u64) -> Result<bool, &'static str> {
    if !catalog::verify(key, text, sig) {
        return Err(RENEWED);
    }
    catalog::accept_refresh(key, text, sig, serial).map_err(|_| "The Hearth Store's new list couldn't be saved on this PC. Is the drive full?")
}

/// Updates ready to tell about: (app name, version, updates itself).
pub fn ready(cat: &Catalog, seen: &Seen) -> Vec<(String, String, bool)> {
    let mut v = Vec::new();
    for e in cat.apps.iter().filter(|e| e.kind == Kind::Install) {
        let (Some(i), Some(r)) = (crate::files::installed_here(e).ok(), seen.rel_of(e)) else { continue };
        if crate::app_newer(&r.version, &i.version, &e.old_numbers_up_to) {
            v.push((e.name.clone(), r.version.clone(), e.self_updates));
        }
    }
    v
}

/// The daily check (`hearth-store-app --check`, from the user timer): nothing while a game runs or on a metered
/// connection, or when "Look for updates" is "Only when the Store opens". One notice per new version, if "Tell me
/// when an update is ready" is on. Writes only the Store's cache. Prints what it did.
pub fn daily() -> i32 {
    let prefs = crate::prefs::load();
    if !prefs.daily {
        println!("hearth-store: looking only when the Store opens (Store settings); nothing done");
        return 0;
    }
    if net::game_running() {
        println!("hearth-store: a game is running; looking later");
        return 0;
    }
    if net::metered() {
        println!("hearth-store: on a metered connection; looking later");
        return 0;
    }
    let mut cat = catalog::load();
    if refresh_catalog(&cat) {
        cat = catalog::load();
    }
    let mut seen = check_all(&cat, prefs.test);
    let mut new_told = Vec::new();
    if prefs.notify {
        for (name, ver, own) in ready(&cat, &seen) {
            let k = format!("{name} {ver}");
            if seen.told.contains(&k) {
                continue;
            }
            let body = if own { format!("Open {name} to update it.") } else { "Open the Hearth Store to update it.".to_string() };
            if net::run_short(5, &["notify-send", "-a", &*hearth_ui::words::word("Hearth Store"), "-i", "system-software-update", &format!("{name} {ver} is ready"), &body]).is_some() {
                new_told.push(k);
            }
        }
    }
    seen.told.extend(new_told);
    // "Install updates by themselves" (store-w11-6; off unless the person turned it on): Hearth parts' quick updates
    // only (each signed and checked by hearth-part, the built-in one kept to fall back on), never test versions, never
    // while a game runs (checked above), and the person is told what changed.
    if prefs.auto && !seen.offline {
        let (hearth, _) = crate::this_pc();
        for e in cat.apps.iter().filter(|e| !e.test) {
            // (never system parts: they ask for the admin password, so only when you press Update)
            let Some(p) = e.part.as_ref().filter(|p| !p.system) else { continue };
            // A Store app (not in this Hearth OS) only updates once you've got it: never installed by itself.
            if !e.cant.is_empty() {
                continue; // (it can't work on this Hearth: nothing to tell about)
            }
            let store = e.kind == crate::catalog::Kind::Store;
            let have = crate::parts::have(&p.id);
            let up = if store { crate::parts::store_offer(p, have.as_ref(), &hearth) } else { crate::parts::offer(p, have.as_ref(), &hearth) };
            let Some(up) = up else { continue };
            // (hearth-part has looked at this very version and it can't run on this PC: not fetched again each time)
            if crate::parts::refused(&p.id).is_some_and(|(v, _)| v == up.version) {
                continue;
            }
            match crate::parts::install(up) {
                Ok(_) => {
                    if store {
                        let _ = crate::parts::store_menu(e);
                    }
                    println!("hearth-store: {} updated to {} by itself", e.name, up.version);
                    let _ = net::run_short(5, &["notify-send", "-a", &*hearth_ui::words::word("Hearth Store"), "-i", "system-software-update", &format!("{} is on {}", e.name, up.version), "Updated by itself (Store settings › Install updates by themselves)."]);
                }
                Err(err) => println!("hearth-store: {} {} didn't install: {err}", e.name, up.version),
            }
        }
    }
    let _ = release::write_seen(&seen);
    println!("hearth-store: checked {} apps{}", seen.apps.len(), if seen.offline { " (offline)" } else { "" });
    0
}

#[cfg(test)]
mod asked {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn a_list_with_the_signature_of_another_isnt_nothing_new() {
        let k = SigningKey::from_bytes(&[7; 32]);
        let sign = |t: &[u8]| k.sign(t).to_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>();
        let (old, new) = (br#"{"serial": 4, "apps": []}"#, br#"{"serial": 5, "apps": []}"#);
        let key = k.verifying_key().to_bytes();
        assert_eq!(taken(&key, new, &sign(old), 4), Err(RENEWED));
        assert_eq!(taken(&key, old, &sign(new), 4), Err(RENEWED));
        assert_eq!(taken(&key, old, "", 4), Err(RENEWED));
        assert_eq!(taken(&key, old, &sign(old), 4), Ok(false), "the one that's here already");
    }
}

#[cfg(test)]
mod latest_tests {
    use super::*;
    #[test]
    fn a_new_name_isnt_no_release() {
        assert_eq!(where_latest_leads("https://github.com/Brackhorn/hearth-ai-command-center/releases/tag/v3.15.0"), Latest::Tag("v3.15.0".into()));
        assert_eq!(where_latest_leads("https://github.com/Brackhorn/Forge/releases"), Latest::None);
        for no in ["https://github.com/Brackhorn/hearth-ai-command-center/releases/latest", "https://github.com/a/b/releases/tag/", ""] { assert_eq!(where_latest_leads(no), Latest::NoAnswer, "{no}"); }
    }
}
