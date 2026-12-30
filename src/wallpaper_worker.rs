//! One rasterizer per compositor. Pending requests replace older work for the
//! same output; only the event loop dispatches jobs, bounding completed pixels
//! as well as queued work. GPU buffers stay on the compositor thread.
use std::{collections::{HashMap, VecDeque}, sync::{Arc, mpsc}};
use smithay::reexports::calloop::{LoopHandle, channel};
use crate::{state::Lumen, theme::{Color, Theme}};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key { size: (i32, i32), generation: u64 }
struct Job {
    output: String,
    key: Key,
    image: Option<Arc<image::RgbaImage>>,
    background: (Color, Color),
}
struct Completed { output: String, key: Key, pixels: Vec<u8> }

pub struct Worker {
    sender: mpsc::SyncSender<Job>,
    active: bool,
    latest: HashMap<String, Key>,
    pending: VecDeque<Job>,
}

impl Worker {
    pub fn new(handle: &LoopHandle<'static, Lumen>) -> Self {
        let (sender, jobs) = mpsc::sync_channel::<Job>(1);
        let (done, results) = channel::channel::<Completed>();
        std::thread::Builder::new().name("wallpaper".into()).spawn(move || {
            while let Ok(job) = jobs.recv() {
                let start = std::time::Instant::now();
                let pixels = crate::ui::wallpaper::render(job.image.as_deref(), job.background,
                    job.key.size.0.max(1) as u32, job.key.size.1.max(1) as u32);
                tracing::debug!(elapsed_ms = start.elapsed().as_millis(), "background wallpaper rasterized");
                if done.send(Completed { output: job.output, key: job.key, pixels }).is_err() { break; }
            }
        }).expect("start wallpaper rasterizer");
        handle.insert_source(results, |event, _, state| {
            let channel::Event::Msg(result) = event else { return };
            let worker = state.wallpaper_worker.as_mut().unwrap();
            worker.active = false;
            let current = worker.latest.get(&result.output) == Some(&result.key)
                && result.key.generation == state.wallpaper_generation
                && state.outputs.iter().any(|o| o.name() == result.output);
            if worker.latest.get(&result.output) == Some(&result.key) {
                worker.latest.remove(&result.output);
            }
            worker.dispatch();
            if current {
                let size = result.key.size;
                let buffer = MemoryRenderBuffer::from_slice(&result.pixels, Fourcc::Abgr8888,
                    size, 1, Transform::Normal, Some(vec![Rectangle::from_size(size.into())]));
                state.wallpapers.insert(result.output, WallpaperCache {
                    size, generation: result.key.generation, buffer,
                });
                state.queue_redraw_all();
            }
        }).expect("register wallpaper results");
        Self { sender, active: false, latest: HashMap::new(), pending: VecDeque::new() }
    }

    pub fn retain_outputs(&mut self, outputs: &[Output]) {
        self.latest.retain(|name, _| outputs.iter().any(|o| o.name() == *name));
        self.pending.retain(|job| outputs.iter().any(|o| o.name() == job.output));
    }

    pub fn request(&mut self, output: String, size: (i32, i32), generation: u64, theme: &Theme) {
        let key = Key { size, generation };
        if self.latest.get(&output) == Some(&key) { return; }
        self.latest.insert(output.clone(), key);
        self.pending.retain(|job| job.output != output);
        self.pending.push_back(Job { output, key, image: theme.wallpaper.clone(),
            background: crate::theme::background_gradient(theme.palette.primary, theme.dark) });
        self.dispatch();
    }

    fn dispatch(&mut self) {
        if !self.active && let Some(job) = self.pending.pop_front() {
            // The previous completion has been consumed, so the single slot is free.
            match self.sender.try_send(job) {
                Ok(()) => self.active = true,
                Err(_) => {
                    self.latest.clear();
                    self.pending.clear();
                    tracing::warn!("wallpaper worker unavailable");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_requests_replace_pending_work_and_share_decoded_image() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut worker = Worker {
            sender, active: false, latest: HashMap::new(), pending: VecDeque::new(),
        };
        // Construct directly: Theme::new/recolor export files into the session.
        let image = Arc::new(image::RgbaImage::new(16, 16));
        let theme = Theme {
            palette: crate::theme::Palette::windows(crate::theme::Color::from_u8(0, 120, 215), true),
            seed: crate::theme::Color::from_u8(0, 120, 215),
            dark: true, radius: 0.0, wallpaper: Some(image.clone()),
        };
        for generation in 0..100 {
            worker.request("test".into(), (1920, 1080), generation, &theme);
        }
        let active = receiver.try_recv().unwrap();
        assert_eq!(active.key.generation, 0);
        assert!(receiver.try_recv().is_err());
        assert_eq!(worker.pending.len(), 1);
        assert_eq!(worker.pending[0].key.generation, 99);
        assert!(Arc::ptr_eq(worker.pending[0].image.as_ref().unwrap(), &image));
        worker.active = false;
        worker.dispatch();
        assert_eq!(receiver.try_recv().unwrap().key.generation, 99);
        assert!(worker.pending.is_empty());
        worker.retain_outputs(&[]);
        assert!(worker.latest.is_empty());
        // Reconnecting with the same key must be eligible again.
        worker.request("test".into(), (1920, 1080), 99, &theme);
        assert_eq!(worker.pending.len(), 1);
    }
}
