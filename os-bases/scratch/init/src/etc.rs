//! /etc: the system's own files (read-only, changed by updates) with what's changed on this PC on top, kept on the
//! data partition (`/data/system/etc`): people's accounts, Wi-Fi networks, the PC's name, the time zone.
//!
//! Changes don't belong to a slot or an update: they're there whichever one starts. Two things would go wrong if that
//! were all, so they're taken care of at every start, before anything reads /etc:
//!
//!  * a file that says how *this* system works (SYSTEM below, and the list in /etc/hearth/system-files) must be the
//!    running system's: a changed copy left from an older one is set aside (/data/system/etc/aside), never used;
//!  * accounts are one file for people and for the system's own users: an update's new system users are put into the
//!    kept files, and people stay as they are.

use std::collections::HashMap;
use std::path::Path;

/// Always the running system's own, never a kept copy.
const SYSTEM: [&str; 5] = ["hearth/services", "hearth/system-files", "os-release", "ld.so.conf", "ld.so.cache"];

fn fields(l: &str) -> Vec<&str> {
    l.split(':').collect()
}

fn id_of(l: &str) -> Option<u32> {
    fields(l).get(2)?.parse().ok()
}

/// passwd or group: the kept file with the system's own accounts (under 1000, and nobody) as this system has them.
/// People, their groups and who's in a group stay. None: nothing to change.
pub fn merge_accounts(system: &str, kept: &str, group: bool) -> Option<String> {
    let is_system = |l: &str| id_of(l).is_some_and(|n| !(1000..65000).contains(&n));
    let mut out: Vec<String> = kept.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
    for l in system.lines().filter(|l| is_system(l)) {
        let name = fields(l)[0];
        match out.iter().position(|k| fields(k)[0] == name) {
            // a new group the image puts its placeholder person in is one for everyone who uses this PC's screen
            None if group && !kept.lines().any(|x| fields(x)[0] == "hearth") => {
                let people = kept.lines().find(|x| fields(x)[0] == "video").and_then(|x| x.rsplit(':').next()).unwrap_or("");
                let f = fields(l);
                let members: Vec<&str> = f.get(3).unwrap_or(&"").split(',').flat_map(|m| if m == "hearth" { people.split(',').collect() } else { vec![m] }).filter(|m| !m.is_empty()).collect();
                out.push(format!("{}:{}:{}:{}", name, f.get(1).unwrap_or(&"x"), f.get(2).unwrap_or(&""), members.join(",")));
            }
            None => out.push(l.to_string()),
            Some(i) if group => {
                // the system's number, and everyone either file puts in it
                let (s, k) = (fields(l), fields(&out[i]).iter().map(|x| x.to_string()).collect::<Vec<_>>());
                let mut members: Vec<&str> = k.get(3).map(|m| m.split(',').filter(|m| !m.is_empty()).collect()).unwrap_or_default();
                for m in s.get(3).map(|m| m.split(',')).into_iter().flatten().filter(|m| !m.is_empty()) {
                    // the image's placeholder person isn't added to a PC that has its own people
                    if !members.contains(&m) && (m != "hearth" || kept.lines().any(|x| fields(x)[0] == "hearth")) {
                        members.push(m);
                    }
                }
                let line = format!("{}:{}:{}:{}", name, s.get(1).unwrap_or(&"x"), s.get(2).unwrap_or(&""), members.join(","));
                out[i] = line;
            }
            // root's shell or name may have been changed by hand; only the number has to be the system's
            Some(i) if id_of(&out[i]) != id_of(l) => out[i] = l.to_string(),
            Some(_) => {}
        }
    }
    let text = out.join("\n") + "\n";
    (text != kept).then_some(text)
}

/// shadow: names the system has and the kept file doesn't.
pub fn merge_shadow(system: &str, kept: &str, names: &str) -> Option<String> {
    let have: Vec<&str> = kept.lines().map(|l| fields(l)[0]).collect();
    let accounts: HashMap<&str, ()> = names.lines().map(|l| (fields(l)[0], ())).collect();
    let more: Vec<&str> = system.lines().filter(|l| !l.is_empty() && !have.contains(&fields(l)[0]) && accounts.contains_key(fields(l)[0])).collect();
    (!more.is_empty()).then(|| format!("{}\n{}\n", kept.trim_end(), more.join("\n")))
}

/// Writes a file whole beside the old one and moves it over, with the same owner and permissions.
pub fn replace(file: &Path, text: &str, mode: u32) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mode = std::fs::metadata(file).map(|m| m.permissions().mode() & 0o7777).unwrap_or(mode);
    let tmp = file.with_file_name(format!(".{}.new", file.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.set_permissions(std::fs::Permissions::from_mode(mode))?;
    f.sync_all()?;
    std::fs::rename(&tmp, file)?;
    if let Some(d) = file.parent() {
        let _ = std::fs::File::open(d).and_then(|d| d.sync_all());
    }
    Ok(())
}

/// Gets the kept folder ready for this system (`etc`: the system's own). Says what it did.
pub fn prepare(etc: &Path, base: &Path) -> Vec<String> {
    let mut said = Vec::new();
    let upper = base.join("upper");
    for d in ["upper", "work", "aside"] {
        if let Err(e) = std::fs::create_dir_all(base.join(d)) {
            said.push(format!("couldn't make {}: {e}", base.join(d).display()));
        }
    }
    let more = std::fs::read_to_string(etc.join("hearth/system-files")).unwrap_or_default();
    let own = more.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.split('/').any(|p| p == ".."));
    for name in SYSTEM.into_iter().chain(own) {
        let kept = upper.join(name.trim_start_matches('/'));
        if std::fs::symlink_metadata(&kept).is_err() {
            continue;
        }
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let to = base.join("aside").join(format!("{}-{secs}", name.replace('/', "-")));
        match std::fs::rename(&kept, &to) {
            Ok(()) => said.push(format!("/etc/{name} is this system's own again (a changed copy was set aside: {})", to.display())),
            Err(e) => said.push(format!("couldn't set the changed /etc/{name} aside: {e}")),
        }
    }
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    for (name, group) in [("passwd", false), ("group", true)] {
        let kept = upper.join(name);
        if let (Some(s), Some(k)) = (read(&etc.join(name)), read(&kept)) {
            if let Some(t) = merge_accounts(&s, &k, group) {
                match replace(&kept, &t, 0o644) {
                    Ok(()) => said.push(format!("/etc/{name}: this system's own accounts brought up to date")),
                    Err(e) => said.push(format!("couldn't bring /etc/{name} up to date: {e}")),
                }
            }
        }
    }
    let kept = upper.join("shadow");
    if let (Some(s), Some(k), Some(names)) = (read(&etc.join("shadow")), read(&kept), read(&upper.join("passwd"))) {
        if let Some(t) = merge_shadow(&s, &k, &names) {
            if let Err(e) = replace(&kept, &t, 0o600) {
                said.push(format!("couldn't bring /etc/shadow up to date: {e}"));
            }
        }
    }
    said
}

/// A person with an account here.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
}

/// The people in a passwd file (numbers from 1000), in order of their number.
pub fn people(passwd: &str) -> Vec<Person> {
    let mut v: Vec<Person> = passwd
        .lines()
        .filter_map(|l| {
            let f = fields(l);
            let uid: u32 = f.get(2)?.parse().ok()?;
            let name = f[0].to_string();
            ((1000..60000).contains(&uid) && !name.is_empty() && !name.contains('/') && !name.starts_with('.')).then(|| Person { name, uid, gid: f.get(3).and_then(|g| g.parse().ok()).unwrap_or(uid) })
        })
        .collect();
    v.sort_by_key(|p| p.uid);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYS: &str = "root:x:0:0:root:/root:/bin/sh\nmessagebus:x:18:18:D-Bus:/run/dbus:/bin/false\nrtkit:x:22:22::/:/bin/false\nhearth:x:1000:1000:Hearth:/home/hearth:/bin/sh\n";

    #[test]
    fn an_updates_new_system_users_come_in_and_people_stay() {
        let kept = "root:x:0:0:root:/root:/bin/sh\nmessagebus:x:81:81:D-Bus:/run/dbus:/bin/false\nsam:x:1000:1000:Sam:/home/sam:/bin/bash\n";
        let t = merge_accounts(SYS, kept, false).unwrap();
        assert!(t.contains("rtkit:x:22") && t.contains("sam:x:1000") && t.contains("messagebus:x:18:18"), "{t}");
        assert!(!t.contains("hearth:"), "the image's placeholder person doesn't come back: {t}");
        assert_eq!(merge_accounts(SYS, &t, false), None, "nothing to do the next time");
        assert_eq!(people(&t), [Person { name: "sam".into(), uid: 1000, gid: 1000 }]);
    }

    #[test]
    fn groups_keep_their_people() {
        let sys = "root:x:0:\nwheel:x:10:hearth\nvideo:x:44:hearth\nseat:x:45:hearth,greeter\nhearth:x:1000:\n";
        let kept = "root:x:0:\nwheel:x:10:sam\nvideo:x:39:sam,kim\nsam:x:1000:\n";
        let t = merge_accounts(sys, kept, true).unwrap();
        assert!(t.contains("video:x:44:sam,kim\n") && t.contains("wheel:x:10:sam\n") && t.contains("seat:x:45:sam,kim,greeter\n"), "{t}");
        assert!(!t.contains("\nhearth:"), "{t}");
        assert_eq!(merge_accounts(sys, &t, true), None);
    }

    #[test]
    fn passwords_stay_and_new_system_users_get_a_line() {
        let t = merge_shadow("root:*:::::::\nrtkit:!:::::::\nhearth:!:::::::\n", "root:*:::::::\nsam:$6$x$y:1::::::\n", "root:x:0\nrtkit:x:22\nsam:x:1000\n").unwrap();
        assert!(t.contains("sam:$6$x$y") && t.contains("rtkit:!") && !t.contains("hearth"), "{t}");
    }

    #[test]
    fn a_kept_copy_of_the_systems_own_file_is_set_aside() {
        let d = std::env::temp_dir().join(format!("hearth-etc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (etc, base) = (d.join("etc"), d.join("kept"));
        std::fs::create_dir_all(etc.join("hearth/services")).unwrap();
        std::fs::create_dir_all(base.join("upper/hearth/services")).unwrap();
        std::fs::write(base.join("upper/hearth/services/old.service"), "run = /bin/gone").unwrap();
        std::fs::write(base.join("upper/hostname"), "sams-pc").unwrap();
        std::fs::write(etc.join("passwd"), SYS).unwrap();
        std::fs::write(base.join("upper/passwd"), "root:x:0:0::/root:/bin/sh\nsam:x:1000:1000::/home/sam:/bin/sh\n").unwrap();
        let said = prepare(&etc, &base);
        assert!(said.iter().any(|s| s.contains("set aside")), "{said:?}");
        assert!(!base.join("upper/hearth/services").exists());
        assert_eq!(std::fs::read_to_string(base.join("upper/hostname")).unwrap(), "sams-pc");
        assert!(std::fs::read_to_string(base.join("upper/passwd")).unwrap().contains("rtkit"));
        assert!(prepare(&etc, &base).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
