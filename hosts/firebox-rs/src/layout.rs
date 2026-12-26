//! Where windows go: halves, quarters, regions, the middle of the screen, the next edge. Only sums, no windows, so
//! every number here is checked by a unit test against what today's Firebox does with Mantel's rc.xml on a 1280 x 720
//! screen (the first side by side run, Dec 26, 2026).

use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::{
    actions::Edge,
    config::{Config, Margin, Region},
};

pub type Rect = Rectangle<i32, Logical>;

/// A rectangle from its four sides.
fn sides(l: i32, t: i32, r: i32, b: i32) -> Rect {
    Rectangle::new((l, t).into(), ((r - l).max(1), (b - t).max(1)).into())
}

/// Half or a quarter of the free part of a screen, with the gap at the screen's edges and between windows.
pub fn tile(area: Rect, edge: Edge, gap: i32) -> Rect {
    let (l, t, r, b) = crate::config::half(edge, area.loc.x, area.loc.y, area.size.w, area.size.h, gap);
    sides(l, t, r, b)
}

/// A <region>: a whole gap where it touches the edge of the free part, half of one where another window can be.
pub fn region(area: Rect, r: &Region, gap: i32) -> Rect {
    let along = |from: f64, share: f64, start: i32, long: i32| {
        let a = (long as f64 * from / 100.0) as i32;
        let z = a + (long as f64 * share / 100.0) as i32;
        let low = if from <= 0.0 { gap } else { a + gap / 2 };
        let high = if from + share >= 100.0 { long - gap } else { z - gap / 2 };
        (start + low, start + high)
    };
    let (l, right) = along(r.x, r.width, area.loc.x, area.size.w);
    let (t, b) = along(r.y, r.height, area.loc.y, area.size.h);
    sides(l, t, right, b)
}

/// The free part of a screen without its <margin>s.
pub fn without_margins(area: Rect, screen: &str, margins: &[Margin]) -> Rect {
    margins.iter().filter(|m| m.output.as_deref().map_or(true, |o| o == screen)).fold(area, |a, m| {
        sides(a.loc.x + m.left, a.loc.y + m.top, a.loc.x + a.size.w - m.right, a.loc.y + a.size.h - m.bottom)
    })
}

/// The middle of the free part; one that's too big starts at its top left corner.
pub fn centered(area: Rect, size: Size<i32, Logical>) -> Point<i32, Logical> {
    (area.loc.x + ((area.size.w - size.w) / 2).max(0), area.loc.y + ((area.size.h - size.h) / 2).max(0)).into()
}

/// The middle, and each next window a step down and to the right of one that's already there. Past the free part's
/// edge it starts from the middle again.
pub fn cascade(area: Rect, size: Size<i32, Logical>, others: &[Rect], step: (i32, i32)) -> Point<i32, Logical> {
    let first = centered(area, size);
    let mut at = first;
    let taken = |p: Point<i32, Logical>| {
        others.iter().any(|o| (o.loc.x - p.x).abs() < step.0.max(1) && (o.loc.y - p.y).abs() < step.1.max(1))
    };
    for _ in 0..200 {
        if !taken(at) {
            return at;
        }
        at += Point::from(step);
        if at.x + size.w > area.loc.x + area.size.w || at.y + size.h > area.loc.y + area.size.h {
            return first;
        }
    }
    first
}

/// Where a window covers the others least; the first of equals, from the top left.
pub fn least_overlap(area: Rect, size: Size<i32, Logical>, others: &[Rect], gap: i32) -> Point<i32, Logical> {
    let (r, b) = (area.loc.x + area.size.w, area.loc.y + area.size.h);
    let mut xs = vec![area.loc.x + gap, r - gap - size.w];
    let mut ys = vec![area.loc.y + gap, b - gap - size.h];
    for o in others {
        xs.extend([o.loc.x + o.size.w + gap, o.loc.x - gap - size.w]);
        ys.extend([o.loc.y + o.size.h + gap, o.loc.y - gap - size.h]);
    }
    let fits = |v: &i32, from: i32, to: i32, long: i32| *v >= from && *v + long <= to;
    xs.retain(|x| fits(x, area.loc.x, r, size.w));
    ys.retain(|y| fits(y, area.loc.y, b, size.h));
    xs.sort_unstable();
    ys.sort_unstable();
    let covered = |p: Point<i32, Logical>| -> i64 {
        let me = Rectangle::new(p, size);
        others.iter().filter_map(|o| me.intersection(*o)).map(|i| i.size.w as i64 * i.size.h as i64).sum()
    };
    ys.iter()
        .flat_map(|y| xs.iter().map(move |x| Point::from((*x, *y))))
        .min_by_key(|p| covered(*p))
        .unwrap_or_else(|| centered(area, size))
}

/// MoveToEdge: until the next edge in that direction, of the free part or (`others`) of another window in the way.
pub fn to_edge(area: Rect, w: Rect, others: &[Rect], edge: Edge, gap: i32) -> Point<i32, Logical> {
    let (l, t) = (w.loc.x, w.loc.y);
    let (r, b) = (l + w.size.w, t + w.size.h);
    let beside = |o: &&Rect| o.loc.y < b && o.loc.y + o.size.h > t;
    let above = |o: &&Rect| o.loc.x < r && o.loc.x + o.size.w > l;
    let mut at = w.loc;
    match edge {
        Edge::Left => {
            let far = area.loc.x + gap;
            at.x = others.iter().filter(beside).map(|o| o.loc.x + o.size.w + gap).filter(|x| *x < l).fold(far, i32::max);
        }
        Edge::Right => {
            let far = area.loc.x + area.size.w - gap;
            at.x = others.iter().filter(beside).map(|o| o.loc.x - gap).filter(|x| *x > r).fold(far, i32::min) - w.size.w;
        }
        Edge::Up => {
            let far = area.loc.y + gap;
            at.y = others.iter().filter(above).map(|o| o.loc.y + o.size.h + gap).filter(|y| *y < t).fold(far, i32::max);
        }
        Edge::Down => {
            let far = area.loc.y + area.size.h - gap;
            at.y = others.iter().filter(above).map(|o| o.loc.y - gap).filter(|y| *y > b).fold(far, i32::min) - w.size.h;
        }
        _ => {}
    }
    at
}

/// Dragged to the edge of a screen: what it would snap to. `inner`: whether another screen is on that side.
pub fn drag_edge(screen: Rect, p: Point<f64, Logical>, c: &Config, inner: impl Fn(Edge) -> bool) -> Option<Edge> {
    let range = |e| if inner(e) { c.snap_inner } else { c.snap_outer };
    let from = [
        (Edge::Left, p.x - screen.loc.x as f64),
        (Edge::Right, (screen.loc.x + screen.size.w) as f64 - 1.0 - p.x),
        (Edge::Up, p.y - screen.loc.y as f64),
        (Edge::Down, (screen.loc.y + screen.size.h) as f64 - 1.0 - p.y),
    ];
    let near = from.iter().filter(|(e, d)| range(*e) > 0 && *d <= range(*e) as f64).map(|(e, _)| *e).next()?;
    // within the corner's reach along the other axis: a quarter
    let corner = from.iter().find(|(e, d)| near.with(*e).is_some() && *d <= c.snap_corner as f64).and_then(|(e, _)| near.with(*e));
    Some(corner.unwrap_or(near))
}

/// Pulled off its place, a window gets its own size back under the pointer, held at the same share of its width.
pub fn under_pointer(p: Point<f64, Logical>, was: Rect, size: Size<i32, Logical>) -> Point<i32, Logical> {
    let share = ((p.x - was.loc.x as f64) / was.size.w.max(1) as f64).clamp(0.0, 1.0);
    let y = (p.y - was.loc.y as f64).clamp(0.0, size.h as f64);
    ((p.x - share * size.w as f64).round() as i32, (p.y - y).round() as i32).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE: i32 = 27; // the title bar and the border over it
    fn area() -> Rect {
        Rectangle::from_size((1280, 720).into())
    }
    /// The app's own part of a framed window, as the test measured it: x, y, width, height.
    fn inside(r: Rect) -> [i32; 4] {
        [r.loc.x + 1, r.loc.y + TITLE, r.size.w - 2, r.size.h - TITLE - 1]
    }

    #[test]
    fn halves_and_quarters_are_todays() {
        let t = |e| inside(tile(area(), e, 6));
        assert_eq!(t(Edge::Left), [7, 33, 629, 680]);
        assert_eq!(t(Edge::Right), [644, 33, 629, 680]);
        assert_eq!(t(Edge::UpLeft), [7, 33, 629, 323]);
        assert_eq!(t(Edge::DownLeft), [7, 390, 629, 323]);
        assert_eq!(t(Edge::UpRight), [644, 33, 629, 323]);
        assert_eq!(t(Edge::DownRight), [644, 390, 629, 323]);
    }

    #[test]
    fn mantels_snap_layouts_are_todays() {
        let c = crate::config::parse(include_str!("../tests/mantel-rc.xml")).unwrap();
        let at = |n: &str| inside(region(area(), c.region(n).unwrap(), c.gap));
        for (name, want) in [
            ("left-two-thirds", [7, 33, 846, 680]),
            ("right-third", [861, 33, 412, 680]),
            ("left-third", [7, 33, 411, 680]),
            ("middle-third", [426, 33, 427, 680]),
            ("top-left", [7, 33, 629, 323]),
            ("top-right", [644, 33, 629, 323]),
            ("bottom-left", [7, 390, 629, 323]),
            ("bottom-right", [644, 390, 629, 323]),
            ("narrow-left", [7, 33, 309, 680]),
            ("wide-middle", [324, 33, 632, 680]),
            ("narrow-right", [964, 33, 309, 680]),
        ] {
            assert_eq!(at(name), want, "{name}");
        }
    }

    #[test]
    fn new_windows_open_where_todays_do() {
        let size: Size<i32, Logical> = (500, 299 + TITLE + 1).into();
        let mut open: Vec<Rect> = Vec::new();
        for want in [[391, 223], [423, 255], [455, 287]] {
            let at = cascade(area(), size, &open, (32, 32));
            assert_eq!([at.x + 1, at.y + TITLE], want);
            open.push(Rectangle::new(at, size));
        }
        // a taller one over a small one isn't in its way, so it isn't moved
        let pill = Rectangle::new((441, 6).into(), (398, 119).into());
        let at = cascade(area(), (500, 494 + TITLE + 1).into(), &[pill], (32, 32));
        assert_eq!([at.x + 1, at.y + TITLE], [391, 126]);
        // bigger than the screen: its title bar stays on it
        assert_eq!(centered(area(), (2000, 1000).into()), (0, 0).into());
    }

    #[test]
    fn hearth_captures_pill_goes_to_the_edge() {
        let pill = Rectangle::new((441, 300).into(), (398, 91 + TITLE + 1).into());
        assert_eq!(to_edge(area(), pill, &[], Edge::Up, 6).y + TITLE, 33);
        assert_eq!(to_edge(area(), pill, &[], Edge::Down, 6).y + TITLE, 622);
        let wall = Rectangle::new((100, 250).into(), (200, 300).into());
        assert_eq!(to_edge(area(), pill, &[wall], Edge::Left, 6).x, 306);
        assert_eq!(to_edge(area(), pill, &[wall], Edge::Right, 6).x, 1280 - 6 - 398);
    }

    #[test]
    fn dragging_to_the_edges_and_corners() {
        let c = crate::config::parse(include_str!("../tests/mantel-rc.xml")).unwrap();
        let at = |x: i32, y: i32| drag_edge(area(), (x as f64, y as f64).into(), &c, |_| false);
        assert_eq!(at(1, 350), Some(Edge::Left));
        assert_eq!(at(1278, 350), Some(Edge::Right));
        assert_eq!(at(640, 1), Some(Edge::Up));
        assert_eq!(at(1, 1), Some(Edge::UpLeft));
        assert_eq!(at(1278, 718), Some(Edge::DownRight));
        assert_eq!(at(640, 13), None);
        assert_eq!(at(300, 300), None);
    }

    #[test]
    fn the_least_covered_place() {
        let left = tile(area(), Edge::Left, 6);
        let p = least_overlap(area(), (400, 300).into(), &[left], 6);
        assert!(p.x >= left.loc.x + left.size.w, "{p:?}");
        // held in the middle of a maximized window, it stays held in the middle
        let p = under_pointer((640.0, 10.0).into(), area(), (500, 300).into());
        assert_eq!(p, (390, 0).into());
    }

    #[test]
    fn margins_only_on_their_screen() {
        let m = vec![Margin { output: Some("DP-1".into()), top: 40, bottom: 0, left: 0, right: 10 }];
        assert_eq!(without_margins(area(), "DP-1", &m), sides(0, 40, 1270, 720));
        assert_eq!(without_margins(area(), "eDP-1", &m), area());
    }
}
