//! A month to pick days from (SysMonthCal32), also as many months side by side as there's room for. A click on its name shows the whole year, then ten years,
//! then a hundred. The field for a date (date.rs) opens one below it.

use super::{exists, input, kit::*, look, msg, n::*, paint, us, w, Kept};
use crate::{facts::ui::*, gdi::{draw::Surf, region::{Point, Rect}}, k32::Parts, said::{DAYS, MONTHS}};

// ---- days counted from January 1, 1970
/// The day a date is. (Howard Hinnant's way, which he gave to everybody)
pub fn day_of(y: i32, m: i32, d: i32) -> i64 { let y = y as i64 - (m <= 2) as i64; let era = y.div_euclid(400); let yoe = y - era * 400; let doy = (153 * ((m as i64 + 9) % 12) + 2) / 5 + d as i64 - 1; era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468 }
pub fn date_of(day: i64) -> (i32, i32, i32) { let z = day + 719_468; let era = z.div_euclid(146_097); let doe = z - era * 146_097; let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = (mp + 2) % 12 + 1; ((yoe + era * 400 + (m <= 2) as i64) as i32, m as i32, (doy - (153 * mp + 2) / 5 + 1) as i32) }
/// 0 is Sunday.
pub fn weekday(day: i64) -> i32 { (day + 4).rem_euclid(7) as i32 }
pub fn month_days(y: i32, m: i32) -> i32 { let (b, n) = if m == 12 { (y + 1, 1) } else { (y, m + 1) }; (day_of(b, n, 1) - day_of(y, m, 1)) as i32 }
/// SYSTEMTIME: the year, the month, the day of the week, the day, then the time.
pub fn parts(day: i64) -> Parts { let (y, m, d) = date_of(day); [y as u16, m as u16, weekday(day) as u16, d as u16, 0, 0, 0, 0] }
pub fn good(p: &Parts) -> bool { (1601..=9999).contains(&p[0]) && (1..=12).contains(&p[1]) && p[3] >= 1 && p[3] as i32 <= month_days(p[0] as i32, p[1] as i32) }
pub fn of_parts(p: &Parts) -> i64 { day_of(p[0] as i32, p[1] as i32, p[3] as i32) }
pub fn today() -> i64 { let mut p: Parts = [0; 8]; unsafe { crate::k32::GetLocalTime(&mut p); } of_parts(&p) }
/// The number of a week, as most of the world counts it when weeks begin on Monday: the first one has the year's first Thursday. In America the first
/// one has January 1.
fn week_of(day: i64, first: i32) -> i32 { if first == 0 { let t = day - (weekday(day) as i64 + 6) % 7 + 3; let y = date_of(t).0; ((t - day_of(y, 1, 1)) / 7 + 1) as i32 } else { let y = date_of(day).0; let b = day_of(y, 1, 1); ((day - b + ((weekday(b) as i64 + 6 - first as i64).rem_euclid(7))) / 7 + 1) as i32 } }

/// `at`: the first month that's shown, counted from the year 0. `view`: 0 days, 1 months, 2 years, 3 ten years. `first`: the day a week begins with (0 is
/// Monday). `bold`: days that stand out, for each month that's shown. `of`: the field it hangs on. `held`: the day where pulling over several began.
struct Month { at: i32, view: u32, sel: (i64, i64), today: i64, own_today: bool, least: Option<i64>, most: Option<i64>, max: i32, first: i32, font: usize, bold: Vec<u32>, hot: Spot, held: Option<i64>, step: i32, colors: [u32; 6], of: usize, keys: bool }
static ALL: Kept<Month> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Month) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
pub fn belongs_to(h: usize, of: usize) { get(h, |t| t.of = of); }

/// What's somewhere: a day, a place of the wider views, or one of the other things.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Spot { #[default] Nothing, Before, After, Name(i32), Day(i64, u8), Cell(i32), Today, WeekDay(i32), Week(i64) }

/// How big everything is: a day, the line with the month's name, the one with the days' names, the numbers of the weeks, the line at the bottom.
#[derive(Clone, Copy, Default)]
struct Sizes { cx: i32, cy: i32, name: i32, days: i32, weeks: i32, foot: i32, pad: i32 }
impl Sizes {
    fn of(h: usize) -> Sizes { let (s, f) = (style(h), font_of(get(h, |t| t.font))); let n = f.height(); let cx = (f.width(&crate::win::w("00")) + look::scaled(14)).max(f.width(&crate::win::w("Wed")) + look::scaled(8)); Sizes { cx, cy: n + look::scaled(10), name: n + look::scaled(18), days: n + look::scaled(8), weeks: if s & MCS_WEEKNUMBERS != 0 { cx } else { 0 }, foot: if s & MCS_NOTODAY != 0 { 0 } else { n + look::scaled(14) }, pad: look::scaled(8) } }
    fn one(&self) -> (i32, i32) { (self.cx * 7 + self.weeks + 2 * self.pad, self.name + self.days + self.cy * 6 + self.pad) }
}
/// Each month that's shown: where it is.
fn months(h: usize) -> Vec<Rect> {
    let (z, r) = (Sizes::of(h), super::size_of(h, false));
    let (x, y) = z.one();
    let (a, b) = ((r.w() / x).clamp(1, 12), ((r.h() - z.foot) / y).clamp(1, 12));
    let (left, top) = ((r.w() - a * x).max(0) / 2, 0);
    (0..(a * b).min(12)).map(|i| Rect::new(left + i % a * x, top + i / a * y, left + i % a * x + x, top + i / a * y + y)).collect()
}
fn year_month(at: i32) -> (i32, i32) { (at.div_euclid(12), at.rem_euclid(12) + 1) }
/// The day in the first square of a month.
fn first_square(at: i32, first: i32) -> i64 { let (y, m) = year_month(at); let b = day_of(y, m, 1); let off = (weekday(b) + 6 - first).rem_euclid(7); b - off as i64 }
/// The places of the wider views: 12 months, or a year or ten years before the ten there are, and one after.
fn cell_name(at: i32, view: u32, i: i32) -> (String, bool) {
    let y = at.div_euclid(12);
    match view { 1 => (MONTHS[i as usize % 12][..3].into(), true), 2 => { let b = y.div_euclid(10) * 10 - 1 + i; (b.to_string(), (1..11).contains(&i)) } _ => { let b = y.div_euclid(100) * 100 - 10 + i * 10; (format!("{b}–\n{}", b + 9), (1..11).contains(&i)) } }
}
fn cell_rect(r: &Rect, z: &Sizes, i: i32) -> Rect { let (x, y) = ((r.w() - 2 * z.pad) / 4, (r.h() - z.name - z.pad) / 3); let (l, t) = (r.l + z.pad + i % 4 * x, r.t + z.name + i / 4 * y); Rect::new(l, t, l + x, t + y) }
fn arrows(h: usize) -> [Rect; 2] { let (z, r) = (Sizes::of(h), super::size_of(h, false)); let n = z.name; [Rect::new(r.l + z.pad, 0, r.l + z.pad + n, n), Rect::new(r.r - z.pad - n, 0, r.r - z.pad, n)] }
fn hit(h: usize, p: Point) -> Spot {
    let z = Sizes::of(h);
    let Some((at, view, first)) = ALL.with(h, |t| (t.at, t.view, t.first)) else { return Spot::Nothing };
    for (i, a) in arrows(h).iter().enumerate() { if a.has(p.x, p.y) { return if i == 0 { Spot::Before } else { Spot::After } } }
    let r = super::size_of(h, false);
    if z.foot > 0 && p.y >= r.b - z.foot && p.y < r.b && p.x >= 0 && p.x < r.r { return Spot::Today }
    for (k, m) in months(h).into_iter().enumerate() {
        if !m.has(p.x, p.y) { continue }
        if p.y < m.t + z.name { return Spot::Name(k as i32) }
        if view > 0 { return if k == 0 { (0..12).find(|i| cell_rect(&m, &z, *i).has(p.x, p.y)).map_or(Spot::Nothing, Spot::Cell) } else { Spot::Nothing } }
        let (x, y) = (p.x - m.l - z.pad - z.weeks, p.y - m.t - z.name - z.days);
        let b = first_square(at + k as i32, first);
        if x < 0 { return if z.weeks > 0 && y >= 0 && y < z.cy * 6 { Spot::Week(b + (y / z.cy * 7) as i64) } else { Spot::Nothing } }
        if x >= z.cx * 7 { return Spot::Nothing }
        if y < 0 { return Spot::WeekDay(x / z.cx) }
        if y >= z.cy * 6 { return Spot::Nothing }
        let d = b + (y / z.cy * 7 + x / z.cx) as i64;
        let (yy, mm, _) = date_of(d);
        let own = yy * 12 + mm - 1;
        // (1: of the month before, 2: of the one after; those are only there beside the first and the last)
        let side = match own.cmp(&(at + k as i32)) { std::cmp::Ordering::Less => 1, std::cmp::Ordering::Greater => 2, _ => 0 };
        return if side != 0 && !trailing(h, k, side) { Spot::Nothing } else { Spot::Day(d, side) };
    }
    Spot::Nothing
}
fn trailing(h: usize, k: usize, side: u8) -> bool { style(h) & MCS_NOTRAILINGDATES == 0 && if side == 1 { k == 0 } else { k + 1 == months(h).len() } }

/// Which days stand out: the program is asked for the months that are seen, and the ones at their sides.
unsafe fn ask_days(h: usize) {
    if style(h) & MCS_DAYSTATE == 0 { return }
    let n = months(h).len() + 2;
    let at = get(h, |t| t.at) - 1;
    let (y, m) = year_month(at);
    let room = crate::com::Low::room(n * 4);
    // (SYSTEMTIME, how many, where they go)
    #[repr(C)] #[derive(Clone, Copy)]
    struct Ask { from: Parts, n: i32, gap: i32, to: usize }
    let mut a = Ask { from: parts(day_of(y, m, 1)), n: n as i32, gap: 0, to: room.at() };
    note(h, MCN_GETDAYSTATE, &mut a);
    let v = (0..n).map(|i| (a.to as *const u32).add(i).read_unaligned()).collect();
    get(h, |t| t.bold = v);
    paint::again(h);
}
fn clamp(h: usize, d: i64) -> i64 { let (a, b) = get(h, |t| (t.least, t.most)); let d = a.map_or(d, |a| d.max(a)); b.map_or(d, |b| d.min(b)) }
unsafe fn tell(h: usize, code: u32) { let (a, b) = get(h, |t| t.sel); note(h, code, &mut [parts(a), if style(h) & MCS_MULTISELECT != 0 { parts(b) } else { [0; 8] }]); }
/// Other days are picked, and the month that has them is shown.
unsafe fn select(h: usize, a: i64, b: i64, say: bool) {
    let (a, b) = (clamp(h, a), clamp(h, b));
    let was = get(h, |t| std::mem::replace(&mut t.sel, (a, b)));
    show(h, if get(h, |t| t.held).is_some_and(|x| x == b) { a } else { b });
    paint::again(h);
    if say && was != (a, b) { tell(h, MCN_SELCHANGE); }
}
unsafe fn show(h: usize, d: i64) { let (y, m, _) = date_of(d); let (to, n, at) = (y * 12 + m - 1, months(h).len() as i32, get(h, |t| t.at)); if to < at { scroll(h, to - at); } else if to >= at + n { scroll(h, to - at - n + 1); } }
unsafe fn scroll(h: usize, by: i32) {
    if by == 0 { return }
    let n = months(h).len() as i32;
    let moved = get(h, |t| {
        let month = |d: i64| { let (y, m, _) = date_of(d); y * 12 + m - 1 };
        let (a, b) = (t.least.map_or(1601 * 12, month), t.most.map_or(9999 * 12 + 11, month));
        let to = (t.at + by).min(b - n + 1).max(a);
        std::mem::replace(&mut t.at, to) != to
    });
    if moved { ask_days(h); paint::again(h); }
}
unsafe fn view(h: usize, to: u32) { let was = get(h, |t| std::mem::replace(&mut t.view, to)); if was != to { note(h, MCN_VIEWCHANGE, &mut [was, to]); paint::again(h); } }
/// Further back or on: a month (or as many as the program says), a year, ten, a hundred.
unsafe fn turn(h: usize, way: i32) { let (v, step) = get(h, |t| (t.view, t.step)); let n = match v { 0 => if step > 0 { step } else { months(h).len() as i32 }, 1 => 12, 2 => 120, _ => 1200 }; scroll(h, way * n); }

fn draw(h: usize, d: usize, s: &Surf) {
    let (l, z) = (look::look(), Sizes::of(h));
    let Some((at, v, sel, today, first, font, bold, hot, keys)) = ALL.with(h, |t| (t.at, t.view, t.sel, t.today, t.first, t.font, t.bold.clone(), t.hot, t.keys)) else { return };
    let (st, f) = (style(h), font_of(font));
    let (off, popup) = (st & WS_DISABLED != 0, get(h, |t| t.of) != 0);
    let r = super::size_of(h, false);
    let (paper, ink) = (if popup { l.popup } else { l.field }, if off { l.dim } else { l.text });
    s.solid(r, paper);
    let dot = look::fine(6.0);
    let focus = us(|u| u.focus) == h || keys;
    for (k, m) in months(h).into_iter().enumerate() {
        let (y, mo) = year_month(at + k as i32);
        let name = match v { 0 => format!("{} {y}", MONTHS[mo as usize - 1]), 1 => y.to_string(), 2 => { let b = y.div_euclid(10) * 10; format!("{b}–{}", b + 9) } _ => { let b = y.div_euclid(100) * 100; format!("{b}–{}", b + 99) } };
        let top = Rect::new(m.l + z.pad, m.t, m.r - z.pad, m.t + z.name);
        if hot == Spot::Name(k as i32) && v < 3 { let n = f.width(&crate::win::w(&name)) / 2 + look::scaled(10); let c = (top.l + top.r) / 2; s.round(Rect::new(c - n, top.t + look::scaled(4), c + n, top.b - look::scaled(4)), dot, Some(l.hot), None); }
        line(d, &name, top, 1, ink);
        if v > 0 {
            if k > 0 { continue }
            let now = match v { 1 => { let (a, b, _) = date_of(sel.0); if a == y { b - 1 } else { -1 } } 2 => date_of(sel.0).0 - y.div_euclid(10) * 10 + 1, _ => (date_of(sel.0).0 - y.div_euclid(100) * 100).div_euclid(10) + 1 };
            for i in 0..12 {
                let (t, own) = cell_name(at, v, i);
                let c = cell_rect(&m, &z, i).inner(look::scaled(3), look::scaled(3));
                let on = i == now;
                if on { s.round(c, dot, Some(l.accent), None); } else if hot == Spot::Cell(i) { s.round(c, dot, Some(l.hot), None); }
                let n = t.lines().count() as i32;
                for (j, t) in t.lines().enumerate() { let y = (c.t + c.b - n * f.height()) / 2 + j as i32 * f.height(); line(d, t, Rect::new(c.l, y, c.r, y + f.height()), 1, if on { l.on_accent } else if own { ink } else { l.dim }); }
            }
            continue
        }
        let x = m.l + z.pad + z.weeks;
        for i in 0..7 { let n = DAYS[((first + 1 + i) % 7) as usize]; line(d, &n[..if st & MCS_SHORTDAYSOFWEEK != 0 { 1 } else { 2 }], Rect::new(x + i * z.cx, m.t + z.name, x + (i + 1) * z.cx, m.t + z.name + z.days), 1, l.dim); }
        let b = first_square(at + k as i32, first);
        for i in 0..42 {
            let day = b + i as i64;
            let c = Rect::new(x + i % 7 * z.cx, m.t + z.name + z.days + i / 7 * z.cy, x + (i % 7 + 1) * z.cx, m.t + z.name + z.days + (i / 7 + 1) * z.cy);
            let (yy, mm, dd) = date_of(day);
            let own = yy * 12 + mm - 1;
            if z.weeks > 0 && i % 7 == 0 { line(d, &week_of(day, first).to_string(), Rect::new(m.l + z.pad, c.t, x - look::scaled(4), c.b), 1, l.dim); }
            let side = if own < at + k as i32 { 1 } else if own > at + k as i32 { 2 } else { 0 };
            if side != 0 && !trailing(h, k, side) { continue }
            let on = day >= sel.0 && day <= sel.1;
            let outside = get(h, |t| t.least.is_some_and(|a| day < a) || t.most.is_some_and(|b| day > b));
            let q = c.inner(look::scaled(2), look::scaled(1));
            if on {
                // (several in a row are one strip)
                let many = Rect::new(if day > sel.0 && i % 7 > 0 { c.l } else { q.l }, q.t, if day < sel.1 && i % 7 < 6 { c.r } else { q.r }, q.b);
                let end = day == sel.0 || day == sel.1;
                if sel.0 != sel.1 { s.round(many, dot, Some(l.select), None); }
                if end { s.round(q, dot, Some(if off { l.button } else { l.accent }), None); }
            } else if hot == Spot::Day(day, side) && !outside { s.round(q, dot, Some(l.hot), None); }
            if day == today && st & MCS_NOTODAYCIRCLE == 0 { s.round(q, dot, None, Some((if on && (day == sel.0 || day == sel.1) { l.on_accent } else { l.accent }, look::fine(1.5)))); }
            if focus && input::cues() && day == sel.1 { s.round(q.inner(-look::scaled(1), -look::scaled(1)), dot, None, Some((l.text, look::fine(1.5)))); }
            let strong = bold.get((own - at + 1).max(0) as usize).is_some_and(|b| b >> (dd - 1) & 1 != 0);
            let t = dd.to_string();
            let ink = if on && (day == sel.0 || day == sel.1) && !off { l.on_accent } else if outside || side != 0 { l.dim } else { ink };
            line(d, &t, c, 1, ink);
            if strong { line(d, &t, c.moved(1, 0), 1, ink); }
        }
    }
    for (i, a) in arrows(h).into_iter().enumerate() {
        if hot == if i == 0 { Spot::Before } else { Spot::After } { s.round(a.inner(look::scaled(4), look::scaled(4)), dot, Some(l.hot), None); }
        look::chevron(s, a, 2 + i as u32, if off { l.dim } else { l.text });
    }
    if z.foot > 0 {
        let (y, m, dd) = date_of(today);
        let q = Rect::new(r.l, r.b - z.foot, r.r, r.b);
        s.solid(Rect::new(q.l + z.pad, q.t, q.r - z.pad, q.t + look::scaled(1).max(1)), l.line);
        line(d, &format!("Today: {m}/{dd}/{y}"), q, 1, if hot == Spot::Today { l.accent } else { l.text });
    }
    if popup { s.round(r, look::fine(8.0), None, Some((l.line, look::fine(1.0).max(1.0)))); }
}

unsafe fn click(h: usize, p: Point) {
    let of = get(h, |t| t.of);
    match hit(h, p) {
        Spot::Before => turn(h, -1),
        Spot::After => turn(h, 1),
        Spot::Name(k) => { let v = get(h, |t| { if t.view == 0 { t.at += k; } t.view }); view(h, (v + 1).min(3)); }
        Spot::Cell(i) => {
            let v = get(h, |t| { let y = t.at.div_euclid(12); let m = t.at.rem_euclid(12); t.at = match t.view { 1 => y * 12 + i, 2 => (y.div_euclid(10) * 10 - 1 + i) * 12 + m, _ => (y.div_euclid(100) * 100 - 10 + i * 10 + y.rem_euclid(10)) * 12 + m }; t.view });
            view(h, v.saturating_sub(1));
            scroll(h, 0);
            ask_days(h);
            paint::again(h);
        }
        Spot::Today => { let d = get(h, |t| t.today); get(h, |t| t.view = 0); select(h, d, d, true); if exists(h) { tell(h, MCN_SELECT); } if of != 0 { super::date::picked(of, get(h, |t| t.sel.0), true); } }
        Spot::Day(d, _) => {
            if get(h, |t| t.least.is_some_and(|a| d < a) || t.most.is_some_and(|b| d > b)) { return }
            if style(h) & MCS_MULTISELECT != 0 && input::held(VK_SHIFT) { let (a, max) = get(h, |t| (t.sel.0, t.max as i64)); get(h, |t| t.held = Some(a)); pull(h, a, d, max); return }
            get(h, |t| t.held = Some(d));
            select(h, d, d, true);
        }
        _ => {}
    }
}
unsafe fn pull(h: usize, a: i64, d: i64, max: i64) { let d = d.clamp(a - max + 1, a + max - 1); select(h, a.min(d), a.max(d), true); }
/// A key that goes from day to day. Also the field's, while it has one open.
pub unsafe fn key(h: usize, k: u32) -> bool {
    let (sel, v, max) = get(h, |t| (t.sel, t.view, t.max as i64));
    if input::held(VK_CONTROL) { match k { VK_UP => view(h, (v + 1).min(3)), VK_DOWN => view(h, v.saturating_sub(1)), VK_LEFT => turn(h, -1), VK_RIGHT => turn(h, 1), _ => return false } return true }
    let by = |m: i32| { let (y, mo, d) = date_of(sel.1); let (ny, nm) = year_month(y * 12 + mo - 1 + m); day_of(ny, nm, d.min(month_days(ny, nm))) };
    let (y, m, _) = date_of(sel.1);
    let wide = [1, 1, 12, 120][v as usize];
    let to = match k { VK_LEFT if v > 0 => by(-wide), VK_RIGHT if v > 0 => by(wide), VK_UP if v > 0 => by(-4 * wide), VK_DOWN if v > 0 => by(4 * wide), VK_RETURN if v > 0 => { view(h, v - 1); return true } VK_LEFT => sel.1 - 1, VK_RIGHT => sel.1 + 1, VK_UP => sel.1 - 7, VK_DOWN => sel.1 + 7, VK_PRIOR => by(-1), VK_NEXT => by(1), VK_HOME => day_of(y, m, 1), VK_END => day_of(y, m, month_days(y, m)), _ => return false };
    if style(h) & MCS_MULTISELECT != 0 && input::held(VK_SHIFT) { let a = get(h, |t| *t.held.get_or_insert(sel.0)); pull(h, a, to, max); } else { get(h, |t| t.held = None); select(h, to, to, true); }
    true
}

pub unsafe extern "win64" fn month(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        let t = today();
        let (y, mo, _) = date_of(t);
        ALL.put(h, Month { at: y * 12 + mo - 1, view: 0, sel: (t, t), today: t, own_today: false, least: None, most: None, max: 7, first: 6, font: 0, bold: Vec::new(), hot: Spot::Nothing, held: None, step: 0, colors: [0; 6], of: 0, keys: false });
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let of = get(h, |t| t.of);
    let many = style(h) & MCS_MULTISELECT != 0;
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_CREATE => { ask_days(h); msg::SetTimer(h, 1, 60_000, 0); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { painting(h, get(h, |t| t.font), |d, s, _| draw(h, d, s)); 0 }
        WM_SETFONT => { get(h, |t| t.font = a); paint::again(h); 0 }
        WM_GETFONT => get(h, |t| t.font) as isize,
        WM_GETDLGCODE => (DLGC_WANTARROWS | DLGC_WANTCHARS) as isize,
        WM_SIZE => { ask_days(h); paint::again(h); 0 }
        WM_ENABLE | WM_SETFOCUS | WM_KILLFOCUS | WM_STYLECHANGED => { paint::again(h); 0 }
        // (midnight)
        WM_TIMER => { let t = today(); if get(h, |x| !x.own_today && std::mem::replace(&mut x.today, t) != t) { paint::again(h); } 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            if of != 0 { if !super::size_of(h, false).has(p.x, p.y) { super::date::shut(of); return 0 } } else { input::focus(h); input::SetCapture(h); }
            click(h, p);
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            let on = hit(h, p);
            if many && us(|u| u.capture) == h { if let (Some(a), Spot::Day(d, _)) = (get(h, |t| t.held), on) { let max = get(h, |t| t.max as i64); pull(h, a, d, max); } return 0 }
            if get(h, |t| std::mem::replace(&mut t.hot, on)) != on { paint::again(h); if of == 0 { watch_leaving(h); } }
            0
        }
        WM_MOUSELEAVE => { get(h, |t| t.hot = Spot::Nothing); paint::again(h); 0 }
        WM_LBUTTONUP => {
            let had = get(h, |t| t.held.take());
            if of == 0 && us(|u| u.capture) == h { input::ReleaseCapture(); }
            if had.is_some() { tell(h, MCN_SELECT); if of != 0 && exists(of) { super::date::picked(of, get(h, |t| t.sel.0), true); } }
            0
        }
        WM_MOUSEWHEEL => { turn(h, if (a as u32 >> 16) as i16 > 0 { -1 } else { 1 }); 0 }
        WM_KEYDOWN => { input::show_cues(true); if key(h, a as u32) && exists(h) { tell(h, MCN_SELECT); } 0 }

        MCM_GETCURSEL => { if many { return 0 } *(b as *mut Parts) = parts(get(h, |t| t.sel.0)); 1 }
        MCM_SETCURSEL => { if many || !good(&*(b as *const Parts)) { return 0 } let d = of_parts(&*(b as *const Parts)); if d != clamp(h, d) { return 0 } select(h, d, d, false); 1 }
        MCM_GETMAXSELCOUNT => get(h, |t| t.max) as isize,
        MCM_SETMAXSELCOUNT => { if !many { return 0 } get(h, |t| t.max = (a as i32).max(1)); 1 }
        MCM_GETSELRANGE => { if !many { return 0 } let (x, y) = get(h, |t| t.sel); *(b as *mut [Parts; 2]) = [parts(x), parts(y)]; 1 }
        MCM_SETSELRANGE => { let p = &*(b as *const [Parts; 2]); if !many || !good(&p[0]) || !good(&p[1]) { return 0 } let (x, y) = (of_parts(&p[0]), of_parts(&p[1])); let (x, y) = (x.min(y), x.max(y)); if y - x >= get(h, |t| t.max) as i64 || x != clamp(h, x) || y != clamp(h, y) { return 0 } select(h, x, y, false); 1 }
        // (how many months are seen whole, or with the days at their sides, and the first and last day of that)
        MCM_GETMONTHRANGE => {
            let (n, at, first) = (months(h).len() as i32, get(h, |t| t.at), get(h, |t| t.first));
            let (x, y) = (year_month(at), year_month(at + n - 1));
            let (mut p, mut q) = (day_of(x.0, x.1, 1), day_of(y.0, y.1, month_days(y.0, y.1)));
            if a != 0 { p = first_square(at, first); q = first_square(at + n - 1, first) + 41; }
            if b != 0 { *(b as *mut [Parts; 2]) = [parts(p), parts(q)]; }
            (if a == 0 { n } else { n + 2 }) as isize
        }
        MCM_SETDAYSTATE => { if style(h) & MCS_DAYSTATE == 0 || a != months(h).len() + 2 { return 0 } let v = crate::gdi::slice(b as *const u32, a as i32).to_vec(); get(h, |t| t.bold = v); paint::again(h); 1 }
        MCM_GETMINREQRECT => { let z = Sizes::of(h); let (x, y) = z.one(); *(b as *mut Rect) = Rect::size(x, y + z.foot); 1 }
        MCM_SIZERECTTOMIN => { let z = Sizes::of(h); let (x, y) = z.one(); let r = &mut *(b as *mut Rect); let (n, k) = ((r.w() / x).clamp(1, 12), ((r.h() - z.foot) / y).clamp(1, 12)); (r.r, r.b) = (r.l + n * x, r.t + k * y + z.foot); 1 }
        MCM_GETMAXTODAYWIDTH => font_of(get(h, |t| t.font)).width(&crate::win::w("Today: 12/30/2000")) as isize,
        MCM_SETCOLOR => get(h, |t| t.colors.get_mut(a).map(|c| std::mem::replace(c, b as u32))).unwrap_or(u32::MAX) as i32 as isize,
        MCM_GETCOLOR => get(h, |t| t.colors.get(a).copied()).unwrap_or(u32::MAX) as i32 as isize,
        MCM_SETTODAY => { let p = b as *const Parts; let d = if p.is_null() { today() } else if good(&*p) { of_parts(&*p) } else { return 0 }; get(h, |t| { t.today = d; t.own_today = !p.is_null(); }); paint::again(h); 0 }
        MCM_GETTODAY => { *(b as *mut Parts) = parts(get(h, |t| t.today)); 1 }
        MCM_HITTEST => {
            // (MCHITTESTINFO: its size, where, then what's there and which day)
            let p = b as *mut u32;
            let (at, on) = (*(p.add(1) as *const Point), hit(h, *(p.add(1) as *const Point)));
            let inside = super::size_of(h, false).has(at.x, at.y);
            let (what, day) = match on { Spot::Before => (MCHT_TITLEBTNPREV, None), Spot::After => (MCHT_TITLEBTNNEXT, None), Spot::Name(_) => (MCHT_TITLEMONTH, None), Spot::Today => (MCHT_TODAYLINK, None), Spot::Day(d, s) => ([MCHT_CALENDARDATE, MCHT_CALENDARDATEPREV, MCHT_CALENDARDATENEXT][s as usize], Some(d)), Spot::WeekDay(_) => (MCHT_CALENDARDAY, None), Spot::Week(d) => (MCHT_CALENDARWEEKNUM, Some(d)), Spot::Cell(_) => (MCHT_CALENDAR, None), Spot::Nothing => (if inside { MCHT_CALENDARBK } else { MCHT_NOWHERE }, None) };
            *p.add(3) = what;
            if let Some(d) = day { *(p.add(4) as *mut Parts) = parts(d); }
            what as isize
        }
        // (the upper half says whether the program chose it)
        MCM_SETFIRSTDAYOFWEEK => { if !(0..7).contains(&b) { return -1 } let was = get(h, |t| std::mem::replace(&mut t.first, b as i32)); paint::again(h); was as isize }
        MCM_GETFIRSTDAYOFWEEK => get(h, |t| t.first) as isize,
        MCM_GETRANGE => { let (x, y) = get(h, |t| (t.least, t.most)); let p = &mut *(b as *mut [Parts; 2]); *p = [x.map_or([0; 8], parts), y.map_or([0; 8], parts)]; (x.is_some() as isize) | (y.is_some() as isize) << 1 }
        MCM_SETRANGE => {
            let p = &*(b as *const [Parts; 2]);
            if a & 1 != 0 && !good(&p[0]) || a & 2 != 0 && !good(&p[1]) { return 0 }
            get(h, |t| { t.least = (a & 1 != 0).then(|| of_parts(&p[0])); t.most = (a & 2 != 0).then(|| of_parts(&p[1])); });
            let (x, y) = get(h, |t| t.sel);
            select(h, x, y, false);
            1
        }
        MCM_GETMONTHDELTA => get(h, |t| t.step) as isize,
        MCM_SETMONTHDELTA => get(h, |t| std::mem::replace(&mut t.step, (a as i32).max(0))) as isize,
        MCM_GETCURRENTVIEW => get(h, |t| t.view) as isize,
        MCM_SETCURRENTVIEW => { if b as u32 > 3 { return 0 } view(h, b as u32); 1 }
        MCM_GETCALENDARCOUNT => months(h).len() as isize,
        MCM_GETCALID => 1,
        MCM_GETUNICODEFORMAT | MCM_SETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_right() {
        assert_eq!((day_of(1970, 1, 1), day_of(2000, 3, 1), day_of(2027, 1, 2)), (0, 11_017, 20_820));
        for d in (-150_000..3_000_000).step_by(997) { let (y, m, n) = date_of(d); assert_eq!(day_of(y, m, n), d); assert!((1..=12).contains(&m) && n >= 1 && n <= month_days(y, m)); }
        assert_eq!((weekday(0), weekday(day_of(2027, 1, 2))), (4, 6));
        assert_eq!((month_days(2024, 2), month_days(2100, 2), month_days(2000, 2), month_days(2026, 12)), (29, 28, 29, 31));
        // January 1, 2027 is a Friday: the world still counts week 53 of 2026, America week 1
        assert_eq!((week_of(day_of(2027, 1, 1), 0), week_of(day_of(2027, 1, 4), 0), week_of(day_of(2027, 1, 1), 6), week_of(day_of(2027, 1, 3), 6)), (53, 1, 1, 2));
        assert_eq!(first_square(2027 * 12, 6), day_of(2026, 12, 27));
        assert!(good(&parts(20_820)) && !good(&[2027, 2, 0, 29, 0, 0, 0, 0]) && !good(&[0; 8]));
        assert_eq!(of_parts(&parts(20_820)), 20_820);
    }
}
