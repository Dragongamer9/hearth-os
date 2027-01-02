//! Windows, menus and messages (user32), as real windows of the desktop. A window at the top is one of the desktop's own, with its title bar; the
//! ones inside it are ours, drawn into it.

pub mod address;
pub mod button;
pub mod clip;
pub mod combo;
pub mod common;
pub mod convert;
pub mod date;
pub mod desk;
pub mod dialog;
pub mod drop;
pub mod edit;
pub mod header;
pub mod hold;
pub mod images;
pub mod input;
pub mod keybox;
pub mod kit;
pub mod layer;
pub mod list;
pub mod listview;
pub mod look;
pub mod marks;
pub mod menu;
pub mod misc;
pub mod month;
pub mod msg;
pub mod n;
pub mod paint;
pub mod peers;
pub mod raw;
pub mod rebar;
pub mod res;
pub mod rich;
pub mod scroll;
pub mod slider;
pub mod syslink;
pub mod tabs;
pub mod toolbar;
pub mod tray;
pub mod tree;
pub mod updown;

use std::{collections::HashMap, sync::{atomic::{AtomicU64, Ordering::SeqCst}, Arc, Mutex, MutexGuard}};

use crate::{gdi::{self, region::{Point, Rect, Region}}, run, win::*};
use desk::{Do, Top};
use n::*;

/// A lock that says where it was when the same thread wants it a second time, instead of standing still forever.
pub struct Lock<T> { inner: Mutex<T>, who: AtomicU64 }
pub struct Held<'a, T> { lock: &'a Lock<T>, inner: MutexGuard<'a, T> }
impl<T> Lock<T> {
    pub const fn new(t: T) -> Lock<T> { Lock { inner: Mutex::new(t), who: AtomicU64::new(0) } }
    #[track_caller]
    pub fn lock(&self) -> Held<'_, T> {
        let me = unsafe { libc::pthread_self() };
        if self.who.load(SeqCst) == me { eprintln!("our runner would wait for itself at {}", std::panic::Location::caller()); run::end(134) }
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.who.store(me, SeqCst);
        Held { lock: self, inner }
    }
}
impl<T> Drop for Held<'_, T> { fn drop(&mut self) { self.lock.who.store(0, SeqCst); } }
impl<T> std::ops::Deref for Held<'_, T> { type Target = T; fn deref(&self) -> &T { &self.inner } }
impl<T> std::ops::DerefMut for Held<'_, T> { fn deref_mut(&mut self) -> &mut T { &mut self.inner } }

/// What a kind of control keeps for each of its windows.
pub struct Kept<T>(Lock<Option<HashMap<usize, T>>>);
impl<T> Kept<T> {
    pub const fn new() -> Kept<T> { Kept(Lock::new(None)) }
    #[track_caller]
    pub fn with<R>(&self, h: usize, f: impl FnOnce(&mut T) -> R) -> Option<R> { self.0.lock().get_or_insert_with(HashMap::new).get_mut(&h).map(f) }
    pub fn put(&self, h: usize, t: T) { self.0.lock().get_or_insert_with(HashMap::new).insert(h, t); }
    pub fn take(&self, h: usize) -> Option<T> { self.0.lock().get_or_insert_with(HashMap::new).remove(&h) }
    pub fn has(&self, h: usize) -> bool { self.0.lock().as_ref().is_some_and(|m| m.contains_key(&h)) }
}

pub type Proc = usize;
#[derive(Clone)]
pub struct Class { pub name: String, pub atom: u16, pub style: u32, pub proc: Proc, pub wide: bool, pub more: Vec<u8>, pub extra: usize, pub inst: usize, pub icon: usize, pub small: usize, pub cursor: usize, pub brush: usize, pub menu: Named, pub ours: bool }
/// A resource's name: a number or a text.
#[derive(Clone, PartialEq, Debug)]
pub enum Named { None, Id(u16), Text(String) }
impl Named {
    pub unsafe fn w(p: *const u16) -> Named { if p.is_null() { Named::None } else if (p as usize) < 65536 { Named::Id(p as usize as u16) } else { Self::text(wide(p)) } }
    pub unsafe fn a(p: *const u8) -> Named { if p.is_null() { Named::None } else if (p as usize) < 65536 { Named::Id(p as usize as u16) } else { Self::text(narrow(p)) } }
    fn text(t: String) -> Named { match t.strip_prefix('#').and_then(|n| n.parse().ok()) { Some(n) => Named::Id(n), None => Named::Text(t) } }
}

/// A scroll bar's numbers.
#[derive(Clone, Copy, Default, Debug)]
pub struct Bar { pub min: i32, pub max: i32, pub page: i32, pub pos: i32, pub track: i32, pub off: bool }

pub struct Win {
    pub class: Arc<Class>, pub thread: u32, pub proc: Proc, pub wide: bool, pub parent: usize, pub owner: usize, pub kids: Vec<usize>,
    /// Where it is: in its parent's client area, or on the screen. `inner`: its client area, from its own corner.
    pub rect: Rect, pub inner: Rect,
    pub style: u32, pub ex: u32, pub id: usize, pub text: Vec<u16>, pub user: usize, pub extra: Vec<u8>, pub inst: usize, pub icon: [usize; 2], pub props: Vec<(String, usize)>, pub bars: [Bar; 2],
    pub stale: Region, pub erase: bool, pub frame: bool, pub mute: bool, pub shape: Option<Region>,
    pub top: Option<Arc<Top>>, pub cap: i32, pub open: bool, pub popup: bool, pub normal: Rect, pub first: bool, pub last_focus: usize, pub dying: bool, pub result: i32, pub help: u32,
}
impl Win { pub fn is(&self, style: u32) -> bool { self.style & style == style } pub fn child(&self) -> bool { self.style & (WS_CHILD | WS_POPUP) == WS_CHILD } }

pub struct User { pub wins: HashMap<usize, Win>, next: usize, pub tops: Vec<usize>, classes: Vec<Arc<Class>>, pub focus: usize, pub active: usize, pub capture: usize, atoms: Vec<String>, place: i32 }
static U: Lock<Option<User>> = Lock::new(None);
#[track_caller]
pub fn us<T>(f: impl FnOnce(&mut User) -> T) -> T { f(U.lock().get_or_insert_with(|| User { wins: HashMap::new(), next: 0x1_0010, tops: Vec::new(), classes: Vec::new(), focus: 0, active: 0, capture: 0, atoms: Vec::new(), place: 0 })) }
/// Looks at a window, or changes it. Nothing of the program's may be called inside.
#[track_caller]
pub fn w<T>(h: usize, f: impl FnOnce(&mut Win) -> T) -> Option<T> { us(|u| u.wins.get_mut(&h).map(f)) }

pub const DESKTOP: usize = 0x1_0000;
pub fn me() -> u32 { run::teb_u32(0x48, None) }

pub fn top_of(h: usize) -> usize { us(|u| { let mut h = h; while let Some(w) = u.wins.get(&h) { if !w.child() || w.parent == 0 { return h } h = w.parent; } 0 }) }
/// Where a window's client area begins, on the screen.
pub fn origin(h: usize) -> Point { us(|u| u.origin(h)) }
pub fn rect_of(h: usize) -> Rect { us(|u| u.rect_of(h)) }
pub fn size_of(h: usize, whole: bool) -> Rect { if h == DESKTOP { let s = look::screen(); return Rect::size(s.0, s.1) } w(h, |w| if whole { Rect::size(w.rect.w(), w.rect.h()) } else { Rect::size(w.inner.w(), w.inner.h()) }).unwrap_or_default() }
impl User {
    fn origin(&self, h: usize) -> Point {
        let (mut x, mut y, mut h) = (0, 0, h);
        while let Some(w) = self.wins.get(&h) { x += w.rect.l + w.inner.l; y += w.rect.t + w.inner.t; if !w.child() { break } h = w.parent; }
        Point { x, y }
    }
    /// Where a whole window is, on the screen.
    pub fn rect_of(&self, h: usize) -> Rect { let Some(w) = self.wins.get(&h) else { return Rect::default() }; if w.child() { let o = self.origin(w.parent); w.rect.moved(o.x, o.y) } else { w.rect } }
    pub fn seen(&self, h: usize) -> bool { let mut h = h; while let Some(w) = self.wins.get(&h) { if w.style & WS_VISIBLE == 0 { return false } if !w.child() { return true } h = w.parent; } false }
    /// It and everything in it, front ones last.
    /// Whether it, or what it's in, isn't to be drawn for now.
    pub fn muted(&self, mut h: usize) -> bool { while let Some(w) = self.wins.get(&h) { if w.mute { return true } if !w.child() { return false } h = w.parent; } false }
    /// A window and all in it, in the order they're painted: where two lie over each other, what was made later is what's seen (an installer's page over the
    /// strip that the other pages have at the top).
    pub fn tree(&self, h: usize, out: &mut Vec<usize>) { if let Some(w) = self.wins.get(&h) { out.push(h); for k in &w.kids { self.tree(*k, out); } } }
}
/// Which of our own kinds of window a procedure belongs to.
pub fn class_with(proc: Proc) -> Option<String> { us(|u| u.classes.iter().find(|c| c.ours && c.proc == proc).map(|c| c.name.clone())) }
pub fn class_is(h: usize, name: &str) -> bool { w(h, |w| w.class.ours && (w.class.name == name || name == "Edit" && rich::is(&w.class.name))).unwrap_or(false) }
pub fn seen(h: usize) -> bool { us(|u| u.seen(h)) }
pub fn takes_files(h: usize) -> bool { let mut all = Vec::new(); us(|u| u.tree(h, &mut all)); all.iter().any(|h| drop::takes(*h)) || us(|u| { let mut all = Vec::new(); u.tree(h, &mut all); all.iter().any(|h| u.wins[h].ex & WS_EX_ACCEPTFILES != 0) }) }

/// How much of a window its frame takes on each side: left, top, right, bottom. The title bar is the desktop's, but it counts.
pub fn frame(style: u32, ex: u32, menu: bool) -> Rect {
    if style & (WS_CHILD | WS_POPUP) != WS_CHILD && style & WS_CAPTION == WS_CAPTION { return Rect::new(0, look::title() + if menu { look::menu_bar() } else { 0 }, 0, 0) }
    let n = if ex & WS_EX_CLIENTEDGE != 0 { look::scaled(3) } else if style & WS_BORDER != 0 || ex & WS_EX_STATICEDGE != 0 { 1 } else { 0 };
    Rect::new(n, n + if menu && style & WS_CHILD == 0 { look::menu_bar() } else { 0 }, n, n)
}
pub fn bar_size() -> i32 { look::scaled(14) }

// ---- classes
fn find_class(u: &User, name: &Named, inst: usize) -> Option<Arc<Class>> {
    let fits = |c: &&Arc<Class>| match name { Named::Id(a) => c.atom == *a, Named::Text(t) => c.name.eq_ignore_ascii_case(t), Named::None => false };
    u.classes.iter().filter(fits).find(|c| c.inst == inst && !c.ours).or_else(|| u.classes.iter().filter(fits).find(|c| !c.ours)).or_else(|| u.classes.iter().find(fits)).cloned()
}
fn class_named(name: &Named, inst: usize) -> Option<Arc<Class>> { standard(); us(|u| find_class(u, name, inst)) }
pub fn register(mut c: Class) -> u16 {
    us(|u| {
        if u.classes.iter().any(|x| x.name.eq_ignore_ascii_case(&c.name) && x.inst == c.inst && x.ours == c.ours) { set_error(1410); return 0 }
        c.atom = if c.ours { 0x8000 } else { 0xc000 } + u.classes.len() as u16 + 1;
        let a = c.atom;
        u.classes.push(Arc::new(c));
        a
    })
}
/// One of the kinds of window every program has.
pub fn ours(name: &str, style: u32, proc: Proc, extra: usize, brush: usize, cursor: u16) { register(Class { name: name.into(), atom: 0, style: style | CS_DBLCLKS, proc, wide: true, more: Vec::new(), extra, inst: 0, icon: 0, small: 0, cursor: res::standard_cursor(cursor), brush, menu: Named::None, ours: true }); }
fn standard() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        ours("Button", CS_VREDRAW | CS_HREDRAW, button::button as *const () as usize, 8, 0, 32512);
        ours("Static", CS_VREDRAW | CS_HREDRAW, button::stat as *const () as usize, 8, 0, 32512);
        ours("Edit", 0, edit::edit as *const () as usize, 8, 0, 32513);
        for n in rich::NAMES { ours(n, 0, rich::rich as *const () as usize, 8, 0, 32513); }
        ours("ListBox", 0, list::list as *const () as usize, 8, 0, 32512);
        ours("ComboLBox", 0, list::list as *const () as usize, 8, 0, 32512);
        ours("ComboBox", CS_VREDRAW | CS_HREDRAW, combo::combo as *const () as usize, 8, 0, 32512);
        ours("ScrollBar", CS_VREDRAW | CS_HREDRAW, scroll::bar as *const () as usize, 8, 0, 32512);
        ours("#32770", 0, dialog::DefDlgProcW as *const () as usize, 30, 16, 32512);
        ours("BrackhornPiece", CS_VREDRAW | CS_HREDRAW, dialog::ask::piece_proc as *const () as usize, 8, 0, 32512);
        ours("#32768", 0, menu::popup as *const () as usize, 8, 0, 32512);
        crate::shell::controls();
    });
}

// ---- making a window
pub struct Create { pub ex: u32, pub class: Named, pub text: Vec<u16>, pub style: u32, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub parent: usize, pub menu: usize, pub inst: usize, pub with: usize }
/// CREATESTRUCT, as it is in memory.
#[repr(C)]
pub struct Cs { pub with: usize, pub inst: usize, pub menu: usize, pub parent: usize, pub h: i32, pub w: i32, pub y: i32, pub x: i32, pub style: u32, pub text: *const u16, pub class: *const u16, pub ex: u32 }
pub const DEFAULT: i32 = i32::MIN;

static SAID: Lock<Vec<&str>> = Lock::new(Vec::new());
static OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether a kind of window was missing, and nothing was ever seen of the program.
pub fn unseen() -> bool { !OPENED.load(std::sync::atomic::Ordering::SeqCst) && !SAID.lock().is_empty() }
/// Windows' own kinds of window that aren't here yet: said by name, as a function would be. Most programs end without a word when they don't get one.
fn not_yet(n: &Named) {
    const ALL: &[&str] = &["SysListView32", "SysHeader32", "SysTabControl32", "ToolbarWindow32", "ComboBoxEx32", "SysDateTimePick32", "SysMonthCal32", "SysAnimate32", "SysIPAddress32", "SysPager", "NativeFontCtl", "SysLink", "msctls_hotkey32", "MDIClient"];
    let Named::Text(t) = n else { return };
    if let Some(k) = ALL.iter().find(|k| k.eq_ignore_ascii_case(t)) { let mut s = SAID.lock(); if !s.contains(k) { s.push(k); eprintln!("The program asked for something our runner doesn't have yet: {k} (a kind of window)"); } }
}

pub unsafe fn create(mut c: Create) -> usize {
    let Some(class) = class_named(&c.class, c.inst) else { not_yet(&c.class); set_error(1407); return 0 };
    let child = c.style & (WS_CHILD | WS_POPUP) == WS_CHILD;
    if child && !w(c.parent, |_| ()).is_some() { set_error(if c.parent == 0 { 1406 } else { 1400 }); return 0 }
    // (a box to type in or a list with a thin line gets the same one as with a deep edge)
    if class.ours && child && (rich::is(&class.name) || matches!(class.name.as_str(), "Edit" | "ListBox")) && c.style & WS_BORDER != 0 { c.style &= !WS_BORDER; c.ex |= WS_EX_CLIENTEDGE; }
    // (and a field with a list draws its line itself)
    if class.ours && class.name == "ComboBox" { c.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); }
    let (sw, sh) = look::screen();
    if c.style & WS_CAPTION == WS_CAPTION || c.style & (WS_CHILD | WS_POPUP) == 0 { c.style |= WS_CLIPSIBLINGS; }
    if c.style & (WS_CHILD | WS_POPUP) == 0 { c.style |= WS_CAPTION; }
    if c.w == DEFAULT { (c.w, c.h) = if child { (0, 0) } else { ((sw * 3 / 5).max(400), (sh * 3 / 5).max(300)) }; }
    if c.h == DEFAULT { c.h = sh * 3 / 5; }
    if c.x == DEFAULT { (c.x, c.y) = if child { (0, 0) } else { us(|u| { u.place = (u.place + 1) % 8; (look::scaled(40 + u.place * 24), look::scaled(20 + u.place * 24)) }) }; }
    if c.y == DEFAULT { c.y = 0; }
    let owner = if child || c.parent == 0 || c.parent == DESKTOP { 0 } else { top_of(c.parent) };
    let menu = if !child && c.menu == 0 && class.menu != Named::None { menu::load(class.inst, &class.menu) } else { c.menu };
    let r = Rect::new(c.x, c.y, c.x + c.w.max(0), c.y + c.h.max(0));
    let style = c.style & !WS_VISIBLE;
    let own = peers::number();
    let h = us(|u| {
        // (the upper half says which program it is, see peers.rs; after sixteen thousand windows the numbers of ones that are gone are used again)
        u.next = (u.next & 0xffff).max(0x10);
        loop { u.next = if u.next >= 0xfffc { 0x14 } else { u.next + 4 }; if !u.wins.contains_key(&(own << 16 | u.next)) { break } }
        let h = own << 16 | u.next;
        u.wins.insert(h, Win { class: class.clone(), thread: me(), proc: class.proc, wide: class.wide, parent: if child { c.parent } else { 0 }, owner, kids: Vec::new(), rect: r, inner: Rect::size(r.w(), r.h()), style, ex: c.ex, id: menu, text: Vec::new(), user: 0, extra: vec![0; class.extra + 8], inst: c.inst, icon: [0; 2], props: Vec::new(), bars: [Bar { max: 100, ..Bar::default() }; 2], stale: Vec::new(), erase: true, frame: true, mute: false, shape: None, top: None, cap: 0, open: false, popup: false, normal: r, first: true, last_focus: 0, dying: false, result: 0, help: 0 });
        if child { if let Some(p) = u.wins.get_mut(&c.parent) { p.kids.push(h); } } else { u.tops.insert(0, h); }
        h
    });
    c.text.push(0);
    let mut name = match &c.class { Named::Id(_) | Named::None => w(h, |w| self::w16(&w.class.name)).unwrap_or_default(), Named::Text(t) => w16(t) };
    name.push(0);
    let cs = Cs { with: c.with, inst: c.inst, menu, parent: c.parent, h: c.h, w: c.w, y: c.y, x: c.x, style: c.style, text: c.text.as_ptr(), class: name.as_ptr(), ex: c.ex };
    if !msg::hook_create(h, &cs) { destroy(h, false); return 0 }
    if !child && c.style & WS_THICKFRAME != 0 { let m = limits(h); let (cw, ch) = (r.w().clamp(m[6], m[8].max(m[6])), r.h().clamp(m[7], m[9].max(m[7]))); if (cw, ch) != (r.w(), r.h()) && c.style & WS_MAXIMIZE == 0 { w(h, |w| { w.rect = Rect::new(r.l, r.t, r.l + cw, r.t + ch); w.normal = w.rect; }); } }
    if msg::send(h, WM_NCCREATE, 0, &cs as *const Cs as isize) == 0 { if exists(h) { destroy(h, false); } return 0 }
    if !exists(h) { return 0 }
    measure(h);
    if !child { us(|u| if let Some(w) = u.wins.get_mut(&h) { w.top = Some(Top::new(h, w.thread, w.rect.w(), w.rect.h() - w.cap)); }); layer::changed(h); }
    if msg::send(h, WM_CREATE, 0, &cs as *const Cs as isize) == -1 { if exists(h) { destroy(h, true); } return 0 }
    if !exists(h) { return 0 }
    // (one of the desktop's hears how big it is when it's first shown: many keep what they need for that only after this)
    if child {
        let s = size_of(h, false);
        msg::send(h, WM_SIZE, 0, pack(s.r, s.b));
        let p = w(h, |w| Point { x: w.rect.l + w.inner.l, y: w.rect.t + w.inner.t }).unwrap_or_default();
        msg::send(h, WM_MOVE, 0, pack(p.x, p.y));
    }
    if child && c.ex & WS_EX_NOPARENTNOTIFY == 0 { msg::send(c.parent, WM_PARENTNOTIFY, WM_CREATE as usize | (menu & 0xffff) << 16, h as isize); }
    if c.style & WS_VISIBLE != 0 { show(h, if c.style & WS_MAXIMIZE != 0 { 3 } else if c.style & WS_MINIMIZE != 0 { 2 } else if child || c.ex & WS_EX_NOACTIVATE != 0 { 8 } else { 5 }); }
    if exists(h) { h } else { 0 }
}
fn w16(t: &str) -> Vec<u16> { crate::win::w(t) }
fn no_desktop() -> ! { eprintln!("There's no desktop here to show its windows on."); run::end(1) }
pub fn exists(h: usize) -> bool { us(|u| u.wins.get(&h).is_some_and(|w| !w.dying)) }
pub fn pack(x: i32, y: i32) -> isize { ((y as u32 & 0xffff) << 16 | x as u32 & 0xffff) as i32 as isize }
pub fn unpack(l: isize) -> Point { Point { x: l as i16 as i32, y: (l >> 16) as i16 as i32 } }

/// Asks the window where in it its client area is, and settles whether the desktop or the program draws its frame.
pub unsafe fn measure(h: usize) {
    let (r, child) = (us(|u| u.wins.get(&h).map(|w| w.rect)).unwrap_or_default(), w(h, |w| w.child()).unwrap_or(true));
    w(h, |w| w.cap = 0);
    // (one rectangle when nothing moves; what it changes it to is its client area)
    let mut p = [r, r, r, Rect::default(), Rect::default()];
    msg::send(h, WM_NCCALCSIZE, 0, p.as_mut_ptr() as isize);
    let i = Rect::new(p[0].l - r.l, p[0].t - r.t, p[0].r - r.l, p[0].b - r.t);
    w(h, |w| { w.inner = Rect::new(i.l, i.t, i.r.max(i.l), i.b.max(i.t)); w.cap = if !child && w.style & WS_CAPTION == WS_CAPTION && i.t >= look::title() { look::title() } else { 0 }; });
}
/// MINMAXINFO: five points, of which the 4th (6, 7) is the least it can be and the 5th (8, 9) the most.
pub unsafe fn limits(h: usize) -> [i32; 10] {
    let (sw, sh) = look::screen();
    let wa = look::work();
    let mut m = [0, 0, wa.w(), wa.h(), 0, 0, look::scaled(120), look::title(), sw.max(wa.w()) * 4, sh * 4];
    msg::send(h, WM_GETMINMAXINFO, 0, m.as_mut_ptr() as isize);
    m
}

pub unsafe fn destroy(h: usize, told: bool) -> bool {
    if !exists(h) { set_error(1400); return false }
    let child = w(h, |w| w.child()).unwrap_or(true);
    if told { msg::hook_destroy(h); if exists(h) { show(h, 0); } }
    let owned: Vec<usize> = us(|u| u.wins.iter().filter(|(_, w)| w.owner == h).map(|x| *x.0).collect());
    for o in owned { destroy(o, true); }
    if child { let (p, ex, id) = w(h, |w| (w.parent, w.ex, w.id)).unwrap_or_default(); if told && ex & WS_EX_NOPARENTNOTIFY == 0 && exists(p) { msg::send(p, WM_PARENTNOTIFY, WM_DESTROY as usize | (id & 0xffff) << 16, h as isize); } }
    if told { end_tree(h); } else { gone(h); }
    true
}
unsafe fn end_tree(h: usize) {
    if w(h, |w| std::mem::replace(&mut w.dying, true)).unwrap_or(true) { return }
    msg::send(h, WM_DESTROY, 0, 0);
    for k in w(h, |w| w.kids.clone()).unwrap_or_default() { end_tree(k); }
    msg::send(h, WM_NCDESTROY, 0, 0);
    gone(h);
}
fn gone(h: usize) {
    let (menu, top) = us(|u| {
        let Some(w) = u.wins.remove(&h) else { return (0, false) };
        u.tops.retain(|x| *x != h);
        if let Some(p) = u.wins.get_mut(&w.parent) { p.kids.retain(|x| *x != h); }
        for x in [&mut u.focus, &mut u.active, &mut u.capture] { if *x == h { *x = 0; } }
        (if w.child() { 0 } else { w.id }, w.top.is_some())
    });
    if top { desk::tell(Do::Close(h)); }
    if menu != 0 { menu::destroy(menu); }
    layer::gone(h);
    tray::window_gone(h);
    gdi::window_gone(h);
    msg::window_gone(h);
}

// ---- moving, showing
/// Puts a window somewhere, as SetWindowPos does.
pub unsafe fn place(h: usize, after: usize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> bool {
    if !exists(h) { set_error(1400); return false }
    #[repr(C)]
    struct Pos { h: usize, after: usize, x: i32, y: i32, cx: i32, cy: i32, flags: u32 }
    let was = us(|u| u.wins[&h].rect);
    let mut p = Pos { h, after, x: if flags & SWP_NOMOVE != 0 { was.l } else { x }, y: if flags & SWP_NOMOVE != 0 { was.t } else { y }, cx: if flags & SWP_NOSIZE != 0 { was.w() } else { cx.max(0) }, cy: if flags & SWP_NOSIZE != 0 { was.h() } else { cy.max(0) }, flags };
    if flags & 0x400 == 0 { msg::send(h, WM_WINDOWPOSCHANGING, 0, &mut p as *mut Pos as isize); }
    if !exists(h) { return false }
    let mut r = Rect::new(p.x, p.y, p.x + p.cx.max(0), p.y + p.cy.max(0));
    if p.flags & SWP_NOMOVE != 0 { r = r.moved(was.l - r.l, was.t - r.t); }
    if p.flags & SWP_NOSIZE != 0 { r.r = r.l + was.w(); r.b = r.t + was.h(); }
    let (child, sized, moved) = (w(h, |w| w.child()).unwrap_or(true), r.w() != was.w() || r.h() != was.h(), r.l != was.l || r.t != was.t);
    if p.flags & SWP_NOZORDER == 0 { order(h, p.after); }
    let visible = seen(h);
    let parent = w(h, |w| w.parent).unwrap_or(0);
    if child && visible && (sized || moved || p.flags & SWP_HIDEWINDOW != 0) { paint::spoil(parent, Some(&[was]), true); }
    w(h, |w| { w.rect = r; if w.style & (WS_MAXIMIZE | WS_MINIMIZE) == 0 { w.normal = r; } });
    if sized || p.flags & SWP_FRAMECHANGED != 0 {
        measure(h);
        us(|u| if let Some(w) = u.wins.get_mut(&h) { if let Some(t) = &w.top { t.resize(w.rect.w(), w.rect.h() - w.cap); } });
        if visible || w(h, |w| w.is(WS_VISIBLE)).unwrap_or(false) { paint::spoil(h, None, true); w(h, |w| w.frame = true); }
        if !child { limits_told(h); let f = w(h, |w| w.cap > 0).unwrap_or(false); if p.flags & SWP_FRAMECHANGED != 0 { desk::tell(Do::Framed(h, f)); } }
    } else if child && moved && visible { paint::spoil(h, None, true); w(h, |w| w.frame = true); }
    if p.flags & SWP_NOZORDER == 0 && child && visible { paint::spoil(h, None, true); w(h, |w| w.frame = true); }
    if !child && (sized || moved) && w(h, |w| w.is(WS_VISIBLE) && (w.popup || !w.open)).unwrap_or(false) { open(h); }
    if p.flags & SWP_SHOWWINDOW != 0 { reveal(h); }
    if p.flags & SWP_HIDEWINDOW != 0 { conceal(h); }
    if p.flags & SWP_NOACTIVATE == 0 && !child && p.flags & SWP_HIDEWINDOW == 0 && seen(h) { input::activate(h, false); }
    (p.x, p.y, p.cx, p.cy) = (r.l, r.t, r.w(), r.h());
    if !sized { p.flags |= SWP_NOSIZE; }
    if !moved { p.flags |= SWP_NOMOVE; }
    if sized || moved || p.flags & (SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_HIDEWINDOW) != 0 || p.flags & SWP_NOZORDER == 0 { msg::send(h, WM_WINDOWPOSCHANGED, 0, &mut p as *mut Pos as isize); }
    true
}
fn order(h: usize, after: usize) {
    us(|u| {
        let Some(w) = u.wins.get(&h) else { return };
        let (child, parent) = (w.child(), w.parent);
        let list = if child { match u.wins.get_mut(&parent) { Some(p) => &mut p.kids, None => return } } else { &mut u.tops };
        list.retain(|x| *x != h);
        let at = match after as isize { 0 | -1 | -2 => 0, 1 => list.len(), _ => list.iter().position(|x| *x == after).map_or(0, |i| i + 1) };
        list.insert(at, h);
    })
}
fn limits_told(h: usize) {
    let Some((thick, r, cap, open)) = w(h, |w| (w.is(WS_THICKFRAME), w.rect, w.cap, w.open && !w.popup)) else { return };
    if !open { return }
    let (a, b) = if thick { let m = unsafe { limits(h) }; ((m[6], (m[7] - cap).max(1)), (0, 0)) } else { ((r.w(), r.h() - cap), (r.w(), r.h() - cap)) };
    desk::tell(Do::Limits(h, a, b));
}

/// Puts a window that's visible on the desktop.
fn open(h: usize) {
    if !desk::there() { no_desktop() }
    res::icon_changed(h);
    let (sw, sh) = look::screen();
    let Some((top, kind)) = us(|u| {
        let w = u.wins.get(&h)?;
        let top = w.top.clone()?;
        // (one without any size is only there to own others, as Delphi's programs have it: nobody could see it. It's opened when it gets one)
        if w.rect.w() <= 0 || w.rect.h() - w.cap <= 0 { return None }
        let framed = w.cap > 0;
        // A window without a title bar that belongs to another is a menu, a list or a tip: it hangs on that one.
        let on = Some(w.owner).filter(|o| u.wins.get(o).is_some_and(|w| w.open)).or_else(|| Some(u.active).filter(|a| *a != h && u.wins.get(a).is_some_and(|w| w.open))).or_else(|| u.tops.iter().copied().find(|t| *t != h && u.wins[t].open));
        let popup = !framed && w.style & WS_CAPTION != WS_CAPTION && w.style & WS_THICKFRAME == 0 && w.ex & WS_EX_APPWINDOW == 0 && on.is_some() && (w.owner != 0 || w.ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 || w.class.ours);
        let kind = if popup {
            let p = &u.wins[&on?];
            desk::Kind::Popup { parent: on?, x: w.rect.l - p.rect.l, y: w.rect.t - p.rect.t - p.cap }
        } else {
            let fixed = (w.rect.w(), w.rect.h() - w.cap);
            let thick = w.is(WS_THICKFRAME);
            let owner = w.owner;
            // (one without a frame that covers the screen means to be the whole screen)
            let full = !framed && w.rect.w() >= sw && w.rect.h() >= sh;
            desk::Kind::Window { title: String::from_utf16_lossy(&w.text), parent: owner, least: if thick || full { (0, 0) } else { fixed }, most: if thick || full { (0, 0) } else { fixed }, framed, big: w.is(WS_MAXIMIZE), full }
        };
        let w = u.wins.get_mut(&h)?;
        w.open = true;
        w.popup = popup;
        Some((top, kind))
    }) else { return };
    OPENED.store(true, std::sync::atomic::Ordering::SeqCst);
    desk::tell(Do::Open(top, kind));
    desk::stirred();
    limits_told(h);
}
unsafe fn reveal(h: usize) {
    if w(h, |w| { let was = w.is(WS_VISIBLE); w.style |= WS_VISIBLE; was }).unwrap_or(true) { return }
    w(h, |w| (w.frame, w.mute) = (true, false));
    paint::spoil(h, None, true);
    if w(h, |w| !w.child()).unwrap_or(false) { open(h); }
}
unsafe fn conceal(h: usize) {
    if !w(h, |w| { let was = w.is(WS_VISIBLE); w.style &= !WS_VISIBLE; was }).unwrap_or(false) { return }
    let (child, parent, r) = w(h, |w| { w.open = false; (w.child(), w.parent, w.rect) }).unwrap_or_default();
    if child { paint::spoil(parent, Some(&[r]), true); } else { desk::tell(Do::Close(h)); }
}
/// ShowWindow. Gives whether it was visible.
pub unsafe fn show(h: usize, how: i32) -> bool {
    let Some((was, child, style)) = w(h, |w| (w.is(WS_VISIBLE), w.child(), w.style)) else { set_error(1400); return false };
    if how == 0 {
        if !was { return false }
        msg::send(h, WM_SHOWWINDOW, 0, 0);
        let focus = us(|u| u.focus);
        let in_it = us(|u| { let mut all = Vec::new(); u.tree(h, &mut all); all.contains(&focus) });
        if !child && us(|u| u.active) == h { input::next_active(h); }
        conceal(h);
        if child && in_it { input::focus(w(h, |w| w.parent).unwrap_or(0)); }
        if exists(h) { msg::send(h, WM_WINDOWPOSCHANGED, 0, [h, 0, 0, 0, (SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) as usize].as_ptr() as isize); }
        return was
    }
    if how == 2 || how == 6 || how == 7 { if was { desk::tell(Do::Small(h)); } else { w(h, |w| w.style |= WS_MINIMIZE); reveal(h); desk::tell(Do::Small(h)); w(h, |w| w.style &= !WS_MINIMIZE); } return was }
    // (one that wasn't to be drawn for a while is, from the moment it's shown: Windows has one switch for both)
    if w(h, |w| std::mem::take(&mut w.mute)).unwrap_or(false) { paint::spoil(h, None, true); }
    let big = how == 3;
    if !child && big != (style & WS_MAXIMIZE != 0) && (big || matches!(how, 1 | 9)) {
        w(h, |w| if big { w.style |= WS_MAXIMIZE } else { w.style &= !WS_MAXIMIZE });
        if was { desk::tell(Do::Big(h, big)); } else if !big { let n = w(h, |w| w.normal).unwrap_or_default(); place(h, 0, n.l, n.t, n.w(), n.h(), SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    if !was {
        msg::send(h, WM_SHOWWINDOW, 1, 0);
        if !exists(h) { return was }
        reveal(h);
        msg::send(h, WM_WINDOWPOSCHANGED, 0, [h, 0, 0, 0, (SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER) as usize].as_ptr() as isize);
    }
    if !child && !matches!(how, 4 | 8) { input::activate(h, false); }
    if !was && !child && exists(h) && w(h, |w| std::mem::replace(&mut w.first, false)).unwrap_or(false) { let s = size_of(h, false); msg::send(h, WM_SIZE, if big { 2 } else { 0 }, pack(s.r, s.b)); let o = origin(h); msg::send(h, WM_MOVE, 0, pack(o.x, o.y)); }
    was
}

/// The desktop said how big it is now.
pub unsafe fn sized(h: usize, cw: i32, ch: i32, serial: u32, states: u32) {
    let Some((cap, r, style)) = w(h, |w| (w.cap, w.rect, w.style)) else { return };
    let big = states & (1 << 1 | 1 << 2) != 0;
    let (was_big, normal) = (style & WS_MAXIMIZE != 0, w(h, |w| w.normal).unwrap_or_default());
    w(h, |w| if big { w.style |= WS_MAXIMIZE } else { w.style &= !WS_MAXIMIZE });
    if cw == 0 { if was_big != big && !big && (normal.w(), normal.h()) != (r.w(), r.h()) { place(h, 0, normal.l, normal.t, normal.w(), normal.h(), SWP_NOZORDER | SWP_NOACTIVATE); } return }
    let keep = normal;
    let (x, y) = if big { (0, 0) } else if was_big { (normal.l, normal.t) } else { (r.l, r.t) };
    place(h, 0, x, y, cw, ch + cap, SWP_NOZORDER | SWP_NOACTIVATE);
    if big { w(h, |w| w.normal = keep); }
    if let Some(t) = w(h, |w| w.top.clone()).flatten() { t.agreed(serial); }
    // (drawn in the same breath, so it never shows half done)
    paint::update(h);
}

pub fn title_changed(h: usize) { if let Some(t) = w(h, |w| (w.open && !w.popup).then(|| String::from_utf16_lossy(&w.text))).flatten() { desk::tell(Do::Title(h, t)); } }

/// Every function here, by name.
pub fn find(name: &str) -> Option<usize> { misc::lookup(name).or_else(|| toolbar::find(name)).or_else(|| updown::find(name)).or_else(|| hold::find(name)).or_else(|| raw::find(name)).or_else(|| convert::find(name)).or_else(|| msg::find(name)).or_else(|| paint::find(name)).or_else(|| input::find(name)).or_else(|| dialog::find(name)).or_else(|| dialog::props::find(name)).or_else(|| dialog::ask::find(name)).or_else(|| crate::gdi::paper::find(name)).or_else(|| menu::find(name)).or_else(|| res::find(name)).or_else(|| scroll::find(name)).or_else(|| clip::find(name)).or_else(|| combo::find(name)).or_else(|| images::find(name)).or_else(|| drop::find(name)).or_else(|| layer::find(name)).or_else(|| tray::find(name)) }
pub fn sig(name: &str) -> Option<crate::win::Sig> { misc::sig(name).or_else(|| toolbar::sig(name)).or_else(|| updown::sig(name)).or_else(|| hold::sig(name)).or_else(|| raw::sig(name)).or_else(|| convert::sig(name)).or_else(|| msg::sig(name)).or_else(|| paint::sig(name)).or_else(|| input::sig(name)).or_else(|| dialog::sig(name)).or_else(|| dialog::props::sig(name)).or_else(|| dialog::ask::sig(name)).or_else(|| crate::gdi::paper::sig(name)).or_else(|| menu::sig(name)).or_else(|| res::sig(name)).or_else(|| scroll::sig(name)).or_else(|| clip::sig(name)).or_else(|| combo::sig(name)).or_else(|| images::sig(name)).or_else(|| drop::sig(name)).or_else(|| layer::sig(name)).or_else(|| tray::sig(name)) }
