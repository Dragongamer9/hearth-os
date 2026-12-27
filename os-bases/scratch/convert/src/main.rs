//! hearth-convert: another system's package becomes one of Hearth's own (../apps/HEARTH-PACKAGE.md, "Converting"). A proof: no page leads to
//! it, and it's in no system.
//!
//!   hearth-convert look WHAT            what it is, what comes along, what can't. Runs nothing of it
//!   hearth-convert make WHAT [--own]    light first, tried; then with its own little system, tried. What came out is said as JSON
//!   hearth-convert pack ID              one signed .hearth of what was made (and of the small system it stands on, once); where they are
//!   hearth-convert check FILE           who made a .hearth, what's in it. Refused: one that was changed, isn't whole, isn't signed
//!   hearth-convert install FILE...      puts them in, all or nothing, by one write
//!   hearth-convert back                 one press back: all the last change changed, together
//!   hearth-convert remove ID            off this PC
//!   hearth-convert start                what's installed is there for this start
//!   hearth-convert try ID               starts it where nobody sees it, uses it a little, and says what happened
//!   hearth-convert run ID [COMMAND...]  starts it (as the person who asks)
//!
//! WHAT: a file, an address, or deb:NAME, rpm:NAME, arch:NAME, nix:NAME (from that distribution). All of it is in $HEARTH_CONVERT (/data/convert).

mod boxed;
#[path = "../../init/src/elf.rs"]
mod elf;
mod get;
mod installed;
mod package;
mod read;
mod screen;
mod view;
mod words;

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use boxed::Box_;
use read::{Package, What};
use serde_json::{json, Value};

type R<T> = Result<T, String>;

pub fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn root() -> PathBuf {
    std::env::var("HEARTH_CONVERT").unwrap_or("/data/convert".into()).into()
}

fn say(step: &str, text: &str) {
    println!("{}", json!({"step": step, "text": text}));
}

const LONG: Duration = Duration::from_secs(1800);

/// How each distribution's own tools are asked, with what they'd bring along by themselves there (what's "recommended" too: some don't start without). `{}`: the package's file.
struct Kind {
    id: &'static str,
    image: (&'static str, &'static str, &'static str),
    /// What most windows need, once for all of its apps.
    common: &'static str,
    cache: &'static str,
    get: &'static str,
    install: &'static str,
    by_name: &'static str,
}

const KINDS: [Kind; 3] = [
    Kind { id: "deb", image: ("public.ecr.aws", "docker/library/debian", "trixie"), cache: "/var/cache/apt/archives",
        common: "printf '#!/bin/sh\\nexit 101\\n' > /usr/sbin/policy-rc.d; chmod 755 /usr/sbin/policy-rc.d; apt-get update && apt-get install -y --no-install-recommends libgl1-mesa-dri libegl1 libegl-mesa0 libgl1 gir1.2-gtk-3.0 gir1.2-gtk-4.0 gir1.2-adw-1 librsvg2-common adwaita-icon-theme libqt6widgets6 qt6-wayland python3-gi libgles2 libglx-mesa0 mesa-vulkan-drivers fonts-dejavu-core ca-certificates xkb-data libasound2-plugins",
        get: "apt-get install -y --download-only {}", install: "apt-get install -y {}", by_name: "cd /x && apt-get download NAME" },
    Kind { id: "rpm", image: ("quay.io", "fedora/fedora", "43"), cache: "/var/cache/libdnf5",
        common: "echo keepcache=1 >> /etc/dnf/dnf.conf; dnf install -y --setopt=install_weak_deps=False mesa-dri-drivers mesa-libEGL mesa-libGL libglvnd-gles libglvnd-egl libglvnd-glx mesa-libgbm mesa-vulkan-drivers dejavu-sans-fonts xkeyboard-config gtk3 gtk4 libadwaita librsvg2 adwaita-icon-theme qt6-qtbase-gui qt6-qtwayland python3-gobject",
        get: "dnf install -y --setopt=keepcache=1 --downloadonly {}", install: "dnf install -y -C {}", by_name: "cd /x && dnf download --arch x86_64 --arch noarch NAME" },
    Kind { id: "arch", image: ("ghcr.io", "archlinux/archlinux", "base"), cache: "/var/cache/pacman/pkg",
        common: "(pacman-key --init && pacman-key --populate archlinux) >/dev/null 2>&1; pacman -Syu --noconfirm --disable-sandbox && pacman -S --noconfirm --needed --disable-sandbox mesa libglvnd vulkan-swrast vulkan-icd-loader ttf-dejavu xkeyboard-config gtk3 gtk4 libadwaita librsvg adwaita-icon-theme qt6-base qt6-wayland python-gobject",
        get: "pacman -U -w --noconfirm --disable-sandbox {}", install: "pacman -U --noconfirm --disable-sandbox {}", by_name: "pacman -Swdd --noconfirm --disable-sandbox --cachedir /x NAME" },
];

impl Kind {
    fn base(&self) -> PathBuf {
        root().join("base").join(self.id)
    }
    fn common_dir(&self) -> PathBuf {
        root().join("base").join(format!("{}-common", self.id))
    }
    fn cache_dir(&self) -> PathBuf {
        root().join("cache").join(self.id)
    }

    fn a_box(&self, upper: PathBuf, x: Option<PathBuf>, common: bool, net: bool) -> Box_<'_> {
        let mut layers = vec![self.base()];
        if common {
            layers.push(self.common_dir());
        }
        let mut binds = vec![(self.cache_dir(), self.cache)];
        if let Some(x) = x {
            binds.push((x, "/x"));
        }
        Box_ { layers, upper, net, binds, env: vec![("DEBIAN_FRONTEND", "noninteractive")] }
    }

    /// The distribution's smallest system, and what most windows need on top. Made once.
    fn ready(&self) -> R<()> {
        let (base, done, cache) = (self.base(), self.base().with_extension("done"), self.cache_dir());
        if done.exists() {
            return Ok(());
        }
        let (h, n, t) = self.image;
        say("get", &format!("the smallest system of its kind ({n}:{t}), once for all"));
        let down = root().join("down");
        std::fs::create_dir_all(&down).map_err(e2s)?;
        // The same is at Docker's own place too, for when one of them has had enough of us for a while.
        let (parts, digest) = get::image(h, n, t, &down).or_else(|e| {
            let there = if self.id == "deb" { n.trim_start_matches("docker/").to_string() } else { format!("library/{}", n.split('/').next().unwrap_or(n)) };
            get::image("registry-1.docker.io", &there, if self.id == "arch" { "latest" } else { t }, &down).map_err(|f| format!("{e}; and {f}"))
        })?;
        open_up(&[base.parent().unwrap(), cache.parent().unwrap()])?;
        boxed::make(|| {
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(&base)?;
            std::fs::create_dir_all(&cache)?;
            for p in &parts {
                image_part(p, &base)?;
            }
            Ok(())
        })
        .map_err(|e| format!("the small system can't be unpacked: {e}"))?;
        for p in parts {
            let _ = std::fs::remove_file(p);
        }
        say("get", "what most windows need, once for all");
        let (code, t) = self.a_box(self.common_dir(), None, false, true).run(&["/bin/sh", "-c", self.common], LONG).map_err(e2s)?;
        if code != 0 {
            return Err(format!("the small system couldn't be made ready: {}", tail(&t)));
        }
        // Places something of Hearth's is put at later: who starts an app may make nothing in it.
        let (code, t) = self
            .a_box(self.common_dir(), None, false, false)
            .run(&["/bin/sh", "-c", "mkdir -p /usr/local/share/fonts /usr/local/share/icons /home /run /opt; touch /etc/hosts /etc/machine-id /etc/resolv.conf"], LONG)
            .map_err(e2s)?;
        if code != 0 {
            return Err(format!("the small system couldn't be made ready: {}", tail(&t)));
        }
        std::fs::write(done, digest).map_err(e2s)
    }
}

/// Folders the box's root may make things in.
fn open_up(dirs: &[&Path]) -> R<()> {
    use std::os::unix::fs::{chown, PermissionsExt};
    std::fs::create_dir_all(root()).map_err(e2s)?;
    std::fs::set_permissions(root(), PermissionsExt::from_mode(0o755)).map_err(e2s)?;
    for d in dirs {
        std::fs::create_dir_all(d).map_err(e2s)?;
        chown(d, Some(boxed::BASE), Some(boxed::BASE)).map_err(e2s)?;
        std::fs::set_permissions(d, PermissionsExt::from_mode(0o755)).map_err(e2s)?;
    }
    Ok(())
}

/// One part of an image over what's there: ".wh.NAME" takes NAME away.
fn image_part(p: &Path, to: &Path) -> std::io::Result<()> {
    let mut f = std::fs::File::open(p)?;
    let mut start = [0; 4];
    f.read_exact(&mut start)?;
    let f = std::fs::File::open(p)?;
    let r: Box<dyn Read> = match start {
        [0x1f, 0x8b, ..] => Box::new(flate2::read::MultiGzDecoder::new(f)),
        [0x28, 0xb5, 0x2f, 0xfd] => Box::new(ruzstd::StreamingDecoder::new(f).map_err(|e| std::io::Error::other(e.to_string()))?),
        _ => Box::new(f),
    };
    let mut a = tar::Archive::new(r);
    a.set_preserve_permissions(true);
    a.set_preserve_ownerships(true);
    a.set_overwrite(true);
    for e in a.entries()? {
        let mut e = e?;
        let path = e.path()?.into_owned();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(gone) = name.strip_prefix(".wh.") {
            let d = to.join(path.parent().unwrap_or(Path::new("")));
            if gone != ".wh..opq" && gone != ".opq" {
                let g = d.join(gone);
                let _ = std::fs::remove_file(&g).or_else(|_| std::fs::remove_dir_all(&g));
            }
            continue;
        }
        if e.header().entry_type().is_character_special() || e.header().entry_type().is_block_special() {
            continue;
        }
        e.unpack_in(to)?;
    }
    Ok(())
}

pub fn tail(t: &str) -> String {
    let l: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    l[l.len().saturating_sub(6)..].join(" / ").chars().rev().take(900).collect::<Vec<_>>().into_iter().rev().collect()
}

/// Where a file of a package goes in an app's own folder, so it's in the same place here: Hearth's /usr/bin is its /bin.
fn here(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        out.push(c);
        for _ in 0..4 {
            let host = Path::new("/").join(&out);
            match std::fs::read_link(&host) {
                Ok(to) if host.is_dir() => {
                    let t = host.parent().unwrap_or(Path::new("/")).join(to);
                    let mut n = PathBuf::new();
                    for c in t.components() {
                        match c {
                            std::path::Component::ParentDir => {
                                n.pop();
                            }
                            std::path::Component::Normal(x) => n.push(x),
                            _ => {}
                        }
                    }
                    out = n;
                }
                _ => break,
            }
        }
    }
    out
}

/// The package's files in a folder, nothing run, no more rights than a file needs.
fn take_out(p: &Package, to: &Path, only: Option<&dyn Fn(&Path) -> bool>, place: bool) -> std::io::Result<()> {
    use std::os::unix::fs::{symlink, PermissionsExt};
    p.each(&mut |e, r| {
        if e.path.as_os_str().is_empty() || only.is_some_and(|f| !f(&e.path)) || p.kind == "arch" && e.path.to_string_lossy().starts_with('.') {
            return Ok(());
        }
        let at = to.join(if place { here(&e.path) } else { e.path.clone() });
        // (a link in the way, made by the package, must not lead a later file out)
        let mut q = to.to_path_buf();
        for c in at.strip_prefix(to).unwrap().parent().into_iter().flat_map(|p| p.components()) {
            q.push(c);
            if q.symlink_metadata().is_ok_and(|m| m.is_symlink()) && !q.canonicalize().is_ok_and(|x| x.starts_with(to)) {
                return Err(std::io::Error::other("a file that leads out of the package"));
            }
        }
        if let Some(d) = at.parent() {
            std::fs::create_dir_all(d)?;
        }
        if e.what != What::Dir {
            let _ = std::fs::remove_file(&at);
        }
        match &e.what {
            What::File => {
                std::io::copy(r, &mut std::fs::File::create(&at)?)?;
                std::fs::set_permissions(&at, PermissionsExt::from_mode(e.mode & 0o755 | 0o444))?;
            }
            What::Dir => std::fs::create_dir_all(&at)?,
            What::Link(t) => symlink(t, &at)?,
            What::Same(t) => {
                let t = read::inside(t).ok_or_else(|| std::io::Error::other("a file that leads out of the package"))?;
                std::fs::hard_link(to.join(if place { here(&t) } else { t }), &at)?;
            }
            What::Other => {}
        }
        Ok(())
    })
}

pub fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), out),
            Ok(_) => out.push(e.path()),
            _ => {}
        }
    }
}

const ADDED: &str = "usr/lib/hearth-added";

/// Every library the programs in `own` need: in it, in Hearth, or brought from `pool`. (What's brought, what a part of it would miss); or
/// why it can't run on what Hearth has. A library nothing in it asks for by name (an add-on for another desktop, often) may miss something:
/// the program goes on without it.
fn libraries(own: &Path, pools: &[PathBuf], packages: &Path) -> R<(BTreeSet<String>, BTreeSet<String>)> {
    let (mut mine, mut theirs) = (vec![], vec![]);
    walk(own, &mut mine);
    for p in pools {
        // (its own libraries' folders: a small system has more)
        for d in ["usr/lib", "usr/lib64", "lib", "lib64"] {
            if !p.join(d).is_symlink() {
                walk(&p.join(d), &mut theirs);
            }
        }
    }
    theirs.retain(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(".so")));
    let mut have = BTreeSet::new();
    for l in ["libc.so.6", "libm.so.6", "libstdc++.so.6", "libgcc_s.so.1"] {
        have.extend(std::fs::read(Path::new("/usr/lib").join(l)).ok().and_then(|b| elf::read(&b)).map(|e| e.defines).unwrap_or_default());
    }
    // Which libraries come in one package: some open another by name while they run (NSS does), which nothing in them says.
    let together: Vec<Vec<PathBuf>> = std::fs::read_dir(packages).into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).map(|t| t.lines().map(|l| pools[0].join(l)).collect()).collect();
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let is_elf = |f: &Path| {
        let mut start = [0; 4];
        std::fs::File::open(f).and_then(|mut x| x.read_exact(&mut start)).is_ok() && &start == b"\x7fELF"
    };
    let (extra, mut todo): (Vec<PathBuf>, Vec<PathBuf>) = mine.iter().filter(|f| is_elf(f)).cloned().partition(|f| name(f).contains(".so"));
    let (mut brought, mut seen, mut missed) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for sure in [true, false] {
        if !sure {
            todo = extra.clone();
        }
        while let Some(f) = todo.pop() {
            if !seen.insert(f.clone()) {
                continue;
            }
            let Some(e) = std::fs::read(&f).ok().and_then(|d| elf::read(&d)) else { continue };
            let mut no = |why: String| {
                if sure {
                    Err(why)
                } else {
                    missed.insert(why);
                    Ok(())
                }
            };
            if let Some(v) = e.versions.iter().find(|v| ["GLIBC_", "GLIBCXX_", "CXXABI_"].iter().any(|p| v.starts_with(p)) && !have.contains(*v)) {
                no(format!("{} wants newer parts than Hearth has ({v})", name(&f)))?;
                continue;
            }
            for n in e.needs {
                if let Some(p) = mine.iter().find(|p| name(p) == n) {
                    todo.push(p.clone());
                    continue;
                }
                if brought.contains(&n) || ["/usr/lib", "/lib", "/lib64"].iter().any(|d| Path::new(d).join(&n).exists()) {
                    continue;
                }
                let Some(from) = theirs.iter().find(|p| name(p) == n && p.exists()) else {
                    no(format!("{} needs {n}, which isn't in it, in Hearth, or in what comes with it", name(&f)))?;
                    continue;
                };
                let to = own.join(ADDED).join(&n);
                std::fs::create_dir_all(to.parent().unwrap()).map_err(e2s)?;
                std::fs::copy(from, &to).map_err(|e| format!("{n}: {e}"))?;
                brought.insert(n);
                todo.push(to);
                for with in together.iter().filter(|l| l.contains(from)).flatten().filter(|w| w.parent() == from.parent()) {
                    let to = own.join(ADDED).join(name(with));
                    if !to.exists() && std::fs::copy(with, &to).is_ok() {
                        brought.insert(name(with));
                    }
                }
            }
        }
    }
    Ok((brought, missed))
}

fn size_of(d: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let (mut l, mut seen) = (vec![], BTreeSet::new());
    walk(d, &mut l);
    l.iter().filter_map(|p| p.symlink_metadata().ok()).filter(|m| seen.insert(m.ino())).map(|m| m.len()).sum()
}

fn id_of(kind: &str, name: &str) -> String {
    format!("{kind}-{}", name.chars().map(|c| if c.is_ascii_alphanumeric() || ".+-".contains(c) { c } else { '-' }).collect::<String>())
}

/// The package's file: as given, from an address, or from its distribution by name.
fn fetch(what: &str) -> R<PathBuf> {
    if let Some((k, name)) = what.split_once(':').filter(|(k, _)| KINDS.iter().any(|x| x.id == *k)) {
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || ".+-_".contains(c)) || name.starts_with('-') {
            return Err("that's no package's name".into());
        }
        let k = KINDS.iter().find(|x| x.id == k).unwrap();
        k.ready()?;
        let x = root().join("x").join(id_of(k.id, name));
        open_up(&[&root().join("x"), &root().join("x/upper")])?;
        let y = x.clone();
        boxed::make(move || {
            let _ = std::fs::remove_dir_all(&y);
            std::fs::create_dir_all(&y)
        })
        .map_err(e2s)?;
        let (code, t) = k.a_box(root().join("x/upper").join(k.id), Some(x.clone()), true, true).run(&["/bin/sh", "-c", &k.by_name.replace("NAME", name)], LONG).map_err(e2s)?;
        let mut l = vec![];
        walk(&x, &mut l);
        return l.into_iter().find(|p| !p.to_string_lossy().ends_with(".sig")).filter(|_| code == 0).ok_or(format!("{name} can't be got: {}", tail(&t)));
    }
    if what.starts_with("https://") {
        let d = root().join("down");
        std::fs::create_dir_all(&d).map_err(e2s)?;
        let p = d.join(format!("package-{:x}", what.bytes().fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b.into()))));
        get::file(what, &p)?;
        return Ok(p);
    }
    Ok(what.into())
}

fn write_json(p: &Path, v: &Value) -> R<()> {
    let n = p.with_extension("new");
    std::fs::write(&n, serde_json::to_vec_pretty(v).map_err(e2s)?).and_then(|()| std::fs::rename(&n, p)).map_err(e2s)
}

fn make(what: &str, only_own: bool) -> R<Value> {
    let begun = Instant::now();
    if let Some(name) = what.strip_prefix("nix:") {
        return nix(name, begun);
    }
    if let Some(why) = what.split_once(':').filter(|(k, _)| KINDS.iter().any(|x| x.id == *k)).and_then(|(_, n)| words::in_the_store(n)) {
        return Ok(json!({"kind": "none", "why": why}));
    }
    let file = fetch(what)?;
    let p = Package::read(&std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?)?;
    let found = words::look(&p).map_err(e2s)?;
    if let Some(n) = found["never"].as_str() {
        return Ok(json!({"kind": "none", "why": n, "found": found}));
    }
    let k = KINDS.iter().find(|k| k.id == p.kind).unwrap();
    let id = id_of(k.id, p.get("name"));
    let app = root().join("apps").join(&id);
    k.ready()?;
    std::fs::create_dir_all(root().join("apps")).map_err(e2s)?;
    let _ = std::fs::remove_dir_all(&app);
    open_up(&[&app, &app.join("own")])?;
    // 1: everything it needs, with the internet, nothing run
    let x = root().join("x").join(format!("{id}-file"));
    open_up(&[&root().join("x"), &x])?;
    let ext = match k.id {
        "deb" => "p.deb",
        "rpm" => "p.rpm",
        _ => "p.pkg.tar.zst",
    };
    std::fs::copy(&file, x.join(ext)).map_err(e2s)?;
    std::fs::set_permissions(x.join(ext), std::os::unix::fs::PermissionsExt::from_mode(0o644)).map_err(e2s)?;
    say("get", "what it needs, from its distribution, each part checked by its own tools");
    let layer = app.join("own/layer");
    let inside = format!("/x/{ext}");
    let (code, t) = k.a_box(app.join("own/get"), Some(x.clone()), true, true).run(&["/bin/sh", "-c", &k.get.replace("{}", &inside)], LONG).map_err(e2s)?;
    let got = (code == 0).then_some(()).ok_or(tail(&t));
    let mut out = json!({"id": id, "found": found, "light": {}, "own": {}});
    let (d, n, s) = found_main(&found);
    let sum = get::sum(&file)?;
    // 2, 3: light, and tried
    if !only_own {
        say("light", "tried on what Hearth has, nothing of it run while putting it together");
        let r = (|| -> R<Value> {
            got.clone()?;
            let (mut cached, pool, files) = (vec![], root().join("pool").join(k.id), app.join("files"));
            walk(&k.cache_dir(), &mut cached);
            for c in cached.iter().filter(|c| [".deb", ".rpm", ".pkg.tar.zst"].iter().any(|e| c.to_string_lossy().ends_with(e))) {
                let mark = pool.join("read").join(c.file_name().unwrap());
                if mark.exists() {
                    continue;
                }
                std::fs::create_dir_all(mark.parent().unwrap()).map_err(e2s)?;
                let mut its = vec![];
                if let Ok(q) = std::fs::read(c).map_err(e2s).and_then(|b| Package::read(&b)) {
                    let is_lib = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().contains(".so"));
                    take_out(&q, &pool.join("files"), Some(&is_lib), false).map_err(e2s)?;
                    let _ = q.each(&mut |e, _| {
                        if is_lib(&e.path) {
                            its.push(e.path.display().to_string());
                        }
                        Ok(())
                    });
                }
                std::fs::write(mark, its.join("\n")).map_err(e2s)?;
            }
            take_out(&p, &files, None, true).map_err(e2s)?;
            let (added, missed) = libraries(&files, &[pool.join("files"), k.base(), k.common_dir()], &pool.join("read"))?;
            let m = json!({"id": id, "how": "light", "found": found, "version": p.get("version"), "where": what, "sha256": sum, "kind": k.id, "main": {"desktops": d, "command": n, "service": s}});
            write_json(&app.join("app.json"), &m)?;
            Ok(json!({"libraries_added": added, "parts_that_miss_something": missed, "size": size_of(&files), "tried": view::try_it(&id)?}))
        })();
        match r {
            Ok(v) if v["tried"]["ok"] == true => {
                out["light"] = v;
                out["kind"] = json!("light");
                out["seconds"] = json!(begun.elapsed().as_secs());
                return Ok(out);
            }
            Ok(v) => out["light"] = v,
            Err(e) => out["light"] = json!({"why_not": e}),
        }
    }
    // 4: its own little system. Its scripts run here, in the box, without the internet
    say("own", "set up in its own little system, in the closed box, without the internet");
    if let Err(e) = got {
        out["kind"] = json!("neither");
        out["why"] = json!(format!("it wants parts its distribution doesn't have (any more): {e}"));
        return Ok(out);
    }
    let (code, t) = k.a_box(layer.clone(), Some(x), true, false).run(&["/bin/sh", "-c", &k.install.replace("{}", &inside)], LONG).map_err(e2s)?;
    if code != 0 {
        out["own"] = json!({"why_not": format!("its own tools couldn't install it: {}", tail(&t))});
        out["kind"] = json!("neither");
        return Ok(out);
    }
    no_more_rights(&layer);
    write_json(&app.join("app.json"), &json!({"id": id, "how": "own", "found": found, "version": p.get("version"), "where": what, "sha256": sum, "kind": k.id, "main": {"desktops": d, "command": n, "service": s}}))?;
    let tried = view::try_it(&id)?;
    out["kind"] = json!(if tried["ok"] == true { "own" } else { "neither" });
    if tried["ok"] != true && tried["what"] == "service" && found["services_with_full_rights"].as_array().is_some_and(|l| l.contains(&s)) {
        out["why"] = json!("it's a service that wants full rights over the whole PC, which it doesn't get from being converted");
    }
    // What it asks on the system's message bus, that no part of Hearth answers.
    let names = |d: &Path| -> BTreeSet<String> {
        std::fs::read_dir(d.join("usr/share/dbus-1/system-services")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().trim_end_matches(".service").to_string()).collect()
    };
    // (systemd's own: here Hearth's own programs do that)
    const SYSTEMD: [&str; 14] = ["home1", "hostname1", "import1", "locale1", "login1", "machine1", "network1", "oom1", "portable1", "resolve1", "systemd1", "sysupdate1", "timedate1", "timesync1"];
    let behind: Vec<String> = names(&layer).difference(&names(Path::new("/"))).filter(|n| !n.strip_prefix("org.freedesktop.").is_some_and(|n| SYSTEMD.contains(&n))).cloned().collect();
    if tried["ok"] != true && out["why"].is_null() {
        let rights = found["services_with_full_rights"].as_array().is_some_and(|l| !l.is_empty());
        let part = if rights { "a service of its own that wants full rights over the whole PC".to_string() } else { behind.join(", ") };
        if !part.is_empty() {
            out["why"] = json!(format!("it didn't work when it was tried. This part of it stays behind, which may be why: {part}"));
        }
    }
    out["own"] = json!({"services_that_stay_behind": behind, "size": size_of(&layer), "shared": size_of(&k.base()) + size_of(&k.common_dir()), "tried": tried, "its_tools_said": tail(&t)});
    out["seconds"] = json!(begun.elapsed().as_secs());
    Ok(out)
}

/// What to start when it's tried: its window, its command, or its service.
fn found_main(f: &Value) -> (Value, Value, Value) {
    let name = f["name"].as_str().unwrap_or("");
    let l = |k: &str| f[k].as_array().cloned().unwrap_or_default();
    let pick = |k: &str| l(k).iter().find(|x| x.as_str().is_some_and(|x| x.starts_with(name))).or(l(k).first()).cloned().unwrap_or(Value::Null);
    (json!(l("menu")), pick("commands"), pick("services"))
}

const NIX: &str = "https://releases.nixos.org/nix/nix-2.31.2/nix-2.31.2-x86_64-linux.tar.xz";
const LIST: &str = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

/// From Nix: got by Nix itself in the box, from its own signed cache; what's kept is the package and all it needs, in Nix's own places.
fn nix(name: &str, begun: Instant) -> R<Value> {
    let (name, window) = name.split_once('/').map(|(n, w)| (n, Some(w))).unwrap_or((name, None));
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || ".+-_".contains(c)) || name.starts_with('-') {
        return Err("that's no package's name".into());
    }
    let base = root().join("base/nix");
    if !base.with_extension("done").exists() {
        say("get", "Nix itself, for the box only, once for all");
        let (tar_, down) = (root().join("down/nix.tar.xz"), root().join("down"));
        std::fs::create_dir_all(&down).map_err(e2s)?;
        get::file(NIX, &tar_)?;
        if get::text(&format!("{NIX}.sha256"))?.split_whitespace().next() != Some(get::sum(&tar_)?.as_str()) {
            return Err("Nix isn't what its makers say it should be".into());
        }
        let mut raw = Vec::new();
        liblzma::read::XzDecoder::new(std::fs::File::open(&tar_).map_err(e2s)?).read_to_end(&mut raw).map_err(e2s)?;
        open_up(&[base.parent().unwrap()])?;
        let certs = std::fs::read("/etc/ssl/certs/ca-certificates.crt").map_err(e2s)?;
        boxed::make(|| {
            use std::os::unix::fs::symlink;
            let _ = std::fs::remove_dir_all(&base);
            for d in ["nix/store", "nix/var", "etc/nix", "etc/ssl/certs", "bin", "usr/bin", "root", "tmp"] {
                std::fs::create_dir_all(base.join(d))?;
            }
            let mut a = tar::Archive::new(&raw[..]);
            a.set_preserve_permissions(true);
            for e in a.entries()? {
                let mut e = e?;
                let p: PathBuf = e.path()?.components().skip(1).collect();
                if p.starts_with("store") {
                    let to = base.join("nix").join(&p);
                    if let Some(d) = to.parent() {
                        std::fs::create_dir_all(d)?;
                    }
                    e.unpack(to)?;
                } else if p == Path::new(".reginfo") {
                    e.unpack(base.join("nix/.reginfo"))?;
                }
            }
            let store = |end: &str| -> std::io::Result<String> {
                std::fs::read_dir(base.join("nix/store"))?
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.contains(end))
                    .find(|n| base.join("nix/store").join(n).join("bin").join(if end == "-nix-" { "nix" } else { "bash" }).exists())
                    .map(|n| format!("/nix/store/{n}"))
                    .ok_or_else(|| std::io::Error::other(format!("no {end} in Nix")))
            };
            symlink(format!("{}/bin/bash", store("-bash")?), base.join("bin/sh"))?;
            symlink(store("-nix-")?, base.join("nix/its-own"))?;
            std::fs::write(base.join("etc/passwd"), "root:x:0:0::/root:/bin/sh\nnobody:x:65534:65534::/:/bin/false\n")?;
            std::fs::write(base.join("etc/group"), "root:x:0:\nnogroup:x:65534:\n")?;
            std::fs::write(base.join("etc/ssl/certs/ca-certificates.crt"), &certs)?;
            std::fs::write(
                base.join("etc/nix/nix.conf"),
                "experimental-features = nix-command flakes\nbuild-users-group =\nsandbox = false\nrequire-sigs = true\nsubstituters = https://cache.nixos.org\nfilter-syscalls = false\n",
            )
        })
        .map_err(e2s)?;
        std::fs::write(base.with_extension("done"), NIX).map_err(e2s)?;
    }
    let store = root().join("base/nix-store");
    let id = id_of("nix", name);
    let run = |cmd: &str, unfree: bool| -> R<(i32, String)> {
        let mut env = vec![("NIX_SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"), ("PATH", "/nix/its-own/bin:/bin")];
        if unfree {
            env.push(("NIXPKGS_ALLOW_UNFREE", "1"));
        }
        Box_ { layers: vec![base.clone()], upper: store.clone(), net: true, binds: vec![], env }.run(&["/bin/sh", "-c", cmd], LONG * 2).map_err(e2s)
    };
    if !store.join("nix/.ready").exists() {
        let (c, t) = run("nix-store --load-db < /nix/.reginfo && : > /nix/.ready", false)?;
        if c != 0 {
            return Err(format!("Nix doesn't start in the box: {}", tail(&t)));
        }
    }
    let list = format!("{LIST}#legacyPackages.x86_64-linux.");
    let (c, t) = run(&format!("nix eval --json --impure '{list}{name}' --apply 'p: {{ name = p.pname or p.name; version = p.version or \"\"; about = p.meta.description or \"\"; site = p.meta.homepage or \"\"; main = p.meta.mainProgram or \"\"; free = p.meta.unfree or false == false; }}' 2>/tmp/e || {{ cat /tmp/e; exit 1; }}"), true)?;
    let about: Value = t.lines().rev().find_map(|l| serde_json::from_str(l).ok()).filter(|_| c == 0).ok_or(format!("Nix's list has no {name}: {}", tail(&t)))?;
    let free = about["free"] == true;
    // Is it ready-made? One that isn't is only built when its maker's file just has to be prepared (the closed ones), and it's said.
    let (_, plan) = run(&format!("nix build --dry-run --impure '{list}{name}'"), !free)?;
    let to_build = plan.lines().skip_while(|l| !l.contains("will be built")).skip(1).take_while(|l| l.trim_start().starts_with("/nix/store")).count();
    say("get", &format!("from Nix's own cache, each part's signature checked; to be built here: {to_build}"));
    let one = format!("nix build --no-link --impure '{list}{name}' && echo CLOSURE && nix path-info --impure '{list}{name}' && echo ALL && nix path-info -r --impure '{list}{name}'");
    let (mut c, mut t) = run(&one, !free)?;
    // One that's free itself can have a closed part in it: that wants its maker's yes as well.
    let closed_part = c != 0 && free && t.contains("allowUnfree");
    if closed_part {
        (c, t) = run(&one, true)?;
    }
    // Something that draws in 3D asks for the driver where NixOS has it: Mesa of the same list.
    if c == 0 && ["-libglvnd-", "-vulkan-loader-"].iter().any(|w| t.contains(w)) {
        let (c, g) = run(&format!("nix build --no-link '{list}mesa' && echo GL && nix path-info '{list}mesa' && echo GLALL && nix path-info -r '{list}mesa'"), false)?;
        if c != 0 {
            return Err(format!("the graphics driver can't be got: {}", tail(&g)));
        }
        t += &format!("\n{g}");
    }
    if c != 0 {
        return Ok(json!({"id": id, "kind": "neither", "found": about, "why": tail(&t), "to_build": to_build}));
    }
    let after = |m: &str| -> Vec<String> { t.lines().skip_while(|l| *l != m).skip(1).take_while(|l| l.starts_with("/nix/store/")).map(String::from).collect() };
    let (mine, gl, mut all, driver) = (after("CLOSURE"), after("GL"), after("ALL"), after("GLALL"));
    let itself = all.len();
    all.extend(driver.into_iter().filter(|p| !all.contains(p)).collect::<Vec<_>>());
    let app = root().join("apps").join(&id);
    std::fs::create_dir_all(&app).map_err(e2s)?;
    let real = |p: &str| [&store, &base].iter().map(|r| r.join(p.trim_start_matches('/'))).find(|x| x.symlink_metadata().is_ok());
    let (mut menu, mut cmds, mut services) = (vec![], vec![], vec![]);
    for p in &mine {
        let names = |d: &str, e: &str| -> Vec<String> {
            let mut l: Vec<String> = view::resolve(&[&store, &base], &format!("{p}/{d}"))
                .and_then(|d| std::fs::read_dir(d).ok())
                .into_iter()
                .flatten()
                .flatten()
                .map(|x| x.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(e) && !n.starts_with('.'))
                .collect();
            l.sort();
            l
        };
        menu.extend(names("share/applications", ".desktop"));
        cmds.extend(names("bin", ""));
        services.extend(names("lib/systemd/system", ".service"));
    }
    let main = window.map(String::from).or(about["main"].as_str().filter(|m| cmds.iter().any(|c| c == m)).map(String::from)).or(cmds.iter().find(|c| name.starts_with(c.as_str())).cloned()).or(cmds.first().cloned());
    let sizes: Vec<u64> = all.iter().map(|p| real(p).map(|p| if p.is_dir() { size_of(&p) } else { p.metadata().map(|m| m.len()).unwrap_or(0) }).unwrap_or(0)).collect();
    let (size, driver): (u64, u64) = (sizes[..itself].iter().sum(), sizes[itself..].iter().sum());
    write_json(
        &app.join("app.json"),
        &json!({"id": id, "how": "nix", "kind": "nix", "found": about, "version": about["version"], "where": LIST, "own_paths": &all[..itself], "driver_paths": &all[itself..], "paths": all, "out": mine, "gl": gl, "main": {"desktops": menu, "command": main, "service": Value::Null, "window": window.is_some()}}),
    )?;
    let tried = view::try_it(&id)?;
    Ok(
        json!({"id": id, "kind": if tried["ok"] == true { "light" } else { "neither" }, "found": {"about": about, "menu": menu, "commands": cmds.iter().take(12).collect::<Vec<_>>(), "services": services, "free": free, "closed_part": closed_part}, "to_build": to_build,
        "light": {"size": size, "driver": driver, "parts": itself, "tried": tried}, "seconds": begun.elapsed().as_secs()}),
    )
}

/// Rights a package's own scripts put on its files (`setcap`): taken off, as setuid is. With them a program doesn't even start in its view.
fn no_more_rights(d: &Path) {
    let mut l = vec![];
    walk(d, &mut l);
    for p in l {
        if let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) {
            unsafe { libc::lremovexattr(c.as_ptr(), c"security.capability".as_ptr()) };
        }
    }
}

/// The manifest of what was made, and the package files: the app's own, and those it stands on.
fn pack(id: &str) -> R<Value> {
    let app: Value = serde_json::from_slice(&std::fs::read(root().join("apps").join(id).join("app.json")).map_err(|_| format!("there's no app {id}"))?).map_err(e2s)?;
    let key = package::own_key(&root().join("key"))?;
    let out = root().join("out");
    std::fs::create_dir_all(&out).map_err(e2s)?;
    let (how, kind, dir, base) = (app["how"].as_str().unwrap_or(""), app["kind"].as_str().unwrap_or(""), root().join("apps").join(id), root().join("base"));
    let mut needs = Vec::new();
    let mut files = Vec::new();
    // What it stands on: made once, and it needs just that one.
    let mut library = |lib: &str, version: &str, trees: &[(PathBuf, String)], over: &[PathBuf]| -> R<()> {
        let to = out.join(format!("{lib}-{version}.hearth"));
        let m = if to.exists() {
            package::open(&to)?.manifest
        } else {
            say("pack", &format!("{lib}, shared by all that stand on it"));
            package::write(&to, json!({"id": lib, "name": lib, "version": version, "library": true, "for": {"os": ["scratch"], "cpu": "x86_64"}, "may": [], "converted": {"from": kind}}), trees, over, &key)?
        };
        needs.push(json!({"id": lib, "exactly": m["files"]["sha256"]}));
        files.push(to.display().to_string());
        Ok(())
    };
    let (mut trees, mut over) = (vec![(dir.join("files"), String::new())], vec![]);
    if how == "own" {
        let d: String = std::fs::read_to_string(base.join(kind).with_extension("done")).map_err(e2s)?.chars().take(12).collect();
        let (b, c) = (base.join(kind), base.join(format!("{kind}-common")));
        library(&format!("system.{kind}"), &d, &[(b.clone(), String::new())], &[])?;
        library(&format!("system.{kind}-common"), &d, &[(c.clone(), String::new())], &[b.clone()])?;
        trees = vec![(dir.join("own/layer"), String::new())];
        over = vec![b, c];
    } else if how == "nix" {
        let real = |p: &str| ["nix-store", "nix"].iter().map(|r| base.join(r).join(p.trim_start_matches('/'))).find(|x| x.symlink_metadata().is_ok()).ok_or(format!("a part of it is gone: {p}"));
        let list = |k: &str| -> R<Vec<(PathBuf, String)>> { app[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(|p| Ok((real(p)?, p.trim_start_matches('/').to_string()))).collect() };
        if let Some(gl) = app["gl"][0].as_str() {
            library("nix.driver", &gl.trim_start_matches("/nix/store/").chars().take(12).collect::<String>(), &list("driver_paths")?, &[])?;
        }
        trees = list("own_paths")?;
    }
    let text = |k: &str| app["found"][k].as_str().unwrap_or("").to_string();
    let menu: serde_json::Map<String, Value> = view::entries(&app).into_iter().map(|(n, t)| (n, json!(t))).collect();
    // (a version as Hearth can use it: Debian's have a number and ":" in front, some a space)
    let version: String = app["version"].as_str().unwrap_or("1").chars().map(|c| if c.is_ascii_alphanumeric() || ".+-_~:".contains(c) { c } else { '-' }).collect();
    let me = format!("converted.{}", id.replacen('-', ".", 1));
    let to = out.join(format!("{me}-{version}.hearth"));
    say("pack", &me);
    let mut run = app.clone();
    for k in ["found", "own_paths", "driver_paths", "id"] {
        run.as_object_mut().unwrap().remove(k);
    }
    let m = json!({"id": me, "name": text("name"), "version": version, "maker": text("maker_says"), "site": text("site"), "licence": text("licence"), "about": text("about"), "for": {"os": ["scratch"], "cpu": "x86_64"},
        "needs": needs, "menu": menu, "may": ["your files", "the internet"], "run": run, "converted": {"from": kind, "name": text("name"), "version": app["version"], "where": app["where"], "sha256": app["sha256"]}});
    let m = package::write(&to, m, &trees, &over, &key)?;
    files.push(to.display().to_string());
    Ok(json!({"id": me, "version": version, "files": files, "size": m["files"]["size"]}))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let b: Vec<&str> = a.iter().map(String::as_str).collect();
    let r = match b[..] {
        ["look", what] => fetch(what).and_then(|f| std::fs::read(f).map_err(e2s)).and_then(|d| Package::read(&d)).and_then(|p| words::look(&p).map_err(e2s)),
        ["make", what] => make(what, false),
        ["make", what, "--own"] => make(what, true),
        ["pack", id] => pack(id),
        ["check", f] => package::open(Path::new(f))
            .and_then(|o| Ok(json!({"who": installed::who(&o)?, "id": o.manifest["id"], "version": o.manifest["version"], "may": o.manifest["may"], "needs": o.manifest["needs"], "size": o.manifest["files"]["size"]}))),
        ["install", "--anyone", ref f @ ..] if !f.is_empty() => installed::install(f, true),
        ["install", ref f @ ..] if !f.is_empty() => installed::install(f, false),
        ["back"] => installed::back(),
        ["remove", id] => installed::remove(id),
        ["start"] => installed::use_all(),
        ["try", id] => view::try_it(id),
        ["run", id, ref cmd @ ..] => view::start(id, cmd).map(|()| Value::Null),
        _ => Err("hearth-convert look|make WHAT, or run ID".into()),
    };
    match r {
        Ok(v) => println!("{}", json!({"ok": true, "result": v})),
        Err(e) => {
            println!("{}", json!({"ok": false, "error": e}));
            std::process::exit(1);
        }
    }
}
