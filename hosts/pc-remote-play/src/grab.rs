//! Holding the mouse for a game (Settings › Mouse for the desktop: Auto and Games). A game looks around by how far the
//! mouse moved, so the pointer has to stay put while its movement goes to the PC: without this it stopped turning when
//! this device's pointer reached the edge of the screen. iced has no call for it, so this asks the desktop itself:
//!
//!   * Wayland: the window's own connection (as Files' dragging out does), pointer-constraints (lock) and
//!     relative-pointer (how far it moved, before this device's own acceleration, as the PC adds its own);
//!   * X11 (Game Mode's gamescope): XInput 2's raw movement, which keeps coming at the screen's edge.
//!
//! `held()` is the real state: only true once the desktop says the mouse is held. Where it can't be, the player falls
//! back to following the pointer, as before. One thread, asleep unless the window gets events.

use crate::stream::{self, Send as S};
use iced::window::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::pointer_constraints::zv1::client::{zwp_locked_pointer_v1 as locked, zwp_pointer_constraints_v1 as cons};
use wayland_protocols::wp::relative_pointer::zv1::client::{zwp_relative_pointer_manager_v1 as relman, zwp_relative_pointer_v1 as rel};

static WANT: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static WAKE: Mutex<Option<OwnedFd>> = Mutex::new(None);

/// Where the window is, as numbers (to cross threads).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Wayland { display: usize, surface: usize },
    X11,
}

pub fn place_of<W: HasWindowHandle + HasDisplayHandle + ?Sized>(w: &W) -> Option<Place> {
    match (w.window_handle().ok()?.as_raw(), w.display_handle().ok()?.as_raw()) {
        (RawWindowHandle::Wayland(s), RawDisplayHandle::Wayland(d)) => Some(Place::Wayland { display: d.display.as_ptr() as usize, surface: s.surface.as_ptr() as usize }),
        (RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_), _) => Some(Place::X11),
        _ => None,
    }
}

/// True the first time only: the window's place is asked for once.
pub fn ask_once() -> bool {
    !STARTED.swap(true, SeqCst)
}

/// The mouse is held now: its movement goes straight to the PC.
pub fn held() -> bool {
    HELD.load(SeqCst)
}

/// Hold the mouse, or let it go (the guide, the bar, the desktop, the stream's end).
pub fn hold(on: bool) {
    if WANT.swap(on, SeqCst) == on {
        return;
    }
    if !on {
        HELD.store(false, SeqCst);
    }
    if let Some(w) = WAKE.lock().unwrap().as_ref() {
        let one: u64 = 1;
        unsafe { libc::write(w.as_raw_fd(), &one as *const u64 as *const libc::c_void, 8) };
    }
}

pub fn start(p: Place) {
    let efd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if efd < 0 {
        return;
    }
    let wake = unsafe { OwnedFd::from_raw_fd(efd) };
    let Ok(mine) = wake.try_clone() else { return };
    *WAKE.lock().unwrap() = Some(wake);
    let _ = std::thread::Builder::new().name("prp-mouse".into()).stack_size(256 * 1024).spawn(move || {
        let r = match p {
            Place::Wayland { display, surface } => wayland(display, surface, mine),
            Place::X11 => x11(mine),
        };
        HELD.store(false, SeqCst);
        if let Err(e) = r {
            crate::log(&format!("holding the mouse for games is off on this desktop: {e}"));
        }
    });
}

/// Whole steps out of small ones: what's left over is kept for the next (a slow hand still turns the view).
#[derive(Default)]
pub struct Steps {
    x: f64,
    y: f64,
}

impl Steps {
    pub fn add(&mut self, dx: f64, dy: f64) -> Option<(i16, i16)> {
        self.x += dx;
        self.y += dy;
        let (a, b) = (self.x.trunc().clamp(-32000.0, 32000.0), self.y.trunc().clamp(-32000.0, 32000.0));
        self.x -= a;
        self.y -= b;
        (a != 0.0 || b != 0.0).then_some((a as i16, b as i16))
    }
}

fn moved(s: &mut Steps, dx: f64, dy: f64) {
    if let Some((dx, dy)) = s.add(dx, dy) {
        stream::send(S::MouseMove { dx, dy });
    }
}

/// Waits for the connection or for `hold`: whether the connection has something, and whether `hold` asked.
fn wait(fd: i32, wake: &OwnedFd) -> (bool, bool) {
    let mut f = [libc::pollfd { fd, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: wake.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
    let n = unsafe { libc::poll(f.as_mut_ptr(), 2, -1) };
    let asked = n > 0 && f[1].revents & libc::POLLIN != 0;
    if asked {
        let mut b = [0u8; 8];
        unsafe { libc::read(wake.as_raw_fd(), b.as_mut_ptr() as *mut libc::c_void, 8) };
    }
    (n > 0 && f[0].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0, asked)
}

// ------------------------------------------------------------------ Wayland
#[derive(Default)]
struct St {
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    cons: Option<cons::ZwpPointerConstraintsV1>,
    relman: Option<relman::ZwpRelativePointerManagerV1>,
    steps: Steps,
}

fn wayland(display: usize, surface: usize, wake: OwnedFd) -> Result<(), String> {
    let conn = Connection::from_backend(unsafe { Backend::from_foreign_display(display as *mut _) });
    let id = unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface as *mut _) }.map_err(|e| format!("{e:?}"))?;
    let surface = wl_surface::WlSurface::from_id(&conn, id).map_err(|e| format!("{e:?}"))?;
    let mut q = conn.new_event_queue::<St>();
    let qh = q.handle();
    let _reg = conn.display().get_registry(&qh, ());
    let mut st = St::default();
    q.roundtrip(&mut st).map_err(|e| e.to_string())?;
    q.roundtrip(&mut st).map_err(|e| e.to_string())?;
    let (Some(cons), Some(relman)) = (st.cons.clone(), st.relman.clone()) else { return Err("it has no pointer lock".into()) };
    let mut on: Option<(locked::ZwpLockedPointerV1, rel::ZwpRelativePointerV1)> = None;
    loop {
        let want = WANT.load(SeqCst);
        match (want, on.is_some(), st.pointer.clone()) {
            (true, false, Some(p)) => {
                on = Some((cons.lock_pointer(&surface, &p, None, cons::Lifetime::Persistent, &qh, ()), relman.get_relative_pointer(&p, &qh, ())));
            }
            (false, true, _) => {
                if let Some((l, r)) = on.take() {
                    l.destroy();
                    r.destroy();
                }
            }
            _ => {}
        }
        q.dispatch_pending(&mut st).map_err(|e| e.to_string())?;
        let _ = conn.flush();
        if let Some(g) = q.prepare_read() {
            let (some, asked) = wait(g.connection_fd().as_raw_fd(), &wake);
            // let go and held again before this thread looked: the old hold never says "held" again, so a new one is asked
            if asked && WANT.load(SeqCst) && !held() {
                if let Some((l, r)) = on.take() {
                    l.destroy();
                    r.destroy();
                }
            }
            if some {
                if let Err(e) = g.read() {
                    if !matches!(&e, wayland_client::backend::WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock) {
                        return Err(e.to_string());
                    }
                }
            }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for St {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "wl_seat" if st.seat.is_none() => st.seat = Some(reg.bind(name, version.min(5), qh, ())),
                "zwp_pointer_constraints_v1" => st.cons = Some(reg.bind(name, 1, qh, ())),
                "zwp_relative_pointer_manager_v1" => st.relman = Some(reg.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for St {
    fn event(st: &mut Self, seat: &wl_seat::WlSeat, ev: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(c) } = ev {
            // a mouse plugged in while it plays gets its pointer then
            if c.contains(wl_seat::Capability::Pointer) && st.pointer.is_none() {
                st.pointer = Some(seat.get_pointer(qh, ()));
            }
        }
    }
}

impl Dispatch<locked::ZwpLockedPointerV1, ()> for St {
    fn event(_: &mut Self, _: &locked::ZwpLockedPointerV1, ev: locked::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            locked::Event::Locked => HELD.store(WANT.load(SeqCst), SeqCst),
            locked::Event::Unlocked => HELD.store(false, SeqCst),
            _ => {}
        }
    }
}

impl Dispatch<rel::ZwpRelativePointerV1, ()> for St {
    fn event(st: &mut Self, _: &rel::ZwpRelativePointerV1, ev: rel::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let rel::Event::RelativeMotion { dx_unaccel, dy_unaccel, .. } = ev {
            if held() {
                moved(&mut st.steps, dx_unaccel, dy_unaccel);
            }
        }
    }
}

delegate_noop!(St: ignore wl_pointer::WlPointer);
delegate_noop!(St: ignore wl_surface::WlSurface);
delegate_noop!(St: ignore cons::ZwpPointerConstraintsV1);
delegate_noop!(St: ignore relman::ZwpRelativePointerManagerV1);

// ------------------------------------------------------------------ X11
fn x11(wake: OwnedFd) -> Result<(), String> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xinput::{self, ConnectionExt as _};
    use x11rb::protocol::Event;
    let (c, n) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let root = c.setup().roots[n].root;
    c.xinput_xi_query_version(2, 2).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?;
    let ask = |on: bool| {
        let m = if on { xinput::XIEventMask::RAW_MOTION } else { xinput::XIEventMask::from(0u32) };
        let _ = c.xinput_xi_select_events(root, &[xinput::EventMask { deviceid: 1, mask: vec![m] }]);
        let _ = c.flush();
        HELD.store(on, SeqCst);
    };
    let mut on = false;
    let mut steps = Steps::default();
    loop {
        let want = WANT.load(SeqCst);
        if want != on {
            on = want;
            ask(on);
        }
        while let Some(e) = c.poll_for_event().map_err(|e| e.to_string())? {
            if let (Event::XinputRawMotion(m), true) = (e, on) {
                let (dx, dy) = raw_xy(&m.valuator_mask, &m.axisvalues_raw.iter().map(|v| v.integral as f64 + v.frac as f64 / 4294967296.0).collect::<Vec<_>>());
                moved(&mut steps, dx, dy);
            }
        }
        wait(c.stream().as_raw_fd(), &wake);
    }
}

/// X's raw movement: a bit per axis that moved, then only those axes' values (0 is x, 1 is y, the wheel after them).
pub fn raw_xy(mask: &[u32], vals: &[f64]) -> (f64, f64) {
    let m = mask.first().copied().unwrap_or(0);
    let mut v = vals.iter().copied();
    let x = if m & 1 != 0 { v.next().unwrap_or(0.0) } else { 0.0 };
    let y = if m & 2 != 0 { v.next().unwrap_or(0.0) } else { 0.0 };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_hand_still_moves_it() {
        let mut s = Steps::default();
        let n: i32 = (0..40).filter_map(|_| s.add(0.25, -0.25)).map(|(x, y)| { assert_eq!(x, -y); x as i32 }).sum();
        assert_eq!(n, 10);
        assert_eq!(s.add(0.0, 0.0), None);
        assert_eq!(s.add(-3.6, 0.0), Some((-3, 0)));
    }

    #[test]
    fn xs_axes_are_read_by_their_bits() {
        assert_eq!(raw_xy(&[0b11], &[4.0, -2.0]), (4.0, -2.0));
        assert_eq!(raw_xy(&[0b10], &[-2.0]), (0.0, -2.0));
        assert_eq!(raw_xy(&[0b1000], &[15.0]), (0.0, 0.0));
        assert_eq!(raw_xy(&[], &[]), (0.0, 0.0));
    }
}
