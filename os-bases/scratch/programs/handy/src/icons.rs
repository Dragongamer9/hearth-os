//! `wrestool -x -t 14 -o FOLDER PROGRAM.exe`: the icons a Windows program carries, as .ico files; `icotool -x -o FOLDER ICON.ico`: each
//! picture in one, as a PNG named by its size. What Windows programs' own icons in the menu are made with.

use crate::{option, R};
use std::path::Path;

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}

/// A Windows program's resources: where they are in the file, and how its addresses lead to them.
struct Resources<'a> {
    b: &'a [u8],
    at: usize,
    sections: Vec<(u32, u32, u32)>, // address, size, place in the file
}

impl<'a> Resources<'a> {
    fn of(b: &'a [u8]) -> Option<Resources<'a>> {
        let pe = u32_at(b, 0x3C)? as usize;
        if b.get(..2)? != b"MZ" || b.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let (count, opt) = (u16_at(b, pe + 6)? as usize, u16_at(b, pe + 20)? as usize);
        let head = pe + 24;
        // The list of places starts further on in a 64-bit program; resources are the third.
        let dirs = head + if u16_at(b, head)? == 0x20B { 112 } else { 96 };
        let rva = u32_at(b, dirs + 2 * 8)?;
        let sections = (0..count.min(96)).filter_map(|i| {
            let s = head + opt + i * 40;
            Some((u32_at(b, s + 12)?, u32_at(b, s + 8)?.max(u32_at(b, s + 16)?), u32_at(b, s + 20)?))
        }).collect();
        let mut r = Resources { b, at: 0, sections };
        r.at = r.place(rva)?;
        (rva != 0).then_some(r)
    }
    fn place(&self, rva: u32) -> Option<usize> {
        self.sections.iter().find(|s| rva >= s.0 && rva - s.0 < s.1).map(|s| (s.2 as usize) + (rva - s.0) as usize)
    }
    /// What a folder of them lists: (number or name, place, is it a folder).
    fn list(&self, off: usize) -> Vec<(String, usize, bool)> {
        let d = self.at + off;
        let n = u16_at(self.b, d + 12).unwrap_or(0) as usize + u16_at(self.b, d + 14).unwrap_or(0) as usize;
        (0..n.min(4096)).filter_map(|i| {
            let (id, to) = (u32_at(self.b, d + 16 + i * 8)?, u32_at(self.b, d + 20 + i * 8)?);
            let name = if id & 0x8000_0000 != 0 {
                let at = self.at + (id & 0x7FFF_FFFF) as usize;
                let len = u16_at(self.b, at)?.min(128) as usize;
                String::from_utf16_lossy(&(0..len).filter_map(|k| u16_at(self.b, at + 2 + k * 2)).collect::<Vec<_>>())
            } else { id.to_string() };
            Some((name, (to & 0x7FFF_FFFF) as usize, to & 0x8000_0000 != 0))
        }).collect()
    }
    /// Everything of a kind: (name, bytes), the first language of each.
    fn kind(&self, kind: u32) -> Vec<(String, &'a [u8])> {
        let Some(k) = self.list(0).into_iter().find(|(n, _, f)| *f && *n == kind.to_string()) else { return Vec::new() };
        self.list(k.1).into_iter().filter_map(|(name, at, folder)| {
            let leaf = if folder { self.list(at).into_iter().find(|l| !l.2)?.1 } else { at };
            let (rva, size) = (u32_at(self.b, self.at + leaf)?, u32_at(self.b, self.at + leaf + 4)? as usize);
            let p = self.place(rva)?;
            Some((name, self.b.get(p..p.checked_add(size)?)?))
        }).collect()
    }
}

/// Each icon of a program as a whole .ico file.
pub fn icons(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let Some(r) = Resources::of(b) else { return Vec::new() };
    let pictures = r.kind(3);
    r.kind(14).into_iter().filter_map(|(name, g)| {
        // A group lists its pictures, 14 bytes each: the same as in an .ico but for the last (a number, not a place).
        let parts: Vec<(&[u8], &[u8])> = (0..u16_at(g, 4)?.min(64) as usize).filter_map(|i| {
            let e = g.get(6 + i * 14..20 + i * 14)?;
            let id = u16_at(e, 12)?.to_string();
            Some((e, pictures.iter().find(|p| p.0 == id)?.1))
        }).collect();
        if parts.is_empty() {
            return None;
        }
        let mut out = vec![0, 0, 1, 0, parts.len() as u8, 0];
        let mut at = 6 + parts.len() * 16;
        for (e, p) in &parts {
            out.extend(&e[..8]);
            out.extend((p.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            at += p.len();
        }
        parts.iter().for_each(|(_, p)| out.extend(*p));
        Some((name, out))
    }).collect()
}

fn plain(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

pub fn wrestool(args: &[String]) -> R {
    let to = option(args, &["-o", "--output"]).ok_or("wrestool -x -t 14 -o FOLDER PROGRAM")?;
    let file = args.last().ok_or("which program?")?;
    let b = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let base = Path::new(file).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let all = icons(&b);
    if all.is_empty() {
        return Err(format!("{file}: no icons in it").into());
    }
    for (n, ico) in all {
        std::fs::write(Path::new(&to).join(format!("{}_14_{}.ico", plain(&base), plain(&n))), ico).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn icotool(args: &[String]) -> R {
    let to = option(args, &["-o", "--output"]).ok_or("icotool -x -o FOLDER ICON")?;
    let file = args.last().ok_or("which icon?")?;
    let b = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let base = Path::new(file).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut made = 0;
    for i in 0..u16_at(&b, 4).unwrap_or(0).min(64) as usize {
        let one = || -> Option<image::RgbaImage> {
            let e = b.get(6 + i * 16..22 + i * 16)?;
            let (size, at) = (u32_at(e, 8)? as usize, u32_at(e, 12)? as usize);
            let p = b.get(at..at.checked_add(size)?)?;
            // An .ico of this picture alone, so the reader takes this one and not the biggest.
            let mut ico = vec![0, 0, 1, 0, 1, 0];
            ico.extend(&e[..12]);
            ico.extend(22u32.to_le_bytes());
            ico.extend(p);
            Some(image::load_from_memory_with_format(&ico, image::ImageFormat::Ico).ok()?.to_rgba8())
        };
        let Some(p) = one() else { continue };
        let depth = b.get(12 + i * 16).copied().unwrap_or(32).max(1);
        p.save(Path::new(&to).join(format!("{}_{}_{}x{}x{}.png", plain(&base), i + 1, p.width(), p.height(), depth))).map_err(|e| e.to_string())?;
        made += 1;
    }
    if made == 0 { Err(format!("{file}: no picture in it could be read").into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small Windows program with nothing in it but one icon of one picture.
    fn program(png: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[..2].copy_from_slice(b"MZ");
        b[0x3C] = 0x40;
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b[0x46] = 1; // one section
        b[0x54] = 240; // how long the next head is
        b[0x58..0x5A].copy_from_slice(&0x20Bu16.to_le_bytes());
        b[0x58 + 112 + 16..0x58 + 112 + 20].copy_from_slice(&0x1000u32.to_le_bytes());
        let s = 0x58 + 240;
        b[s + 8..s + 12].copy_from_slice(&0x4000u32.to_le_bytes());
        b[s + 12..s + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        b[s + 16..s + 20].copy_from_slice(&0x4000u32.to_le_bytes());
        b[s + 20..s + 24].copy_from_slice(&0x200u32.to_le_bytes());
        let dir = |entries: &[(u32, u32)]| {
            let mut d = vec![0u8; 12];
            d.extend([0, 0]);
            d.extend((entries.len() as u16).to_le_bytes());
            entries.iter().for_each(|(i, t)| {
                d.extend(i.to_le_bytes());
                d.extend(t.to_le_bytes());
            });
            d
        };
        let f = 0x8000_0000u32;
        let group: Vec<u8> = [0u8, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0].into_iter().chain((png.len() as u32).to_le_bytes()).chain([7, 0]).collect();
        let mut r = dir(&[(3, 32 | f), (14, 80 | f)]); // 0..32
        r.extend(dir(&[(7, 56 | f)])); // 32..56
        r.extend(dir(&[(1033, 128)])); // 56..80
        r.extend(dir(&[(1, 104 | f)])); // 80..104
        r.extend(dir(&[(1033, 144)])); // 104..128
        for (at, len) in [(160u32, png.len()), (0x1000, group.len())] {
            r.extend((0x1000 + at).to_le_bytes());
            r.extend((len as u32).to_le_bytes());
            r.extend([0; 8]);
        }
        r.extend(png);
        r.resize(0x1000, 0);
        r.extend(group);
        b.extend(r);
        b
    }

    #[test]
    fn a_programs_icon_comes_out_as_a_png() {
        let d = std::env::temp_dir().join(format!("hearth-icon-{}", std::process::id()));
        std::fs::create_dir_all(d.join("png")).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(16, 16, image::Rgba([255, 120, 0, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let exe = d.join("My Game.exe");
        std::fs::write(&exe, program(png.get_ref())).unwrap();
        let s = |p: &Path| p.to_string_lossy().to_string();
        assert!(wrestool(&["-x".into(), "-t".into(), "14".into(), "-o".into(), s(&d), s(&exe)]).is_ok());
        let ico = d.join("My_Game.exe_14_1.ico");
        assert!(ico.is_file());
        assert!(icotool(&["-x".into(), "-o".into(), s(&d.join("png")), s(&ico)]).is_ok());
        let p = image::open(d.join("png/My_Game.exe_14_1_1_16x16x32.png")).unwrap().to_rgba8();
        assert_eq!(p.get_pixel(3, 3).0, [255, 120, 0, 255]);
        // Damaged ones are said, never a crash.
        let whole = program(png.get_ref());
        for n in (0..whole.len()).step_by(97) {
            icons(&whole[..n]);
            let mut b = whole.clone();
            b[n] ^= 0xFF;
            icons(&b);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
