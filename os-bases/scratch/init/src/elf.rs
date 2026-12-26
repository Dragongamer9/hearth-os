//! What a program needs before it can start: the libraries it asks for, and the versions of the C and C++ library's functions.
//! Asked before a download from the Hearth Store is used, so "made for Hearth OS on Debian" is no longer a guess: a copy that
//! can't start here is refused with the reason in words, and what was there stays.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
pub struct Elf {
    pub needs: Vec<String>,
    /// "GLIBC_2.39"...: what it asks of other libraries.
    pub versions: BTreeSet<String>,
    /// What a library itself has.
    pub defines: BTreeSet<String>,
}

/// Reads a 64-bit x86 program or library; None when it isn't one (a script, a picture, a program for another processor).
pub fn read(data: &[u8]) -> Option<Elf> {
    if data.len() < 64 || &data[..6] != b"\x7fELF\x02\x01" || data[18] != 62 {
        return None;
    }
    let u16_ = |o: usize| data.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_ = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let u64_ = |o: usize| data.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    let (off, size, n) = (u64_(32)? as usize, u16_(54)? as usize, u16_(56)? as usize);
    let mut loads = Vec::new();
    let mut dynamic = None;
    for i in 0..n {
        let p = off.checked_add(i * size)?;
        let (kind, at, addr, len) = (u32_(p)?, u64_(p + 8)?, u64_(p + 16)?, u64_(p + 32)?);
        match kind {
            1 => loads.push((addr, at, len)),
            2 => dynamic = Some((at as usize, len as usize)),
            _ => {}
        }
    }
    let mut out = Elf::default();
    let Some((at, len)) = dynamic else { return Some(out) };
    // where an address is in the file
    let place = |a: u64| loads.iter().find(|(s, _, l)| a >= *s && a - *s < *l).and_then(|(s, o, _)| usize::try_from(a - s + o).ok());
    let (mut names, mut needs, mut verneed, mut verdef) = (0, Vec::new(), (0, 0), (0, 0));
    for i in 0..len / 16 {
        let p = at.checked_add(i * 16)?;
        let (Some(tag), Some(v)) = (u64_(p), u64_(p + 8)) else { break };
        match tag {
            0 => break,
            1 => needs.push(v),
            5 => names = place(v)?,
            0x6fff_fffe => verneed.0 = place(v)?,
            0x6fff_ffff => verneed.1 = v,
            0x6fff_fffc => verdef.0 = place(v)?,
            0x6fff_fffd => verdef.1 = v,
            _ => {}
        }
    }
    let text = |o: u64| -> Option<String> {
        let s = data.get(names.checked_add(o as usize)?..)?;
        Some(String::from_utf8_lossy(&s[..s.iter().position(|b| *b == 0)?]).into_owned())
    };
    out.needs = needs.into_iter().filter_map(text).collect();
    let mut p = verneed.0;
    for _ in 0..verneed.1.min(4096) {
        let (count, aux, next) = (u16_(p + 2)?, u32_(p + 8)? as usize, u32_(p + 12)? as usize);
        let mut a = p + aux;
        for _ in 0..count {
            // (a "weak" one may be missing: the program goes on without)
            if u16_(a + 4)? & 2 == 0 {
                out.versions.extend(text(u32_(a + 8)?.into()));
            }
            a += u32_(a + 12)? as usize;
        }
        p += next;
    }
    let mut p = verdef.0;
    for _ in 0..verdef.1.min(4096) {
        let (aux, next) = (u32_(p + 12)? as usize, u32_(p + 16)? as usize);
        out.defines.extend(text(u32_(p + aux)?.into()));
        p += next;
    }
    Some(out)
}

const LIBS: [&str; 3] = ["usr/lib", "lib", "lib64"];

fn library(root: &Path, name: &str) -> Option<PathBuf> {
    LIBS.iter().map(|d| root.join(d).join(name)).find(|p| p.exists())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), out),
            Ok(t) if t.is_file() => out.push(e.path()),
            _ => {}
        }
    }
}

/// Why `program` can't start on the system at `root`, in words; None when it can. `own`: the folder it came in, whose libraries
/// count too. What one of those needs is looked at as well; what the system's own libraries need is the system's business.
pub fn cant_start(program: &Path, own: &Path, root: &Path) -> Option<String> {
    let mut files = Vec::new();
    walk(own, &mut files);
    let mine = |n: &str| files.iter().find(|f| f.file_name().is_some_and(|x| x == n)).cloned();
    let mut have = BTreeSet::new();
    for l in ["libc.so.6", "libm.so.6", "libstdc++.so.6", "libgcc_s.so.1"] {
        have.extend(library(root, l).and_then(|p| std::fs::read(p).ok()).and_then(|b| read(&b)).map(|e| e.defines).unwrap_or_default());
    }
    let (mut todo, mut seen, mut missing) = (vec![program.to_path_buf()], BTreeSet::new(), BTreeSet::new());
    while let Some(f) = todo.pop() {
        if !seen.insert(f.clone()) {
            continue;
        }
        let Ok(data) = std::fs::read(&f) else { return Some(format!("{} isn't in it", f.file_name().unwrap_or_default().to_string_lossy())) };
        let Some(e) = read(&data) else {
            if data.starts_with(b"\x7fELF\x01") && data.get(18) == Some(&3) {
                continue; // a 32-bit one: they run here too, with libraries of their own
            }
            if data.starts_with(b"\x7fELF") {
                return Some("it's made for another kind of processor".into());
            }
            continue; // a script: its own programs are its business
        };
        // only the C and C++ library's: others' version names say nothing about being newer
        let too_new = e.versions.iter().filter(|v| ["GLIBC_", "GLIBCXX_", "CXXABI_"].iter().any(|p| v.starts_with(p))).find(|v| !have.is_empty() && !have.contains(*v));
        if let Some(v) = too_new {
            return Some(format!("it needs a newer system than this one ({v})"));
        }
        for n in e.needs {
            match mine(&n) {
                Some(p) => todo.push(p),
                None if library(root, &n).is_some() => {}
                None => {
                    missing.insert(n);
                }
            }
        }
    }
    (!missing.is_empty()).then(|| format!("it needs {}, which this Hearth doesn't have", missing.into_iter().collect::<Vec<_>>().join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_starts_and_ones_that_cant() {
        // the build machine's own programs, whatever its folders are called
        let here = std::env::temp_dir().join(format!("hearth-elf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&here);
        let (root, own) = (here.join("root"), here.join("own"));
        std::fs::create_dir_all(root.join("usr/lib")).unwrap();
        std::fs::create_dir_all(&own).unwrap();
        let Some(libc) = ["/lib/x86_64-linux-gnu/libc.so.6", "/usr/lib/libc.so.6", "/lib64/libc.so.6"].into_iter().map(Path::new).find(|p| p.exists()) else { return };
        let program = own.join("app");
        std::fs::copy("/bin/ls", &program).unwrap();
        let e = read(&std::fs::read(&program).unwrap()).unwrap();
        assert!(e.needs.contains(&"libc.so.6".to_string()) && e.versions.iter().any(|v| v.starts_with("GLIBC_2.")), "{e:?}");
        assert!(read(&std::fs::read(libc).unwrap()).unwrap().defines.contains("GLIBC_2.2.5"));
        // nothing of it is there
        assert!(cant_start(&program, &own, &root).unwrap().contains("libc.so.6"));
        // everything is
        let all = |n: &str| read(&std::fs::read(libc.with_file_name(n)).unwrap()).unwrap().needs;
        for n in e.needs.iter().flat_map(|n| std::iter::once(n.clone()).chain(all(n))) {
            std::fs::copy(libc.with_file_name(&n), root.join("usr/lib").join(&n)).unwrap();
        }
        assert_eq!(cant_start(&program, &own, &root), None);
        // a library that came with it counts
        let extra = e.needs.iter().find(|n| *n != "libc.so.6").unwrap();
        std::fs::rename(root.join("usr/lib").join(extra), own.join(extra)).unwrap();
        assert_eq!(cant_start(&program, &own, &root), None);
        // a version from the future: the name in the file changed in place
        let mut b = std::fs::read(&program).unwrap();
        let i = b.windows(8).position(|w| w == b"GLIBC_2.").unwrap();
        b[i + 6] = b'9';
        std::fs::write(&program, &b).unwrap();
        assert!(cant_start(&program, &own, &root).unwrap().contains("newer system"));
        // another processor, a script, half a file
        b[18] = 183;
        std::fs::write(&program, &b).unwrap();
        assert!(cant_start(&program, &own, &root).unwrap().contains("processor"));
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        assert_eq!(cant_start(&program, &own, &root), None);
        let whole = std::fs::read("/bin/ls").unwrap();
        for n in [70, 500, 5000, whole.len() / 2] {
            let _ = read(&whole[..n]);
        }
        std::fs::remove_dir_all(&here).unwrap();
    }
}
