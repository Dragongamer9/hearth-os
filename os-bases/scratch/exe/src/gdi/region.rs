//! Rectangles, and regions made of them: rectangles that don't overlap.

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Rect { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Point { pub x: i32, pub y: i32 }

impl Rect {
    pub const fn new(l: i32, t: i32, r: i32, b: i32) -> Rect { Rect { l, t, r, b } }
    pub fn size(w: i32, h: i32) -> Rect { Rect::new(0, 0, w, h) }
    pub fn w(&self) -> i32 { self.r - self.l }
    pub fn h(&self) -> i32 { self.b - self.t }
    pub fn empty(&self) -> bool { self.r <= self.l || self.b <= self.t }
    pub fn and(&self, o: &Rect) -> Rect { let r = Rect::new(self.l.max(o.l), self.t.max(o.t), self.r.min(o.r), self.b.min(o.b)); if r.empty() { Rect::default() } else { r } }
    /// The smallest one around both.
    pub fn or(&self, o: &Rect) -> Rect { if self.empty() { *o } else if o.empty() { *self } else { Rect::new(self.l.min(o.l), self.t.min(o.t), self.r.max(o.r), self.b.max(o.b)) } }
    pub fn moved(&self, x: i32, y: i32) -> Rect { Rect::new(self.l + x, self.t + y, self.r + x, self.b + y) }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.l && x < self.r && y >= self.t && y < self.b }
    /// Smaller by this much on every side (bigger when it's below zero).
    pub fn inner(&self, x: i32, y: i32) -> Rect { Rect::new(self.l + x, self.t + y, self.r - x, self.b - y) }
    pub fn sorted(&self) -> Rect { Rect::new(self.l.min(self.r), self.t.min(self.b), self.l.max(self.r), self.t.max(self.b)) }
}

pub type Region = Vec<Rect>;

pub fn of(r: Rect) -> Region { if r.empty() { Vec::new() } else { vec![r] } }

pub fn minus_one(a: &[Rect], b: &Rect) -> Region {
    let mut out = Vec::with_capacity(a.len() + 3);
    for r in a {
        let c = r.and(b);
        if c.empty() { out.push(*r); continue }
        for p in [Rect::new(r.l, r.t, r.r, c.t), Rect::new(r.l, c.t, c.l, c.b), Rect::new(c.r, c.t, r.r, c.b), Rect::new(r.l, c.b, r.r, r.b)] { if !p.empty() { out.push(p); } }
    }
    out
}
pub fn minus(a: &[Rect], b: &[Rect]) -> Region { let mut a = a.to_vec(); for r in b { if a.is_empty() { break } a = minus_one(&a, r); } a }
pub fn and_one(a: &[Rect], b: &Rect) -> Region { a.iter().map(|r| r.and(b)).filter(|r| !r.empty()).collect() }
pub fn and(a: &[Rect], b: &[Rect]) -> Region { b.iter().flat_map(|r| and_one(a, r)).collect() }
pub fn or(a: &[Rect], b: &[Rect]) -> Region { let mut o = minus(a, b); o.extend_from_slice(b); tidy(o) }
pub fn xor(a: &[Rect], b: &[Rect]) -> Region { let mut o = minus(a, b); o.extend(minus(b, a)); tidy(o) }
pub fn moved(a: &[Rect], x: i32, y: i32) -> Region { a.iter().map(|r| r.moved(x, y)).collect() }
pub fn around(a: &[Rect]) -> Rect { a.iter().fold(Rect::default(), |o, r| o.or(r)) }
pub fn same(a: &[Rect], b: &[Rect]) -> bool { minus(a, b).is_empty() && minus(b, a).is_empty() }

/// Neighbors that make one rectangle together become it, so a region stays short however often it's changed.
pub fn tidy(mut a: Region) -> Region {
    if a.len() < 2 { return a }
    for upright in [false, true, false] {
        if upright { a.sort_by_key(|r| (r.l, r.r, r.t)); } else { a.sort_by_key(|r| (r.t, r.b, r.l)); }
        let mut out: Region = Vec::with_capacity(a.len());
        for r in a {
            match out.last_mut() {
                Some(o) if upright && o.l == r.l && o.r == r.r && o.b == r.t => o.b = r.b,
                Some(o) if !upright && o.t == r.t && o.b == r.b && o.r == r.l => o.r = r.r,
                _ => out.push(r),
            }
        }
        a = out;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_add_up() {
        let area = |r: &[Rect]| r.iter().map(|r| r.w() * r.h()).sum::<i32>();
        let (a, b) = (of(Rect::new(0, 0, 10, 10)), of(Rect::new(5, 5, 15, 15)));
        assert_eq!(area(&or(&a, &b)), 175);
        assert_eq!(area(&and(&a, &b)), 25);
        assert_eq!(area(&minus(&a, &b)), 75);
        assert_eq!(area(&xor(&a, &b)), 150);
        assert_eq!(around(&or(&a, &b)), Rect::new(0, 0, 15, 15));
        // what's taken out and put back is the same again
        assert!(same(&or(&minus(&a, &[Rect::new(3, 3, 6, 6)]), &[Rect::new(3, 3, 6, 6)]), &a));
        assert!(same(&or(&a, &a), &a) && !same(&a, &b));
    }
}
