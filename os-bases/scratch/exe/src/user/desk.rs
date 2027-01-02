//! The desktop: every window of the program's is a real one there, over Wayland. One thread of our own talks with it; the program's threads tell
//! it what they want, and get what happens as messages.

use std::{collections::HashMap, os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd}, sync::{atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::*}, mpsc, Arc, Mutex, OnceLock}, time::{Duration, Instant}};

use wayland_client::{delegate_noop, event_created_child, protocol::{wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface, wl_touch}, Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::{wp::{pointer_constraints::zv1::client::{zwp_confined_pointer_v1::ZwpConfinedPointerV1, zwp_locked_pointer_v1::{self, ZwpLockedPointerV1}, zwp_pointer_constraints_v1::{Lifetime, ZwpPointerConstraintsV1}}, relative_pointer::zv1::client::{zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1, zwp_relative_pointer_v1::{self, ZwpRelativePointerV1}}, cursor_shape::v1::client::{wp_cursor_shape_device_v1::{self, WpCursorShapeDeviceV1}, wp_cursor_shape_manager_v1::WpCursorShapeManagerV1}, fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::{self, WpFractionalScaleV1}}, viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter}}, xdg::{decoration::zv1::client::{zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, zxdg_toplevel_decoration_v1::{self, ZxdgToplevelDecorationV1}}, shell::client::{xdg_popup::{self, XdgPopup}, xdg_positioner::{self, XdgPositioner}, xdg_surface::{self, XdgSurface}, xdg_toplevel::{self, XdgToplevel}, xdg_wm_base::{self, XdgWmBase}}, xdg_output::zv1::client::{zxdg_output_manager_v1::ZxdgOutputManagerV1, zxdg_output_v1::{self, ZxdgOutputV1}}}};
use xkbcommon::xkb;
// (the desktop's own library is looked for when it's needed: a PC without a desktop still runs programs without windows)
use wayland_backend as _;

use super::{drop::Way, layer::{dress, Veil}, msg::{self, Raw}};
use crate::gdi::{draw::Bits, region::Rect};

/// A window of the desktop's, as both sides see it.
pub struct Top { pub hwnd: usize, pub thread: u32, bits: Mutex<Arc<Bits>>, pub seen: Arc<Mutex<Rect>>, ack: AtomicU32, pub scale: AtomicU32, pub round: AtomicI32, pub shadow: AtomicBool, veil: Mutex<Veil> }
impl Top {
    /// How much of it is seen from now on.
    pub fn dress(&self, v: Veil) { *self.veil.lock().unwrap() = v; *self.seen.lock().unwrap() = self.bits().rect(); stirred(); }
    pub fn given(&self) -> bool { self.veil.lock().unwrap().own }
    pub fn new(hwnd: usize, thread: u32, w: i32, h: i32) -> Arc<Top> { Arc::new(Top { hwnd, thread, bits: Mutex::new(Arc::new(Bits::screen(w, h))), seen: Arc::new(Mutex::new(Rect::size(w, h))), ack: AtomicU32::new(0), scale: AtomicU32::new(super::look::scale120()), round: AtomicI32::new(0), shadow: AtomicBool::new(false), veil: Mutex::new(Veil::default()) }) }
    pub fn bits(&self) -> Arc<Bits> { self.bits.lock().unwrap().clone() }
    /// Another size: what was there stays where it was.
    pub fn resize(&self, w: i32, h: i32) {
        let mut b = self.bits.lock().unwrap();
        let (w, h) = (w.max(1), h.max(1));
        if b.w == w && b.h == h { return }
        let n = Bits::screen(w, h);
        let back = super::look::look().page;
        for y in 0..n.h { let k = if y < b.h { b.w.min(n.w) } else { 0 }; if k > 0 { n.line(y, 0, k).copy_from_slice(b.line(y, 0, k)); } n.line(y, k, n.w).fill(back); }
        *b = Arc::new(n);
        *self.seen.lock().unwrap() = Rect::size(w, h);
    }
    pub fn agreed(&self, serial: u32) { self.ack.store(serial, SeqCst); *self.seen.lock().unwrap() = self.bits().rect(); stirred(); }
}

pub enum Kind { Window { title: String, parent: usize, least: (i32, i32), most: (i32, i32), framed: bool, big: bool, full: bool }, Popup { parent: usize, x: i32, y: i32 } }
pub enum Cursor { None, Named(wp_cursor_shape_device_v1::Shape), Picture(Arc<Bits>, i32, i32) }
/// Free; standing still, and only saying how far it went; only in a part of the window; or put somewhere, once.
pub enum Want { Free, Still, In(Rect), There }
enum Pin { Still(ZwpLockedPointerV1), In(ZwpConfinedPointerV1) }
pub enum Do {
    Open(Arc<Top>, Kind), Close(usize), Title(usize, String), Limits(usize, (i32, i32), (i32, i32)), Big(usize, bool), Small(usize), Full(usize, bool), Framed(usize, bool), Move(usize), Size(usize, u32),
    Cursor(Cursor), Copy(Vec<String>), Paste(String, mpsc::Sender<Option<Vec<u8>>>), Beep, Game(usize, mpsc::Sender<usize>),
    /// something's dragged out of the window the mouse was pressed in: the forms it has, what may happen to it, and who hears how it goes
    Drag(Vec<String>, u32, mpsc::Sender<super::drop::Said>), LetGo,
    /// What's dragged over here: in which form it's wanted and what would happen to it; its bytes; and that it was taken, or not, once it was let go.
    Would(Option<String>, u32), Take(String, mpsc::Sender<Option<Vec<u8>>>), Took(bool),
    /// What the mouse may do over a window, and where in it it is, as the program counts.
    Hold(usize, (i32, i32), Want),
}

/// What the desktop is like: how big it wants things, and the main screen; then every screen's name, place, size, how big it really is, and how often it's drawn.
pub struct Info { pub there: bool, pub scale: u32, pub w: i32, pub h: i32, outs: Vec<Out> }
/// The screens as `screens.rs` has them, in the pixels the program counts in.
pub fn screens() -> Option<Vec<crate::screens::Screen>> {
    if crate::run::ABOUT.get().is_none() || !there() { return None }
    let s = super::look::scaled;
    Some(info().outs.iter().map(|o| { let (w, h) = (s(o.logical.0), s(o.logical.1)); crate::screens::Screen { name: o.name.clone(), x: s(o.at.0), y: s(o.at.1), w, h, hz: o.hz, dpi: super::look::dpi() as u32, sizes: vec![(w, h)] } }).collect())
}
struct Link { to: Mutex<mpsc::Sender<Do>>, bell: i32, info: Info }
static LINK: OnceLock<Link> = OnceLock::new();
/// Its name for the desktop was made here: it isn't installed.
pub static OWN_ID: AtomicBool = AtomicBool::new(false);
static STIRRED: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
/// What can be pasted now, by its Linux names.
pub static OFFERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// How often what's copied changed, ours or anybody's.
pub static COPIED: AtomicU32 = AtomicU32::new(1);
/// What's been copied here is still what's pasted everywhere.
pub static OURS: AtomicBool = AtomicBool::new(false);
/// Each letter this keyboard has: its key's number and whether Shift is held.
pub static LETTERS: Mutex<Vec<(char, u32, bool)>> = Mutex::new(Vec::new());

fn link() -> &'static Link {
    LINK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let bell = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        let (itx, irx) = mpsc::channel();
        // (the volume list knows the program by the same name)
        if std::env::var_os("BRACKHORN_APP_ID").is_none_or(|i| i.is_empty()) { std::env::set_var("BRACKHORN_APP_ID", app_id()); OWN_ID.store(true, SeqCst); }
        let _ = std::thread::Builder::new().name("desktop".into()).stack_size(1 << 20).spawn(move || run(rx, bell, itx));
        let info = irx.recv().unwrap_or(Info { there: false, scale: 120, w: 1280, h: 800, outs: Vec::new() });
        Link { to: Mutex::new(tx), bell, info }
    })
}
pub fn info() -> &'static Info { &link().info }
pub fn there() -> bool { info().there }
/// Every screen together.
pub fn whole() -> Rect { let s = super::look::scaled; let r = crate::gdi::region::around(&info().outs.iter().map(|o| Rect::size(s(o.logical.0), s(o.logical.1)).moved(s(o.at.0), s(o.at.1))).collect::<Vec<_>>()); if r.empty() { let (w, h) = super::look::screen(); Rect::size(w, h) } else { r } }
/// Whether this desktop lets a window hold the mouse and says how far it went.
pub fn holds() -> bool { there() && HOLDS.load(SeqCst) }
static HOLDS: AtomicBool = AtomicBool::new(false);
fn ring() { let one = 1u64; unsafe { libc::write(link().bell, &one as *const u64 as _, 8); } }
pub fn tell(d: Do) { if !there() { return } let _ = link().to.lock().unwrap().send(d); ring(); }
/// Something was drawn: it's shown when the program has nothing more to do, or in a moment if it goes on.
pub fn stirred() { if !STIRRED.swap(true, SeqCst) { ring(); } }
pub fn flush() { if STIRRED.load(SeqCst) && !READY.swap(true, SeqCst) { ring(); } }

static DISPLAY: AtomicUsize = AtomicUsize::new(0);
/// Our connection, as everything on Linux knows it (wl_display).
pub fn display() -> Option<usize> { if !there() { return None } Some(DISPLAY.load(SeqCst)).filter(|d| *d != 0) }
/// What a game's pictures for a window go to (wl_surface): one of its own that lies on the window's inside, so the graphics driver has it to itself and the
/// window around it stays ours. It's never taken away: the driver may still hold on to it when the window is long gone.
pub fn game(h: usize) -> Option<(usize, usize)> {
    let d = display()?;
    if !super::exists(h) { return None }
    let (to, from) = mpsc::channel();
    tell(Do::Game(h, to));
    from.recv().ok().filter(|s| *s != 0).map(|s| (d, s))
}
struct Game { hwnd: usize, top: usize, surface: wl_surface::WlSurface, sub: Option<wl_subsurface::WlSubsurface>, view: Option<WpViewport>, at: (i32, i32, i32, i32) }

struct Buf { buffer: wl_buffer::WlBuffer, at: usize, len: usize, w: i32, h: i32, busy: bool, clear: bool, stale: Rect }
struct Sfc { top: Arc<Top>, surface: wl_surface::WlSurface, xdg: XdgSurface, toplevel: Option<XdgToplevel>, popup: Option<XdgPopup>, deco: Option<ZxdgToplevelDecorationV1>, frac: Option<WpFractionalScaleV1>, view: Option<WpViewport>, bufs: Vec<Buf>, ready: bool, waiting: bool, first: bool, told: Option<(i32, i32)>, next: (i32, i32, u32), serial: u32, agreed: u32, parent: usize, veiled: bool }

#[derive(Default, Clone)]
pub struct Out { mode: (i32, i32), at: (i32, i32), logical: (i32, i32), scale: i32, hz: u32, name: String }

struct St {
    qh: QueueHandle<St>, compositor: Option<wl_compositor::WlCompositor>, shm: Option<wl_shm::WlShm>, base: Option<XdgWmBase>, decos: Option<ZxdgDecorationManagerV1>, fracs: Option<WpFractionalScaleManagerV1>, views: Option<WpViewporter>, shapes: Option<WpCursorShapeManagerV1>, outs: Option<ZxdgOutputManagerV1>, datas: Option<wl_data_device_manager::WlDataDeviceManager>,
    seat: Option<wl_seat::WlSeat>, pointer: Option<wl_pointer::WlPointer>, keyboard: Option<wl_keyboard::WlKeyboard>, finger: Option<wl_touch::WlTouch>, shaper: Option<WpCursorShapeDeviceV1>, device: Option<wl_data_device::WlDataDevice>, outputs: HashMap<u32, (wl_output::WlOutput, Out)>,
    subs: Option<wl_subcompositor::WlSubcompositor>, games: Vec<Game>, all: Vec<Sfc>, over: usize, enter: u32, pressed: u32, last: u32, keys_to: usize, wheel: (f64, f64), at: (f64, f64), touch: Option<i32>,
    cursor_surface: Option<wl_surface::WlSurface>, cursor_buf: Option<Buf>, cursor: Cursor,
    ctx: xkb::Context, keys: Option<xkb::State>, compose: Option<xkb::compose::State>, rate: (i32, i32), again: Option<(u32, Instant)>,
    pins: Option<ZwpPointerConstraintsV1>, ways: Option<ZwpRelativePointerManagerV1>, way: Option<ZwpRelativePointerV1>, pin: Option<(usize, Pin)>, still: bool, left: [f64; 4],
    offers: Vec<(wl_data_offer::WlDataOffer, Vec<String>, u32)>, selection: Option<wl_data_offer::WlDataOffer>, source: Option<wl_data_source::WlDataSource>, drag: Option<(wl_data_offer::WlDataOffer, usize, u32)>, fallen: Option<wl_data_offer::WlDataOffer>, dragged: Option<(wl_data_source::WlDataSource, mpsc::Sender<super::drop::Said>)>,
}

/// How much room a shadow has around a menu, at 100 %.
const SHADOW: i32 = 22;

impl St {
    fn of(&mut self, hwnd: usize) -> Option<&mut Sfc> { self.all.iter_mut().find(|s| s.top.hwnd == hwnd) }
    fn on(&self, s: &wl_surface::WlSurface) -> usize { self.all.iter().find(|x| x.surface == *s).map_or(0, |s| s.top.hwnd) }

    fn open(&mut self, top: Arc<Top>, kind: Kind) {
        let (Some(c), Some(base)) = (&self.compositor, &self.base) else { return };
        let hwnd = top.hwnd;
        if self.all.iter().any(|s| s.top.hwnd == hwnd) { self.close(hwnd); return self.open(top, kind) }
        let qh = &self.qh;
        let surface = c.create_surface(qh, hwnd);
        let xdg = base.get_xdg_surface(&surface, qh, hwnd);
        let frac = self.fracs.as_ref().map(|f| f.get_fractional_scale(&surface, qh, hwnd));
        let view = self.views.as_ref().map(|v| v.get_viewport(&surface, qh, ()));
        let scale = top.scale.load(Relaxed) as f64 / 120.0;
        let size = { let b = top.bits(); (b.w, b.h) };
        let mut s = Sfc { top: top.clone(), surface, xdg, toplevel: None, popup: None, deco: None, frac, view, bufs: Vec::new(), ready: false, waiting: false, first: true, told: None, next: (0, 0, 0), serial: 0, agreed: 0, parent: 0, veiled: false };
        let log = |v: i32| (v as f64 / scale).round() as i32;
        match kind {
            Kind::Window { title, parent, least, most, framed, big, full } => {
                let t = s.xdg.get_toplevel(qh, hwnd);
                t.set_title(title);
                t.set_app_id(app_id());
                if let Some(p) = self.all.iter().find(|s| s.top.hwnd == parent).and_then(|s| s.toplevel.as_ref()) { t.set_parent(Some(p)); }
                limit(&t, [log(least.0), log(least.1)], [log(most.0), log(most.1)]);
                if let Some(d) = &self.decos { let d = d.get_toplevel_decoration(&t, qh, ()); d.set_mode(if framed { zxdg_toplevel_decoration_v1::Mode::ServerSide } else { zxdg_toplevel_decoration_v1::Mode::ClientSide }); s.deco = Some(d); }
                if big { t.set_maximized(); }
                if full { t.set_fullscreen(None); }
                s.toplevel = Some(t);
            }
            Kind::Popup { parent, x, y } => {
                let Some(p) = self.all.iter().find(|s| s.top.hwnd == parent) else { s.end(); return };
                let pos = base.create_positioner(qh, ());
                let pb = p.top.bits();
                let (pw, ph) = (log(pb.w).max(1), log(pb.h).max(1));
                pos.set_size(log(size.0).max(1), log(size.1).max(1));
                // (said from a point inside the other window: outside it isn't allowed)
                let (ax, ay) = (log(x).clamp(0, pw - 1), log(y).clamp(0, ph - 1));
                pos.set_anchor_rect(ax, ay, 1, 1);
                pos.set_anchor(xdg_positioner::Anchor::TopLeft);
                pos.set_gravity(xdg_positioner::Gravity::BottomRight);
                pos.set_offset(log(x) - ax, log(y) - ay);
                pos.set_constraint_adjustment(xdg_positioner::ConstraintAdjustment::SlideX | xdg_positioner::ConstraintAdjustment::SlideY);
                s.popup = Some(s.xdg.get_popup(Some(&p.xdg), &pos, qh, hwnd));
                s.parent = parent;
                pos.destroy();
            }
        }
        s.surface.commit();
        self.all.push(s);
    }
    fn close(&mut self, hwnd: usize) {
        if self.pin.as_ref().is_some_and(|p| p.0 == hwnd) { self.unpin(None); }
        // (what hangs on it goes first)
        while let Some(k) = self.all.iter().find(|s| s.parent == hwnd).map(|s| s.top.hwnd) { self.close(k); }
        for g in self.games.iter_mut().filter(|g| g.top == hwnd) { g.off(); }
        if let Some(i) = self.all.iter().position(|s| s.top.hwnd == hwnd) { self.all.remove(i).end(); }
        if self.over == hwnd { self.over = 0; }
        if self.keys_to == hwnd { self.again = None; }
    }

    /// Games' pictures go where their windows are now.
    fn lay(&mut self) {
        if self.games.is_empty() { return }
        self.games.retain_mut(|g| super::exists(g.hwnd) || { g.off(); false });
        let (Some(c), Some(m)) = (&self.compositor, &self.subs) else { return };
        for g in &mut self.games {
            let at = super::paint::aim(g.hwnd, false).map(|s| (super::top_of(g.hwnd), s.x, s.y, super::size_of(g.hwnd, false)));
            let Some((s, (_, x, y, z))) = at.and_then(|a| Some((self.all.iter().find(|s| s.top.hwnd == a.0 && s.ready)?, a))) else { g.off(); continue };
            let scale = s.top.scale.load(Relaxed) as f64 / 120.0;
            let log = |v: i32| (v as f64 / scale).round() as i32;
            let to = (log(x), log(y), log(z.w()).max(1), log(z.h()).max(1));
            if g.top != s.top.hwnd { g.off(); }
            if g.sub.is_some() && g.at == to { continue }
            let sub = g.sub.get_or_insert_with(|| {
                let n = m.get_subsurface(&g.surface, &s.surface, &self.qh, ());
                n.set_desync();
                // (the mouse goes through it, to the window)
                let r = c.create_region(&self.qh, ());
                g.surface.set_input_region(Some(&r));
                r.destroy();
                n
            });
            sub.set_position(to.0, to.1);
            if let Some(v) = &g.view { v.set_destination(to.2, to.3); }
            (g.top, g.at) = (s.top.hwnd, to);
            // (it's moved when the window around it is shown next: now)
            let mut seen = s.top.seen.lock().unwrap();
            *seen = seen.or(&Rect::size(1, 1));
        }
    }
    fn show(&mut self) {
        self.lay();
        let Some(shm) = self.shm.clone() else { return };
        let qh = self.qh.clone();
        for s in &mut self.all {
            if !s.ready || s.waiting { continue }
            let ack = s.top.ack.swap(0, SeqCst);
            let seen = std::mem::take(&mut *s.top.seen.lock().unwrap());
            if seen.empty() && ack == 0 && !s.first { continue }
            let b = s.top.bits();
            let scale = s.top.scale.load(Relaxed) as f64 / 120.0;
            let edge = if s.top.shadow.load(Relaxed) { (SHADOW as f64 * scale).round() as i32 } else { 0 };
            let (w, h) = (b.w + edge * 2, b.h + edge * 2);
            for f in &mut s.bufs { f.stale = f.stale.or(&seen); }
            let veil = s.top.veil.lock().unwrap().clone();
            let clear = s.top.round.load(Relaxed) > 0 || edge > 0 || veil.on();
            let mut k = s.bufs.iter().position(|f| !f.busy && f.w == w && f.h == h && f.clear == clear);
            if k.is_none() {
                s.bufs.retain(|f| { let keep = f.busy || (f.w == w && f.h == h && f.clear == clear); if !keep { f.end(); } keep });
                if s.bufs.len() > 3 { *s.top.seen.lock().unwrap() = seen; continue }
                if let Some(f) = Buf::new(&shm, &qh, w, h, s.top.hwnd, clear) { s.bufs.push(f); k = Some(s.bufs.len() - 1); }
            }
            let Some(k) = k else { continue };
            if ack != 0 { s.agree(ack); } else if s.serial != 0 { let n = s.serial; s.agree(n); }
            let f = &mut s.bufs[k];
            let mut stops = None;
            if veil.on() && edge == 0 { f.stale = Rect::default(); let f = &*f; stops = Some(dress(&veil, &b, |y| f.row(y))); } else { f.fill(&b, edge, s.top.round.load(Relaxed) as f32, scale); }
            f.busy = true;
            s.serial = 0;
            let log = |v: i32| (v as f64 / scale).round().max(1.0) as i32;
            let (lw, lh) = match s.told { Some(t) if ((t.0 as f64 * scale).round() as i32 - b.w).abs() <= 1 && ((t.1 as f64 * scale).round() as i32 - b.h).abs() <= 1 => t, _ => (log(b.w), log(b.h)) };
            let e = (edge as f64 / scale).round() as i32;
            if let Some(v) = &s.view { v.set_destination(lw + e * 2, lh + e * 2); }
            s.xdg.set_window_geometry(e, e, lw, lh);
            if edge > 0 { if let Some(c) = &self.compositor { let r = c.create_region(&qh, ()); r.add(e, e, lw, lh); s.surface.set_input_region(Some(&r)); r.destroy(); } }
            // (the mouse goes through where nothing of the window is)
            if stops.is_some() || s.veiled { if let Some(c) = &self.compositor {
                let down = |v: i32| (v as f64 / scale).floor() as i32;
                let r = stops.as_ref().map(|all| { let r = c.create_region(&qh, ()); for q in all { let (x, y) = (down(q.l), down(q.t)); r.add(x, y, (down(q.r) - x).max(1), (down(q.b) - y).max(1)); } r });
                s.surface.set_input_region(r.as_ref());
                if let Some(r) = r { r.destroy(); }
                s.veiled = stops.is_some();
            } }
            s.surface.attach(Some(&f.buffer), 0, 0);
            let d = if s.first || ack != 0 { Rect::size(w, h) } else { seen.moved(edge, edge) };
            s.surface.damage_buffer(d.l, d.t, d.w(), d.h());
            s.surface.frame(&qh, s.top.hwnd);
            s.surface.commit();
            s.waiting = true;
            s.first = false;
        }
    }
    fn undone(&self) -> bool { self.all.iter().any(|s| s.ready && !s.waiting && !s.top.seen.lock().unwrap().empty()) }

    fn set_cursor(&mut self) {
        let Some(p) = &self.pointer else { return };
        if self.enter == 0 { return }
        match &self.cursor {
            Cursor::None => p.set_cursor(self.enter, None, 0, 0),
            Cursor::Named(n) => if let Some(s) = &self.shaper { s.set_shape(self.enter, *n); },
            Cursor::Picture(b, x, y) => {
                let (Some(c), Some(shm)) = (&self.compositor, &self.shm) else { return };
                let s = self.cursor_surface.get_or_insert_with(|| c.create_surface(&self.qh, 0usize));
                let Some(mut f) = Buf::new(shm, &self.qh, b.w, b.h, 0, true) else { return };
                f.fill_own(b);
                p.set_cursor(self.enter, Some(s), *x, *y);
                s.attach(Some(&f.buffer), 0, 0);
                s.damage_buffer(0, 0, b.w, b.h);
                s.commit();
                f.busy = true;
                if let Some(o) = self.cursor_buf.replace(f) { o.end(); }
            }
        }
    }

    fn act(&mut self, d: Do) {
        match d {
            Do::Open(t, k) => self.open(t, k),
            Do::Close(h) => self.close(h),
            Do::Title(h, t) => if let Some(t2) = self.of(h).and_then(|s| s.toplevel.as_ref()) { t2.set_title(t); },
            Do::Limits(h, a, b) => if let Some(s) = self.of(h) { let k = s.top.scale.load(Relaxed) as f64 / 120.0; let l = |v: i32| (v as f64 / k).round() as i32; if let Some(t) = &s.toplevel { limit(t, [l(a.0), l(a.1)], [l(b.0), l(b.1)]); } },
            Do::Big(h, on) => if let Some(t) = self.of(h).and_then(|s| s.toplevel.as_ref()) { if on { t.set_maximized() } else { t.unset_maximized() } },
            Do::Full(h, on) => if let Some(t) = self.of(h).and_then(|s| s.toplevel.as_ref()) { if on { t.set_fullscreen(None) } else { t.unset_fullscreen() } },
            Do::Small(h) => if let Some(t) = self.of(h).and_then(|s| s.toplevel.as_ref()) { t.set_minimized(); },
            Do::Framed(h, on) => if let Some(d) = self.of(h).and_then(|s| s.deco.as_ref()) { d.set_mode(if on { zxdg_toplevel_decoration_v1::Mode::ServerSide } else { zxdg_toplevel_decoration_v1::Mode::ClientSide }); },
            Do::Move(h) => { let (seat, n) = (self.seat.clone(), self.pressed); if let (Some(t), Some(seat)) = (self.of(h).and_then(|s| s.toplevel.as_ref()), seat) { t._move(&seat, n); } }
            Do::Size(h, e) => { let (seat, n) = (self.seat.clone(), self.pressed); if let (Some(t), Some(seat), Ok(e)) = (self.of(h).and_then(|s| s.toplevel.as_ref()), seat, xdg_toplevel::ResizeEdge::try_from(e)) { t.resize(&seat, n, e); } }
            Do::Cursor(c) => { self.cursor = c; self.set_cursor(); }
            Do::Copy(names) => {
                let (Some(m), Some(d)) = (&self.datas, &self.device) else { return };
                let s = m.create_data_source(&self.qh, ());
                for n in names { s.offer(n); }
                d.set_selection(Some(&s), self.last);
                if let Some(o) = self.source.replace(s) { o.destroy(); }
            }
            Do::Paste(mime, to) => match &self.selection { Some(o) => receive(o, mime, move |v| { let _ = to.send(v); }), None => { let _ = to.send(None); } },
            Do::Drag(names, may, to) => {
                let over = self.of(self.over).map(|s| s.surface.clone());
                let (Some(m), Some(d), Some(from)) = (&self.datas, &self.device, over) else { return };
                let s = m.create_data_source(&self.qh, ());
                for n in names { s.offer(n); }
                let mut can = wl_data_device_manager::DndAction::empty();
                if may & 5 != 0 { can |= wl_data_device_manager::DndAction::Copy; }
                if may & 2 != 0 { can |= wl_data_device_manager::DndAction::Move; }
                if s.version() >= 3 { s.set_actions(can); }
                d.start_drag(Some(&s), &from, None, self.pressed);
                if let Some((o, _)) = self.dragged.replace((s, to)) { o.destroy(); }
            }
            Do::Would(mime, what) => if let Some((o, _, serial)) = &self.drag {
                o.accept(*serial, mime);
                let a = if what & 5 != 0 { wl_data_device_manager::DndAction::Copy } else if what & 2 != 0 { wl_data_device_manager::DndAction::Move } else { wl_data_device_manager::DndAction::None };
                if o.version() >= 3 { o.set_actions(a, a); }
            },
            Do::Take(mime, to) => match self.fallen.as_ref().or(self.drag.as_ref().map(|d| &d.0)) { Some(o) => receive(o, mime, move |v| { let _ = to.send(v); }), None => { let _ = to.send(None); } },
            Do::Took(yes) => if let Some(o) = self.fallen.take() {
                // (to say so about something that isn't taken is a mistake the desktop ends a program for)
                if yes && o.version() >= 3 { o.finish(); }
                self.offers.retain(|x| x.0 != o);
                o.destroy();
            },
            Do::LetGo => if let Some((s, _)) = self.dragged.take() { s.destroy(); },
            Do::Beep => {}
            Do::Hold(h, at, want) => self.hold(h, at, want),
            Do::Game(h, to) => {
                if !self.games.iter().any(|g| g.hwnd == h) {
                    if let (Some(c), Some(_)) = (&self.compositor, &self.subs) {
                        let surface = c.create_surface(&self.qh, 0usize);
                        let view = self.views.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
                        self.games.push(Game { hwnd: h, top: 0, surface, sub: None, view, at: (0, 0, 0, 0) });
                    }
                }
                let _ = to.send(self.games.iter().find(|g| g.hwnd == h).map_or(0, |g| g.surface.id().as_ptr() as usize));
            }
        }
    }

    /// Lets go of the mouse. `at`: where it should be then, on the window.
    fn unpin(&mut self, at: Option<(f64, f64)>) {
        self.still = false;
        let Some((h, p)) = self.pin.take() else { return };
        match p {
            Pin::Still(l) => { if let (Some(at), Some(s)) = (at, self.of(h)) { l.set_cursor_position_hint(at.0, at.1); s.surface.commit(); } l.destroy(); }
            Pin::In(c) => c.destroy(),
        }
    }
    fn hold(&mut self, h: usize, at: (i32, i32), want: Want) {
        let Some((k, surface)) = self.of(h).map(|s| (s.top.scale.load(Relaxed) as f64 / 120.0, s.surface.clone())) else { return };
        let at = Some((at.0 as f64 / k, at.1 as f64 / k));
        // (only one may hold it on a window at a time, and there's no changing what for)
        self.unpin(at);
        let (Some(m), Some(p)) = (&self.pins, &self.pointer) else { return };
        self.left = [0.0; 4];
        match want {
            Want::Free => {}
            Want::Still | Want::There => { let l = m.lock_pointer(&surface, p, None, Lifetime::Persistent, &self.qh, ()); self.pin = Some((h, Pin::Still(l))); if let Want::There = want { self.unpin(at); } }
            Want::In(r) => {
                let Some(c) = &self.compositor else { return };
                let g = c.create_region(&self.qh, ());
                let (x, y) = ((r.l as f64 / k).ceil() as i32, (r.t as f64 / k).ceil() as i32);
                g.add(x, y, ((r.r as f64 / k).floor() as i32 - x).max(1), ((r.b as f64 / k).floor() as i32 - y).max(1));
                let c = m.confine_pointer(&surface, p, Some(&g), Lifetime::Persistent, &self.qh, ());
                g.destroy();
                self.pin = Some((h, Pin::In(c)));
            }
        }
    }

    fn key(&mut self, code: u32, down: bool, again: bool) {
        let Some(k) = &self.keys else { return };
        let kc = xkb::Keycode::new(code + 8);
        let sym = k.key_get_one_sym(kc);
        let base = k.get_keymap().key_get_syms_by_level(kc, k.key_get_layout(kc), 0).first().map_or(0, |s| s.raw());
        let mut text = if down { k.key_get_utf8(kc) } else { String::new() };
        if down && !again {
            if let Some(c) = &mut self.compose {
                c.feed(sym);
                match c.status() { xkb::compose::Status::Composing => text.clear(), xkb::compose::Status::Composed => { text = c.utf8().unwrap_or_default(); c.reset(); } xkb::compose::Status::Cancelled => { text.clear(); c.reset(); } _ => {} }
            }
        }
        let (caps, num) = (k.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_LOCKED), k.mod_name_is_active(xkb::MOD_NAME_NUM, xkb::STATE_MODS_LOCKED));
        msg::raw(self.keys_to, Raw::Key { code, down, again, base, text, caps, num });
    }
    fn learn(&self) {
        let Some(k) = &self.keys else { return };
        let m = k.get_keymap();
        let mut all = Vec::new();
        for code in 1..100u32 { for level in 0..2 { if let Some(c) = m.key_get_syms_by_level(xkb::Keycode::new(code + 8), 0, level).first().and_then(|s| s.key_char()) { if !c.is_control() { all.push((c, code, level == 1)); } } } }
        *LETTERS.lock().unwrap() = all;
    }
    /// Something dragged is over a window, here in it.
    fn carried(&mut self, h: usize, x: f64, y: f64) {
        if let Some(s) = self.of(h) { let (k, e) = (s.top.scale.load(Relaxed) as f64 / 120.0, if s.top.shadow.load(Relaxed) { SHADOW } else { 0 } as f64); msg::raw(h, Raw::Drag(Way::At(((x - e) * k).floor() as i32, ((y - e) * k).floor() as i32))); }
    }
    fn moved(&mut self, hwnd: usize, x: f64, y: f64) {
        self.at = (x, y);
        if let Some(s) = self.of(hwnd) { let k = s.top.scale.load(Relaxed) as f64 / 120.0; msg::raw(hwnd, Raw::Move((x * k).floor() as i32, (y * k).floor() as i32)); }
    }
}

impl Sfc {
    /// Says yes to what the desktop wants. (never to something older than what was agreed to already: that's against its rules)
    fn agree(&mut self, n: u32) { if self.agreed == 0 || n.wrapping_sub(self.agreed) as i32 > 0 { self.xdg.ack_configure(n); self.agreed = n; } }
    fn end(self) {
        for b in &self.bufs { b.end(); }
        if let Some(d) = self.deco { d.destroy(); }
        if let Some(f) = self.frac { f.destroy(); }
        if let Some(v) = self.view { v.destroy(); }
        if let Some(p) = self.popup { p.destroy(); }
        if let Some(t) = self.toplevel { t.destroy(); }
        self.xdg.destroy();
        self.surface.destroy();
    }
}

impl Game { fn off(&mut self) { if let Some(s) = self.sub.take() { s.destroy(); } self.at = (0, 0, 0, 0); } }

impl Buf {
    fn new(shm: &wl_shm::WlShm, qh: &QueueHandle<St>, w: i32, h: i32, hwnd: usize, clear: bool) -> Option<Buf> {
        let len = w as usize * h as usize * 4;
        unsafe {
            let fd = libc::memfd_create(c"window".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 { return None }
            let fd = OwnedFd::from_raw_fd(fd);
            if libc::ftruncate(fd.as_raw_fd(), len as i64) != 0 { return None }
            let at = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd.as_raw_fd(), 0);
            if at == libc::MAP_FAILED { return None }
            let pool = shm.create_pool(fd.as_fd(), len as i32, qh, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, if clear { wl_shm::Format::Argb8888 } else { wl_shm::Format::Xrgb8888 }, qh, hwnd);
            pool.destroy();
            Some(Buf { buffer, at: at as usize, len, w, h, busy: false, clear, stale: Rect::size(w, h) })
        }
    }
    fn end(&self) { self.buffer.destroy(); unsafe { libc::munmap(self.at as _, self.len); } }
    #[allow(clippy::mut_from_ref)]
    fn row(&self, y: i32) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut((self.at as *mut u32).add(y as usize * self.w as usize), self.w as usize) } }
    /// What changed since this one was last shown, out of the window's picture.
    fn fill(&mut self, b: &Bits, edge: i32, round: f32, scale: f64) {
        let r = std::mem::take(&mut self.stale);
        if edge == 0 && round <= 0.0 { let r = r.and(&b.rect()); for y in r.t..r.b { self.row(y)[r.l as usize..r.r as usize].copy_from_slice(b.line(y, r.l, r.r)); } return }
        // A menu: round corners, and a soft shadow that lies a little lower.
        let (hw, hh, sigma) = (b.w as f32 / 2.0, b.h as f32 / 2.0, edge as f32 / 2.0);
        let far = |x: f32, y: f32| { let (qx, qy) = ((x - hw).abs() - hw + round, (y - hh).abs() - hh + round); (if qx > 0.0 && qy > 0.0 { qx.hypot(qy) } else { qx.max(qy) }) - round };
        for y in 0..self.h { for x in 0..self.w {
            let (bx, by) = (x - edge, y - edge);
            let (fx, fy) = (bx as f32 + 0.5, by as f32 + 0.5);
            let inside = (0.5 - far(fx, fy)).clamp(0.0, 1.0);
            let v = if inside > 0.0 { b.get(bx.clamp(0, b.w - 1), by.clamp(0, b.h - 1)) } else { 0 };
            let dark = if edge > 0 && inside < 1.0 { let d = far(fx, fy - 3.0 * scale as f32).max(0.0) / sigma; 0.34 * (-d * d).exp() * (1.0 - d / 2.0).max(0.0) } else { 0.0 };
            let a = inside + dark * (1.0 - inside);
            let c = |s: u32| ((v >> s & 255) as f32 * inside) as u32;
            self.row(y)[x as usize] = ((a * 255.0) as u32) << 24 | c(16) << 16 | c(8) << 8 | c(0);
        } }
    }
    fn fill_own(&mut self, b: &Bits) { for y in 0..b.h { self.row(y).copy_from_slice(b.line(y, 0, b.w)); } }
}

/// What the desktop knows the program by: its icon and its place on the bar.
/// The least and the most a window can be. (the desktop closes a program that says less than nothing, or a most below its least; 0 is "no limit")
fn limit(t: &XdgToplevel, least: [i32; 2], most: [i32; 2]) {
    let a = least.map(|v| v.max(0));
    t.set_min_size(a[0], a[1]);
    t.set_max_size(if most[0] > 0 { most[0].max(a[0]) } else { 0 }, if most[1] > 0 { most[1].max(a[1]) } else { 0 });
}
pub fn app_id() -> String { std::env::var("BRACKHORN_APP_ID").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| format!("windows.{}", crate::run::about().file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace(' ', "-"))) }

fn receive(o: &wl_data_offer::WlDataOffer, mime: String, then: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let mut p = [0i32; 2];
    if unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) } != 0 { return then(None) }
    let (r, w) = unsafe { (OwnedFd::from_raw_fd(p[0]), OwnedFd::from_raw_fd(p[1])) };
    o.receive(mime, w.as_fd());
    std::thread::spawn(move || {
        drop(w);
        let mut v = Vec::new();
        // (somebody who never ends isn't waited for)
        let mut f = std::fs::File::from(r);
        let until = Instant::now() + Duration::from_secs(5);
        let mut b = [0u8; 65536];
        loop {
            let mut p = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let left = until.saturating_duration_since(Instant::now()).as_millis() as i32;
            if left == 0 || unsafe { libc::poll(&mut p, 1, left) } <= 0 { return then(None) }
            match std::io::Read::read(&mut f, &mut b) { Ok(0) => break, Ok(n) => v.extend_from_slice(&b[..n]), Err(_) => return then(None) }
        }
        then(Some(v))
    });
}

fn run(rx: mpsc::Receiver<Do>, bell: i32, told: mpsc::Sender<Info>) {
    let Ok(conn) = Connection::connect_to_env() else { return };
    DISPLAY.store(conn.backend().display_ptr() as usize, SeqCst);
    let mut q = conn.new_event_queue::<St>();
    let qh = q.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut st = St { qh: qh.clone(), compositor: None, shm: None, base: None, decos: None, fracs: None, views: None, shapes: None, outs: None, datas: None, seat: None, pointer: None, keyboard: None, finger: None, shaper: None, device: None, outputs: HashMap::new(), subs: None, games: Vec::new(), all: Vec::new(), over: 0, enter: 0, pressed: 0, last: 0, keys_to: 0, wheel: (0.0, 0.0), at: (0.0, 0.0), touch: None, cursor_surface: None, cursor_buf: None, cursor: Cursor::Named(wp_cursor_shape_device_v1::Shape::Default), ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS), keys: None, compose: None, rate: (25, 600), again: None, pins: None, ways: None, way: None, pin: None, still: false, left: [0.0; 4], offers: Vec::new(), selection: None, source: None, drag: None, fallen: None, dragged: None };
    if q.roundtrip(&mut st).is_err() || st.compositor.is_none() || st.base.is_none() { return }
    if let Some(m) = &st.outs { for (n, (o, _)) in &st.outputs { m.get_xdg_output(o, &qh, *n); } }
    if let (Some(m), Some(s)) = (&st.datas, &st.seat) { st.device = Some(m.get_data_device(s, &qh, ())); }
    let _ = q.roundtrip(&mut st);
    let _ = q.roundtrip(&mut st);
    let table = xkb::compose::Table::new_from_locale(&st.ctx, &std::env::var_os("LC_ALL").or_else(|| std::env::var_os("LC_CTYPE")).or_else(|| std::env::var_os("LANG")).filter(|l| !l.is_empty()).unwrap_or_else(|| "C".into()), xkb::compose::COMPILE_NO_FLAGS);
    st.compose = table.ok().map(|t| xkb::compose::State::new(&t, xkb::compose::STATE_NO_FLAGS));
    let mut outs: Vec<Out> = st.outputs.values().map(|o| { let mut o = o.1.clone(); if o.logical.0 <= 0 { o.logical = (o.mode.0 / o.scale.max(1), o.mode.1 / o.scale.max(1)); } o }).filter(|o| o.mode.0 > 0).collect();
    if outs.is_empty() { outs.push(Out { mode: (1280, 800), logical: (1280, 800), scale: 1, hz: 60, name: "Screen".into(), at: (0, 0) }); }
    // (the one the others are beside is the main one)
    outs.sort_by_key(|o| (o.at.0.abs() + o.at.1.abs(), o.name.clone()));
    let o = &outs[0];
    let scale = if st.views.is_some() { (o.mode.0.max(o.mode.1) as f64 * 120.0 / o.logical.0.max(o.logical.1) as f64).round() as u32 } else { o.scale.max(1) as u32 * 120 };
    HOLDS.store(st.pins.is_some() && st.ways.is_some(), SeqCst);
    let _ = told.send(Info { there: true, scale: scale.clamp(60, 600), w: o.logical.0.max(320), h: o.logical.1.max(200), outs });
    let mut since: Option<Instant> = None;
    let mut colors = Instant::now();
    loop {
        while let Ok(d) = rx.try_recv() { st.act(d); }
        if STIRRED.load(SeqCst) && since.is_none() { since = Some(Instant::now()); }
        // What's drawn is shown when the program says it has nothing more to do. One that only draws and never asks is shown anyway, soon.
        let all = READY.swap(false, SeqCst) || since.is_some_and(|s| s.elapsed() > Duration::from_millis(60));
        if all { STIRRED.store(false, SeqCst); since = None; }
        if all || !STIRRED.load(SeqCst) { st.show(); }
        if let Some((code, at)) = st.again { if Instant::now() >= at { st.key(code, true, true); st.again = Some((code, at.max(Instant::now() - Duration::from_millis(50)) + Duration::from_millis(1000 / st.rate.0.max(1) as u64))); } }
        if colors.elapsed() > Duration::from_secs(2) { colors = Instant::now(); if super::look::changed() { msg::to_all(Raw::Colors); } }
        if q.flush().is_err() { break }
        if q.dispatch_pending(&mut st).is_err() { break }
        let Some(guard) = q.prepare_read() else { continue };
        let mut p = [libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: bell, events: libc::POLLIN, revents: 0 }];
        let mut nap = -1i32;
        let mut by = |d: Duration| { let ms = d.as_millis() as i32 + 1; nap = if nap < 0 { ms } else { nap.min(ms) }; };
        if let Some(s) = since { by(Duration::from_millis(60).saturating_sub(s.elapsed())); }
        if let Some((_, at)) = st.again { by(at.saturating_duration_since(Instant::now())); }
        if nap < 0 && st.keys_to != 0 { nap = 2100; }
        unsafe { libc::poll(p.as_mut_ptr(), 2, nap); }
        if p[1].revents != 0 { let mut n = 0u64; unsafe { libc::read(bell, &mut n as *mut u64 as _, 8); } }
        if p[0].revents != 0 { if guard.read().is_err() { break } } else { drop(guard); }
        if q.dispatch_pending(&mut st).is_err() { break }
        if st.undone() && since.is_none() && !STIRRED.load(SeqCst) { st.show(); }
    }
    // The desktop is gone, and every window with it.
    if let Some(e) = conn.protocol_error() { eprintln!("The desktop closed the program's windows: {} {} {}", e.object_interface, e.code, e.message); }
    crate::run::end(1);
}

delegate_noop!(St: wl_compositor::WlCompositor);
delegate_noop!(St: wl_region::WlRegion);
delegate_noop!(St: wl_subcompositor::WlSubcompositor);
delegate_noop!(St: wl_subsurface::WlSubsurface);
delegate_noop!(St: wl_shm_pool::WlShmPool);
delegate_noop!(St: ignore wl_shm::WlShm);
delegate_noop!(St: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(St: ZxdgDecorationManagerV1);
delegate_noop!(St: ignore ZxdgToplevelDecorationV1);
delegate_noop!(St: WpFractionalScaleManagerV1);
delegate_noop!(St: WpViewporter);
delegate_noop!(St: WpViewport);
delegate_noop!(St: WpCursorShapeManagerV1);
delegate_noop!(St: ZwpPointerConstraintsV1);
delegate_noop!(St: ZwpRelativePointerManagerV1);
delegate_noop!(St: ignore ZwpConfinedPointerV1);
delegate_noop!(St: WpCursorShapeDeviceV1);
delegate_noop!(St: ZxdgOutputManagerV1);
delegate_noop!(St: XdgPositioner);

impl Dispatch<wl_registry::WlRegistry, ()> for St {
    fn event(st: &mut Self, r: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_registry::Event::Global { name, interface, version } = e else { return };
        match interface.as_str() {
            "wl_compositor" => st.compositor = Some(r.bind(name, version.min(5), qh, ())),
            "wl_subcompositor" => st.subs = Some(r.bind(name, 1, qh, ())),
            "wl_shm" => st.shm = Some(r.bind(name, 1, qh, ())),
            "xdg_wm_base" => st.base = Some(r.bind(name, version.min(5), qh, ())),
            "zxdg_decoration_manager_v1" => st.decos = Some(r.bind(name, 1, qh, ())),
            "wp_fractional_scale_manager_v1" => st.fracs = Some(r.bind(name, 1, qh, ())),
            "wp_viewporter" => st.views = Some(r.bind(name, 1, qh, ())),
            "wp_cursor_shape_manager_v1" => st.shapes = Some(r.bind(name, 1, qh, ())),
            "zwp_pointer_constraints_v1" => st.pins = Some(r.bind(name, 1, qh, ())),
            "zwp_relative_pointer_manager_v1" => st.ways = Some(r.bind(name, 1, qh, ())),
            "zxdg_output_manager_v1" => st.outs = Some(r.bind(name, version.min(3), qh, ())),
            "wl_data_device_manager" => st.datas = Some(r.bind(name, version.min(3), qh, ())),
            "wl_seat" if st.seat.is_none() => st.seat = Some(r.bind(name, version.min(7), qh, ())),
            "wl_output" => { let o = r.bind(name, version.min(3), qh, name); st.outputs.insert(name, (o, Out::default())); }
            _ => {}
        }
    }
}
impl Dispatch<wl_output::WlOutput, u32> for St {
    fn event(st: &mut Self, _: &wl_output::WlOutput, e: wl_output::Event, n: &u32, _: &Connection, _: &QueueHandle<Self>) {
        let Some(o) = st.outputs.get_mut(n) else { return };
        match e { wl_output::Event::Mode { flags: WEnum::Value(f), width, height, refresh } if f.contains(wl_output::Mode::Current) => { o.1.mode = (width, height); o.1.hz = ((refresh + 500) / 1000).max(1) as u32; } wl_output::Event::Scale { factor } => o.1.scale = factor, _ => {} }
    }
}
impl Dispatch<ZxdgOutputV1, u32> for St {
    fn event(st: &mut Self, _: &ZxdgOutputV1, e: zxdg_output_v1::Event, n: &u32, _: &Connection, _: &QueueHandle<Self>) {
        let Some(o) = st.outputs.get_mut(n) else { return };
        match e { zxdg_output_v1::Event::LogicalSize { width, height } => o.1.logical = (width, height), zxdg_output_v1::Event::LogicalPosition { x, y } => o.1.at = (x, y), zxdg_output_v1::Event::Description { description } if !description.is_empty() => o.1.name = description, _ => {} }
    }
}
impl Dispatch<XdgWmBase, ()> for St {
    fn event(_: &mut Self, b: &XdgWmBase, e: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { if let xdg_wm_base::Event::Ping { serial } = e { b.pong(serial); } }
}
impl Dispatch<wl_surface::WlSurface, usize> for St { fn event(_: &mut Self, _: &wl_surface::WlSurface, _: wl_surface::Event, _: &usize, _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<XdgSurface, usize> for St {
    fn event(st: &mut Self, _: &XdgSurface, e: xdg_surface::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let xdg_surface::Event::Configure { serial } = e else { return };
        let Some(s) = st.of(*h) else { return };
        let (w, hh, states) = s.next;
        s.ready = true;
        let k = s.top.scale.load(Relaxed) as f64 / 120.0;
        let (pw, ph) = ((w as f64 * k).round() as i32, (hh as f64 * k).round() as i32);
        let b = s.top.bits();
        if s.toplevel.is_some() {
            s.told = (w > 0 && hh > 0).then_some((w, hh));
            // (it says yes to a new size when it has drawn it)
            if s.told.is_some() && (pw != b.w || ph != b.h) { msg::raw(*h, Raw::Sized { w: pw, h: ph, serial, states }); return }
            msg::raw(*h, Raw::Sized { w: 0, h: 0, serial: 0, states });
        }
        s.serial = serial;
        if !s.first { s.agree(serial); s.serial = 0; s.surface.commit(); }
    }
}
impl Dispatch<XdgToplevel, usize> for St {
    fn event(st: &mut Self, _: &XdgToplevel, e: xdg_toplevel::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) {
        match e {
            xdg_toplevel::Event::Configure { width, height, states } => if let Some(s) = st.of(*h) { let bits = states.chunks_exact(4).fold(0, |o, b| o | 1u32 << u32::from_ne_bytes([b[0], b[1], b[2], b[3]]).min(31)); s.next = (width, height, bits); },
            xdg_toplevel::Event::Close => msg::raw(*h, Raw::Close),
            _ => {}
        }
    }
}
impl Dispatch<XdgPopup, usize> for St {
    fn event(st: &mut Self, _: &XdgPopup, e: xdg_popup::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) {
        match e {
            xdg_popup::Event::Configure { x, y, .. } => { let p = st.of(*h).map_or(0, |s| s.parent); if let Some(s) = st.of(p) { let k = s.top.scale.load(Relaxed) as f64 / 120.0; msg::raw(*h, Raw::Placed((x as f64 * k).round() as i32, (y as f64 * k).round() as i32)); } }
            xdg_popup::Event::PopupDone => msg::raw(*h, Raw::Gone),
            _ => {}
        }
    }
}
impl Dispatch<WpFractionalScaleV1, usize> for St {
    fn event(st: &mut Self, _: &WpFractionalScaleV1, e: wp_fractional_scale_v1::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) { if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e { if st.of(*h).is_some_and(|s| s.toplevel.is_some() && s.top.scale.load(Relaxed) != scale) { msg::raw(*h, Raw::Scale(scale)); } } }
}
impl Dispatch<wl_buffer::WlBuffer, usize> for St {
    fn event(st: &mut Self, b: &wl_buffer::WlBuffer, e: wl_buffer::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) { if let wl_buffer::Event::Release = e { if let Some(f) = st.of(*h).and_then(|s| s.bufs.iter_mut().find(|f| f.buffer == *b)) { f.busy = false; } } }
}
impl Dispatch<wl_callback::WlCallback, usize> for St {
    fn event(st: &mut Self, _: &wl_callback::WlCallback, e: wl_callback::Event, h: &usize, _: &Connection, _: &QueueHandle<Self>) { if let wl_callback::Event::Done { .. } = e { if let Some(s) = st.of(*h) { s.waiting = false; } } }
}
impl Dispatch<wl_seat::WlSeat, ()> for St {
    fn event(st: &mut Self, s: &wl_seat::WlSeat, e: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(c) } = e else { return };
        // (what was unplugged is let go of, or a new one would speak twice)
        match (c.contains(wl_seat::Capability::Pointer), st.pointer.is_some()) { (true, false) => { let p = s.get_pointer(qh, ()); st.shaper = st.shapes.as_ref().map(|m| m.get_pointer(&p, qh, ())); st.way = st.ways.as_ref().map(|m| m.get_relative_pointer(&p, qh, ())); st.pointer = Some(p); } (false, true) => { st.unpin(None); if let Some(w) = st.way.take() { w.destroy(); } if let Some(x) = st.shaper.take() { x.destroy(); } if let Some(p) = st.pointer.take() { if p.version() >= 3 { p.release(); } } st.enter = 0; } _ => {} }
        match (c.contains(wl_seat::Capability::Keyboard), st.keyboard.is_some()) { (true, false) => st.keyboard = Some(s.get_keyboard(qh, ())), (false, true) => { if let Some(k) = st.keyboard.take() { if k.version() >= 3 { k.release(); } } st.again = None; } _ => {} }
        match (c.contains(wl_seat::Capability::Touch), st.finger.is_some()) { (true, false) => st.finger = Some(s.get_touch(qh, ())), (false, true) => { if let Some(t) = st.finger.take() { if t.version() >= 3 { t.release(); } } } _ => {} }
    }
}
impl Dispatch<wl_pointer::WlPointer, ()> for St {
    fn event(st: &mut Self, _: &wl_pointer::WlPointer, e: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // (a menu's shadow is part of its surface: it's taken off)
        let inside = |st: &mut St, h: usize, x: f64, y: f64| { let e = st.of(h).map_or(0, |s| if s.top.shadow.load(Relaxed) { SHADOW } else { 0 }) as f64; (x - e, y - e) };
        match e {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => { st.enter = serial; st.over = st.on(&surface); st.set_cursor(); let p = inside(st, st.over, surface_x, surface_y); st.moved(st.over, p.0, p.1); }
            wl_pointer::Event::Leave { .. } => { msg::raw(st.over, Raw::Left); st.over = 0; st.enter = 0; }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => { let p = inside(st, st.over, surface_x, surface_y); st.moved(st.over, p.0, p.1); }
            wl_pointer::Event::Button { serial, button, state, .. } => { let down = state == WEnum::Value(wl_pointer::ButtonState::Pressed); if down { st.pressed = serial; } st.last = serial; msg::raw(st.over, Raw::Button(button, down)); }
            wl_pointer::Event::AxisValue120 { axis, value120 } => if axis == WEnum::Value(wl_pointer::Axis::VerticalScroll) { st.wheel.1 += value120 as f64; } else { st.wheel.0 += value120 as f64; },
            wl_pointer::Event::AxisDiscrete { axis, discrete } => if axis == WEnum::Value(wl_pointer::Axis::VerticalScroll) { st.wheel.1 = discrete as f64 * 120.0; } else { st.wheel.0 = discrete as f64 * 120.0; },
            // (a touchpad says how far; a wheel says it in steps too)
            wl_pointer::Event::Axis { axis, value, .. } => if axis == WEnum::Value(wl_pointer::Axis::VerticalScroll) { if st.wheel.1 == 0.0 { st.wheel.1 = value * 8.0; } } else if st.wheel.0 == 0.0 { st.wheel.0 = value * 8.0; },
            wl_pointer::Event::Frame => { let w = std::mem::take(&mut st.wheel); if w.1 as i32 != 0 { msg::raw(st.over, Raw::Wheel(-(w.1 as i32), false)); } if w.0 as i32 != 0 { msg::raw(st.over, Raw::Wheel(w.0 as i32, true)); } }
            _ => {}
        }
    }
}
impl Dispatch<ZwpLockedPointerV1, ()> for St {
    fn event(st: &mut Self, l: &ZwpLockedPointerV1, e: zwp_locked_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let Some((_, Pin::Still(x))) = &st.pin { if x == l { st.still = matches!(e, zwp_locked_pointer_v1::Event::Locked); } }
    }
}
impl Dispatch<ZwpRelativePointerV1, ()> for St {
    fn event(st: &mut Self, _: &ZwpRelativePointerV1, e: zwp_relative_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, dx_unaccel, dy_unaccel, .. } = e else { return };
        // (parts of a step are kept for the next: a slow hand would never get anywhere)
        let k = st.of(st.over).map_or(1.0, |s| s.top.scale.load(Relaxed) as f64 / 120.0);
        let mut way = [0; 4];
        for (i, d) in [dx_unaccel, dy_unaccel, dx * k, dy * k].into_iter().enumerate() { st.left[i] += d; let whole = st.left[i].trunc(); st.left[i] -= whole; way[i] = whole as i32; }
        if (way[0], way[1]) != (0, 0) { msg::went(way[0], way[1]); }
        if st.still && (way[2], way[3]) != (0, 0) { msg::raw(st.over, Raw::By(way[2], way[3])); }
    }
}
impl Dispatch<wl_touch::WlTouch, ()> for St {
    fn event(st: &mut Self, _: &wl_touch::WlTouch, e: wl_touch::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // (a finger is the mouse's left button)
        match e {
            wl_touch::Event::Down { serial, surface, id, x, y, .. } if st.touch.is_none() => { st.touch = Some(id); st.over = st.on(&surface); st.pressed = serial; st.last = serial; let e = st.of(st.over).map_or(0, |s| if s.top.shadow.load(Relaxed) { SHADOW } else { 0 }) as f64; st.moved(st.over, x - e, y - e); msg::raw(st.over, Raw::Button(0x110, true)); }
            wl_touch::Event::Motion { id, x, y, .. } if st.touch == Some(id) => st.moved(st.over, x, y),
            wl_touch::Event::Up { id, .. } if st.touch == Some(id) => { st.touch = None; msg::raw(st.over, Raw::Button(0x110, false)); msg::raw(st.over, Raw::Left); }
            _ => {}
        }
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for St {
    fn event(st: &mut Self, _: &wl_keyboard::WlKeyboard, e: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_keyboard::Event::Keymap { format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1), fd, size } => {
                if let Ok(Some(m)) = unsafe { xkb::Keymap::new_from_fd(&st.ctx, fd, size as usize, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS) } { st.keys = Some(xkb::State::new(&m)); st.learn(); }
            }
            wl_keyboard::Event::Enter { serial, surface, .. } => { st.last = serial; st.keys_to = st.on(&surface); msg::raw(st.keys_to, Raw::Active(true)); }
            wl_keyboard::Event::Leave { .. } => { st.again = None; msg::raw(st.keys_to, Raw::Active(false)); st.keys_to = 0; }
            wl_keyboard::Event::Key { serial, key, state, .. } => {
                st.last = serial;
                let down = state == WEnum::Value(wl_keyboard::KeyState::Pressed);
                st.key(key, down, false);
                let repeats = st.keys.as_ref().is_some_and(|k| k.get_keymap().key_repeats(xkb::Keycode::new(key + 8)));
                if down && repeats && st.rate.0 > 0 { st.again = Some((key, Instant::now() + Duration::from_millis(st.rate.1.max(1) as u64))); } else if st.again.is_some_and(|a| a.0 == key) { st.again = None; }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => if let Some(k) = &mut st.keys { k.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group); },
            wl_keyboard::Event::RepeatInfo { rate, delay } => st.rate = (rate, delay),
            _ => {}
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for St {
    fn event(st: &mut Self, _: &wl_data_device::WlDataDevice, e: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_data_device::Event::DataOffer { id } => st.offers.push((id, Vec::new(), 1)),
            wl_data_device::Event::Selection { id } => {
                let names = id.as_ref().and_then(|i| st.offers.iter().find(|o| o.0 == *i)).map(|o| o.1.clone()).unwrap_or_default();
                st.offers.retain(|o| { let keep = Some(&o.0) == id.as_ref() || st.drag.as_ref().is_some_and(|d| d.0 == o.0) || st.fallen.as_ref() == Some(&o.0); if !keep { o.0.destroy(); } keep });
                st.selection = id;
                *OFFERED.lock().unwrap() = names;
                if !OURS.load(SeqCst) { COPIED.fetch_add(1, SeqCst); msg::to_all(Raw::Copied); }
            }
            wl_data_device::Event::Enter { serial, surface, x, y, id: Some(id) } => {
                let h = st.on(&surface);
                let (names, may) = st.offers.iter().find(|o| o.0 == id).map(|o| (o.1.clone(), o.2)).unwrap_or_default();
                st.drag = Some((id, h, serial));
                msg::raw(h, Raw::Drag(Way::In(names, may, st.dragged.is_some())));
                st.carried(h, x, y);
            }
            wl_data_device::Event::Motion { x, y, .. } => if let Some(h) = st.drag.as_ref().map(|d| d.1) { st.carried(h, x, y); },
            wl_data_device::Event::Leave => if let Some((o, h, _)) = st.drag.take() { st.offers.retain(|x| x.0 != o); o.destroy(); msg::raw(h, Raw::Drag(Way::Out)); },
            // (it stays until the program has taken what it wants of it)
            wl_data_device::Event::Drop => if let Some((o, h, _)) = st.drag.take() {
                if let Some(o) = st.fallen.replace(o) { st.offers.retain(|x| x.0 != o); o.destroy(); }
                msg::raw(h, Raw::Drag(Way::Fell));
            },
            _ => {}
        }
    }
    event_created_child!(St, wl_data_device::WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ())]);
}
/// The files of a list as Linux says it: file:///a%20b
pub fn from_list(t: &str) -> Vec<std::path::PathBuf> {
    t.lines().filter_map(|l| l.trim().strip_prefix("file://")).map(|l| {
        let b = l[l.find('/').unwrap_or(0)..].as_bytes();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Ok(v) = u8::from_str_radix(&String::from_utf8_lossy(&b[i + 1..i + 3]), 16) { out.push(v); i += 3; continue } } out.push(b[i]); i += 1; }
        std::path::PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(out))
    }).collect()
}
impl Dispatch<wl_data_offer::WlDataOffer, ()> for St {
    fn event(st: &mut Self, o: &wl_data_offer::WlDataOffer, e: wl_data_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(x) = st.offers.iter_mut().find(|x| x.0 == *o) else { return };
        match e {
            wl_data_offer::Event::Offer { mime_type } => x.1.push(mime_type),
            wl_data_offer::Event::SourceActions { source_actions: WEnum::Value(a) } => x.2 = a.contains(wl_data_device_manager::DndAction::Copy) as u32 | (a.contains(wl_data_device_manager::DndAction::Move) as u32) << 1,
            _ => {}
        }
    }
}
impl Dispatch<wl_data_source::WlDataSource, ()> for St {
    fn event(st: &mut Self, s: &wl_data_source::WlDataSource, e: wl_data_source::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let Some((_, to)) = st.dragged.as_ref().filter(|d| d.0 == *s) {
            use super::drop::Said;
            let over = match e {
                wl_data_source::Event::Action { dnd_action } => { let a = match dnd_action { WEnum::Value(a) => a, _ => wl_data_device_manager::DndAction::empty() }; let _ = to.send(Said::Would(if a.contains(wl_data_device_manager::DndAction::Copy) { 1 } else if a.contains(wl_data_device_manager::DndAction::Move) { 2 } else { 0 })); false }
                wl_data_source::Event::Send { mime_type, fd } => { let _ = to.send(Said::Wants(mime_type, fd.into())); false }
                wl_data_source::Event::DndDropPerformed => { let _ = to.send(Said::Dropped); false }
                wl_data_source::Event::DndFinished => { let _ = to.send(Said::Over(true)); true }
                wl_data_source::Event::Cancelled => { let _ = to.send(Said::Over(false)); true }
                _ => false,
            };
            if over { s.destroy(); st.dragged = None; }
            return
        }
        match e {
            wl_data_source::Event::Send { mime_type, fd } => { let v = super::clip::bytes(&mime_type); std::thread::spawn(move || { let _ = std::io::Write::write_all(&mut std::fs::File::from(fd), &v); }); }
            wl_data_source::Event::Cancelled => { s.destroy(); if st.source.as_ref() == Some(s) { st.source = None; OURS.store(false, SeqCst); COPIED.fetch_add(1, SeqCst); msg::to_all(Raw::Copied); } }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn files_that_are_dropped_have_their_real_names() { assert_eq!(super::from_list("#x\r\nfile:///a%20b/%C3%A9.txt\r\nfile://pc/c\r\n"), [std::path::PathBuf::from("/a b/é.txt"), "/c".into()]); }
}
