//! Reading a package without running anything of it: what it is, its files, its scripts as text. .deb, .rpm, Arch's.

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    File,
    Dir,
    Link(String),
    /// Another name of a file that came before.
    Same(String),
    /// A device, a pipe: never taken.
    Other,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub mode: u32,
    pub what: What,
}

#[derive(Debug, Default)]
pub struct Package {
    /// "deb", "rpm" or "arch".
    pub kind: &'static str,
    pub fields: BTreeMap<String, String>,
    /// (when it would run, its text)
    pub scripts: Vec<(String, String)>,
    pub(crate) files: Vec<u8>,
    pub(crate) cpio: bool,
}

type R<T> = Result<T, String>;

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Unpacks by what the data says it is, not by its name.
fn unpacked(d: &[u8]) -> R<Vec<u8>> {
    let mut out = Vec::new();
    if d.starts_with(&[0x1f, 0x8b]) {
        flate2::read::MultiGzDecoder::new(d).read_to_end(&mut out).map_err(e2s)?;
    } else if d.starts_with(b"\xfd7zXZ") {
        lzma_rs::xz_decompress(&mut io::Cursor::new(d), &mut out).map_err(|e| format!("{e:?}"))?;
    } else if d.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        let mut left = d;
        while !left.is_empty() {
            ruzstd::StreamingDecoder::new(&mut left).map_err(e2s)?.read_to_end(&mut out).map_err(e2s)?;
        }
    } else {
        out = d.to_vec();
    }
    Ok(out)
}

/// A path that stays inside; None when it leads out.
pub fn inside(p: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in Path::new(p).components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::CurDir | Component::RootDir => {}
            _ => return None,
        }
    }
    Some(out)
}

impl Package {
    pub fn read(data: &[u8]) -> R<Package> {
        if data.starts_with(b"!<arch>\n") {
            return deb(data);
        }
        if data.starts_with(&[0xed, 0xab, 0xee, 0xdb]) {
            return rpm(data);
        }
        let files = unpacked(data)?;
        let mut p = Package { kind: "arch", files, ..Default::default() };
        let mut texts = BTreeMap::new();
        p.each(&mut |e, r| {
            if matches!(e.path.to_str(), Some(".PKGINFO" | ".INSTALL")) {
                let mut t = String::new();
                let _ = r.read_to_string(&mut t);
                texts.insert(e.path.display().to_string(), t);
            }
            Ok(())
        })
        .map_err(|_| "this isn't a package Hearth knows".to_string())?;
        for l in texts.get(".PKGINFO").ok_or("this isn't a package Hearth knows")?.lines() {
            if let Some((k, v)) = l.split_once(" = ") {
                let k = match k {
                    "pkgname" => "name",
                    "pkgver" => "version",
                    "pkgdesc" => "about",
                    "url" => "site",
                    "packager" => "maker",
                    k => k,
                };
                p.fields.entry(k.into()).and_modify(|o| *o = format!("{o}, {v}")).or_insert(v.into());
            }
        }
        if let Some(t) = texts.get(".INSTALL") {
            p.scripts.push(("installing or removing".into(), t.clone()));
        }
        Ok(p)
    }

    pub fn get(&self, k: &str) -> &str {
        self.fields.get(k).map(String::as_str).unwrap_or("")
    }

    /// Every file of it, in order. Paths are inside, never out.
    pub fn each(&self, f: &mut dyn FnMut(&Entry, &mut dyn Read) -> io::Result<()>) -> io::Result<()> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
        if self.cpio {
            return cpio(&self.files, f);
        }
        let mut a = tar::Archive::new(&self.files[..]);
        for e in a.entries()? {
            let mut e = e?;
            let path = inside(&String::from_utf8_lossy(&e.path_bytes())).ok_or_else(|| bad("a file that leads out of the package"))?;
            let to = e.link_name_bytes().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            use tar::EntryType as T;
            let what = match e.header().entry_type() {
                T::Regular | T::Continuous | T::GNUSparse => What::File,
                T::Directory => What::Dir,
                T::Symlink => What::Link(to),
                T::Link => What::Same(to),
                T::XGlobalHeader => continue,
                _ => What::Other,
            };
            let mode = e.header().mode().unwrap_or(0o644);
            f(&Entry { path, mode, what }, &mut e)?;
        }
        Ok(())
    }
}

fn deb(data: &[u8]) -> R<Package> {
    let mut p = Package { kind: "deb", ..Default::default() };
    let mut at = 8;
    let mut control = None;
    while at + 60 <= data.len() {
        let h = &data[at..at + 60];
        let name = String::from_utf8_lossy(&h[..16]).trim().trim_end_matches('/').to_string();
        let n: usize = String::from_utf8_lossy(&h[48..58]).trim().parse().map_err(|_| "the .deb is damaged")?;
        let body = data.get(at + 60..at + 60 + n).ok_or("the .deb isn't whole: get it again")?;
        if name.starts_with("control.tar") {
            control = Some(unpacked(body)?);
        } else if name.starts_with("data.tar") {
            p.files = unpacked(body)?;
        }
        at += 60 + n + n % 2;
    }
    let mut a = tar::Archive::new(io::Cursor::new(control.ok_or("the .deb says nothing about itself")?));
    for e in a.entries().map_err(e2s)? {
        let mut e = e.map_err(e2s)?;
        let name = e.path().map_err(e2s)?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut t = Vec::new();
        if !e.header().entry_type().is_file() {
            continue;
        }
        e.read_to_end(&mut t).map_err(e2s)?;
        let t = String::from_utf8_lossy(&t).into_owned();
        match name.as_str() {
            "control" => {
                let mut last = String::new();
                for l in t.lines() {
                    if let Some(more) = l.strip_prefix(' ') {
                        p.fields.entry(last.clone()).and_modify(|o| {
                            o.push('\n');
                            o.push_str(more)
                        });
                    } else if let Some((k, v)) = l.split_once(':') {
                        last = match k {
                            "Package" => "name".into(),
                            "Version" => "version".into(),
                            "Description" => "about".into(),
                            "Maintainer" => "maker".into(),
                            "Homepage" => "site".into(),
                            k => k.to_lowercase(),
                        };
                        p.fields.insert(last.clone(), v.trim().into());
                    }
                }
            }
            "preinst" | "postinst" | "prerm" | "postrm" => p.scripts.push((
                match name.as_str() {
                    "preinst" => "before installing",
                    "postinst" => "after installing",
                    "prerm" => "before removing",
                    _ => "after removing",
                }
                .into(),
                t,
            )),
            _ => {}
        }
    }
    Ok(p)
}

/// An rpm's header: its tags' texts. (tag, texts), and where the header ends.
fn header(d: &[u8], at: usize) -> R<(BTreeMap<u32, Vec<String>>, usize)> {
    let u = |o: usize| d.get(o..o + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize).ok_or("the .rpm is damaged");
    if d.get(at..at + 3) != Some(&[0x8e, 0xad, 0xe8]) {
        return Err("the .rpm is damaged".into());
    }
    let (n, len) = (u(at + 8)?, u(at + 12)?);
    let store = at + 16 + n * 16;
    let mut out = BTreeMap::new();
    for i in 0..n {
        let e = at + 16 + i * 16;
        let (tag, kind, off, count) = (u(e)?, u(e + 4)?, u(e + 8)?, u(e + 12)?);
        if ![6, 8, 9].contains(&kind) {
            continue;
        }
        let (mut texts, mut p) = (Vec::new(), store + off);
        for _ in 0..count.min(100_000) {
            let s = d.get(p..).ok_or("the .rpm is damaged")?;
            let end = s.iter().position(|b| *b == 0).ok_or("the .rpm is damaged")?;
            texts.push(String::from_utf8_lossy(&s[..end]).into_owned());
            p += end + 1;
        }
        out.insert(tag as u32, texts);
    }
    Ok((out, store + len))
}

fn rpm(d: &[u8]) -> R<Package> {
    let (_, end) = header(d, 96)?; // the signatures: whoever's tools install it check them
    let (h, end) = header(d, end.div_ceil(8) * 8)?;
    let one = |t: u32| h.get(&t).and_then(|v| v.first()).cloned().unwrap_or_default();
    let mut p = Package { kind: "rpm", cpio: true, ..Default::default() };
    for (k, t) in [("name", 1000), ("about", 1004), ("maker", 1011), ("license", 1014), ("site", 1020), ("architecture", 1022)] {
        p.fields.insert(k.into(), one(t));
    }
    p.fields.insert("version".into(), format!("{}-{}", one(1001), one(1002)));
    p.fields.insert("depends".into(), h.get(&1049).cloned().unwrap_or_default().join(", "));
    for (t, w) in [(1023, "before installing"), (1024, "after installing"), (1025, "before removing"), (1026, "after removing"), (1151, "before everything"), (1152, "after everything")] {
        if h.contains_key(&t) {
            p.scripts.push((w.into(), one(t)));
        }
    }
    p.files = unpacked(&d[end..])?;
    Ok(p)
}

fn cpio(d: &[u8], f: &mut dyn FnMut(&Entry, &mut dyn Read) -> io::Result<()>) -> io::Result<()> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut at = 0;
    let mut first: BTreeMap<usize, String> = BTreeMap::new(); // a file with several names: its number, the name it came under
    let mut waiting: BTreeMap<usize, Vec<(String, usize)>> = BTreeMap::new();
    loop {
        let h = d.get(at..at + 110).ok_or_else(|| bad("the package isn't whole"))?;
        if !h.starts_with(b"07070") {
            return Err(bad("a kind of .rpm Hearth can't read"));
        }
        let x = |i: usize| usize::from_str_radix(&String::from_utf8_lossy(&h[6 + i * 8..14 + i * 8]), 16).map_err(|_| bad("the package is damaged"));
        let (ino, mode, links, size, named) = (x(0)?, x(1)?, x(4)?, x(6)?, x(11)?);
        let name = String::from_utf8_lossy(d.get(at + 110..at + 110 + named.max(1) - 1).ok_or_else(|| bad("the package isn't whole"))?).into_owned();
        let body = (at + 110 + named).div_ceil(4) * 4;
        let data = d.get(body..body + size).ok_or_else(|| bad("the package isn't whole"))?;
        at = (body + size).div_ceil(4) * 4;
        if name == "TRAILER!!!" {
            return Ok(());
        }
        let path = inside(&name).ok_or_else(|| bad("a file that leads out of the package"))?;
        let what = match mode & 0o170000 {
            0o100000 => What::File,
            0o040000 => What::Dir,
            0o120000 => What::Link(String::from_utf8_lossy(data).into_owned()),
            _ => What::Other,
        };
        // (the content comes with the last of a file's names)
        if what == What::File && links > 1 {
            if size == 0 && !first.contains_key(&ino) {
                waiting.entry(ino).or_default().push((name, mode));
                continue;
            }
            if let Some(to) = first.get(&ino) {
                f(&Entry { path, mode: mode as u32 & 0o7777, what: What::Same(to.clone()) }, &mut io::empty())?;
                continue;
            }
            first.insert(ino, name.clone());
        }
        f(&Entry { path, mode: mode as u32 & 0o7777, what }, &mut &data[..])?;
        for (other, mode) in waiting.remove(&ino).unwrap_or_default() {
            let path = inside(&other).ok_or_else(|| bad("a file that leads out of the package"))?;
            f(&Entry { path, mode: mode as u32 & 0o7777, what: What::Same(name.clone()) }, &mut io::empty())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tarred(files: &[(&str, u32, &str)]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (n, m, t) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(t.len() as u64);
            h.set_mode(*m);
            h.set_cksum();
            b.append_data(&mut h, n, t.as_bytes()).unwrap();
        }
        b.into_inner().unwrap()
    }

    pub fn a_deb(control: &str, post: &str, files: &[(&str, u32, &str)]) -> Vec<u8> {
        let mut out = b"!<arch>\n".to_vec();
        for (n, d) in [("debian-binary", b"2.0\n".to_vec()), ("control.tar", tarred(&[("./control", 0o644, control), ("./postinst", 0o755, post)])), ("data.tar", tarred(files))] {
            out.extend(format!("{n:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, "100644", d.len()).as_bytes());
            out.extend(&d);
            if d.len() % 2 == 1 {
                out.push(b'\n');
            }
        }
        out
    }

    #[test]
    fn a_deb_is_read() {
        let p = Package::read(&a_deb("Package: x\nVersion: 1.2-3\nDescription: short\n long\n", "#!/bin/sh\nldconfig\n", &[("./usr/bin/x", 0o4755, "hi")])).unwrap();
        assert_eq!((p.kind, p.get("name"), p.get("version"), p.get("about")), ("deb", "x", "1.2-3", "short\nlong"));
        assert_eq!(p.scripts[0].0, "after installing");
        let mut seen = Vec::new();
        p.each(&mut |e, r| {
            let mut t = String::new();
            r.read_to_string(&mut t)?;
            seen.push((e.path.clone(), e.mode, t));
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, [(PathBuf::from("usr/bin/x"), 0o4755, "hi".to_string())]);
        assert!(Package::read(b"not one").is_err() && Package::read(b"!<arch>\n").is_err());
    }

    #[test]
    fn nothing_leads_out() {
        assert_eq!(inside("./usr/bin/x"), Some("usr/bin/x".into()));
        assert_eq!(inside("/etc/x"), Some("etc/x".into()));
        assert_eq!(inside("usr/../../etc/passwd"), None);
    }

    #[test]
    fn a_file_with_two_names_in_an_rpm() {
        let mut d = Vec::new();
        for (name, ino, mode, links, data) in [("./a", 5, 0o100755, 2, ""), ("./b", 5, 0o100755, 2, "text"), ("TRAILER!!!", 0, 0, 1, "")] {
            let n = |v: usize| format!("{v:08x}");
            let mut h = String::from("070701");
            for v in [ino, mode, 0, 0, links, 0, data.len(), 0, 0, 0, 0, name.len() + 1, 0] {
                h += &n(v);
            }
            d.extend(h.as_bytes());
            d.extend(name.as_bytes());
            d.push(0);
            while d.len() % 4 != 0 {
                d.push(0);
            }
            d.extend(data.as_bytes());
            while d.len() % 4 != 0 {
                d.push(0);
            }
        }
        let mut seen = Vec::new();
        cpio(&d, &mut |e, _| {
            seen.push((e.path.clone(), e.what.clone()));
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, [("b".into(), What::File), ("a".into(), What::Same("./b".into()))]);
    }
}
