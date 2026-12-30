//! Plays a stream URL or a local file: ffmpeg decodes, a thread applies the
//! volume, and pw-cat hands the samples to PipeWire.

use std::{
    io::{Read, Write},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

/// How much of a song its intro clip plays before the stream takes over.
pub const INTRO: f64 = 10.0;

#[derive(Clone)]
pub enum Source {
    Url { url: String, user_agent: Option<String> },
    File(std::path::PathBuf),
    /// A song's saved first seconds, then `rest` (its stream, once the app has
    /// it) from where the clip stops.
    Intro { path: std::path::PathBuf, rest: Arc<Mutex<Option<Source>>> },
}

pub enum Event {
    /// The first samples reached the speaker (again, after `Waiting`).
    Started,
    /// The intro ran out before the stream arrived.
    Waiting,
    /// The song played to its end (`heard` is false when no sound ever came out,
    /// which usually means the stream URL stopped working).
    Ended { heard: bool },
}

/// A running decoder and sink. Dropping it silences them immediately.
pub struct Playback {
    stop: Arc<AtomicBool>,
    /// The sink first, then the decoders.
    children: Arc<Mutex<Vec<Child>>>,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for mut child in self.children.lock().unwrap().drain(..) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Starts ffmpeg decoding `source` from `start` (for at most `length` seconds)
/// into 48 kHz stereo s16 samples.
fn decode(source: &Source, start: f64, length: Option<f64>) -> Result<(Child, ChildStdout), String> {
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-nostdin"]);
    match source {
        Source::Url { url, user_agent } => {
            command.args(["-reconnect", "1", "-reconnect_streamed", "1", "-reconnect_on_network_error", "1"]);
            command.args(["-reconnect_delay_max", "4", "-rw_timeout", "15000000"]);
            if let Some(agent) = user_agent {
                command.arg("-user_agent").arg(agent);
            }
            // Start sound quickly instead of analysing the stream first.
            command.args(["-probesize", "32768", "-analyzeduration", "0"]);
            command.args(["-ss", &format!("{start:.3}"), "-i", url]);
        }
        Source::File(path) | Source::Intro { path, .. } => {
            command.args(["-ss", &format!("{start:.3}"), "-i"]).arg(path);
        }
    }
    if let Some(length) = length {
        command.args(["-t", &format!("{length:.3}")]);
    }
    let mut decoder = command
        .args(["-map", "0:a:0", "-f", "s16le", "-ac", "2", "-ar", "48000", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't run ffmpeg: {e}"))?;
    let pcm = decoder.stdout.take().unwrap();
    Ok((decoder, pcm))
}

/// Interleaved samples of the intro's end matched against the stream (20 ms).
const MATCH: usize = 960 * 2;
/// How far into the stream to look for that match (200 ms).
const HEAD: usize = 9600 * 2;

/// The stream restarts a few milliseconds off where the intro stopped (codec
/// priming and seek rounding). Finds the intro's last samples in the stream's
/// first ones, and returns how many of those to skip so it carries on exactly.
fn overlap(tail: &[i16], head: &[i16]) -> usize {
    if tail.len() < MATCH || head.len() < MATCH * 2 {
        return 0;
    }
    let tail = &tail[tail.len() - MATCH..];
    let energy: i64 = tail.iter().map(|&x| (x as i64).abs()).sum();
    // Silence matches anywhere: leave it alone.
    if energy < MATCH as i64 * 64 {
        return 0;
    }
    let (mut best, mut at) = (i64::MAX, 0);
    for offset in (0..=head.len() - MATCH).step_by(2) {
        let mut error = 0i64;
        for (a, b) in tail.iter().zip(&head[offset..offset + MATCH]) {
            error += (*a as i64 - *b as i64).abs();
            if error >= best {
                break;
            }
        }
        if error < best {
            (best, at) = (error, offset);
        }
    }
    // Only a close match is the same moment of the song.
    if best * 4 < energy { at + MATCH } else { 0 }
}

pub fn play(source: &Source, start: f64, volume: Arc<AtomicU32>, event: impl Fn(Event) + Send + 'static) -> Result<Playback, String> {
    let mut sink = Command::new("pw-cat")
        .args(["--playback", "--raw", "--format", "s16", "--rate", "48000", "--channels", "2", "--latency", "100ms"])
        .args(["--media-role", "Music", "--properties"])
        .arg("{ media.name = Cadence application.name = Cadence application.icon-name = lumen-cadence node.name = cadence }")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't run pw-cat: {e}"))?;
    let mut speaker = sink.stdin.take().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let children = Arc::new(Mutex::new(vec![sink]));
    let playback = Playback { stop: stop.clone(), children: children.clone() };

    // What to play, in order: the intro clip (if it covers `start`), then the rest.
    let (first, rest) = match source {
        Source::Intro { rest, .. } if start < INTRO - 0.05 => {
            let (child, pcm) = decode(source, start, Some(INTRO - start))?;
            children.lock().unwrap().push(child);
            (Some(pcm), Some((rest.clone(), INTRO)))
        }
        Source::Intro { rest, .. } => (None, Some((rest.clone(), start))),
        _ => {
            let (child, pcm) = decode(source, start, None)?;
            children.lock().unwrap().push(child);
            (Some(pcm), None)
        }
    };

    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        // The intro's last samples, to line the stream up with.
        let mut tail: Vec<i16> = Vec::new();
        let mut current: Option<Box<dyn Read + Send>> = first.map(|p| Box::new(p) as Box<dyn Read + Send>);
        let mut next: Option<Box<dyn Read + Send>> = None;
        // Whether `current` is the rest (the last part), whether sound has come
        // out at all, whether the current part made any, and whether the
        // intro ran out before the stream arrived.
        let (mut in_rest, mut started, mut heard, mut waiting) = (rest.is_none(), false, false, false);
        // Starts the rest's decoder as soon as the app hands over the stream,
        // so it has connected and buffered by the time the intro runs out.
        let take_rest = |next: &mut Option<Box<dyn Read + Send>>| {
            let Some((slot, from)) = &rest else { return };
            if next.is_some() {
                return;
            }
            let Some(source) = slot.lock().unwrap().clone() else { return };
            if let Ok((child, pcm)) = decode(&source, *from, None) {
                children.lock().unwrap().push(child);
                *next = Some(Box::new(pcm));
            }
        };
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Some(pcm) = current.as_mut() else {
                if in_rest {
                    break;
                }
                take_rest(&mut next);
                if next.is_some() {
                    current = next.take();
                    in_rest = true;
                    heard = false;
                    if !tail.is_empty() {
                        // Read the stream's start whole to line it up with the intro.
                        let mut head = vec![0u8; HEAD * 2];
                        let mut n = 0;
                        while n < head.len() {
                            match current.as_mut().unwrap().read(&mut head[n..]) {
                                Ok(0) | Err(_) => break,
                                Ok(count) => n += count,
                            }
                        }
                        let samples: Vec<i16> = head[..n & !1].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                        let skip = overlap(&tail, &samples).min(samples.len()) & !1;
                        let rest = samples[skip..].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
                        current = Some(Box::new(std::io::Cursor::new(rest).chain(current.take().unwrap())) as Box<dyn Read + Send>);
                        tail.clear();
                    }
                } else {
                    if started && !waiting {
                        waiting = true;
                        event(Event::Waiting);
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
                continue;
            };
            let mut n = 0;
            while n < buf.len() {
                match pcm.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => n += count,
                }
            }
            if n >= 2 && !in_rest {
                tail.extend(buf[..n & !1].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
                if tail.len() > MATCH * 2 {
                    tail.drain(..tail.len() - MATCH);
                }
            }
            if n >= 2 {
                // Volume on a perceptual curve, so the slider's middle sounds like the middle.
                let v = (volume.load(Ordering::Relaxed) as f32 / 1000.0).powi(2);
                for sample in buf[..n & !1].chunks_exact_mut(2) {
                    let x = i16::from_le_bytes([sample[0], sample[1]]) as f32 * v;
                    sample.copy_from_slice(&(x.clamp(-32768.0, 32767.0) as i16).to_le_bytes());
                }
                if speaker.write_all(&buf[..n & !1]).is_err() {
                    return;
                }
                heard = true;
                if !started || waiting {
                    started = true;
                    waiting = false;
                    event(Event::Started);
                }
            }
            if n < buf.len() {
                // This part is over.
                current = None;
            } else if !in_rest {
                take_rest(&mut next);
            }
        }
        // Closing stdin lets pw-cat play out what it holds, then exit.
        drop(speaker);
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match children.lock().unwrap().first_mut().map(|sink| sink.try_wait()) {
                Some(Ok(None)) => {}
                None => return,
                Some(_) => break,
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !stop.load(Ordering::Relaxed) {
            event(Event::Ended { heard });
        }
    });
    Ok(playback)
}
