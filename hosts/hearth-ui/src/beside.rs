//! A setting's words with its control beside them, or under them when the window is too narrow for both. Before (Dec 26, 2026), a small screen or
//! 150 % left a row with long choices no room for its own name, and cut the choices off (red flag 16).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::Tree;
use iced::advanced::{overlay, renderer, Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

/// The least a row's words get beside its control.
const WORDS: f32 = 180.0;
/// Between the words and a control under them.
const UNDER: f32 = 10.0;

/// Whether the control goes under the words: beside them they'd have less than [`WORDS`].
fn goes_under(width: f32, icon: f32, control: f32, gap: f32) -> bool {
    let icon = if icon > 0.0 { icon + gap } else { 0.0 };
    control > 0.0 && width - icon - control - gap < WORDS
}

struct Beside<'a, M> {
    /// the icon (or nothing), the words, the control
    kids: [Element<'a, M>; 3],
    gap: f32,
}

/// `icon` (none: words from the edge), the words (as wide as they may be) and the control, `gap` apart, each in the middle of the row's height.
pub fn beside<'a, M: 'a>(icon: Option<Element<'a, M>>, words: impl Into<Element<'a, M>>, control: impl Into<Element<'a, M>>, gap: f32) -> Element<'a, M> {
    let icon = icon.unwrap_or_else(|| iced::widget::Space::new().into());
    Element::new(Beside { kids: [icon, words.into(), control.into()], gap })
}

impl<'a, M: 'a> Widget<M, Theme, Renderer> for Beside<'a, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max();
        let up_to = |w: f32| layout::Limits::new(Size::ZERO, Size::new(w.max(0.0), max.height));
        let gap = self.gap;
        let [ki, kw, kc] = &mut self.kids;
        let [ti, tw, tc] = &mut tree.children[..] else { return layout::Node::new(Size::ZERO) };
        let icon = ki.as_widget_mut().layout(ti, renderer, &up_to(max.width));
        let left = if icon.size().width > 0.0 { icon.size().width + gap } else { 0.0 };
        // (one that takes all the width there is, like a text field, gets half, as beside the words in a plain row)
        let fills = matches!(kc.as_widget().size().width, Length::Fill | Length::FillPortion(_));
        let control = kc.as_widget_mut().layout(tc, renderer, &up_to(if fills { (max.width - left - gap) / 2.0 } else { max.width }));
        let (cw, ch) = (control.size().width, control.size().height);
        if goes_under(max.width, icon.size().width, cw, gap) {
            let words = kw.as_widget_mut().layout(tw, renderer, &up_to(max.width - left));
            let control = if fills { kc.as_widget_mut().layout(tc, renderer, &up_to(max.width - left)) } else { control };
            let (cw, ch) = (control.size().width, control.size().height);
            let top = icon.size().height.max(words.size().height);
            // under the words, or from the row's edge when it needs that much
            let x = if left + cw <= max.width { left } else { 0.0 };
            let (iy, wy) = ((top - icon.size().height) / 2.0, (top - words.size().height) / 2.0);
            return layout::Node::with_children(
                Size::new(max.width, top + UNDER + ch),
                vec![icon.move_to(Point::new(0.0, iy)), words.move_to(Point::new(left, wy)), control.move_to(Point::new(x, top + UNDER))],
            );
        }
        let room = max.width - left - if cw > 0.0 { cw + gap } else { 0.0 };
        let words = kw.as_widget_mut().layout(tw, renderer, &up_to(room));
        let h = icon.size().height.max(words.size().height).max(ch);
        let (iy, wy) = ((h - icon.size().height) / 2.0, (h - words.size().height) / 2.0);
        layout::Node::with_children(
            Size::new(max.width, h),
            vec![icon.move_to(Point::new(0.0, iy)), words.move_to(Point::new(left, wy)), control.move_to(Point::new(max.width - cw, (h - ch) / 2.0))],
        )
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        for ((k, t), l) in self.kids.iter().zip(&tree.children).zip(layout.children()) {
            k.as_widget().draw(t, renderer, theme, style, l, cursor, viewport);
        }
    }
    fn children(&self) -> Vec<Tree> {
        self.kids.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.kids);
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.kids.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()).for_each(|((k, t), l)| k.as_widget_mut().operate(t, l, renderer, operation));
        });
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        for ((k, t), l) in self.kids.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            k.as_widget_mut().update(t, event, l, cursor, renderer, clipboard, shell, viewport);
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.kids.iter().zip(&tree.children).zip(layout.children()).map(|((k, t), l)| k.as_widget().mouse_interaction(t, l, cursor, viewport, renderer)).max().unwrap_or_default()
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(&mut self.kids, tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_goes_under_only_when_the_words_would_have_no_room() {
        // Bar and dock's Layout (three long choices) in Settings at 1280 x 800, at 150 % of it, and on a big screen
        assert!(!goes_under(1100.0, 40.0, 430.0, 16.0));
        assert!(goes_under(480.0, 40.0, 430.0, 16.0));
        // a switch, or nothing, always beside
        assert!(!goes_under(346.0, 40.0, 46.0, 16.0));
        assert!(!goes_under(200.0, 40.0, 0.0, 16.0));
    }
}
