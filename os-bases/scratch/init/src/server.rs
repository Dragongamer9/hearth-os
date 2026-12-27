//! What Hearth OS on Debian's home server keeps outside people's folders, brought along as a copy when a PC gets this Hearth beside it (moving.rs;
//! the table: ../../apps/HOME-SERVER.md). Debian's own is only read, never written to. What's in people's folders (the server apps' data) is where
//! it was, for both systems.
//!
//! It's all secret-bearing (passwords, keys): only names and sizes are ever said, never what's in a file.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::btrfs;
use crate::install::{e2s, R};

/// (what it's called, in Debian's /etc or /var/lib, the place). A name ending in * is every file that begins so.
const THINGS: [(&str, Root, &str); 23] = [
    ("Shared folders", Root::Etc, "samba/smb.conf"),
    ("Shared folders", Root::Etc, "samba/hearth-*"),
    ("Shared folders", Root::Etc, "samba/.hearth-*"),
    ("Shared folders", Root::Lib, "samba/private"),
    ("Settings of the home server", Root::Etc, "hearth/home-server*"),
    ("Settings of the home server", Root::Lib, "hearth/home-server-*"),
    ("Remote desktop", Root::Etc, "hearth/remote-desktop.nft"),
    ("Backups", Root::Etc, "hearth/backup"),
    ("Backups", Root::Etc, "hearth/backup-receiver"),
    ("Tailscale", Root::Lib, "tailscale"),
    ("A UPS", Root::Etc, "nut"),
    ("Jellyfin", Root::Lib, "hearth/jellyfin"),
    ("Jellyfin", Root::Lib, "hearth/apps/jellyfin"),
    ("AI models", Root::Lib, "hearth/apps/ollama"),
    ("AI models", Root::Lib, "hearth-ollama"),
    ("AI models", Root::Lib, "private/hearth-ollama"),
    ("The home's DNS and game cache", Root::Etc, "hearth/server-dns.json"),
    ("The home's DNS and game cache", Root::Lib, "hearth/server-dns/*"),
    ("Rules for the server", Root::Etc, "hearth/server-rules.json"),
    ("Rules for the server", Root::Lib, "hearth/server-rules.json"),
    ("Rules for the server", Root::Lib, "hearth/power-history.json"),
    ("AI sharing", Root::Etc, "hearth/ai-share.nft"),
    ("AI sharing", Root::Etc, "hearth/ai-share.off"),
];
const SHARES_ONLY: &str = "Hearth home server person (sharing only)";
const GROUP: &str = "hearth-share";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Root {
    Etc,
    Lib,
}

impl Root {
    /// Where it goes on this Hearth's data partition.
    fn here(self) -> &'static str {
        match self {
            Root::Etc => "system/etc/upper",
            Root::Lib => "programdata",
        }
    }
}

/// Somebody who may only open shared folders: no home, no sign-in.
#[derive(Clone, Debug, PartialEq)]
struct Sharer {
    name: String,
    uid: u32,
    gid: u32,
    secret: String,
}

#[derive(Clone, Debug, Default)]
pub struct Server {
    /// (what it's called, where it is from the file system's top, where it goes from the data partition's, bytes)
    things: Vec<(&'static str, PathBuf, PathBuf, u64)>,
    drives: Vec<String>,
    /// Drives' places written down by the drive's order (/dev/sdb1): another drive could be there next time, so they don't come along.
    pub unplaced: Vec<String>,
    sharers: Vec<Sharer>,
    group: Option<u32>,
}

pub fn size(p: &Path) -> std::io::Result<u64> {
    let m = std::fs::symlink_metadata(p)?;
    if !m.is_dir() {
        return Ok(if m.is_file() { m.blocks() * 512 } else { 0 });
    }
    std::fs::read_dir(p)?.try_fold(4096, |n, e| Ok(n + size(&e?.path())?))
}

fn files(p: &Path) -> std::io::Result<u64> {
    let m = std::fs::symlink_metadata(p)?;
    if !m.is_dir() {
        return Ok(1);
    }
    std::fs::read_dir(p)?.try_fold(0, |n, e| Ok(n + files(&e?.path())?))
}

/// The places a line of THINGS means: itself, or all that begin so.
fn found(root: &Path, place: &str) -> std::io::Result<Vec<String>> {
    let Some(start) = place.strip_suffix('*') else {
        return Ok(root.join(place).symlink_metadata().is_ok().then(|| place.to_string()).into_iter().collect());
    };
    let (dir, start) = start.rsplit_once('/').unwrap_or(("", start));
    let list = match std::fs::read_dir(root.join(dir)) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut v = Vec::new();
    for e in list {
        let n = e?.file_name().to_string_lossy().into_owned();
        // (a file somebody was still writing, or its spare copy from before, isn't one of its own)
        // (the game cache is up to 500 GB and fills itself again)
        if n == "cache" && dir.ends_with("server-dns") {
            continue;
        }
        if n.starts_with(start) && !n.ends_with(".new") && !n.ends_with(".tmp") {
            v.push(format!("{dir}/{n}"));
        }
    }
    v.sort();
    Ok(v)
}

fn rows(etc: &Path, f: &str) -> R<Vec<Vec<String>>> {
    let t = std::fs::read_to_string(etc.join(f)).map_err(|e| format!("Debian's accounts can't be read ({f}: {e})"))?;
    Ok(t.lines().map(|l| l.split(':').map(str::to_string).collect()).collect())
}

/// Reads what there is. `top`: Debian's file system; `dep` its system and `var` its /var, both in it.
pub fn read(top: &Path, dep: &Path, var: &Path) -> R<Server> {
    let (etc, lib) = (dep.join("etc"), var.join("lib"));
    let mut s = Server::default();
    for (what, root, place) in THINGS {
        let at = if root == Root::Etc { &etc } else { &lib };
        for f in found(at, place).map_err(|e| format!("{what} can't be read ({e})"))? {
            let from = at.join(&f);
            let bytes = size(&from).map_err(|e| format!("{what} can't be read ({e})"))?;
            if from.is_dir() && files(&from).map_err(|e| format!("{what} can't be read ({e})"))? == 0 {
                continue; // (made for later, with nothing in it)
            }
            s.things.push((what, from.strip_prefix(top).map_err(e2s)?.to_path_buf(), Path::new(root.here()).join(&f), bytes));
        }
    }
    // Samba's own settings are on every Debian: they're somebody's only when something is shared.
    if !s.things.iter().any(|t| t.1.to_string_lossy().contains("samba/hearth-")) {
        s.things.retain(|t| t.0 != "Shared folders");
    }
    match std::fs::read_to_string(etc.join("fstab")) {
        Ok(t) => {
            for l in t.lines().filter(|l| !l.trim_start().starts_with('#')) {
                let f: Vec<&str> = l.split_whitespace().collect();
                let (Some(source), Some(at)) = (f.first(), f.get(1)) else { continue };
                if !at.starts_with("/var/mnt/") && !at.starts_with("/mnt/") {
                    continue;
                }
                if ["UUID=", "PARTUUID=", "/dev/disk/by-uuid/", "/dev/disk/by-partuuid/", "/dev/disk/by-id/"].iter().any(|p| source.starts_with(p)) {
                    s.drives.push(l.to_string());
                } else {
                    s.unplaced.push(format!("{source} at {at}"));
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("the list of drives can't be read ({e})")),
    }
    let shadow = rows(&etc, "shadow")?;
    for l in rows(&etc, "passwd")?.iter().filter(|l| l.len() >= 7 && l[4] == SHARES_ONLY) {
        let (Ok(uid), Ok(gid)) = (l[2].parse(), l[3].parse()) else { continue };
        let secret = shadow.iter().find(|x| x[0] == l[0]).map(|x| x[1..].join(":")).unwrap_or("!:20000::::::".into());
        s.sharers.push(Sharer { name: l[0].clone(), uid, gid, secret });
    }
    s.group = rows(&etc, "group")?.iter().find(|g| g.len() > 2 && g[0] == GROUP).and_then(|g| g[2].parse().ok());
    Ok(s)
}

impl Server {
    pub fn has(&self, what: &str) -> bool {
        self.things.iter().any(|t| t.0 == what)
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty() && self.drives.is_empty()
    }

    pub fn bytes(&self) -> u64 {
        self.things.iter().map(|t| t.3).sum()
    }

    /// What comes along, by name, with how much it is.
    pub fn names(&self) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = Vec::new();
        for (what, _, _, n) in &self.things {
            match v.iter_mut().find(|x| x.0 == *what) {
                Some(x) => x.1 += n,
                None => v.push((what.to_string(), *n)),
            }
        }
        let people = self.sharers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
        v.extend((!self.sharers.is_empty()).then(|| (format!("People who only share: {people}"), 0)));
        v.extend(self.drives.iter().filter_map(|d| Some((format!("The drive at {}", d.split_whitespace().nth(1)?), 0))));
        v
    }

    /// Adds the people who only share to this Hearth's account files, with the numbers they have: what they own on a shared drive carries those.
    /// An account or a number that's something else here is a reason not to go on, never one to give them another.
    pub fn accounts(&self, passwd: &mut String, group: &mut String, shadow: &mut String) -> R<()> {
        let has = |text: &str, name: &str, id: u32, at: usize| {
            text.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|l| l[0] == name || l.get(at).and_then(|n| n.parse().ok()) == Some(id)).map(|l| l[0].to_string())
        };
        let taken = |who: &str, by: String| Err(format!("{who}, who opens shared folders, has the same number or name as this Hearth's own \"{by}\""));
        for p in &self.sharers {
            if let Some(by) = has(passwd, &p.name, p.uid, 2).or_else(|| has(group, &p.name, p.gid, 2)) {
                return taken(&p.name, by);
            }
            passwd.push_str(&format!("{}:x:{}:{}:{SHARES_ONLY}:/nonexistent:/usr/sbin/nologin\n", p.name, p.uid, p.gid));
            group.push_str(&format!("{}:x:{}:\n", p.name, p.gid));
            shadow.push_str(&format!("{}:{}\n", p.name, p.secret));
        }
        if let Some(g) = self.group {
            let members = self.sharers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(",");
            // (this Hearth may have the group itself: with the same number it's the same one)
            let ours = format!("{GROUP}:x:{g}:");
            if let Some(l) = group.lines().find(|l| l.starts_with(&ours)).map(str::to_string) {
                let all = [&l[ours.len()..], &members].into_iter().filter(|m| !m.is_empty()).collect::<Vec<_>>().join(",");
                *group = group.replacen(&l, &format!("{ours}{all}"), 1);
                return Ok(());
            }
            if let Some(by) = has(group, GROUP, g, 2) {
                return taken("The group of people", by);
            }
            group.push_str(&format!("{GROUP}:x:{g}:{members}\n"));
        }
        Ok(())
    }

    /// Copies it all: `top` is Debian's file system (only read), `data` this Hearth's data partition. A thing is under another name until all of it is
    /// there, so a power cut never leaves half of one that looks whole.
    pub fn put(&self, top: &Path, data: &Path) -> R<()> {
        for (what, from, to, _) in &self.things {
            let to = data.join(to);
            let up = to.parent().ok_or("no folder for it")?;
            std::fs::create_dir_all(up).map_err(|e| format!("{what} can't be brought along ({e})"))?;
            // (the folder it's in has the rights it has on Debian: /var/lib/private is only root's)
            if let Some(d) = from.parent().filter(|d| d.ends_with("private")) {
                let m = std::fs::metadata(top.join(d)).map_err(e2s)?;
                std::fs::set_permissions(up, m.permissions()).map_err(e2s)?;
            }
            let half = up.join(format!(".{}.half", to.file_name().unwrap_or_default().to_string_lossy()));
            clear(&half)?;
            clear(&to)?;
            btrfs::copy_tree(&top.join(from), &half).and_then(|_| std::fs::rename(&half, &to)).map_err(|e| format!("{what} can't be brought along ({e})"))?;
        }
        if !self.drives.is_empty() {
            let f = data.join(Root::Etc.here()).join("fstab");
            let mut t = std::fs::read_to_string(&f).unwrap_or_default();
            for d in self.drives.iter().filter(|d| !t.contains(d.as_str())).cloned().collect::<Vec<_>>() {
                if !t.is_empty() && !t.ends_with('\n') {
                    t.push('\n');
                }
                t.push_str(&d);
                t.push('\n');
            }
            crate::etc::replace(&f, &t, 0o644).map_err(e2s)?;
        }
        Ok(())
    }
}

fn clear(p: &Path) -> R<()> {
    match p.symlink_metadata() {
        Err(_) => Ok(()),
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p).map_err(e2s),
        Ok(_) => std::fs::remove_file(p).map_err(e2s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn debian(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-server-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |f: &str, t: &str| {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), t).unwrap();
        };
        put("dep/etc/passwd", "root:x:0:0:root:/root:/bin/bash\nsam:x:1000:1000:Sam:/var/home/sam:/bin/bash\ntv:x:990:989:Hearth home server person (sharing only):/nonexistent:/usr/sbin/nologin\n");
        put("dep/etc/group", "root:x:0:\nhearth-share:x:988:tv\ntv:x:989:\n");
        put("dep/etc/shadow", "root:!:1::::::\ntv:!:20100::::::\n");
        put("dep/etc/fstab", "# hearth-home-server\n/dev/sda1 / btrfs\nUUID=0f0e-11 /var/mnt/Big btrfs defaults,nofail 0 0 # hearth-home-server\nUUID=0f0e-12 /mnt/Mine ntfs3 defaults 0 0\n/dev/sdb1 /mnt/Order ext4 defaults 0 0\n");
        put("dep/etc/samba/smb.conf", "[global]\n");
        put("dep/etc/samba/hearth-home-server.conf", "[Films]\n");
        put("dep/etc/samba/hearth-home-server.conf.new", "[Fil");
        put("dep/etc/samba/.hearth-home-server-started", "");
        put("dep/etc/samba/other.conf", "not Hearth's\n");
        put("dep/etc/hearth/backup/password", "secret\n");
        std::fs::set_permissions(d.join("dep/etc/hearth/backup/password"), std::fs::Permissions::from_mode(0o600)).unwrap();
        put("var/lib/samba/private/passdb.tdb", "tdb");
        put("var/lib/tailscale/tailscaled.state", "{}");
        put("var/lib/hearth/home-server-backups.json", "{}");
        put("var/lib/hearth/unlock/record.json", "{}");
        put("var/lib/hearth/server-dns/cache/big", "a game");
        put("var/lib/hearth/server-dns/names", "a name");
        d
    }

    #[test]
    fn all_of_a_home_server_comes_along_and_debians_stays_as_it_is() {
        let d = debian("all");
        let s = read(&d, &d.join("dep"), &d.join("var")).unwrap();
        let names: Vec<String> = s.names().into_iter().map(|n| n.0).collect();
        assert_eq!(names, ["Shared folders", "Settings of the home server", "Backups", "Tailscale", "The home's DNS and game cache", "People who only share: tv", "The drive at /var/mnt/Big", "The drive at /mnt/Mine"]);
        assert_eq!(s.unplaced, ["/dev/sdb1 at /mnt/Order"]);
        let data = d.join("data");
        s.put(&d, &data).unwrap();
        s.put(&d, &data).unwrap(); // (again, after a power cut)
        let up = data.join("system/etc/upper");
        assert_eq!(std::fs::read_to_string(up.join("samba/hearth-home-server.conf")).unwrap(), "[Films]\n");
        assert!(up.join("samba/.hearth-home-server-started").exists() && data.join("programdata/samba/private/passdb.tdb").exists() && data.join("programdata/tailscale/tailscaled.state").exists());
        assert!(!up.join("samba/other.conf").exists() && !up.join("samba/hearth-home-server.conf.new").exists() && !data.join("programdata/hearth/unlock").exists() && !data.join("programdata/hearth/server-dns/cache").exists() && data.join("programdata/hearth/server-dns/names").exists());
        assert_eq!(std::fs::metadata(up.join("hearth/backup/password")).unwrap().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(up.join("fstab")).unwrap(), "UUID=0f0e-11 /var/mnt/Big btrfs defaults,nofail 0 0 # hearth-home-server\nUUID=0f0e-12 /mnt/Mine ntfs3 defaults 0 0\n");
        assert_eq!(std::fs::read_to_string(d.join("dep/etc/samba/hearth-home-server.conf")).unwrap(), "[Films]\n");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn people_who_only_share_keep_their_numbers_or_it_stops() {
        let d = debian("people");
        let s = read(&d, &d.join("dep"), &d.join("var")).unwrap();
        let (mut p, mut g, mut h) = ("root:x:0:0::/root:/bin/sh\n".to_string(), "root:x:0:\n".to_string(), "root:!:1::::::\n".to_string());
        s.accounts(&mut p, &mut g, &mut h).unwrap();
        assert!(p.contains("tv:x:990:989:Hearth home server person (sharing only):/nonexistent:/usr/sbin/nologin\n") && g.contains("tv:x:989:\n") && g.contains("hearth-share:x:988:tv\n") && h.contains("tv:!:20100::::::\n"));
        let mut theirs = "hearth-share:x:988:\n".to_string();
        s.accounts(&mut String::new(), &mut theirs, &mut String::new()).unwrap();
        assert!(theirs.contains("hearth-share:x:988:tv\n") && theirs.matches("hearth-share").count() == 1, "{theirs}");
        let e = s.accounts(&mut "fprint:x:990:990::/:/bin/false\n".to_string(), &mut String::new(), &mut String::new()).unwrap_err();
        assert!(e.contains("tv") && e.contains("fprint"), "{e}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_pc_that_is_no_home_server_has_nothing_to_bring() {
        let d = debian("none");
        for f in ["dep/etc/samba", "dep/etc/hearth", "var/lib"] {
            std::fs::remove_dir_all(d.join(f)).unwrap();
        }
        for f in ["dep/etc/samba", "var/lib/samba/private", "var/lib/tailscale"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
        }
        std::fs::write(d.join("dep/etc/samba/smb.conf"), "[global]\n").unwrap();
        std::fs::write(d.join("dep/etc/fstab"), "").unwrap();
        std::fs::write(d.join("dep/etc/passwd"), "sam:x:1000:1000:Sam:/home/sam:/bin/bash\n").unwrap();
        let s = read(&d, &d.join("dep"), &d.join("var")).unwrap();
        assert!(s.is_empty() && s.names().is_empty() && s.bytes() == 0);
        std::fs::remove_dir_all(d).unwrap();
    }
}
