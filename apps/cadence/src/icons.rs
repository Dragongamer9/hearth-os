//! Cadence's own icons, drawn on a 24-unit grid.

use lumen_app::{Canvas, Color};
use tiny_skia::PathBuilder;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Home,
    HomeFilled,
    Library,
    Heart,
    HeartFilled,
    Plus,
    Shuffle,
    Repeat,
    RepeatOne,
    Prev,
    Next,
    Play,
    Pause,
    Download,
    Downloaded,
    Queue,
    More,
    Trash,
    Radio,
}

struct Grid {
    ox: f32,
    oy: f32,
    u: f32,
}

impl Grid {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + x * self.u, self.oy + y * self.u)
    }
}

fn poly(g: &Grid, points: &[(f32, f32)], close: bool) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        let (x, y) = g.p(x, y);
        if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
    }
    if close {
        b.close();
    }
    b.finish()
}

fn heart(g: &Grid) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    let m = |x, y| g.p(x, y);
    let (x, y) = m(12.0, 20.5);
    b.move_to(x, y);
    let c = |b: &mut PathBuilder, a: (f32, f32), bb: (f32, f32), e: (f32, f32)| {
        let (a, bb, e) = (m(a.0, a.1), m(bb.0, bb.1), m(e.0, e.1));
        b.cubic_to(a.0, a.1, bb.0, bb.1, e.0, e.1);
    };
    c(&mut b, (6.0, 16.5), (2.5, 13.0), (2.5, 9.0));
    c(&mut b, (2.5, 6.0), (4.8, 3.8), (7.5, 3.8));
    c(&mut b, (9.4, 3.8), (11.1, 4.9), (12.0, 6.6));
    c(&mut b, (12.9, 4.9), (14.6, 3.8), (16.5, 3.8));
    c(&mut b, (19.2, 3.8), (21.5, 6.0), (21.5, 9.0));
    c(&mut b, (21.5, 13.0), (18.0, 16.5), (12.0, 20.5));
    b.close();
    b.finish()
}

fn arc_path(g: &Grid, cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    let steps = 24;
    for i in 0..=steps {
        let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
        let (x, y) = g.p(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
    }
    b.finish()
}

pub fn draw(c: &mut Canvas, icon: Icon, cx: f32, cy: f32, size: f32, color: Color) {
    let g = Grid { ox: cx - size / 2.0, oy: cy - size / 2.0, u: size / 24.0 };
    let s = 2.0 * g.u;
    let stroke = |c: &mut Canvas, path: Option<tiny_skia::Path>| {
        if let Some(path) = path {
            c.stroke_path(&path, s, color);
        }
    };
    let fill = |c: &mut Canvas, path: Option<tiny_skia::Path>| {
        if let Some(path) = path {
            c.fill_path(&path, color);
        }
    };
    match icon {
        Icon::Home | Icon::HomeFilled => {
            let house = poly(&g, &[(3.5, 10.5), (12.0, 3.5), (20.5, 10.5), (20.5, 20.5), (3.5, 20.5)], true);
            if icon == Icon::HomeFilled {
                fill(c, house.clone());
                stroke(c, house);
            } else {
                stroke(c, house);
                stroke(c, poly(&g, &[(9.5, 20.5), (9.5, 14.5), (14.5, 14.5), (14.5, 20.5)], false));
            }
        }
        Icon::Library => {
            stroke(c, poly(&g, &[(4.0, 3.5), (4.0, 20.5)], false));
            stroke(c, poly(&g, &[(9.0, 3.5), (9.0, 20.5)], false));
            stroke(c, poly(&g, &[(13.5, 4.5), (19.5, 20.0)], false));
        }
        Icon::Heart => stroke(c, heart(&g)),
        Icon::HeartFilled => {
            fill(c, heart(&g));
            stroke(c, heart(&g));
        }
        Icon::Plus => {
            stroke(c, poly(&g, &[(12.0, 4.5), (12.0, 19.5)], false));
            stroke(c, poly(&g, &[(4.5, 12.0), (19.5, 12.0)], false));
        }
        Icon::Shuffle => {
            stroke(c, poly(&g, &[(3.0, 7.0), (7.0, 7.0), (15.0, 17.0), (20.0, 17.0)], false));
            stroke(c, poly(&g, &[(3.0, 17.0), (7.0, 17.0), (9.6, 13.8)], false));
            stroke(c, poly(&g, &[(12.4, 10.2), (15.0, 7.0), (20.0, 7.0)], false));
            stroke(c, poly(&g, &[(17.5, 4.5), (20.5, 7.0), (17.5, 9.5)], false));
            stroke(c, poly(&g, &[(17.5, 14.5), (20.5, 17.0), (17.5, 19.5)], false));
        }
        Icon::Repeat | Icon::RepeatOne => {
            stroke(c, poly(&g, &[(4.0, 13.0), (4.0, 7.5), (19.0, 7.5)], false));
            stroke(c, poly(&g, &[(16.5, 5.0), (19.0, 7.5), (16.5, 10.0)], false));
            stroke(c, poly(&g, &[(20.0, 11.0), (20.0, 16.5), (5.0, 16.5)], false));
            stroke(c, poly(&g, &[(7.5, 14.0), (5.0, 16.5), (7.5, 19.0)], false));
            if icon == Icon::RepeatOne {
                let (x, y) = g.p(12.0, 12.0);
                c.circle(x, y, 4.2 * g.u, color);
            }
        }
        Icon::Prev => {
            fill(c, poly(&g, &[(19.0, 4.5), (19.0, 19.5), (8.0, 12.0)], true));
            let (x, y) = g.p(5.0, 4.5);
            c.rounded_rect(x, y, 2.4 * g.u, 15.0 * g.u, 1.0 * g.u, color);
        }
        Icon::Next => {
            fill(c, poly(&g, &[(5.0, 4.5), (5.0, 19.5), (16.0, 12.0)], true));
            let (x, y) = g.p(16.6, 4.5);
            c.rounded_rect(x, y, 2.4 * g.u, 15.0 * g.u, 1.0 * g.u, color);
        }
        Icon::Play => {
            if let Some(path) = poly(&g, &[(7.5, 4.5), (7.5, 19.5), (19.5, 12.0)], true) {
                c.fill_path(&path, color);
                c.stroke_path(&path, 1.5 * g.u, color);
            }
        }
        Icon::Pause => {
            for x in [6.5, 14.0] {
                let (x, y) = g.p(x, 4.5);
                c.rounded_rect(x, y, 3.5 * g.u, 15.0 * g.u, 1.0 * g.u, color);
            }
        }
        Icon::Download => {
            stroke(c, arc_path(&g, 12.0, 12.0, 9.0, 0.0, 360.0));
            stroke(c, poly(&g, &[(12.0, 7.0), (12.0, 16.0)], false));
            stroke(c, poly(&g, &[(8.5, 12.5), (12.0, 16.0), (15.5, 12.5)], false));
        }
        Icon::Downloaded => {
            let (x, y) = g.p(12.0, 12.0);
            c.circle(x, y, 10.0 * g.u, color);
            // A filled disc with a dark arrow, so it reads on any accent colour.
            let dark = color.layer(Color::from_u8(0, 0, 0), 0.75);
            let mut b = PathBuilder::new();
            for (i, (px, py)) in [(12.0, 7.0), (12.0, 16.0)].into_iter().enumerate() {
                let (px, py) = g.p(px, py);
                if i == 0 { b.move_to(px, py) } else { b.line_to(px, py) }
            }
            if let Some(path) = b.finish() {
                c.stroke_path(&path, s, dark);
            }
            if let Some(path) = poly(&g, &[(8.5, 12.5), (12.0, 16.0), (15.5, 12.5)], false) {
                c.stroke_path(&path, s, dark);
            }
        }
        Icon::Queue => {
            stroke(c, poly(&g, &[(3.5, 6.0), (15.0, 6.0)], false));
            stroke(c, poly(&g, &[(3.5, 11.0), (15.0, 11.0)], false));
            stroke(c, poly(&g, &[(3.5, 16.0), (10.0, 16.0)], false));
            fill(c, poly(&g, &[(14.0, 13.0), (14.0, 21.0), (20.5, 17.0)], true));
        }
        Icon::More => {
            for x in [5.0, 12.0, 19.0] {
                let (x, y) = g.p(x, 12.0);
                c.circle(x, y, 1.9 * g.u, color);
            }
        }
        Icon::Trash => {
            stroke(c, poly(&g, &[(4.0, 6.5), (20.0, 6.5)], false));
            stroke(c, poly(&g, &[(9.0, 6.5), (9.0, 3.5), (15.0, 3.5), (15.0, 6.5)], false));
            stroke(c, poly(&g, &[(6.0, 6.5), (7.0, 20.5), (17.0, 20.5), (18.0, 6.5)], false));
        }
        Icon::Radio => {
            let (x, y) = g.p(12.0, 12.0);
            c.circle(x, y, 2.5 * g.u, color);
            stroke(c, arc_path(&g, 12.0, 12.0, 6.0, -60.0, 60.0));
            stroke(c, arc_path(&g, 12.0, 12.0, 6.0, 120.0, 240.0));
            stroke(c, arc_path(&g, 12.0, 12.0, 10.0, -50.0, 50.0));
            stroke(c, arc_path(&g, 12.0, 12.0, 10.0, 130.0, 230.0));
        }
    }
}
