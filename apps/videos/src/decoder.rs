//! Persistent libavformat/libavcodec context, accessed only by decode workers.
use super::pipeline::Shared;
use std::{
    ffi::{CString, c_char, c_int, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Cache(pub Arc<Mutex<Option<Decoder>>>);
pub struct Decoder(*mut c_void);
// FFmpeg contexts are never accessed concurrently: Cache serializes all calls.
unsafe impl Send for Decoder {}
type Cancel = unsafe extern "C" fn(*mut c_void) -> c_int;
unsafe extern "C" {
    fn lumen_decoder_open(
        path: *const c_char,
        cancel: Cancel,
        data: *mut c_void,
        error: *mut c_char,
        len: usize,
    ) -> *mut c_void;
    fn lumen_decoder_close(decoder: *mut c_void);
    fn lumen_decoder_seek(
        decoder: *mut c_void,
        seconds: f64,
        cancel: Cancel,
        data: *mut c_void,
        error: *mut c_char,
        len: usize,
    ) -> c_int;
    fn lumen_decoder_next(
        decoder: *mut c_void,
        rgba: *mut u8,
        width: c_int,
        height: c_int,
        seconds: *mut f64,
        cancel: Cancel,
        data: *mut c_void,
        error: *mut c_char,
        len: usize,
    ) -> c_int;
}
unsafe extern "C" fn cancelled(data: *mut c_void) -> c_int {
    // The worker's Shared lives for the entire synchronous C call.
    let state = unsafe { &*(data as *const Shared) };
    state.0.lock().map_or(1, |state| i32::from(state.stop))
}
fn error(bytes: &[c_char]) -> String {
    String::from_utf8_lossy(
        &bytes
            .iter()
            .take_while(|b| **b != 0)
            .map(|b| *b as u8)
            .collect::<Vec<_>>(),
    )
    .into_owned()
}
impl Decoder {
    pub fn open(path: &Path, state: &Shared) -> Result<Self, String> {
        let path =
            CString::new(path.as_os_str().as_bytes()).map_err(|_| "Invalid video filename")?;
        let mut message = [0 as c_char; 256];
        let pointer = unsafe {
            lumen_decoder_open(
                path.as_ptr(),
                cancelled,
                state as *const Shared as *mut c_void,
                message.as_mut_ptr(),
                message.len(),
            )
        };
        if pointer.is_null() {
            Err(error(&message))
        } else {
            Ok(Self(pointer))
        }
    }
    pub fn seek(&mut self, seconds: f64, state: &Shared) -> Result<(), String> {
        let mut message = [0 as c_char; 256];
        let result = unsafe {
            lumen_decoder_seek(
                self.0,
                seconds,
                cancelled,
                state as *const Shared as *mut c_void,
                message.as_mut_ptr(),
                message.len(),
            )
        };
        if result < 0 {
            Err(error(&message))
        } else {
            Ok(())
        }
    }
    pub fn next(
        &mut self,
        size: (u32, u32),
        state: &Shared,
    ) -> Result<Option<(Vec<u8>, f64)>, String> {
        let length = (size.0 as usize)
            .checked_mul(size.1 as usize)
            .and_then(|v| v.checked_mul(4))
            .filter(|v| *v > 0 && *v <= 512 * 1024 * 1024)
            .ok_or("Invalid decoded frame size")?;
        let mut pixels = vec![0u8; length + 64];
        let mut pts = 0.0;
        let mut message = [0 as c_char; 256];
        let result = unsafe {
            lumen_decoder_next(
                self.0,
                pixels.as_mut_ptr(),
                size.0 as i32,
                size.1 as i32,
                &mut pts,
                cancelled,
                state as *const Shared as *mut c_void,
                message.as_mut_ptr(),
                message.len(),
            )
        };
        pixels.truncate(length);
        match result {
            0 => Ok(None),
            n if n > 0 => Ok(Some((pixels, pts))),
            _ => Err(error(&message)),
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { lumen_decoder_close(self.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{process::Command, time::Instant};
    #[test]
    #[ignore = "creates local H.264 media and measures repeated native seeks"]
    fn repeated_seeks_reuse_decoder_and_preserve_timestamps() {
        let directory =
            std::env::temp_dir().join(format!("lumen-native-video-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("test.mp4");
        assert!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=1280x720:rate=60",
                    "-t",
                    "8",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-g",
                    "120",
                    "-y"
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let state = Arc::new((
            Mutex::new(super::super::pipeline::State::default()),
            std::sync::Condvar::new(),
        ));
        let mut decoder = Decoder::open(&path, &state).unwrap();
        let mut samples = Vec::new();
        for target in [0.0, 3.0, 6.5, 2.0, 7.0, 1.0] {
            let start = Instant::now();
            decoder.seek(target, &state).unwrap();
            let (frame, pts) = decoder.next((1280, 720), &state).unwrap().unwrap();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(frame.len(), 1280 * 720 * 4);
            assert!(
                pts >= target - 0.001 && pts < target + 0.04,
                "{target} became {pts}"
            );
        }
        eprintln!("Native repeated seek-to-frame latency (ms): {samples:?}");
        state.0.lock().unwrap().stop = true;
        assert!(decoder.next((1280, 720), &state).is_err());
        state.0.lock().unwrap().stop = false;
        decoder.seek(3.0, &state).unwrap();
        assert!(decoder.next((1280, 720), &state).unwrap().unwrap().1 >= 3.0);
        drop(decoder);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
