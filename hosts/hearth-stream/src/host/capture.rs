//! The screen, read from the desktop's compositor (labwc, Mantel's desktop) with wlr-screencopy: one picture of one
//! screen each time it's asked, into shared memory. No prompt and no helper program (wf-recorder and ffmpeg aren't on
//! every PC). Hearth's own compositor setup, so nothing else is needed. (DMA-BUF straight to the encoder is the next
//! step: docs/HEARTH-STREAM.md.)

use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use wayland_client::protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::{zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1};

use zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1 as Frame;
use zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Manager;

#[derive(Default, Clone, Debug)]
pub struct OutInfo {
    pub name: String,
    pub desc: String,
    pub w: i32,
    pub h: i32,
    pub refresh_mhz: i32,
}

#[derive(Default)]
struct FrameState {
    format: Option<WEnum<wl_shm::Format>>,
    w: u32,
    h: u32,
    stride: u32,
    flags: u32,
    buffer_done: bool,
    ready: bool,
    failed: bool,
}

#[derive(Default)]
struct State {
    outputs: Vec<(Option<wl_output::WlOutput>, OutInfo)>,
    shm: Option<wl_shm::WlShm>,
    mgr: Option<Manager>,
    mgr_version: u32,
    frame: FrameState,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "wl_output" => {
                    let i = st.outputs.len();
                    let o = reg.bind::<wl_output::WlOutput, usize, State>(name, version.min(4), qh, i);
                    st.outputs.push((Some(o), OutInfo::default()));
                }
                "wl_shm" => st.shm = Some(reg.bind::<wl_shm::WlShm, (), State>(name, 1, qh, ())),
                "zwlr_screencopy_manager_v1" => {
                    st.mgr_version = version.min(3);
                    st.mgr = Some(reg.bind::<Manager, (), State>(name, st.mgr_version, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, usize> for State {
    fn event(st: &mut Self, _: &wl_output::WlOutput, ev: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some((_, info)) = st.outputs.get_mut(*i) else { return };
        match ev {
            wl_output::Event::Mode { flags, width, height, refresh } => {
                let current = matches!(flags, WEnum::Value(f) if f.contains(wl_output::Mode::Current));
                if current || info.w == 0 {
                    info.w = width;
                    info.h = height;
                    info.refresh_mhz = refresh;
                }
            }
            wl_output::Event::Name { name } => info.name = name,
            wl_output::Event::Description { description } => info.desc = description,
            _ => {}
        }
    }
}

impl Dispatch<wl_shm::WlShm, ()> for State {
    fn event(_: &mut Self, _: &wl_shm::WlShm, _: wl_shm::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
    fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(_: &mut Self, _: &wl_buffer::WlBuffer, _: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<Manager, ()> for State {
    fn event(_: &mut Self, _: &Manager, _: zwlr_screencopy_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<Frame, ()> for State {
    fn event(st: &mut Self, _: &Frame, ev: zwlr_screencopy_frame_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let f = &mut st.frame;
        match ev {
            zwlr_screencopy_frame_v1::Event::Buffer { format, width, height, stride } => {
                f.format = Some(format);
                f.w = width;
                f.h = height;
                f.stride = stride;
            }
            zwlr_screencopy_frame_v1::Event::Flags { flags } => {
                f.flags = match flags {
                    WEnum::Value(v) => v.bits(),
                    WEnum::Unknown(u) => u,
                }
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => f.buffer_done = true,
            zwlr_screencopy_frame_v1::Event::Ready { .. } => f.ready = true,
            zwlr_screencopy_frame_v1::Event::Failed => f.failed = true,
            _ => {}
        }
    }
}

/// What a captured picture is, for GStreamer.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub w: u32,
    pub h: u32,
    /// GStreamer's name for the pixels ("BGRx", ...).
    pub format: &'static str,
    /// Upside down (the compositor said so).
    pub flipped: bool,
}

/// wl_shm's pixel formats GStreamer can take as they are, and bytes per pixel (little-endian: XRGB8888 is B, G, R, X
/// in memory; the 24-bit ones too: BGR888 is R, G, B in memory). The owner's NVIDIA PC's desktop gives BGR888
/// (0x34324742; Dec 11, "The screen's pixels are in a form Hearth Stream doesn't read yet").
pub fn gst_format(f: u32) -> Option<(&'static str, usize)> {
    Some(match f {
        0 => ("BGRA", 4),           // ARGB8888
        1 => ("BGRx", 4),           // XRGB8888
        0x34324241 => ("RGBA", 4),  // ABGR8888
        0x34324258 => ("RGBx", 4),  // XBGR8888
        0x34325241 => ("BGRA", 4),  // ARGB8888 (fourcc spelling)
        0x34325258 => ("BGRx", 4),  // XRGB8888 (fourcc spelling)
        0x34324742 => ("RGB", 3),   // BGR888
        0x34324752 => ("BGR", 3),   // RGB888
        _ => return None,
    })
}

struct Mapped {
    fd: OwnedFd,
    ptr: *mut u8,
    size: usize,
    pool: wl_shm_pool::WlShmPool,
    buffer: wl_buffer::WlBuffer,
    key: (u32, u32, u32, u32),
}

impl Drop for Mapped {
    fn drop(&mut self) {
        self.buffer.destroy();
        self.pool.destroy();
        unsafe { libc::munmap(self.ptr as *mut libc::c_void, self.size) };
        let _ = &self.fd;
    }
}

pub struct Capture {
    _conn: Connection,
    queue: EventQueue<State>,
    qh: QueueHandle<State>,
    state: State,
    output: wl_output::WlOutput,
    pub info: OutInfo,
    mapped: Option<Mapped>,
}

// The capture is made and used on one thread (the capture thread), never shared.
unsafe impl Send for Capture {}

impl Capture {
    /// The compositor's screens, and the one to stream: `want` by name ("DP-1") when it's there, else the biggest.
    pub fn open(want: Option<&str>) -> Result<Capture, String> {
        // The live desktop's socket, found here (WAYLAND_DISPLAY is only a hint: Hearth Link may have started before
        // the desktop, or kept an old one's; the owner's PC, Dec 12, 2026: "Could not find wayland compositor").
        let runtime = crate::desk_socket::runtime_dir();
        let hint = std::env::var("WAYLAND_DISPLAY").ok();
        let conn = match crate::desk_socket::find_live(hint.as_deref(), &runtime) {
            Some((_, sock)) => Connection::from_socket(sock).map_err(|e| format!("Can't reach this PC's desktop ({e})"))?,
            None => return Err(crate::desk_socket::no_desktop_message(&runtime, &crate::desk_socket::candidates(hint.as_deref(), &runtime))),
        };
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        let _reg = conn.display().get_registry(&qh, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        if state.mgr.is_none() {
            return Err("This desktop doesn't let Hearth Stream see the screen (no wlr-screencopy): Hearth Stream needs Mantel's desktop".into());
        }
        if state.shm.is_none() {
            return Err("This desktop has no shared memory for pictures".into());
        }
        let pick = pick_output(&state.outputs.iter().map(|(_, i)| i.clone()).collect::<Vec<_>>(), want).ok_or("This PC has no screen turned on")?;
        let (output, info) = state.outputs[pick].clone();
        let output = output.ok_or("That screen went away")?;
        Ok(Capture { _conn: conn, queue, qh, state, output, info, mapped: None })
    }

    /// One picture: its shape and its pixels (tightly packed rows).
    pub fn grab(&mut self) -> Result<(Shape, Vec<u8>), String> {
        let mgr = self.state.mgr.clone().ok_or("no screencopy")?;
        self.state.frame = FrameState::default();
        let frame = mgr.capture_output(1, &self.output, &self.qh, ());
        let v3 = self.state.mgr_version >= 3;
        // Its buffer's shape (v3: every kind of buffer is listed, then BufferDone).
        while !(self.state.frame.failed || (self.state.frame.format.is_some() && (!v3 || self.state.frame.buffer_done))) {
            self.queue.blocking_dispatch(&mut self.state).map_err(|e| e.to_string())?;
        }
        if self.state.frame.failed {
            frame.destroy();
            return Err("The desktop wouldn't give a picture of the screen".into());
        }
        let f = &self.state.frame;
        let fmt = match f.format { Some(WEnum::Value(v)) => u32::from(v), Some(WEnum::Unknown(u)) => u, None => 0 };
        let (gfmt, bpp) = gst_format(fmt).ok_or_else(|| format!("The screen's pixels are in a form Hearth Stream doesn't read yet ({fmt:#x})"))?;
        let key = (fmt, f.w, f.h, f.stride);
        if self.mapped.as_ref().map(|m| m.key != key).unwrap_or(true) {
            self.mapped = None;
            self.mapped = Some(self.map(key)?);
        }
        let m = self.mapped.as_ref().ok_or("no buffer")?;
        frame.copy(&m.buffer);
        while !(self.state.frame.ready || self.state.frame.failed) {
            self.queue.blocking_dispatch(&mut self.state).map_err(|e| e.to_string())?;
        }
        frame.destroy();
        if self.state.frame.failed {
            return Err("The desktop stopped giving pictures of the screen".into());
        }
        let (w, h, stride) = (key.1 as usize, key.2 as usize, key.3 as usize);
        let src = unsafe { std::slice::from_raw_parts(m.ptr, m.size) };
        let flipped = self.state.frame.flags & 1 != 0;
        // 24-bit pixels (the owner's NVIDIA desktop gives BGR888) are widened to 32-bit here, in the copy that's made
        // anyway, four bands at once: the encoder's upload takes 32-bit pixels, and a separate conversion pass on the
        // CPU (videoconvert) cost a few more milliseconds on every frame.
        if bpp == 3 && !crate::encode::before() {
            let mut px = Vec::new();
            widen(src, w, h, stride, gfmt == "RGB", &mut px);
            return Ok((Shape { w: key.1, h: key.2, format: "BGRx", flipped }, px));
        }
        let row = w * bpp;
        // GStreamer's rows are padded to 4 bytes (matters for 24-bit pixels at widths like 1366).
        let out_row = (row + 3) & !3;
        let mut px = Vec::with_capacity(out_row * h);
        if stride == row && out_row == row {
            px.extend_from_slice(&src[..row * h]);
        } else {
            for y in 0..h {
                px.extend_from_slice(&src[y * stride..y * stride + row]);
                px.resize(px.len() + (out_row - row), 0);
            }
        }
        Ok((Shape { w: key.1, h: key.2, format: gfmt, flipped }, px))
    }

    fn map(&mut self, key: (u32, u32, u32, u32)) -> Result<Mapped, String> {
        let (fmt, w, h, stride) = key;
        let size = stride as usize * h as usize;
        let raw = unsafe { libc::memfd_create(c"hearth-stream".as_ptr(), libc::MFD_CLOEXEC) };
        if raw < 0 {
            return Err("Couldn't make memory for the picture".into());
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        if unsafe { libc::ftruncate(raw, size as libc::off_t) } != 0 {
            return Err("Couldn't size memory for the picture".into());
        }
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, raw, 0) };
        if ptr == libc::MAP_FAILED {
            return Err("Couldn't map memory for the picture".into());
        }
        let shm = self.state.shm.clone().ok_or("no shm")?;
        let pool = shm.create_pool(fd.as_fd(), size as i32, &self.qh, ());
        let format = wl_shm::Format::try_from(fmt).map_err(|_| "unknown pixel form".to_string())?;
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride as i32, format, &self.qh, ());
        Ok(Mapped { fd, ptr: ptr as *mut u8, size, pool, buffer, key })
    }
}

/// 24-bit rows (`stride` bytes apart) as tightly packed 32-bit BGRx pixels (B, G, R, 255 in memory: the form the
/// encoders' uploads already took from videoconvert on the owner's PC), from BGR, or from RGB with `swap`. Big
/// pictures are done in four bands on four threads.
pub fn widen(src: &[u8], w: usize, h: usize, stride: usize, swap: bool, out: &mut Vec<u8>) {
    out.clear();
    if w == 0 || h == 0 || src.len() < stride * (h - 1) + w * 3 {
        return;
    }
    let row = w * 4;
    out.resize(row * h, 0);
    let bands = if w * h >= 1_000_000 { 4 } else { 1 };
    let per = h.div_ceil(bands);
    std::thread::scope(|sc| {
        for (b, chunk) in out.chunks_mut(per * row).enumerate() {
            sc.spawn(move || {
                for (dy, drow) in chunk.chunks_exact_mut(row).enumerate() {
                    let y = b * per + dy;
                    let srow = &src[y * stride..y * stride + w * 3];
                    for (d, p) in drow.chunks_exact_mut(4).zip(srow.chunks_exact(3)) {
                        if swap {
                            d[0] = p[2];
                            d[2] = p[0];
                        } else {
                            d[0] = p[0];
                            d[2] = p[2];
                        }
                        d[1] = p[1];
                        d[3] = 255;
                    }
                }
            });
        }
    });
}

/// Which screen: the one named, else the biggest (on a tie the first).
pub fn pick_output(outs: &[OutInfo], want: Option<&str>) -> Option<usize> {
    if let Some(w) = want.filter(|w| !w.is_empty()) {
        if let Some(i) = outs.iter().position(|o| o.name == w || o.desc == w) {
            return Some(i);
        }
    }
    let mut best: Option<usize> = None;
    for (i, o) in outs.iter().enumerate() {
        if o.w <= 0 || o.h <= 0 {
            continue;
        }
        if best.map(|b| (o.w as i64 * o.h as i64) > (outs[b].w as i64 * outs[b].h as i64)).unwrap_or(true) {
            best = Some(i);
        }
    }
    best.or(if outs.is_empty() { None } else { Some(0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(name: &str, w: i32, h: i32) -> OutInfo {
        OutInfo { name: name.into(), w, h, ..OutInfo::default() }
    }

    #[test]
    fn the_named_screen_else_the_biggest() {
        let outs = vec![o("eDP-1", 1920, 1080), o("HDMI-A-1", 3840, 2160), o("DP-2", 2560, 1440)];
        assert_eq!(pick_output(&outs, Some("DP-2")), Some(2));
        assert_eq!(pick_output(&outs, Some("gone")), Some(1));
        assert_eq!(pick_output(&outs, None), Some(1));
        assert_eq!(pick_output(&[], None), None);
    }

    #[test]
    fn twenty_four_bit_pixels_are_widened_in_the_copy() {
        // 3 × 2 pixels, rows 12 bytes apart (3 bytes of padding each).
        let src: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0, 10, 11, 12, 13, 14, 15, 16, 17, 18, 0, 0, 0];
        let mut out = Vec::new();
        widen(&src, 3, 2, 12, false, &mut out);
        assert_eq!(out, vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255]);
        // RGB (R, G, B in memory) comes out as BGRx too.
        widen(&src, 3, 2, 12, true, &mut out);
        assert_eq!(&out[..8], &[3, 2, 1, 255, 6, 5, 4, 255]);
        // A big screen (four bands) comes out the same as one band would.
        let (w, h, stride) = (1366, 768, 1366 * 3 + 2);
        let big: Vec<u8> = (0..stride * h).map(|i| (i % 251) as u8).collect();
        widen(&big, w, h, stride, false, &mut out);
        assert_eq!(out.len(), w * h * 4);
        for (x, y) in [(0, 0), (1365, 0), (700, 383), (0, 767), (1365, 767)] {
            let s = y * stride + x * 3;
            let d = (y * w + x) * 4;
            assert_eq!(&out[d..d + 4], &[big[s], big[s + 1], big[s + 2], 255], "pixel {x},{y}");
        }
        widen(&[], 0, 0, 0, false, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn pixel_forms() {
        assert_eq!(gst_format(1), Some(("BGRx", 4)));
        assert_eq!(gst_format(0), Some(("BGRA", 4)));
        assert_eq!(gst_format(0x34324742), Some(("RGB", 3)), "the owner's NVIDIA desktop");
        assert_eq!(gst_format(0x34324752), Some(("BGR", 3)));
        assert_eq!(gst_format(0x30335258), None);
    }
}
