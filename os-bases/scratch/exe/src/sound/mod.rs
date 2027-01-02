//! Sound, every way Windows has it: WASAPI (`wasapi.rs`), waveOut, PlaySound and timers (`wave.rs`), DirectSound (`ds.rs`) and XAudio2 (`xaudio.rs`).
//! All of them come down to the streams in `pulse.rs`.

pub mod ds;
pub mod pulse;
mod wasapi;
pub mod wave;
mod xaudio;

use crate::com::{Guid, Maker};
use pulse::{Format, Kind};

use crate::facts::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT as FLOAT, KSDATAFORMAT_SUBTYPE_PCM as PCM};

/// What a WAVEFORMATEX says, when it's something we can play: plain samples, whole or broken numbers.
pub unsafe fn format(p: *const u8) -> Option<Format> {
    if p.is_null() { return None }
    let two = |o: usize| (p.add(o) as *const u16).read_unaligned();
    let four = |o: usize| (p.add(o) as *const u32).read_unaligned();
    let (mut tag, channels, rate, align, bits, mut mask) = (two(0), two(2), four(4), two(12), two(14), 0);
    if tag == 0xfffe && two(16) >= 22 {
        mask = four(20);
        tag = match (p.add(24) as *const Guid).read_unaligned() { PCM => 1, FLOAT => 3, _ => return None };
    }
    let kind = match (tag, bits) { (1, 8) => Kind::U8, (1, 16) => Kind::S16, (1, 24) => Kind::S24, (1, 32) => Kind::S32, (3, 32) => Kind::F32, _ => return None };
    let f = Format { kind, rate, channels: u8::try_from(channels).ok().filter(|c| (1..=32).contains(c))?, mask };
    ((1000..=384_000).contains(&rate) && align as usize == f.frame()).then_some(f)
}

/// The same written down again: WAVEFORMATEXTENSIBLE.
pub fn written(f: &Format) -> [u8; 40] {
    let mut b = [0u8; 40];
    let (frame, bits) = (f.frame() as u16, f.kind.bytes() as u16 * 8);
    b[..2].copy_from_slice(&0xfffeu16.to_le_bytes());
    b[2..4].copy_from_slice(&(f.channels as u16).to_le_bytes());
    b[4..8].copy_from_slice(&f.rate.to_le_bytes());
    b[8..12].copy_from_slice(&(f.rate * frame as u32).to_le_bytes());
    b[12..14].copy_from_slice(&frame.to_le_bytes());
    b[14..16].copy_from_slice(&bits.to_le_bytes());
    b[16..18].copy_from_slice(&22u16.to_le_bytes());
    b[18..20].copy_from_slice(&bits.to_le_bytes());
    b[20..24].copy_from_slice(&(if f.mask != 0 { f.mask } else { pulse::usual(f.channels) }).to_le_bytes());
    let g = if f.kind == Kind::F32 { FLOAT } else { PCM };
    b[24..28].copy_from_slice(&g.0.to_le_bytes());
    b[28..30].copy_from_slice(&g.1.to_le_bytes());
    b[30..32].copy_from_slice(&g.2.to_le_bytes());
    b[32..].copy_from_slice(&g.3);
    b
}

/// An id for a device that stays the same as long as its name does.
pub fn id_of(name: &str) -> Guid {
    let (mut a, mut b) = (0xcbf2_9ce4_8422_2325u64, 0x9ae1_6a3b_2f90_404fu64);
    for c in name.bytes() { a = (a ^ c as u64).wrapping_mul(0x100_0000_01b3); b = (b ^ c as u64).wrapping_mul(0x100_0000_01b3).rotate_left(5); }
    Guid(a as u32, (a >> 32) as u16, (a >> 48) as u16, b.to_le_bytes())
}

/// Interfaces of XAudio2 2.7, which Microsoft's newer lists don't have any more (xaudio.rs says where they're from).
#[cfg(test)]
pub const OLD: &[Guid] = xaudio::OLD;
#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static crate::com::Table)> { [wasapi::tables(), ds::tables(), xaudio::tables()].concat() }

pub fn class(c: &Guid) -> Option<Maker> { wasapi::class(c).or_else(|| ds::class(c)).or_else(|| xaudio::class(c)) }
pub fn sig(name: &str) -> Option<crate::win::Sig> { wasapi::sig(name).or_else(|| wave::sig(name)).or_else(|| ds::sig(name)).or_else(|| xaudio::sig(name)) }
pub fn find(name: &str) -> Option<usize> { wasapi::find(name).or_else(|| wave::find(name)).or_else(|| ds::find(name)).or_else(|| xaudio::find(name)) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_reads_as_it_was_written() {
        for f in [Format { kind: Kind::F32, rate: 48000, channels: 2, mask: 3 }, Format { kind: Kind::S24, rate: 44100, channels: 6, mask: 0x3f }, Format { kind: Kind::U8, rate: 8000, channels: 1, mask: 4 }] {
            assert_eq!(unsafe { format(written(&f).as_ptr()) }, Some(f));
        }
        let mut b = written(&Format { kind: Kind::S16, rate: 48000, channels: 2, mask: 3 });
        b[12] = 3;
        assert_eq!(unsafe { format(b.as_ptr()) }, None);
        assert_ne!(id_of("a"), id_of("b"));
    }
}
