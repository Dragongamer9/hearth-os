//! Files packed together (a cabinet, [MS-CAB]): what's in one is read from its beginning to its end, once, and each file is given out as it comes by.
//! Packed the usual way (MSZIP: 32 KB at a time, each going on from the one before), as LZX, or not at all.

use std::io::{self, Read, Write};

fn bad(t: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, t.to_string()) }
fn take<const N: usize>(r: &mut dyn Read) -> io::Result<[u8; N]> { let mut b = [0; N]; r.read_exact(&mut b)?; Ok(b) }
fn two(b: &[u8], i: usize) -> usize { u16::from_le_bytes([b[i], b[i + 1]]) as usize }
fn four(b: &[u8], i: usize) -> usize { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize }
fn text(r: &mut Counted) -> io::Result<Vec<u8>> { let mut v = Vec::new(); loop { let [b] = take(r)?; if b == 0 { return Ok(v) } v.push(b); if v.len() > 1024 { return Err(bad("a name without an end")) } } }
/// How far it's been read.
struct Counted<'a> { r: &'a mut dyn Read, at: usize }
impl Read for Counted<'_> { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { let n = self.r.read(b)?; self.at += n; Ok(n) } }
impl Counted<'_> { fn to(&mut self, at: usize) -> io::Result<()> { if at < self.at { return Err(bad("its parts aren't in order")) } let n = (at - self.at) as u64; if io::copy(&mut self.take(n), &mut io::sink())? < n { return Err(io::ErrorKind::UnexpectedEof.into()) } Ok(()) } }

pub struct File { pub name: String, pub size: usize, /// seconds since 1970, by this PC's own clock
    pub when: i64, at: usize, folder: usize }
enum How { Plain, Zip, Lzx(Box<lzxd::Lzxd>) }

/// The day and time of a file, as DOS wrote it.
fn when(day: usize, time: usize) -> i64 {
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec, t.tm_isdst) = ((day >> 9) as i32 + 80, (day >> 5 & 15) as i32 - 1, (day & 31) as i32, (time >> 11) as i32, (time >> 5 & 63) as i32, (time & 31) as i32 * 2, -1);
    unsafe { libc::mktime(&mut t) }
}

/// Goes through all of it. `want` says for each file where it's to go, or nothing; `done` is told when one is whole.
pub fn read<W: Write>(r: &mut dyn Read, mut want: impl FnMut(&File) -> io::Result<Option<W>>, mut done: impl FnMut(&File, W) -> io::Result<()>) -> io::Result<()> {
    let mut r = Counted { r, at: 0 };
    let h: [u8; 36] = take(&mut r)?;
    if &h[..4] != b"MSCF" { return Err(bad("these aren't files packed together")) }
    let (files_at, folders, files, flags) = (four(&h, 16), two(&h, 26), two(&h, 28), two(&h, 30));
    let (mut per_folder, mut per_block) = (0, 0);
    if flags & 4 != 0 { let b: [u8; 4] = take(&mut r)?; per_folder = b[2] as usize; per_block = b[3] as usize; let n = two(&b, 0); let at = r.at + n; r.to(at)?; }
    for _ in 0..(flags & 1) * 2 + (flags & 2) { text(&mut r)?; }
    let mut fs = Vec::new();
    for _ in 0..folders { let b: [u8; 8] = take(&mut r)?; let at = r.at + per_folder; r.to(at)?; fs.push((four(&b, 0), two(&b, 4), two(&b, 6))); }
    r.to(files_at)?;
    let mut all: Vec<File> = Vec::new();
    for _ in 0..files {
        let b: [u8; 16] = take(&mut r)?;
        let name = text(&mut r)?;
        // (one that goes on in the next cabinet, or began in the one before)
        if two(&b, 8) >= folders { return Err(io::Error::new(io::ErrorKind::Unsupported, "a file that's spread over several cabinets")) }
        all.push(File { name: String::from_utf8(name).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect()), size: four(&b, 0), at: four(&b, 4), folder: two(&b, 8), when: when(two(&b, 10), two(&b, 12)) });
    }
    for (n, (at, blocks, kind)) in fs.into_iter().enumerate() {
        let mut mine: Vec<&File> = all.iter().filter(|f| f.folder == n).collect();
        mine.sort_by_key(|f| f.at);
        if mine.is_empty() { continue }
        let mut mine = mine.into_iter().peekable();
        r.to(at)?;
        let mut how = match kind & 15 {
            0 => How::Plain, 1 => How::Zip,
            3 => How::Lzx(Box::new(lzxd::Lzxd::new(match kind >> 8 & 31 { 15 => lzxd::WindowSize::KB32, 16 => lzxd::WindowSize::KB64, 17 => lzxd::WindowSize::KB128, 18 => lzxd::WindowSize::KB256, 19 => lzxd::WindowSize::KB512, 20 => lzxd::WindowSize::MB1, 21 => lzxd::WindowSize::MB2, _ => return Err(bad("a window of a size that isn't there")) }))),
            _ => return Err(io::Error::new(io::ErrorKind::Unsupported, "a way of packing that's hardly ever used (Quantum)")),
        };
        // (32 KB from before, which a piece can take from, and the piece itself)
        let (mut room, mut had) = (vec![0u8; 65536], 0usize);
        let mut pos = 0usize;
        let mut open: Option<(&File, Option<W>, usize)> = None;
        let mut packed = Vec::new();
        for _ in 0..blocks {
            let b: [u8; 8] = take(&mut r)?;
            let (len, out) = (two(&b, 4), two(&b, 6));
            let at = r.at + per_block; r.to(at)?;
            if out > 32768 { return Err(bad("a piece that's too long")) }
            if out == 0 { return Err(io::Error::new(io::ErrorKind::Unsupported, "a file that's spread over several cabinets")) }
            packed.resize(len, 0);
            r.read_exact(&mut packed)?;
            let piece: &[u8] = match &mut how {
                How::Plain => { if len != out { return Err(bad("a piece of the wrong length")) } &packed }
                How::Zip => {
                    use miniz_oxide::inflate::{core::{decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF, DecompressorOxide}, TINFLStatus};
                    if !packed.starts_with(b"CK") { return Err(bad("a piece that isn't packed as it says")) }
                    let (s, _, n) = decompress(&mut DecompressorOxide::new(), &packed[2..], &mut room[..had + out], had, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
                    if s != TINFLStatus::Done || n != out { return Err(bad("a piece that can't be unpacked")) }
                    &room[had..had + out]
                }
                How::Lzx(l) => l.decompress_next(&packed, out).map_err(|e| bad(&e.to_string()))?,
            };
            // What's in this piece of each file.
            let end = pos + piece.len();
            loop {
                if open.is_none() { let Some(f) = mine.next_if(|f| f.at < end || f.at == end && f.size == 0) else { break }; if f.at < pos { return Err(bad("files that lie over each other")) } open = Some((f, want(f)?, 0)); }
                let (f, w, got) = open.as_mut().unwrap();
                let from = f.at + *got - pos;
                let n = (f.size - *got).min(piece.len() - from);
                if let Some(w) = w { w.write_all(&piece[from..from + n])?; }
                *got += n;
                if *got < f.size { break }
                if let Some((f, Some(w), _)) = open.take() { done(f, w)?; }
            }
            pos = end;
            if let How::Zip = how { let all = had + out; let keep = all.min(32768); room.copy_within(all - keep..all, 0); had = keep; }
        }
        while let Some(f) = mine.next_if(|f| f.size == 0) { if let Some(w) = want(f)? { done(f, w)?; } }
        if open.is_some() || mine.next().is_some() { return Err(bad("it ends before its last file does")) }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cabinet with two files, packed in pieces as asked.
    fn made(kind: u16, files: &[(&str, &[u8])]) -> Vec<u8> {
        let data: Vec<u8> = files.iter().flat_map(|f| f.1.iter().copied()).collect();
        let pieces: Vec<&[u8]> = data.chunks(32768).collect();
        let list: usize = files.iter().map(|f| 17 + f.0.len()).sum();
        let mut v = b"MSCF".to_vec();
        for x in [0u32, 0, 0, 44, 0] { v.extend(x.to_le_bytes()); }
        v.extend([3, 1]);
        for x in [1u16, files.len() as u16, 0, 0, 0] { v.extend(x.to_le_bytes()); }
        v.extend((44 + list as u32).to_le_bytes());
        for x in [pieces.len() as u16, kind] { v.extend(x.to_le_bytes()); }
        let mut at = 0u32;
        for (n, d) in files { v.extend((d.len() as u32).to_le_bytes()); v.extend(at.to_le_bytes()); for x in [0u16, 0x5a21, 0x6000, 0x20] { v.extend(x.to_le_bytes()); } v.extend(n.as_bytes()); v.push(0); at += d.len() as u32; }
        for p in pieces { let b = if kind == 1 { [b"CK".to_vec(), miniz_oxide::deflate::compress_to_vec(p, 6)].concat() } else { p.to_vec() }; v.extend([0; 4]); for x in [b.len() as u16, p.len() as u16] { v.extend(x.to_le_bytes()); } v.extend(b); }
        v
    }
    fn out(v: &[u8]) -> io::Result<Vec<(String, Vec<u8>)>> { let mut all = Vec::new(); read(&mut &v[..], |f| Ok((f.name != "no").then(Vec::new)), |f, w: Vec<u8>| { assert!(f.when > 0); all.push((f.name.clone(), w)); Ok(()) })?; Ok(all) }
    #[test]
    fn files_come_out_as_they_went_in() {
        let long: Vec<u8> = (0..100_000u32).flat_map(|i| (i / 7).to_le_bytes()).collect();
        for kind in [0, 1] {
            let v = made(kind, &[("one", b"first"), ("empty", b""), ("no", b"not asked for"), ("long", &long), ("last", b"x")]);
            let o = out(&v).unwrap();
            assert_eq!(o.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["one", "empty", "long", "last"]);
            assert!(o[0].1 == b"first" && o[1].1.is_empty() && o[2].1 == long && o[3].1 == b"x");
            // cut anywhere it's an error, never a wrong file
            for n in (0..v.len()).step_by(977) { assert!(out(&v[..n]).is_err(), "{n}"); }
        }
        assert!(out(b"no cabinet at all, but long enough to be looked at").is_err());
    }
}
