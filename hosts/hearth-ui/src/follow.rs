//! The controller views scroll with the controller (the owner, Dec 1, 2026: "when moving down the page it needs to
//! scroll with it"). An app wraps the item the controller is on in `focused(..)` and after each move returns
//! `follow()`: the page (the innermost scrollable around the item) scrolls just enough to show the whole item, with a
//! little room around it, and doesn't move at all when the item is already in view.

use iced::advanced::widget::operation::{self, Operation, Outcome, Scrollable};
use iced::advanced::widget::Id;
use iced::widget::container;
use iced::{Element, Rectangle, Task, Vector};

/// The id of the item the controller is on (one per window: only the focused item gets it).
pub const FOCUS: &str = "hearth-pad-focus";
/// Room left above and below the item when the page scrolls to it.
const ROOM: f32 = 24.0;

/// The item the controller is on.
pub fn focused<'a, M: 'a>(e: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(e).id(Id::new(FOCUS)).into()
}

/// Where the page must scroll to show the item: None when it's already in view. `top` and `bottom` are the item's
/// place in the page (0 at the page's top), `offset` where the page is scrolled to, `view` how tall the shown part is.
pub fn offset_for(top: f32, bottom: f32, offset: f32, view: f32, page: f32) -> Option<f32> {
    let max = (page - view).max(0.0);
    let want = if top - ROOM < offset {
        top - ROOM
    } else if bottom + ROOM > offset + view {
        // taller than the view: show its top
        if bottom - top + 2.0 * ROOM > view { top - ROOM } else { bottom + ROOM - view }
    } else {
        return None;
    };
    let want = want.clamp(0.0, max);
    ((want - offset).abs() > 0.5).then_some(want)
}

/// The first pass: where the item is, and every scrollable it went past.
struct Find {
    seen: usize,
    pages: Vec<(usize, Rectangle, Rectangle, Vector)>,
    item: Option<Rectangle>,
}

impl Operation for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if self.item.is_none() && id == Some(&Id::new(FOCUS)) {
            self.item = Some(bounds);
        }
    }

    fn scrollable(&mut self, _id: Option<&Id>, bounds: Rectangle, content: Rectangle, translation: Vector, _state: &mut dyn Scrollable) {
        self.pages.push((self.seen, bounds, content, translation));
        self.seen += 1;
    }

    fn finish(&self) -> Outcome<()> {
        let Some(item) = self.item else { return Outcome::None };
        // the innermost page that scrolls up and down and holds the item (pages come outer first)
        let inside = |c: &Rectangle| item.y >= c.y - 0.5 && item.y + item.height <= c.y + c.height + 0.5 && item.x >= c.x - 0.5 && item.x <= c.x + c.width;
        let Some(&(n, view, content, tr)) = self.pages.iter().rev().find(|(_, v, c, _)| c.height > v.height + 0.5 && inside(c)) else { return Outcome::None };
        let top = item.y - content.y;
        match offset_for(top, top + item.height, tr.y, view.height, content.height) {
            Some(y) => Outcome::Chain(Box::new(ScrollNth { n, seen: 0, y })),
            None => Outcome::None,
        }
    }
}

/// The second pass: scroll that page (the n-th scrollable, in the same order) to y, its sideways place kept.
struct ScrollNth {
    n: usize,
    seen: usize,
    y: f32,
}

impl Operation for ScrollNth {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.seen <= self.n {
            operate(self);
        }
    }

    fn scrollable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _content: Rectangle, _translation: Vector, state: &mut dyn Scrollable) {
        if self.seen == self.n {
            state.scroll_to(operation::scrollable::AbsoluteOffset { x: None, y: Some(self.y) });
        }
        self.seen += 1;
    }
}

/// Scroll the page the item the controller is on sits in, so the whole item is in view (nothing moves when it
/// already is). Works on any page: the page needs no id, only the item `focused(..)`.
pub fn follow<M: Send + 'static>() -> Task<M> {
    iced::advanced::widget::operate(Find { seen: 0, pages: Vec::new(), item: None }).discard()
}

#[cfg(test)]
mod tests {
    use super::offset_for;

    #[test]
    fn stays_when_in_view() {
        assert_eq!(offset_for(100.0, 160.0, 0.0, 600.0, 2000.0), None);
    }

    #[test]
    fn scrolls_down_just_enough() {
        // item at 700..760 with a 600 tall view at 0: scroll so its bottom (plus room) is at the view's bottom
        assert_eq!(offset_for(700.0, 760.0, 0.0, 600.0, 2000.0), Some(184.0));
    }

    #[test]
    fn scrolls_up_to_show_the_top() {
        assert_eq!(offset_for(100.0, 160.0, 400.0, 600.0, 2000.0), Some(76.0));
        // never above the page's top
        assert_eq!(offset_for(10.0, 60.0, 400.0, 600.0, 2000.0), Some(0.0));
    }

    #[test]
    fn never_past_the_end() {
        assert_eq!(offset_for(1950.0, 1990.0, 0.0, 600.0, 2000.0), Some(1400.0));
    }
}
