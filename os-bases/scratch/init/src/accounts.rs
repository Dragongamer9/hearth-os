//! The accounts: /etc/passwd, group and shadow, the files every Linux program knows, kept on the data partition with the
//! rest of this PC's /etc (so they survive updates and both slots share them). Reading them, making a person's account
//! (the first start's page and the installer: hearth-people), and who signs in by themselves (/etc/hearth/signin.json).
//! Passwords are only ever stored hashed (SHA-512 crypt, many rounds), for PAM to check.

use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub full: String,
    pub home: String,
    pub shell: String,
    /// Every group's number they're in, their own first.
    pub groups: Vec<u32>,
}

/// Where the first start's page asks for the first account (hearth-login answers).
pub const FIRST_SOCKET: &str = "/run/hearth/first-start";

/// The groups a person's account gets: sound, the screen, printers and drives. wheel is the administrators. Never "input": every
/// program of theirs could read the keyboard. Controllers are handed over by udev and logind.
pub const GROUPS: [&str; 7] = ["audio", "video", "render", "lp", "plugdev", "netdev", "users"];

fn text(etc: &Path, file: &str) -> String {
    std::fs::read_to_string(etc.join(file)).unwrap_or_default()
}

pub fn all(etc: &Path) -> Vec<Person> {
    let groups = text(etc, "group");
    text(etc, "passwd")
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() < 7 {
                return None;
            }
            let gid = f[3].parse().ok()?;
            let mut mine = vec![gid];
            for g in groups.lines() {
                let g: Vec<&str> = g.split(':').collect();
                if g.len() >= 4 && g[3].split(',').any(|m| m == f[0]) {
                    if let Ok(n) = g[2].parse() {
                        if !mine.contains(&n) {
                            mine.push(n);
                        }
                    }
                }
            }
            Some(Person { name: f[0].into(), uid: f[2].parse().ok()?, gid, full: f[4].split(',').next().unwrap_or("").into(), home: f[5].into(), shell: f[6].into(), groups: mine })
        })
        .collect()
}

/// By name, or by number.
pub fn lookup(who: &str) -> Option<Person> {
    lookup_in(Path::new("/etc"), who)
}

pub fn lookup_in(etc: &Path, who: &str) -> Option<Person> {
    if who.is_empty() {
        return None;
    }
    let all = all(etc);
    all.iter().find(|p| p.name == who).or_else(|| who.parse().ok().and_then(|n: u32| all.iter().find(|p| p.uid == n))).cloned()
}

/// A group's number, by name (or a number as it is).
pub fn group(name: &str) -> Option<u32> {
    name.parse().ok().or_else(|| {
        text(Path::new("/etc"), "group").lines().find_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() >= 3 && f[0] == name { f[2].parse().ok() } else { None }
        })
    })
}

/// The system comes with a stand-in person (this name, number 1000, no way to sign in): it holds the place, and the
/// groups, of the PC's first person, who replaces it.
pub const STAND_IN: &str = "hearth";

/// The people with an account here (not the system's own accounts, nor the stand-in).
pub fn people(etc: &Path) -> Vec<Person> {
    all(etc).into_iter().filter(|p| p.name != STAND_IN && (1000..60000).contains(&p.uid) && !p.shell.ends_with("nologin") && !p.shell.ends_with("/false")).collect()
}

/// Writes a file whole, or not at all: a temporary one first, then renamed over it.
fn write_whole(path: &Path, text: &str, mode: u32) -> std::io::Result<()> {
    let tmp = PathBuf::from(format!("{}.hearth-new", path.display()));
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().create_new(true).write(true).mode(mode).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.set_permissions(std::fs::Permissions::from_mode(mode))?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)
}

/// The same lock useradd and passwd take (/etc/.pwd.lock), so two changes at once can't lose each other.
fn lock(etc: &Path) -> std::io::Result<std::fs::File> {
    use std::os::fd::AsRawFd;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(etc.join(".pwd.lock"))?;
    let mut l: libc::flock = unsafe { std::mem::zeroed() };
    l.l_type = libc::F_WRLCK as _;
    for _ in 0..150 {
        if unsafe { libc::fcntl(f.as_raw_fd(), libc::F_SETLK, &l) } == 0 {
            return Ok(f);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(std::io::Error::other("the accounts are being changed by something else"))
}

/// A person's account to make.
#[derive(Clone, Debug, Default)]
pub struct New {
    pub name: String,
    pub full: String,
    /// Empty: no password (they press Enter at the login screen).
    pub password: String,
    pub admin: bool,
}

/// Why a name can't be an account's, in plain words.
pub fn name_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("Type a name for the account.");
    }
    if [STAND_IN, "admin", "system", "liveuser", "nogroup"].contains(&name) {
        return Some("Hearth uses that name itself: pick another.");
    }
    if name.len() > 31 {
        return Some("That's too long: 31 letters at most.");
    }
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Some("It has to start with a small letter.");
    }
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
        return Some("Only small letters (a to z), numbers, - and _.");
    }
    None
}

pub fn hash(password: &str) -> Result<String, String> {
    if password.is_empty() {
        return Ok(String::new());
    }
    let p = sha_crypt::Sha512Params::new(200_000).map_err(|e| format!("{e:?}"))?;
    sha_crypt::sha512_simple(password, &p).map_err(|e| format!("{e:?}"))
}

/// Makes the account in `etc` (the running system's, or a disk the installer is filling). The folder in Users is the
/// caller's to make (layout.rs). The password's line is written first, so an account never exists without it.
pub fn add(etc: &Path, new: &New) -> Result<Person, String> {
    if let Some(p) = name_problem(&new.name) {
        return Err(p.into());
    }
    if new.full.contains([':', '\n', ',']) || new.password.contains(['\n', '\0']) {
        return Err("A name can't have a colon, a comma or a line break in it.".into());
    }
    let hashed = hash(&new.password)?;
    let _lock = lock(etc).map_err(|e| e.to_string())?;
    let not_it = |l: &&str| l.split(':').next() != Some(STAND_IN);
    let mut passwd = std::fs::read_to_string(etc.join("passwd")).map_err(|e| format!("the accounts can't be read ({e}): nothing changed"))?;
    let groups = std::fs::read_to_string(etc.join("group")).map_err(|e| format!("the groups can't be read ({e}): nothing changed"))?;
    let shadow = match std::fs::read_to_string(etc.join("shadow")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("the passwords can't be read ({e}): nothing changed")),
    };
    if passwd.lines().chain(groups.lines()).any(|l| l.split(':').next() == Some(new.name.as_str())) {
        return Err(format!("There's already an account called {}.", new.name));
    }
    // The stand-in goes, and its groups are the first person's.
    let passwd_now = passwd;
    let first = passwd_now.lines().any(|l| !not_it(&l));
    passwd = passwd_now.lines().filter(not_it).map(|l| format!("{l}\n")).collect();
    let groups: String = groups.lines().filter(not_it).map(|l| format!("{l}\n")).collect();
    let taken: Vec<u32> = passwd.lines().chain(groups.lines()).filter_map(|l| l.split(':').nth(2)?.parse().ok()).collect();
    let uid = (1000..60000).find(|n| !taken.contains(n)).ok_or("there's no room for another account")?;
    passwd.push_str(&format!("{0}:x:{uid}:{uid}:{1}:/home/{0}:/bin/bash\n", new.name, new.full));
    let mut lines: Vec<String> = groups.lines().map(str::to_string).collect();
    for l in lines.iter_mut() {
        let f: Vec<&str> = l.split(':').collect();
        let g = f[0].to_string();
        let mut members: Vec<&str> = f.get(3).unwrap_or(&"").split(',').filter(|m| !m.is_empty()).collect();
        if first && members.contains(&STAND_IN) {
            members.retain(|m| *m != STAND_IN);
            if g != "wheel" || new.admin {
                members.push(&new.name);
            }
            *l = format!("{}:{}:{}:{}", g, f.get(1).unwrap_or(&"x"), f.get(2).unwrap_or(&""), members.join(","));
            continue;
        }
        if GROUPS.contains(&g.as_str()) || (new.admin && g == "wheel") {
            let sep = if l.ends_with(':') { "" } else { "," };
            l.push_str(&format!("{sep}{}", new.name));
        }
    }
    lines.push(format!("{}:x:{uid}:", new.name));
    let days = crate::services::now_unix() / 86400;
    // A line left from an account that was removed goes.
    let mut shadow: String = shadow.lines().filter(|l| not_it(l) && l.split(':').next() != Some(new.name.as_str())).map(|l| format!("{l}\n")).collect();
    shadow.push_str(&format!("{}:{hashed}:{days}:0:99999:7:::\n", new.name));
    write_whole(&etc.join("shadow"), &shadow, 0o600).map_err(|e| e.to_string())?;
    write_whole(&etc.join("group"), &(lines.join("\n") + "\n"), 0o644).map_err(|e| e.to_string())?;
    write_whole(&etc.join("passwd"), &passwd, 0o644).map_err(|e| e.to_string())?;
    sub_ids(etc);
    lookup_in(etc, &new.name).ok_or_else(|| "the account wasn't there after making it".into())
}

/// A range of numbers of their own for every person (/etc/subuid, /etc/subgid): what's inside a container (Podman) counts as
/// somebody there without being anybody here. Lines that are there stay as they are.
pub fn sub_ids(etc: &Path) {
    for file in ["subuid", "subgid"] {
        let old = text(etc, file);
        let has = |n: &str, uid: u32| old.lines().any(|l| l.split(':').next().is_some_and(|x| x == n || x == uid.to_string()));
        let mut next = old.lines().filter_map(|l| { let mut f = l.split(':').skip(1); Some(f.next()?.parse::<u64>().ok()? + f.next()?.parse::<u64>().ok()?) }).max().unwrap_or(0).max(524_288);
        let mut new = old.clone();
        if !new.is_empty() && !new.ends_with('\n') {
            new.push('\n');
        }
        for p in people(etc).iter().filter(|p| !has(&p.name, p.uid)) {
            new.push_str(&format!("{}:{next}:65536\n", p.name));
            next += 65536;
        }
        if new != old {
            let _ = write_whole(&etc.join(file), &new, 0o644);
        }
    }
}

/// How signing in goes (/etc/hearth/signin.json, the installer's and the first start's choice).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    /// auto: straight to the desktop. start: the password when the PC starts. always: when it starts and when it wakes.
    pub mode: String,
    pub user: String,
}

const SIGN_IN: &str = "hearth/signin.json";

/// The choice, or nothing when there's none that can be read (then the sign-in screen asks: the safe one).
pub fn sign_in(etc: &Path) -> Option<SignIn> {
    let read = |f: PathBuf| {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()?;
        let mode = v["mode"].as_str().filter(|m| ["auto", "start", "always"].contains(m))?;
        Some(SignIn { mode: mode.into(), user: v["user"].as_str().unwrap_or("").into() })
    };
    read(etc.join(SIGN_IN)).or_else(|| {
        // The one before it, but never to let someone in without asking.
        let old = read(etc.join(format!("{SIGN_IN}.bak")))?;
        Some(SignIn { mode: if old.mode == "auto" { "start".into() } else { old.mode }, user: old.user })
    })
}

/// Where Settings and the desktop look for the same choice: there while the login screen asks.
pub const ASKS: &str = "nimbus/no-autologin";

/// Keeps the choice; anything else in the file stays, and the one before is kept as .bak. The mark Settings' switch reads
/// says the same, so it shows what was picked when the account was made.
pub fn set_sign_in(etc: &Path, s: &SignIn) -> std::io::Result<()> {
    let f = etc.join(SIGN_IN);
    std::fs::create_dir_all(etc.join("hearth"))?;
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    let mut v: serde_json::Value = serde_json::from_str(&old).ok().filter(serde_json::Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    if !old.is_empty() {
        write_whole(&etc.join(format!("{SIGN_IN}.bak")), &old, 0o644)?;
    }
    v["mode"] = s.mode.clone().into();
    v["user"] = s.user.clone().into();
    write_whole(&f, &format!("{v}\n"), 0o644)?;
    let mark = etc.join(ASKS);
    if s.mode == "auto" {
        match std::fs::remove_file(&mark) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else if mark.exists() {
        Ok(())
    } else {
        std::fs::create_dir_all(etc.join("nimbus"))?;
        write_whole(&mark, "", 0o644)
    }
}

/// Who signs in by themselves when the PC starts, if anyone.
pub fn auto_sign_in(etc: &Path) -> Option<Person> {
    // (without their files nobody signs in, by itself least of all: home.rs)
    if Path::new(crate::home::MISSING).exists() {
        return None;
    }
    let s = sign_in(etc).filter(|s| s.mode == "auto")?;
    people(etc).into_iter().find(|p| p.name == s.user)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn etc(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-accounts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("passwd"), "root:x:0:0:root:/root:/bin/sh\npolkitd:x:27:27::/:/bin/false").unwrap();
        std::fs::write(d.join("group"), "root:x:0:\nwheel:x:10:\naudio:x:29:\nvideo:x:44:someone\n").unwrap();
        std::fs::write(d.join("shadow"), "root:!:1::::::\n").unwrap();
        d
    }

    #[test]
    fn a_person_gets_an_account_with_a_hashed_password() {
        let d = etc("add");
        let p = add(&d, &New { name: "chris".into(), full: "Chris Smith".into(), password: "fire side".into(), admin: true }).unwrap();
        assert_eq!((p.uid, p.home.as_str(), p.full.as_str()), (1000, "/home/chris", "Chris Smith"));
        assert_eq!(p.groups, [1000, 10, 29, 44]);
        let shadow = std::fs::read_to_string(d.join("shadow")).unwrap();
        let line = shadow.lines().find(|l| l.starts_with("chris:")).unwrap();
        assert!(line.starts_with("chris:$6$rounds=200000$") && !shadow.contains("fire side"), "{line}");
        assert!(sha_crypt::sha512_check("fire side", line.split(':').nth(1).unwrap()).is_ok());
        assert!(sha_crypt::sha512_check("fireside", line.split(':').nth(1).unwrap()).is_err());
        assert_eq!(std::fs::metadata(d.join("shadow")).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(std::fs::read_to_string(d.join("group")).unwrap().contains("video:x:44:someone,chris\n"));
        // the same name again, or a system account's: refused, nothing changed
        let before = std::fs::read_to_string(d.join("passwd")).unwrap();
        assert!(add(&d, &New { name: "chris".into(), ..Default::default() }).is_err());
        assert!(add(&d, &New { name: "polkitd".into(), ..Default::default() }).is_err());
        assert_eq!(std::fs::read_to_string(d.join("passwd")).unwrap(), before);
        // no password, not an administrator
        let q = add(&d, &New { name: "dad".into(), ..Default::default() }).unwrap();
        assert_eq!((q.uid, q.groups.contains(&10)), (1001, false));
        assert!(std::fs::read_to_string(d.join("shadow")).unwrap().contains("\ndad::"));
        assert_eq!(people(&d).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["chris", "dad"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_first_person_takes_the_stand_ins_place() {
        let d = etc("standin");
        std::fs::write(d.join("passwd"), "root:x:0:0:root:/root:/bin/sh\nhearth:x:1000:1000:Hearth:/home/hearth:/bin/bash\n").unwrap();
        std::fs::write(d.join("group"), "wheel:x:10:hearth\nseat:x:45:greeter,hearth\nvideo:x:44:\nhearth:x:1000:\n").unwrap();
        std::fs::write(d.join("shadow"), "root:!:1::::::\nhearth:!:1::::::\n").unwrap();
        assert!(people(&d).is_empty());
        let p = add(&d, &New { name: "sam".into(), admin: true, ..Default::default() }).unwrap();
        assert_eq!((p.uid, p.gid), (1000, 1000));
        assert_eq!(std::fs::read_to_string(d.join("group")).unwrap(), "wheel:x:10:sam\nseat:x:45:greeter,sam\nvideo:x:44:sam\nsam:x:1000:\n");
        assert!(!std::fs::read_to_string(d.join("shadow")).unwrap().contains("hearth"));
        assert!(!std::fs::read_to_string(d.join("passwd")).unwrap().contains("hearth"));
        // numbers of their own for containers: everybody different ones, and never changed once they're there
        assert_eq!(std::fs::read_to_string(d.join("subuid")).unwrap(), "sam:524288:65536\n");
        add(&d, &New { name: "kim".into(), ..Default::default() }).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("subgid")).unwrap(), "sam:524288:65536\nkim:589824:65536\n");
        std::fs::write(d.join("subuid"), "sam:100000:65536").unwrap();
        sub_ids(&d);
        assert_eq!(std::fs::read_to_string(d.join("subuid")).unwrap(), "sam:100000:65536\nkim:524288:65536\n");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn names() {
        for bad in ["", "hearth", "Chris", "1a", "a b", "a:b", "-a", &"a".repeat(32)] {
            assert!(name_problem(bad).is_some(), "{bad}");
        }
        assert!(name_problem("chris-2_b").is_none());
    }

    #[test]
    fn who_signs_in_by_themselves() {
        let d = etc("auto");
        let set = |m: &str, u: &str| set_sign_in(&d, &SignIn { mode: m.into(), user: u.into() }).unwrap();
        assert_eq!(auto_sign_in(&d), None);
        add(&d, &New { name: "chris".into(), ..Default::default() }).unwrap();
        set("auto", "chris");
        assert_eq!(auto_sign_in(&d).unwrap().name, "chris");
        assert!(!d.join(ASKS).exists());
        set("auto", "nobody-here");
        assert_eq!(auto_sign_in(&d), None);
        set("auto", "root");
        assert_eq!(auto_sign_in(&d), None, "never the system's own accounts");
        set("start", "chris");
        assert!(d.join(ASKS).exists(), "Settings' switch says it asks");
        set("auto", "chris");
        assert!(!d.join(ASKS).exists());
        set("auto", "root");
        set("start", "chris");
        assert_eq!(auto_sign_in(&d), None);
        // a broken file: the one before it (never a guess that lets someone in)
        std::fs::write(d.join(SIGN_IN), "{\"mode\":").unwrap();
        assert_eq!(sign_in(&d).unwrap(), SignIn { mode: "start".into(), user: "root".into() });
        assert_eq!(auto_sign_in(&d), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
