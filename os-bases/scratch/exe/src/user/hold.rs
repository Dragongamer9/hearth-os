//! Holding the mouse: ClipCursor, SetCursorPos, and games that want its movement and not its place. Nobody may move the mouse of a Wayland desktop, but a
//! window may ask to keep it in a part of itself or to have it stand still, and is then told how far it went, without end. Where it is, as the program
//! knows it, is ours to count as long as it stands still.

use super::{desk::{self, Do, Want}, input, msg::{self, Raw}, raw, us, w, Lock};
use crate::{gdi::region::{Point, Rect}, win::*};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Now { Free, Still(usize), In(usize, Rect) }
/// `put`: a program that hides the mouse also puts it somewhere (the old way to hear how far it went: back to the middle each time). `direct`: who has it
/// through DirectInput, and whether nobody else may. `hid`: it's hidden because of one of those.
struct Hold { clip: Option<Rect>, put: bool, direct: Vec<(usize, bool)>, now: Now, hid: bool }
static H: Lock<Hold> = Lock::new(Hold { clip: None, put: false, direct: Vec::new(), now: Now::Free, hid: false });

/// The inside of a window of the desktop's, on the screen.
fn inside(h: usize) -> Option<Rect> { w(h, |w| (w.open && !w.popup).then(|| Rect::new(w.rect.l, w.rect.t + w.cap, w.rect.r, w.rect.b))).flatten().filter(|r| !r.empty()) }
fn front() -> Option<(usize, Rect)> { let h = us(|u| u.active); inside(h).map(|r| (h, r)) }
fn into(p: Point, r: &Rect) -> Point { Point { x: p.x.clamp(r.l, r.r.max(r.l + 1) - 1), y: p.y.clamp(r.t, r.b.max(r.t + 1) - 1) } }

/// What's asked for, out of everything a program did. Hidden and wanted for something: it stands still. Seen: it only stays inside.
fn meant(h: &Hold, front: Option<(usize, Rect)>, hidden: bool, raw: bool) -> Now {
    let Some((top, r)) = front else { return Now::Free };
    let dot = h.clip.is_some_and(|c| c.w() <= 1 && c.h() <= 1);
    if dot || h.direct.iter().any(|d| d.1) || (hidden && (h.clip.is_some() || h.put || raw || !h.direct.is_empty())) { return Now::Still(top) }
    match h.clip.map(|c| c.and(&r)) { Some(c) if !c.empty() => Now::In(top, c), _ => Now::Free }
}
/// Looks again at what's meant, and tells the desktop when that's something else than before.
pub fn settle() {
    if !desk::holds() { return }
    let (front, hidden, raw, at) = (front(), input::hidden(), raw::wants(raw::MOUSE).is_some(), input::cursor());
    let (was, now, hid, hide) = {
        let mut h = H.lock();
        if !hidden { h.put = false; }
        let now = meant(&h, front, hidden, raw);
        let hide = matches!(now, Now::Still(_)) && h.direct.iter().any(|d| d.1);
        (std::mem::replace(&mut h.now, now), now, std::mem::replace(&mut h.hid, hide), hide)
    };
    if hid != hide { input::show_cursor(hide); }
    if was == now { return }
    let tell = |h: usize, p: Point, w: Want| if let Some(r) = inside(h) { desk::tell(Do::Hold(h, (p.x - r.l, p.y - r.t), w)); };
    match (was, now) { (Now::Still(a) | Now::In(a, _), Now::Free) => tell(a, at, Want::Free), (Now::Still(a) | Now::In(a, _), Now::Still(b) | Now::In(b, _)) if a != b => tell(a, at, Want::Free), _ => {} }
    match now {
        Now::Still(h) => tell(h, at, Want::Still),
        Now::In(h, c) => {
            // (it's brought inside first: from outside it would only be kept out)
            let p = into(at, &c);
            if p != at { input::place(p); tell(h, p, Want::There); msg::raw(h, Raw::By(0, 0)); }
            if let Some(r) = inside(h) { tell(h, p, Want::In(c.moved(-r.l, -r.t))); }
        }
        Now::Free => {}
    }
}
/// Where it may be while it stands still for the desktop: in what the program said, or in its window.
pub fn within(h: usize, p: Point) -> Point { let c = H.lock().clip; let r = inside(h).unwrap_or_default(); into(p, &c.unwrap_or(r)) }
/// Another window is in front: nothing holds any more, as on Windows. A program that wants it back asks again when it's in front.
pub fn lost() { { let mut h = H.lock(); h.clip = None; h.put = false; } settle(); }
pub fn direct(who: usize, alone: Option<bool>) { { let mut h = H.lock(); h.direct.retain(|d| d.0 != who); if let Some(a) = alone { h.direct.push((who, a)); } } settle(); }

win! {
    fn ClipCursor(r: *const Rect) -> i32 {
        let whole = desk::whole();
        let c = if r.is_null() { None } else { let r = *r; if r.r < r.l || r.b < r.t { set_error(err::PARAMETER); return 0 } Some(if r.w() == 0 || r.h() == 0 { Rect::new(r.l, r.t, r.r.max(r.l + 1), r.b.max(r.t + 1)) } else { r.and(&whole) }).filter(|c| *c != whole && !c.empty()) };
        if c.is_some() && !desk::holds() { set_error(err::DENIED); return 0 }
        H.lock().clip = c;
        settle();
        1
    }
    fn GetClipCursor(r: *mut Rect) -> i32 { let c = H.lock().clip; *r = c.unwrap_or_else(desk::whole); 1 }
    fn SetCursorPos(x: i32, y: i32) -> i32 {
        // (only the one in front may, and only inside itself)
        let (Some((top, r)), true) = (front(), desk::holds()) else { set_error(err::DENIED); return 0 };
        let c = H.lock().clip;
        let p = into(Point { x, y }, &c.unwrap_or_else(desk::whole));
        let was = input::place(p);
        if input::hidden() { H.lock().put = true; settle(); } else if p != was {
            let now = H.lock().now;
            desk::tell(Do::Hold(top, { let p = into(p, &r); (p.x - r.l, p.y - r.t) }, Want::There));
            if let Now::In(h, c) = now { desk::tell(Do::Hold(h, (0, 0), Want::In(c.moved(-r.l, -r.t)))); }
        }
        if p != was { msg::raw(top, Raw::By(0, 0)); }
        1
    }
    fn SetPhysicalCursorPos(x: i32, y: i32) -> i32 { SetCursorPos(x, y) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_games_do_is_understood() {
        let r = Rect::new(100, 100, 500, 400);
        let h = |clip, put, direct: &[(usize, bool)]| Hold { clip, put, direct: direct.to_vec(), now: Now::Free, hid: false };
        let m = |h: &Hold, hidden, raw| meant(h, Some((7, r)), hidden, raw);
        // a game with a cursor that stays in its window; one that looks around; the old way; raw input alone; DirectInput, shared and alone
        assert_eq!(m(&h(Some(Rect::new(0, 0, 300, 900)), false, &[]), false, true), Now::In(7, Rect::new(100, 100, 300, 400)));
        assert_eq!(m(&h(Some(r), false, &[]), true, false), Now::Still(7));
        assert_eq!((m(&h(None, true, &[]), true, false), m(&h(None, false, &[]), true, true), m(&h(None, false, &[]), false, true)), (Now::Still(7), Now::Still(7), Now::Free));
        assert_eq!((m(&h(None, false, &[(1, false)]), false, false), m(&h(None, false, &[(1, false)]), true, false), m(&h(None, false, &[(1, true)]), false, false)), (Now::Free, Now::Still(7), Now::Still(7)));
        // a writing program hides it while one types: that's nothing. And nobody holds it from behind.
        assert_eq!((m(&h(None, false, &[]), true, false), meant(&h(Some(r), true, &[(1, true)]), None, true, true)), (Now::Free, Now::Free));
        assert_eq!((into(Point { x: 900, y: -5 }, &r), into(Point { x: 200, y: 300 }, &r)), (Point { x: 499, y: 100 }, Point { x: 200, y: 300 }));
    }
}
