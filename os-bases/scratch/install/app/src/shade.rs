//! Soft shadows and glows. iced's own, drawn by the processor, are laid over themselves again each time a part of the page is drawn
//! again (they aren't held to that part), so every step of the focus made the glow under a button brighter and a panel darker.
//! These are a pile of see-through shapes, each a little smaller, together as soft as the page's blur.

use crate::Msg;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{Border, Color, Element, Event, Length, Rectangle, Renderer, Shadow, Size, Theme, Vector};

struct Shade<'a> {
    inner: Element<'a, Msg>,
    r: f32,
    s: Shadow,
}

/// `el`, its corners `r` round, with a shadow under it.
pub fn shade<'a>(el: impl Into<Element<'a, Msg>>, r: f32, s: Shadow) -> Element<'a, Msg> {
    Element::new(Shade { inner: el.into(), r, s })
}

/// How much of a blurred edge there is `d` outside it (0 to 1), for a blur of `b`: the page's bell shape.
fn there(d: f32, b: f32) -> f32 {
    1.0 / (1.0 + (d / (b * 0.5) * 1.7).exp())
}

/// The shapes: how far each reaches outside, and how much of the colour it adds on top of the ones before.
fn pile(s: &Shadow) -> Vec<(f32, f32)> {
    let b = s.blur_radius.max(1.0);
    let inside = s.offset.y.abs().max(s.offset.x.abs()) + 2.0;
    let n = (b / 2.0).clamp(4.0, 28.0) as usize;
    let mut had = 0.0;
    (0..=n)
        .map(|i| {
            let d = b - (b + inside) * i as f32 / n as f32;
            let all = s.color.a * there(d, b);
            let more = 1.0 - (1.0 - all) / (1.0 - had);
            had = all;
            (d, more.max(0.0))
        })
        .collect()
}

impl Widget<Msg, Theme, Renderer> for Shade<'_> {
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        self.inner.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.inner.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.inner.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.inner.as_widget().diff(tree);
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.inner.as_widget_mut().layout(tree, renderer, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.inner.as_widget_mut().operate(tree, layout, renderer, op);
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds() + self.s.offset;
        for (d, a) in pile(&self.s) {
            let bounds = Rectangle { x: b.x - d, y: b.y - d, width: b.width + 2.0 * d, height: b.height + 2.0 * d };
            if a > 0.0 && bounds.width > 0.0 && bounds.height > 0.0 {
                renderer.fill_quad(renderer::Quad { bounds, border: Border { radius: (self.r + d).max(0.0).into(), ..Border::default() }, ..renderer::Quad::default() }, Color { a, ..self.s.color });
            }
        }
        self.inner.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Msg>, viewport: &Rectangle) {
        self.inner.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.inner.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Msg, Theme, Renderer>> {
        self.inner.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pile_is_as_dark_as_the_shadow_and_fades_out() {
        let s = Shadow { color: Color { a: 0.4, ..Color::BLACK }, offset: Vector::new(0.0, 10.0), blur_radius: 30.0 };
        let p = pile(&s);
        assert!(p[0].0 == 30.0 && p[0].1 < 0.02, "hardly there at its edge: {:?}", p[0]);
        assert!(p.windows(2).all(|w| w[1].0 < w[0].0) && p.iter().all(|x| x.1 < 0.12), "no step anybody sees");
        let all = 1.0 - p.iter().fold(1.0, |k, x| k * (1.0 - x.1));
        assert!(all > 0.25 && all <= 0.4, "{all}");
    }
}
