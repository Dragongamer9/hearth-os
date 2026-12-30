//! Bounded frame delivery from a persistent native FFmpeg decoder. Source
//! timestamps pace VFR content; process startup is absent from video seeks.
use std::{io::{Read, Write}, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Condvar, Mutex, atomic::{AtomicU32, Ordering}}, time::{Duration, Instant}};

static WORKERS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());
fn spawn(work: impl FnOnce() + Send + 'static) {
    let mut workers = WORKERS.lock().unwrap();
    workers.retain(|worker| !worker.is_finished());
    workers.push(std::thread::spawn(work));
}
/// Called only after the UI loop has returned and dropped Playback.
pub fn drain() {
    loop {
        let workers = std::mem::take(&mut *WORKERS.lock().unwrap());
        if workers.is_empty() { break; }
        for worker in workers { let _ = worker.join(); }
    }
}

#[derive(Default)]
pub struct State {
    pub frame: Option<Vec<u8>>,
    pub clock: Option<Instant>,
    pub decoded: u64,
    pub dropped: u64,
    pub presented: u64,
    pub ended: bool,
    pub error: Option<String>,
    pub(super) stop: bool,
    pending: bool,
    audio_ready: bool,
    children: Vec<Child>,
}
pub type Shared = Arc<(Mutex<State>, Condvar)>;
pub struct Playback(pub Shared);
impl Drop for Playback {
    fn drop(&mut self) {
        // No process operation or wait on the UI thread. The reaper owns cleanup.
        self.0.0.lock().unwrap().stop = true;
        self.0.1.notify_all();
    }
}

pub fn take(shared: &Shared) -> (Option<Vec<u8>>, Option<Instant>, bool, Option<String>) {
    let mut s = shared.0.lock().unwrap();
    let frame = s.frame.take();
    if frame.is_some() {
        s.clock.get_or_insert_with(Instant::now);
        s.presented += 1;
    }
    s.pending = false;
    let result = (frame, s.clock, s.ended, s.error.clone());
    shared.1.notify_all();
    result
}

fn register(shared: &Shared, mut child: Child) {
    let mut s = shared.0.lock().unwrap();
    if s.stop {
        drop(s);
        let _ = child.kill();
        let _ = child.wait();
    } else {
        s.children.push(child);
    }
}

#[cfg(test)]
fn late(clock: Instant, now: Instant, index: u64, fps: f64) -> bool {
    now.saturating_duration_since(clock).as_secs_f64() > (index as f64 + 2.0) / fps
}

pub struct Request {
    pub decoder: super::decoder::Cache,
    pub path: PathBuf,
    pub start: f64,
    pub size: (u32, u32),
    pub fps: f64,
    pub preview: bool,
    pub audio: bool,
    pub volume: Arc<AtomicU32>,
}
impl Request {
    fn plays_audio(&self) -> bool { self.audio && !self.preview }
}

pub fn start(request: Request, wake: impl Fn() -> bool + Send + 'static) -> Playback {
    let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
    let reaper = shared.clone();
    spawn(move || {
        let mut s = reaper.0.lock().unwrap();
        while !s.stop {
            s = reaper.1.wait(s).unwrap();
        }
        let children = std::mem::take(&mut s.children);
        drop(s);
        for mut child in children {
            let _ = child.kill();
            let _ = child.wait();
        }
    });
    let worker = shared.clone();
    spawn(move || {
        let r = request;
        let (w, h) = r.size;
        // The cached decoder stays open across seeks and play/pause. Only this
        // background worker can access it; superseded requests are interrupted.
        let initialized = (|| -> Result<(),String> {
            let mut cache=r.decoder.0.lock().unwrap();
            if worker.0.lock().unwrap().stop {return Ok(());}
            if cache.is_none() {*cache=Some(super::decoder::Decoder::open(&r.path,&worker)?);}
            cache.as_mut().unwrap().seek(r.start,&worker)
        })();
        if let Err(error)=initialized {
            let mut state=worker.0.lock().unwrap();
            if state.stop {return;}
            state.error=Some(error);state.ended=true;drop(state);wake();stop(&worker);return;
        }
        if r.plays_audio() {
            let audio_worker=worker.clone();
            let audio_request=Request {decoder:r.decoder.clone(),path:r.path.clone(),start:r.start,size:r.size,fps:r.fps,preview:r.preview,audio:r.audio,volume:r.volume.clone()};
            spawn(move ||audio(&audio_request,&audio_worker));
        }
        let mut first_pts=None;
        loop {
            let decoded = {
                let mut cache=r.decoder.0.lock().unwrap();
                if worker.0.lock().unwrap().stop {return;}
                cache.as_mut().unwrap().next((w,h),&worker)
            };
            let mut s = worker.0.lock().unwrap();
            if s.stop {return;}
            let (frame,pts)=match decoded {
                Ok(Some(frame))=>frame,
                other=>{
                    s.ended=true;
                    if let Err(error)=other{s.error=Some(error);}
                    drop(s);wake();stop(&worker);return;
                }
            };
            s.decoded += 1;
            let start_pts=*first_pts.get_or_insert(pts);
            let offset=(pts-start_pts).max(0.0);
            if let Some(clock) = s.clock {
                let due = clock + Duration::from_secs_f64(offset);
                while !s.stop && Instant::now() < due {
                    s = worker.1.wait_timeout(s, due.saturating_duration_since(Instant::now())).unwrap().0;
                }
                if s.stop { return; }
                if Instant::now().saturating_duration_since(clock).as_secs_f64() > offset + 2.0 / r.fps {
                    s.dropped += 1;
                    continue;
                }
            }
            s.frame = Some(frame);
            s.pending = true;
            drop(s);
            if !wake() { stop(&worker); return; }
            s = worker.0.lock().unwrap();
            // At most one frame/wake outstanding. UI acceptance anchors startup.
            while s.pending && !s.stop { s = worker.1.wait(s).unwrap(); }
            if s.stop { return; }
            drop(s);
            if r.preview { stop(&worker); return; }
        }
    });
    Playback(shared)
}

fn stop(shared: &Shared) {
    shared.0.lock().unwrap().stop = true;
    shared.1.notify_all();
}

fn audio(r: &Request, shared: &Shared) {
    let ready = || {
        shared.0.lock().unwrap().audio_ready = true;
        shared.1.notify_all();
    };
    let decoder = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-threads", "2", "-ss", &format!("{:.6}", r.start), "-i"])
        .arg(&r.path).args(["-map", "0:a:0", "-f", "s16le", "-ac", "2", "-ar", "48000", "-"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut decoder) = decoder else { ready(); return };
    let mut pcm = decoder.stdout.take().unwrap();
    register(shared, decoder);
    let sink = Command::new("pw-cat").args(["--playback", "--raw", "--format", "s16", "--rate", "48000", "--channels", "2", "--latency", "20ms", "-"])
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut sink) = sink else { ready(); return };
    let mut speaker = sink.stdin.take().unwrap();
    register(shared, sink);
    let shared = shared.clone();
    let volume = r.volume.clone();
    spawn(move || {
        let mut buf = [0u8; 4096];
        let mut first = true;
        while !shared.0.lock().unwrap().stop {
            let mut n = 0;
            while n < buf.len() {
                match pcm.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => n += count,
                }
            }
            let eof=n==0;
            if first {
                let mut s = shared.0.lock().unwrap();
                s.audio_ready = true;
                shared.1.notify_all();
                while s.clock.is_none() && !s.stop { s = shared.1.wait(s).unwrap(); }
                if s.stop { return; }
                let clock=s.clock.unwrap();
                drop(s);
                // Video starts immediately; discard audio decoded before its
                // current clock position instead of delaying the first picture.
                let mut skip=(clock.elapsed().as_secs_f64()*48000.0) as usize*4;
                let buffered=skip.min(n);buf.copy_within(buffered..n,0);n-=buffered;skip-=buffered;
                let mut discard=[0u8;4096];
                while skip>0 {
                    let length=skip.min(discard.len());
                    match pcm.read(&mut discard[..length]) {Ok(0)|Err(_)=>break,Ok(count)=>skip-=count,}
                }
                first = false;
            }
            if n == 0 { if eof {break;} else {continue;} }
            let v = volume.load(Ordering::Relaxed) as f32 / 1000.0;
            for sample in buf[..n & !1].chunks_exact_mut(2) {
                let x = i16::from_le_bytes([sample[0], sample[1]]) as f32 * v;
                sample.copy_from_slice(&(x.clamp(-32768.0, 32767.0) as i16).to_le_bytes());
            }
            if speaker.write_all(&buf[..n & !1]).is_err() { break; }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_waits_for_acceptance_and_mailbox_is_drained() {
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        { let mut s = shared.0.lock().unwrap(); s.frame = Some(vec![7]); s.pending = true; }
        assert!(shared.0.lock().unwrap().clock.is_none());
        let (frame, clock, _, _) = take(&shared);
        assert_eq!(frame, Some(vec![7]));
        assert!(clock.is_some());
        assert!(take(&shared).0.is_none());
        assert_eq!(shared.0.lock().unwrap().presented, 1);
    }
    #[test]
    fn deadline_accounts_for_cadence() {
        let clock = Instant::now();
        assert!(!late(clock, clock, 0, 60.0));
        assert!(!late(clock, clock + Duration::from_millis(100), 6, 60.0));
        assert!(late(clock, clock + Duration::from_millis(151), 6, 60.0));
    }
    #[test]
    fn preview_never_requests_audio() {
        let mut request = Request { decoder:super::super::decoder::Cache::default(), path: PathBuf::new(), start: 3.0, size: (2, 2), fps: 60.0,
            preview: true, audio: true, volume: Arc::new(AtomicU32::new(1000)) };
        assert!(!request.plays_audio());
        request.preview = false;
        assert!(request.plays_audio());
    }
    #[test]
    fn cancellation_wakes_blocked_producer_without_waiting_for_processes() {
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let worker = shared.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut s = worker.0.lock().unwrap();
            s.pending = true;
            tx.send(()).unwrap();
            while s.pending && !s.stop { s = worker.1.wait(s).unwrap(); }
            assert!(s.stop);
        });
        rx.recv().unwrap();
        drop(Playback(shared));
        thread.join().unwrap();
    }
}
