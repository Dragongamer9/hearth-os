//! The stick without its system: every piece of its picture that isn't empty, and where it goes. Made by step.sh (frame.py).
//! "BHFRAME1", the picture's size, then for each piece: where (8 bytes), how long (8 bytes), its bytes. All of it gzip.

use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::FileExt;

fn number(r: &mut impl Read) -> io::Result<Option<u64>> {
    let (mut b, mut n) = ([0u8; 8], 0);
    while n < 8 {
        match r.read(&mut b[n..])? {
            0 if n == 0 => return Ok(None),
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            k => n += k,
        }
    }
    Ok(Some(u64::from_le_bytes(b)))
}

/// Lays it out in `to`, which takes no more room than what's in it.
pub fn lay(from: impl Read, to: &File) -> io::Result<u64> {
    let bad = |t: &str| io::Error::new(io::ErrorKind::InvalidData, t.to_string());
    let mut r = flate2::read::GzDecoder::new(from);
    let mut head = [0u8; 8];
    r.read_exact(&mut head)?;
    if &head != b"BHFRAME1" {
        return Err(bad("it isn't a frame"));
    }
    let size = number(&mut r)?.ok_or_else(|| bad("it has no size"))?;
    to.set_len(size)?;
    while let Some(at) = number(&mut r)? {
        let len = number(&mut r)?.ok_or_else(|| bad("it ends in the middle"))?;
        if len > 64 << 20 || at.checked_add(len).is_none_or(|e| e > size) {
            return Err(bad("a piece of it goes past the end"));
        }
        let mut b = vec![0u8; len as usize];
        r.read_exact(&mut b)?;
        to.write_all_at(&b, at)?;
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn packed(size: u64, pieces: &[(u64, &[u8])]) -> Vec<u8> {
        let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        w.write_all(b"BHFRAME1").unwrap();
        w.write_all(&size.to_le_bytes()).unwrap();
        for (at, b) in pieces {
            w.write_all(&at.to_le_bytes()).unwrap();
            w.write_all(&(b.len() as u64).to_le_bytes()).unwrap();
            w.write_all(b).unwrap();
        }
        w.finish().unwrap()
    }
    fn file(n: &str) -> File {
        let p = std::env::temp_dir().join(format!("step-{n}-{}", std::process::id()));
        let f = File::options().read(true).write(true).create(true).truncate(true).open(&p).unwrap();
        let _ = std::fs::remove_file(p);
        f
    }

    #[test]
    fn the_pieces_go_where_they_belong() {
        let f = file("lay");
        assert_eq!(lay(&packed(1 << 30, &[(0, b"start"), ((1 << 30) - 3, b"end")])[..], &f).unwrap(), 1 << 30);
        let mut b = [0u8; 6];
        f.read_exact_at(&mut b, 0).unwrap();
        assert_eq!(&b, b"start\0");
        f.read_exact_at(&mut b[..3], (1 << 30) - 3).unwrap();
        assert_eq!(&b[..3], b"end");
    }

    #[test]
    fn one_that_is_cut_short_or_goes_past_the_end_is_refused() {
        assert!(lay(&packed(10, &[(8, b"long")])[..], &file("past")).is_err());
        assert!(lay(&packed(10, &[(u64::MAX, b"x")])[..], &file("wrap")).is_err());
        let p = packed(1 << 20, &[(0, &[7; 5000])]);
        assert!(lay(&p[..p.len() / 2], &file("cut")).is_err());
        assert!(lay(&b"nothing"[..], &file("none")).is_err());
    }
}
