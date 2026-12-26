//! The page's two small sounds: one when the focus moves (1400 Hz, 0.03 s) and one when something is chosen (880 Hz, 0.06 s), each
//! fading away, as quiet as the page has them. Played by the stick's own sound (PipeWire, which hearth-login's empty screen
//! starts beside it); without any, nothing is heard and nothing is said.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

const RATE: u32 = 48_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Move,
    Choose,
}

/// How high, how long in seconds, how loud (the page's tone()).
fn tone(s: Sound) -> (f32, f32, f32) {
    match s {
        Sound::Move => (1400.0, 0.03, 0.015),
        Sound::Choose => (880.0, 0.06, 0.03),
    }
}

/// The sound as a file (WAV, 16 bit): a sine that goes down to nothing the page's way (exponentially to 0.0001).
fn wav(s: Sound) -> Vec<u8> {
    let (hz, long, loud) = tone(s);
    let n = (RATE as f32 * long) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let v = loud * (0.0001f32 / loud).powf(t / long) * (std::f32::consts::TAU * hz * t).sin();
        b.extend(((v * 32767.0) as i16).to_le_bytes());
    }
    b
}

fn file(s: Sound) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(if s == Sound::Move { "move.wav" } else { "choose.wav" });
    if !p.exists() {
        std::fs::write(&p, wav(s)).ok()?;
    }
    Some(p)
}

/// The ones that are playing (never more than a few: a held key doesn't pile them up).
static PLAYING: Mutex<Vec<Child>> = Mutex::new(Vec::new());

pub fn play(s: Sound) {
    // Only on the stick: hearth-login says where its sound is.
    let Some(at) = std::env::var_os("HEARTH_SOUND").filter(|p| std::path::Path::new(p).join("pipewire-0").exists()) else { return };
    let Ok(mut playing) = PLAYING.lock() else { return };
    playing.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
    if playing.len() >= 3 {
        return;
    }
    let Some(f) = file(s) else { return };
    if let Ok(c) = Command::new("pw-play").arg(f).env("PIPEWIRE_RUNTIME_DIR", &at).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        playing.push(c);
        if crate::stops::telling() {
            println!("sound {s:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sounds_are_the_pages() {
        for (s, n) in [(Sound::Move, 1440), (Sound::Choose, 2880)] {
            let b = wav(s);
            assert_eq!((&b[..4], b.len()), (&b"RIFF"[..], 44 + n * 2));
            let v: Vec<i16> = b[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
            let (hz, long, loud) = tone(s);
            let top = v.iter().map(|x| x.unsigned_abs()).max().unwrap() as f32 / 32767.0;
            assert!(top <= loud && top > loud * 0.6, "{s:?} {top}");
            assert!(v[v.len() - 50..].iter().all(|x| x.abs() < 12), "it has faded away");
            // as many times up through nothing as the page's tone in that time
            let ups = v.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count() as f32;
            assert!((ups - hz * long).abs() < hz * long * 0.35 + 2.0, "{s:?} {ups}");
        }
    }
}
