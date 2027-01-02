//! Little icons beside the clock (Shell_NotifyIcon), as the desktop's own: over D-Bus, the way Linux programs have them (StatusNotifierItem). The menu a
//! program opens at its icon is given to the desktop (com.canonical.dbusmenu), which shows it where and how it shows all of them.

use std::{collections::HashMap, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc, Condvar, Mutex}, time::{Duration, Instant}};

use zbus::{blocking::{connection, Connection, Proxy}, zvariant::{OwnedObjectPath, OwnedValue, StructureBuilder, Value}};

use super::{desk, exists, menu::{self, Told}, msg, n::*, res, w};
use crate::win::*;

const ITEM: &str = "org.kde.StatusNotifierItem";
const AT: &str = "/StatusNotifierItem";
type Dots = Vec<(i32, i32, Vec<u8>)>;

/// What both sides of an icon know: the window it belongs to, the number the program gave it, the message it wants to hear, and how it looks.
#[derive(Default)]
struct About { h: usize, id: u32, call: u32, version: u32, tip: String, dots: Dots, hidden: bool, last: Option<Instant>, note: u32 }
type Shared = Arc<Mutex<About>>;
struct Icon { h: usize, id: u32, with: Shared, line: Option<Connection> }
static ALL: Mutex<Vec<Icon>> = Mutex::new(Vec::new());

/// The program hears what happened at its icon. (from version 4 on where it was, and what, in another order)
fn say(a: &Shared, what: &[u32], x: i32, y: i32) {
    let (h, id, call, version) = { let a = a.lock().unwrap(); (a.h, a.id, a.call, a.version) };
    if call == 0 || !exists(h) { return }
    for m in what {
        if version >= 4 { msg::post(h, call, (x as u32 & 0xffff | (y as u32) << 16) as usize, (m & 0xffff | id << 16) as i32 as isize); } else { msg::post(h, call, id as usize, *m as isize); }
    }
}

struct Item(Shared);
#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, x: i32, y: i32) {
        offer_off();
        let (again, version) = { let mut a = self.0.lock().unwrap(); let again = a.last.take().is_some_and(|t| t.elapsed() < Duration::from_millis(500)); if !again { a.last = Some(Instant::now()); } (again, a.version) };
        say(&self.0, &[if again { WM_LBUTTONDBLCLK } else { WM_LBUTTONDOWN }, WM_LBUTTONUP], x, y);
        if version >= 3 && !again { say(&self.0, &[0x400], x, y); }          // NIN_SELECT
    }
    fn secondary_activate(&self, x: i32, y: i32) { say(&self.0, &[WM_MBUTTONDOWN, WM_MBUTTONUP], x, y); }
    /// (asked for only when there was no menu to be had: the program has heard of it already)
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _by: i32, _way: &str) {}
    #[zbus(property)] fn category(&self) -> &str { "ApplicationStatus" }
    #[zbus(property)] fn id(&self) -> String { desk::app_id() }
    #[zbus(property)] fn title(&self) -> String { let t = self.0.lock().unwrap().tip.lines().next().unwrap_or("").to_string(); if t.is_empty() { res::called() } else { t } }
    #[zbus(property)] fn status(&self) -> &str { "Active" }
    #[zbus(property)] fn window_id(&self) -> i32 { 0 }
    #[zbus(property)] fn icon_name(&self) -> &str { "" }
    #[zbus(property)] fn icon_pixmap(&self) -> Dots { self.0.lock().unwrap().dots.clone() }
    #[zbus(property)] fn overlay_icon_name(&self) -> &str { "" }
    #[zbus(property)] fn attention_icon_name(&self) -> &str { "" }
    #[zbus(property)] fn tool_tip(&self) -> (String, Dots, String, String) { (String::new(), Vec::new(), self.0.lock().unwrap().tip.clone(), String::new()) }
    #[zbus(property)] fn item_is_menu(&self) -> bool { false }
    #[zbus(property)] fn menu(&self) -> OwnedObjectPath { OwnedObjectPath::try_from("/Menu").unwrap() }
}

// ---- its menu: the desktop asks for it, the program is told of the click and opens one, and that one is the answer
/// `wanted`: the desktop waits for one. `lines`: what's shown, each with its number. `picked`: the number that was clicked, or that none will be (0).
#[derive(Default)]
struct Offer { wanted: bool, thread: u32, serial: u32, lines: Vec<Told>, on: bool, picked: Option<i32> }
static OFFER: Mutex<Offer> = Mutex::new(Offer { wanted: false, thread: 0, serial: 0, lines: Vec::new(), on: false, picked: None });
static CAME: Condvar = Condvar::new();

/// The one that's shown is over, if there is one: the program goes on as if nothing was picked.
pub fn offer_off() { let t = { let mut o = OFFER.lock().unwrap(); if !o.on || o.picked.is_some() { return } o.picked = Some(0); o.thread }; msg::nudge(t); }

/// A program opens a menu: when the desktop waits for one it gets it. Gives None when it doesn't, or else what was picked.
pub unsafe fn take(m: usize, owner: usize) -> Option<Option<(usize, usize)>> {
    if !OFFER.lock().unwrap().wanted { return None }
    msg::send(owner, WM_ENTERMENULOOP, 1, 0);
    let mut lines = Vec::new();
    menu::told(m, owner, 0, &mut lines);
    { let mut o = OFFER.lock().unwrap(); *o = Offer { wanted: false, thread: super::me(), serial: o.serial + 1, lines, on: true, picked: None }; }
    CAME.notify_all();
    msg::until(|_| false, &|| !exists(owner) || OFFER.lock().unwrap().picked.is_some());
    let got = { let mut o = OFFER.lock().unwrap(); o.on = false; let p = o.picked.take().unwrap_or(0); o.lines.iter().find(|l| l.id == p && p != 0).map(|l| (l.menu, l.place)) };
    msg::send(owner, WM_EXITMENULOOP, 1, 0);
    Some(got)
}

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
fn said(l: &Told) -> HashMap<String, Value<'static>> {
    let mut p: HashMap<String, Value<'static>> = HashMap::new();
    if l.line { p.insert("type".into(), "separator".into()); return p }
    p.insert("label".into(), label(&l.text).into());
    if l.off { p.insert("enabled".into(), false.into()); }
    if let Some(round) = l.check { p.insert("toggle-type".into(), if round { "radio" } else { "checkmark" }.into()); p.insert("toggle-state".into(), (l.checked as i32).into()); }
    if l.more { p.insert("children-display".into(), "submenu".into()); }
    p
}
/// Windows marks a letter with &, this with _, and both write the sign itself twice. (the keys behind a tab aren't the desktop's business)
fn label(t: &str) -> String {
    let (mut out, mut c) = (String::new(), t.split('\t').next().unwrap_or("").chars().peekable());
    while let Some(x) = c.next() { match x { '&' if c.peek() == Some(&'&') => { c.next(); out.push('&'); } '&' => if c.peek().is_some() { out.push('_') }, '_' => out.push_str("__"), x => out.push(x) } }
    out
}
fn owned(m: HashMap<String, Value<'static>>) -> HashMap<String, OwnedValue> { m.into_iter().filter_map(|(k, v)| Some((k, OwnedValue::try_from(v).ok()?))).collect() }
fn under(all: &[Told], of: i32) -> Vec<OwnedValue> {
    all.iter().filter(|l| l.under == of).filter_map(|l| {
        let kids: Vec<Value<'static>> = under(all, l.id).into_iter().map(Value::from).collect();
        OwnedValue::try_from(Value::from(StructureBuilder::new().add_field(l.id).add_field(said(l)).add_field(kids).build().ok()?)).ok()
    }).collect()
}

struct Shown(Shared);
#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Shown {
    fn about_to_show(&self, id: i32) -> bool {
        if id != 0 { return false }
        offer_off();
        // (the program may still be in the one before: it comes out of it first)
        let mut o = OFFER.lock().unwrap();
        let end = Instant::now() + Duration::from_millis(1500);
        while o.on { let left = end.saturating_duration_since(Instant::now()); if left.is_zero() { break } o = CAME.wait_timeout(o, left.min(Duration::from_millis(20))).unwrap().0; }
        o.wanted = true;
        o.lines = Vec::new();
        let (was, version) = (o.serial, self.0.lock().unwrap().version);
        drop(o);
        say(&self.0, &[WM_RBUTTONDOWN, WM_RBUTTONUP], 0, 0);
        if version >= 3 { say(&self.0, &[WM_CONTEXTMENU], 0, 0); }
        let mut o = OFFER.lock().unwrap();
        // (one that opens no menu but a window of its own, or nothing: then there's none)
        while o.serial == was { let left = end.saturating_duration_since(Instant::now()); if left.is_zero() { break } o = CAME.wait_timeout(o, left).unwrap().0; }
        o.wanted = false;
        true
    }
    fn get_layout(&self, parent: i32, _deep: i32, _names: Vec<String>) -> (u32, Node) {
        let o = OFFER.lock().unwrap();
        let mine = o.lines.iter().find(|l| l.id == parent).map(said).unwrap_or_else(|| HashMap::from([("children-display".to_string(), Value::from("submenu"))]));
        (o.serial, (parent, owned(mine), under(&o.lines, parent)))
    }
    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, HashMap<String, OwnedValue>)> { let o = OFFER.lock().unwrap(); o.lines.iter().filter(|l| ids.is_empty() || ids.contains(&l.id)).map(|l| (l.id, owned(said(l)))).collect() }
    fn event(&self, id: i32, kind: &str, _with: Value<'_>, _when: u32) {
        let t = { let mut o = OFFER.lock().unwrap(); if !o.on || o.picked.is_some() { return } o.picked = Some(match kind { "clicked" => id, "closed" if id == 0 => 0, _ => return }); o.thread };
        msg::nudge(t);
    }
    #[zbus(property)] fn version(&self) -> u32 { 3 }
    #[zbus(property)] fn status(&self) -> &str { "normal" }
    #[zbus(property)] fn text_direction(&self) -> &str { "ltr" }
    #[zbus(property)] fn icon_theme_path(&self) -> Vec<String> { Vec::new() }
}

/// Puts one beside the clock. Nobody there who keeps such icons: the program hears that it didn't work.
fn show(with: &Shared) -> zbus::Result<Connection> {
    static N: AtomicU32 = AtomicU32::new(1);
    let name = format!("{ITEM}-{}-{}", std::process::id(), N.fetch_add(1, SeqCst));
    let c = connection::Builder::session()?.name(name.as_str())?.serve_at(AT, Item(with.clone()))?.serve_at("/Menu", Shown(with.clone()))?.build()?;
    c.call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.kde.StatusNotifierWatcher"), "RegisterStatusNotifierItem", &(name.as_str()))?;
    Ok(c)
}

// ---- what a program says for a moment beside its icon: one of the desktop's own notes
fn note(with: &Shared, head: String, text: String, kind: u32) {
    let with = with.clone();
    std::thread::spawn(move || { let _ = note_now(&with, &head, &text, kind); });
}
fn note_now(with: &Shared, head: &str, text: &str, kind: u32) -> zbus::Result<()> {
    let c = Connection::session()?;
    let p = Proxy::new(&c, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications")?;
    let was = with.lock().unwrap().note;
    if head.is_empty() && text.is_empty() { if was != 0 { p.call_method("CloseNotification", &(was,))?; } return Ok(()) }
    let heard = p.receive_all_signals()?;
    let plain = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let id = desk::app_id();
    let icon = match kind & 15 { 2 => "dialog-warning", 3 => "dialog-error", _ => id.as_str() };
    let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from(id.as_str())), ("suppress-sound", Value::from(kind & 0x10 != 0))]);
    let n: u32 = p.call("Notify", &(res::called(), was, icon, if head.is_empty() { res::called() } else { head.to_string() }, plain, vec!["default", "Open"], hints, -1i32))?;
    with.lock().unwrap().note = n;
    say(with, &[0x402], 0, 0);                                              // NIN_BALLOONSHOW
    for m in heard {
        let (h, body) = (m.header(), m.body());
        match h.member().map(|m| m.as_str()) {
            Some("ActionInvoked") => if body.deserialize::<(u32, String)>().is_ok_and(|b| b.0 == n) { say(with, &[0x405], 0, 0); break },        // NIN_BALLOONUSERCLICK
            Some("NotificationClosed") => if body.deserialize::<(u32, u32)>().is_ok_and(|b| b.0 == n) { say(with, &[0x404], 0, 0); break },       // NIN_BALLOONTIMEOUT
            _ => {}
        }
    }
    let mut a = with.lock().unwrap();
    if a.note == n { a.note = 0; }
    Ok(())
}

/// NOTIFYICONDATA as far as a program of its time fills it in. In one place, because a 32 bit program's is another size.
struct Given { h: usize, id: u32, flags: u32, call: u32, icon: usize, tip: String, state: u32, mask: u32, info: String, head: String, version: u32, kind: u32 }
unsafe fn read(p: *const u8, two: bool) -> Given {
    let d = |o: usize| (p.add(o) as *const u32).read_unaligned();
    let q = |o: usize| (p.add(o) as *const usize).read_unaligned();
    let size = d(0) as usize;
    let z = if two { 2 } else { 1 };
    let old = size < 40 + 128 * z;
    let t = |o: usize, n: usize| { if old && o != 40 { return String::new() } if two { let v: Vec<u16> = (0..n).map(|i| (p.add(o + i * 2) as *const u16).read_unaligned()).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) } else { let v: Vec<u8> = (0..n).map(|i| *p.add(o + i)).take_while(|c| *c != 0).collect(); String::from_utf8_lossy(&v).into_owned() } };
    // (the oldest one ends after a tip of 64 letters; all later ones have the rest. How big it says it is differs for a 32 bit program, and is less)
    let state = 40 + 128 * z;
    let d2 = |o: usize| if old { 0 } else { d(o) };
    let info = state + 8;
    let version = info + 256 * z;
    Given { h: q(8), id: d(16), flags: d(20), call: d(24), icon: q(32), tip: if old { t(40, 64) } else { t(40, 128) }, state: d2(state), mask: d2(state + 4), info: t(info, 256), version: d2(version), head: t(version + 4, 64), kind: d2(version + 4 + 64 * z) }
}
unsafe fn notify(what: u32, p: *const u8, two: bool) -> i32 {
    if p.is_null() { return 0 }
    let g = read(p, two);
    let mut all = ALL.lock().unwrap();
    let at = all.iter().position(|i| i.h == g.h && i.id == g.id);
    let i = match (what, at) {
        (0, None) => { if !exists(g.h) { set_error(1400); return 0 } all.push(Icon { h: g.h, id: g.id, with: Arc::new(Mutex::new(About { h: g.h, id: g.id, ..About::default() })), line: None }); all.len() - 1 }
        (1..=4, Some(i)) => i,
        _ => return 0,
    };
    if what == 2 { let gone = all.remove(i); drop(all); offer_off(); drop(gone); return 1 }
    if what == 3 { return 1 }
    if what == 4 { all[i].with.lock().unwrap().version = g.version; return 1 }
    let (with, mut new) = (all[i].with.clone(), Vec::new());
    {
        let mut a = with.lock().unwrap();
        if g.flags & 1 != 0 { a.call = g.call; }
        if g.flags & 2 != 0 { let d = res::dots(g.icon); if d != a.dots { a.dots = d; new.push("NewIcon"); } }
        if g.flags & 4 != 0 && a.tip != g.tip { a.tip = g.tip; new.extend(["NewToolTip", "NewTitle"]); }
        if g.flags & 8 != 0 && g.mask & 1 != 0 { a.hidden = g.state & 1 != 0; }
    }
    let hidden = with.lock().unwrap().hidden;
    if hidden { all[i].line = None; }
    else if let Some(c) = &all[i].line { for n in new { let _ = c.emit_signal(None::<&str>, AT, ITEM, n, &()); } }
    else { match show(&with) { Ok(c) => all[i].line = Some(c), Err(_) => { if what == 0 { all.remove(i); } set_error(1460); return 0 } } }
    drop(all);
    if g.flags & 0x10 != 0 { note(&with, g.head, g.info, g.kind); }
    1
}
/// A window that's gone takes its icons with it.
pub fn window_gone(h: usize) { let gone: Vec<Icon> = { let Ok(mut all) = ALL.try_lock() else { return }; let (a, b) = std::mem::take(&mut *all).into_iter().partition(|i| i.h == h); *all = b; a }; drop(gone); }

win! {
    fn Shell_NotifyIconW(what: u32, p: *const u8) -> i32 { notify(what, p, true) }
    fn Shell_NotifyIconA(what: u32, p: *const u8) -> i32 { notify(what, p, false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_gives_is_read_old_and_new() {
        let mut b = vec![0u8; 976];
        let put = |b: &mut Vec<u8>, o: usize, v: &[u8]| b[o..o + v.len()].copy_from_slice(v);
        let t = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        put(&mut b, 0, &976u32.to_le_bytes()); put(&mut b, 8, &7u64.to_le_bytes()); put(&mut b, 16, &3u32.to_le_bytes()); put(&mut b, 24, &0x8001u32.to_le_bytes());
        put(&mut b, 40, &t("Tip")); put(&mut b, 296, &1u32.to_le_bytes()); put(&mut b, 300, &1u32.to_le_bytes()); put(&mut b, 304, &t("Done")); put(&mut b, 816, &4u32.to_le_bytes()); put(&mut b, 820, &t("Head")); put(&mut b, 948, &2u32.to_le_bytes());
        let g = unsafe { read(b.as_ptr(), true) };
        assert_eq!((g.h, g.id, g.call, g.tip.as_str(), g.state, g.mask, g.info.as_str(), g.version, g.head.as_str(), g.kind), (7, 3, 0x8001, "Tip", 1, 1, "Done", 4, "Head", 2));
        put(&mut b, 0, &168u32.to_le_bytes());
        let g = unsafe { read(b.as_ptr(), true) };
        assert_eq!((g.tip.as_str(), g.state, g.info.as_str(), g.version), ("Tip", 0, "", 0));
    }

    #[test]
    fn a_menu_as_the_desktop_reads_it() {
        assert_eq!((label("&Open\tCtrl+O"), label("A && B_c"), label("E&xit")), ("_Open".into(), "A & B__c".into(), "E_xit".into()));
        let l = |id, under, text: &str, more| Told { id, under, text: text.into(), more, menu: 1, place: 0, line: false, off: false, check: None, checked: false };
        let all = [l(1, 0, "One", false), l(2, 0, "More", true), l(3, 2, "In it", false)];
        let u = under(&all, 0);
        assert_eq!(u.len(), 2);
        let (id, p, kids): Node = Node::try_from(Value::from(u[1].try_clone().unwrap())).unwrap();
        assert_eq!((id, kids.len(), String::try_from(p["label"].try_clone().unwrap()).unwrap()), (2, 1, "More".to_string()));
    }
}
