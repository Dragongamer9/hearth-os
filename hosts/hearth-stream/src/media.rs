//! The picture and the sound as datagrams. Each encoded frame (one picture, or one piece of sound) is cut into equal
//! shards; every block of up to [`MAX_K`] shards gets Reed-Solomon parity shards, so up to that many lost datagrams per
//! block are rebuilt on the player with nothing resent. Each datagram carries a 26-byte header:
//!
//! | bytes | what |
//! |---|---|
//! | 0..2 | `HS` |
//! | 2 | kind: 1 picture, 2 sound, 3 hello (the player's first datagram, so the host learns where to send) |
//! | 3 | flags: 1 a whole picture (keyframe) |
//! | 4..8 | frame number (big-endian) |
//! | 8, 9 | block, blocks |
//! | 10, 11, 12 | shard in the block, data shards, parity shards |
//! | 13 | 0 |
//! | 14..18 | the frame's length |
//! | 18..26 | its time (microseconds) |

use reed_solomon_erasure::galois_8::ReedSolomon;
use std::collections::BTreeMap;

pub const HEADER: usize = 26;
/// The most bytes of a frame in one datagram (with the header it fits Hearth Link's datagrams and the Hearth network's
/// 1100-byte MTU's worst case through the relay; Hearth Link cuts bigger ones itself).
pub const SHARD: usize = 1024;
/// The biggest datagram Hearth Stream sends (header and one shard).
pub const MAX_DATAGRAM: usize = HEADER + SHARD;
/// What Hearth Link adds to each datagram it carries (which port, a number, part and parts: moonlight.rs `frag`).
pub const LINK_PART_HEADER: usize = 4;
/// QUIC's own bytes around a datagram at most (short header with an 8-byte connection id, a 4-byte packet number,
/// the 16-byte AEAD tag, and the DATAGRAM frame's type and length).
pub const QUIC_OVERHEAD: usize = 1 + 8 + 4 + 16 + 1 + 2;
/// The smallest packet every QUIC path carries (Hearth Link's iroh starts there): a picture datagram must fit one, so
/// none is ever split in two (a split one is lost when either half is) or broken into IP fragments.
pub const QUIC_MIN_PACKET: usize = 1200;
/// IPv6's and UDP's headers (the bigger of IPv4's and IPv6's).
pub const IP_UDP: usize = 40 + 8;
/// The Hearth network's device (hearth0) carries packets of at most this many bytes (hearth-link net.rs MTU).
pub const HEARTH_NET_MTU: usize = 1100;
/// The most data shards in one block (Reed-Solomon over GF(2^8) allows 255 shards in all).
pub const MAX_K: usize = 200;

pub const KIND_VIDEO: u8 = 1;
pub const KIND_AUDIO: u8 = 2;
pub const KIND_HELLO: u8 = 3;
pub const FLAG_KEY: u8 = 1;

/// The controller's buttons as [`crate::proto::Msg::Pad`] carries them.
pub mod pad {
    pub const UP: u32 = 0x0001;
    pub const DOWN: u32 = 0x0002;
    pub const LEFT: u32 = 0x0004;
    pub const RIGHT: u32 = 0x0008;
    pub const START: u32 = 0x0010;
    pub const BACK: u32 = 0x0020;
    pub const LS: u32 = 0x0040;
    pub const RS: u32 = 0x0080;
    pub const LB: u32 = 0x0100;
    pub const RB: u32 = 0x0200;
    pub const GUIDE: u32 = 0x0400;
    pub const A: u32 = 0x1000;
    pub const B: u32 = 0x2000;
    pub const X: u32 = 0x4000;
    pub const Y: u32 = 0x8000;
}

/// The player's hello datagram (to the picture's and the sound's ports, again every second: it keeps the way open).
pub fn hello() -> Vec<u8> {
    let mut h = vec![0u8; HEADER];
    h[0] = b'H';
    h[1] = b'S';
    h[2] = KIND_HELLO;
    h
}

/// The data shards in each block, for `n` shards in `blocks` blocks (the same on both sides).
pub fn block_ks(n: usize, blocks: usize) -> Vec<usize> {
    let blocks = blocks.max(1);
    let (base, extra) = (n / blocks, n % blocks);
    (0..blocks).map(|b| base + usize::from(b < extra)).collect()
}

/// Parity shards for `k` data shards at `pct` percent (at least one when pct > 0, never past 255 in all).
pub fn parity_for(k: usize, pct: u32) -> usize {
    if pct == 0 || k == 0 {
        return 0;
    }
    let m = (k * pct as usize).div_ceil(100).max(1);
    m.min(255 - k)
}

/// One frame as datagrams.
pub fn packetize(data: &[u8], kind: u8, flags: u8, frame: u32, pts_us: u64, fec_pct: u32) -> Vec<Vec<u8>> {
    let len = data.len();
    let s = SHARD.min(len.max(1));
    let n = len.div_ceil(s).max(1);
    let blocks = n.div_ceil(MAX_K).max(1);
    let ks = block_ks(n, blocks);
    let mut out = Vec::new();
    let mut shard_at = 0usize;
    for (b, &k) in ks.iter().enumerate() {
        let m = parity_for(k, fec_pct);
        let mut shards: Vec<Vec<u8>> = (0..k)
            .map(|i| {
                let from = ((shard_at + i) * s).min(len);
                let to = ((shard_at + i + 1) * s).min(len);
                let mut v = data[from..to].to_vec();
                v.resize(s, 0);
                v
            })
            .collect();
        if m > 0 {
            shards.extend((0..m).map(|_| vec![0u8; s]));
            if let Ok(rs) = ReedSolomon::new(k, m) {
                if rs.encode(&mut shards).is_err() {
                    shards.truncate(k);
                }
            } else {
                shards.truncate(k);
            }
        }
        let m_sent = shards.len() - k;
        for (i, sh) in shards.into_iter().enumerate() {
            let mut d = Vec::with_capacity(HEADER + s);
            d.extend_from_slice(b"HS");
            d.push(kind);
            d.push(flags);
            d.extend_from_slice(&frame.to_be_bytes());
            d.push(b as u8);
            d.push(blocks as u8);
            d.push(i as u8);
            d.push(k as u8);
            d.push(m_sent as u8);
            d.push(0);
            d.extend_from_slice(&(len as u32).to_be_bytes());
            d.extend_from_slice(&pts_us.to_be_bytes());
            d.extend_from_slice(&sh);
            out.push(d);
        }
        shard_at += k;
    }
    out
}

/// One datagram's header.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    pub kind: u8,
    pub flags: u8,
    pub frame: u32,
    pub block: u8,
    pub blocks: u8,
    pub idx: u8,
    pub k: u8,
    pub m: u8,
    pub len: u32,
    pub pts_us: u64,
}

pub fn head(d: &[u8]) -> Option<Head> {
    if d.len() < HEADER || &d[..2] != b"HS" {
        return None;
    }
    Some(Head {
        kind: d[2],
        flags: d[3],
        frame: u32::from_be_bytes(d[4..8].try_into().ok()?),
        block: d[8],
        blocks: d[9],
        idx: d[10],
        k: d[11],
        m: d[12],
        len: u32::from_be_bytes(d[14..18].try_into().ok()?),
        pts_us: u64::from_be_bytes(d[18..26].try_into().ok()?),
    })
}

/// A whole frame, back together.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub frame: u32,
    pub key: bool,
    pub pts_us: u64,
    pub data: Vec<u8>,
}

struct Part {
    len: usize,
    flags: u8,
    pts_us: u64,
    s: usize,
    blocks: Vec<Option<Vec<Option<Vec<u8>>>>>,
    done: Vec<Option<Vec<u8>>>,
}

/// Puts one kind's frames back together. Frames come in order; one that can't be finished by the time a newer one is
/// finished is counted as lost (the player then asks for a whole picture).
#[derive(Default)]
pub struct Assembler {
    parts: BTreeMap<u32, Part>,
    last: Option<u32>,
    /// Frames given up on so far.
    pub lost: u32,
    /// Frames finished so far.
    pub done: u32,
    /// Datagrams that were rebuilt from parity.
    pub rebuilt: u32,
}

impl Assembler {
    /// Takes a datagram; gives the frame it finished, if any.
    pub fn push(&mut self, d: &[u8]) -> Option<Frame> {
        let h = head(d)?;
        if h.kind == KIND_HELLO || h.k == 0 || h.blocks == 0 || h.block >= h.blocks || h.idx as usize >= h.k as usize + h.m as usize {
            return None;
        }
        if let Some(l) = self.last {
            // Older than the last finished one (or a frame number that wrapped far back): too late.
            if h.frame <= l && l - h.frame < u32::MAX / 2 {
                return None;
            }
        }
        let s = d.len() - HEADER;
        if s == 0 {
            return None;
        }
        let p = self.parts.entry(h.frame).or_insert_with(|| Part {
            len: h.len as usize,
            flags: h.flags,
            pts_us: h.pts_us,
            s,
            blocks: vec![None; h.blocks as usize],
            done: vec![None; h.blocks as usize],
        });
        if p.s != s || p.blocks.len() != h.blocks as usize || p.len != h.len as usize {
            return None;
        }
        let b = h.block as usize;
        if p.done[b].is_some() {
            return None;
        }
        let (k, m) = (h.k as usize, h.m as usize);
        let shards = p.blocks[b].get_or_insert_with(|| vec![None; k + m]);
        if shards.len() != k + m {
            return None;
        }
        shards[h.idx as usize] = Some(d[HEADER..].to_vec());
        let have = shards.iter().filter(|x| x.is_some()).count();
        if have < k {
            return None;
        }
        // The block: straight from its data shards, else rebuilt from parity.
        let missing_data = shards[..k].iter().any(|x| x.is_none());
        if missing_data {
            let Ok(rs) = ReedSolomon::new(k, m.max(1)) else { return None };
            if m == 0 || rs.reconstruct_data(shards).is_err() {
                return None;
            }
            self.rebuilt += 1;
        }
        let mut data = Vec::with_capacity(k * s);
        for sh in shards[..k].iter() {
            data.extend_from_slice(sh.as_deref().unwrap_or(&[]));
        }
        p.done[b] = Some(data);
        p.blocks[b] = None;
        if p.done.iter().any(|x| x.is_none()) {
            return None;
        }
        let p = self.parts.remove(&h.frame)?;
        let mut data: Vec<u8> = p.done.into_iter().flatten().flatten().collect();
        data.truncate(p.len);
        // Everything older than this one is now lost.
        let older: Vec<u32> = self.parts.keys().copied().filter(|f| *f < h.frame).collect();
        for f in &older {
            self.parts.remove(f);
        }
        let skipped = match self.last {
            Some(l) if h.frame > l => h.frame - l - 1,
            _ => 0,
        };
        self.lost += skipped;
        self.last = Some(h.frame);
        self.done += 1;
        // A runaway backlog of unfinished frames (a stream from a confused sender) is let go.
        while self.parts.len() > 64 {
            let first = *self.parts.keys().next()?;
            self.parts.remove(&first);
        }
        Some(Frame { frame: h.frame, key: p.flags & FLAG_KEY != 0, pts_us: p.pts_us, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 + 7) as u8).collect()
    }

    #[test]
    fn a_frame_comes_back_whole() {
        for n in [1, 100, SHARD, SHARD + 1, 50_000, 400_000] {
            let data = bytes(n);
            let mut a = Assembler::default();
            let mut got = None;
            for d in packetize(&data, KIND_VIDEO, FLAG_KEY, 7, 1234, 20) {
                if let Some(f) = a.push(&d) {
                    got = Some(f);
                }
            }
            let f = got.expect("finished");
            assert_eq!((f.frame, f.key, f.pts_us, f.data.len()), (7, true, 1234, n));
            assert_eq!(f.data, data, "{n} bytes");
        }
    }

    #[test]
    fn lost_datagrams_are_rebuilt_from_parity() {
        let data = bytes(300_000);
        let ds = packetize(&data, KIND_VIDEO, 0, 1, 0, 20);
        // Drop every 7th datagram: fewer per block than its parity shards.
        let mut a = Assembler::default();
        let mut got = None;
        for (i, d) in ds.iter().enumerate() {
            if i % 7 == 3 {
                continue;
            }
            if let Some(f) = a.push(d) {
                got = Some(f);
            }
        }
        assert_eq!(got.expect("rebuilt").data, data);
        assert!(a.rebuilt > 0);
    }

    #[test]
    fn too_many_lost_and_the_frame_is_counted_lost_when_a_newer_one_arrives() {
        let mut a = Assembler::default();
        for d in packetize(&bytes(5000), KIND_VIDEO, 0, 1, 0, 20) {
            a.push(&d);
        }
        // Frame 2 loses half its datagrams (more than its parity can cover).
        for (i, d) in packetize(&bytes(20_000), KIND_VIDEO, 0, 2, 0, 20).iter().enumerate() {
            if i % 2 == 0 {
                a.push(d);
            }
        }
        let mut f3 = None;
        for d in packetize(&bytes(5000), KIND_VIDEO, 0, 3, 0, 20) {
            if let Some(f) = a.push(&d) {
                f3 = Some(f);
            }
        }
        assert_eq!(f3.map(|f| f.frame), Some(3));
        assert_eq!((a.done, a.lost), (2, 1));
        // Frame 2's late datagrams are ignored now.
        for d in packetize(&bytes(20_000), KIND_VIDEO, 0, 2, 0, 20) {
            assert!(a.push(&d).is_none());
        }
    }

    #[test]
    fn sound_is_small_and_needs_no_parity() {
        let ds = packetize(&bytes(160), KIND_AUDIO, 0, 9, 20_000, 0);
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0].len(), HEADER + 160);
        let mut a = Assembler::default();
        assert_eq!(a.push(&ds[0]).map(|f| f.data.len()), Some(160));
    }

    #[test]
    fn blocks_are_split_evenly_and_parity_stays_in_bounds() {
        assert_eq!(block_ks(401, 3), vec![134, 134, 133]);
        assert_eq!(parity_for(200, 20), 40);
        assert_eq!(parity_for(250, 20), 5);
        assert_eq!(parity_for(3, 20), 1);
        assert_eq!(parity_for(3, 0), 0);
    }

    #[test]
    fn parity_is_what_the_tv_player_expects() {
        // Hearth TV's own Reed-Solomon (hosts/android-tv .../stream/ReedSolomon.kt, ReedSolomonTest) checks these same
        // numbers: a picture this host protects is rebuilt the same way on the TV.
        let mut s: Vec<Vec<u8>> = vec![vec![7, 38, 69, 100], vec![131, 162, 193, 224], vec![255, 30, 61, 92], vec![0; 4], vec![0; 4]];
        ReedSolomon::new(3, 2).unwrap().encode(&mut s).unwrap();
        assert_eq!(s[3], vec![123, 154, 185, 216]);
        assert_eq!(s[4], vec![121, 226, 28, 160]);
        // And the header, byte for byte (HsMediaTest.theHeaderIsTheHostsByteForByte).
        let d = packetize(&bytes(2500), KIND_VIDEO, FLAG_KEY, 0x0102_0304, 0x0102_0304_0506_0708, 20);
        assert_eq!(d.len(), 4);
        assert_eq!(&d[3][..HEADER], &[b'H', b'S', 1, 1, 1, 2, 3, 4, 0, 1, 3, 3, 1, 0, 0, 0, 0x09, 0xC4, 1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn every_datagram_fits_one_packet_on_every_path() {
        // The biggest datagram of a big keyframe, with parity: never over MAX_DATAGRAM.
        let biggest = packetize(&bytes(600_000), KIND_VIDEO, FLAG_KEY, 1, 0, 20).iter().map(Vec::len).max().unwrap();
        assert_eq!(biggest, MAX_DATAGRAM);
        // Inside Hearth Link's QUIC datagrams: one QUIC packet, on the smallest path QUIC allows.
        assert!(MAX_DATAGRAM + LINK_PART_HEADER + QUIC_OVERHEAD <= QUIC_MIN_PACKET, "{} bytes", MAX_DATAGRAM + LINK_PART_HEADER + QUIC_OVERHEAD);
        // Straight over the Hearth network (hearth0, MTU 1100): no IP fragments, even over IPv6.
        assert!(MAX_DATAGRAM + IP_UDP <= HEARTH_NET_MTU, "{} bytes", MAX_DATAGRAM + IP_UDP);
        // Sound is one small datagram.
        assert!(packetize(&bytes(400), KIND_AUDIO, 0, 1, 0, 0).iter().all(|d| d.len() <= MAX_DATAGRAM));
    }

    #[test]
    fn junk_is_ignored() {
        let mut a = Assembler::default();
        assert!(a.push(b"nonsense").is_none());
        assert!(a.push(&hello()).is_none());
        let mut d = packetize(&bytes(10), KIND_VIDEO, 0, 1, 0, 0).remove(0);
        d[10] = 9; // a shard past the end
        assert!(a.push(&d).is_none());
    }
}
