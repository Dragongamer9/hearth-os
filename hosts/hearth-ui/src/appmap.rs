//! What a Hearth app shows, for Hearth Pilot (its checklist line 36: "an app map for Hearth's own apps"). Hearth's
//! apps draw themselves (iced), so unlike GTK or Qt apps they publish nothing to the screen reader Hearth Pilot reads
//! first. Instead every app's window (describe::with_bar, which every app takes around its view) is wrapped in
//! [`mapped`]: while Hearth Pilot is running, after the window's layout changes and it's drawn again, the app writes
//! its buttons, text boxes and words, each with where it is in the window, to
//! `$XDG_RUNTIME_DIR/hearth-apps/<pid>.json` (whole, through a temporary file). Hearth Pilot's see.py reads the file of
//! the window in front (Firebox's firebox-windows.json says which process it is and where its window is).
//!
//! At rest it costs nothing: it only looks when the window was laid out again and is drawn or touched, never on a timer, and
//! writes nothing while Hearth Pilot isn't running (its socket isn't there).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::operation::{Focusable, Operation, Scrollable, TextInput};
use iced::advanced::widget::{tree, Id, Tree};
use iced::advanced::{overlay, Clipboard, Shell, Widget};
use iced::{mouse, window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// the window was laid out again since the map was last written
static DIRTY: AtomicBool = AtomicBool::new(true);

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

static CHECKED_AT: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Hearth Pilot is running (it answers on this socket: hearth-pilot's link.rs). Looked at no more than twice a
/// second, so moving the mouse costs nothing.
pub fn pilot_running() -> bool {
    let now = now_ms();
    if now.saturating_sub(CHECKED_AT.load(Ordering::Relaxed)) < 500 {
        return RUNNING.load(Ordering::Relaxed);
    }
    let on = runtime().join("hearth-pilot.sock").exists();
    RUNNING.store(on, Ordering::Relaxed);
    CHECKED_AT.store(now, Ordering::Relaxed);
    on
}

/// Where this app's map goes.
pub fn map_file() -> PathBuf {
    runtime().join("hearth-apps").join(format!("{}.json", std::process::id()))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// One thing on the window: a button (or anything pressed through its words), a text box, or words.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub role: &'static str,
    pub name: String,
    pub value: String,
    pub bounds: Rectangle,
    pub focused: bool,
}

/// Walks the app's widgets (iced's Operation) and keeps what a person would see: words, the box round a button's
/// words, and text boxes, moved by how far their list is scrolled and left out when scrolled out of sight.
#[derive(Default)]
pub struct Collect {
    /// (how far scrolled, what's visible) for the widgets being walked now
    shift: Vec<(Vector, Rectangle)>,
    /// a scrollable just met: applies to the children walked next
    pending: Option<(Vector, Rectangle)>,
    /// containers round the widgets being walked now, innermost last
    boxes: Vec<Rectangle>,
    pending_box: Option<Rectangle>,
    window: Rectangle,
    pub items: Vec<Item>,
}

impl Collect {
    pub fn new(window: Rectangle) -> Self {
        Collect { window, ..Default::default() }
    }

    fn place(&self, b: Rectangle) -> Option<Rectangle> {
        let (by, clip) = self.shift.last().copied().unwrap_or((Vector::new(0.0, 0.0), self.window));
        let r = Rectangle { x: b.x - by.x, y: b.y - by.y, ..b };
        let seen = r.intersection(&clip)?.intersection(&self.window)?;
        (seen.width >= 2.0 && seen.height >= 2.0).then_some(r)
    }

    /// A list scrolled by `translation`, showing `bounds`: the widgets walked next are inside it.
    fn scrolled(&mut self, bounds: Rectangle, translation: Vector) {
        self.pending = Some((translation, bounds));
        self.pending_box = None;
    }

    /// The box a click on these words lands in: the smallest container round them that's button-sized.
    fn button_round(&self, words: Rectangle) -> Option<Rectangle> {
        self.boxes.iter().rev().find_map(|c| {
            let r = self.place(*c)?;
            let holds = r.x <= words.x + 1.0 && r.y <= words.y + 1.0 && r.x + r.width + 1.0 >= words.x + words.width && r.y + r.height + 1.0 >= words.y + words.height;
            let sized = r.height <= (words.height * 3.0).max(64.0) && r.width <= 640.0 && r.width < self.window.width * 0.9;
            (holds && sized && (r.width > words.width + 4.0 || r.height > words.height + 4.0)).then_some(r)
        })
    }
}

impl Operation for Collect {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let shifted = self.pending.take().map(|(t, clip)| {
            let (by, outer) = self.shift.last().copied().unwrap_or((Vector::new(0.0, 0.0), self.window));
            let seen = Rectangle { x: clip.x - by.x, y: clip.y - by.y, ..clip }.intersection(&outer).unwrap_or(Rectangle::new(iced::Point::ORIGIN, Size::ZERO));
            self.shift.push((by + t, seen));
        });
        let boxed = self.pending_box.take().map(|b| self.boxes.push(b));
        operate(self);
        if boxed.is_some() {
            self.boxes.pop();
        }
        if shifted.is_some() {
            self.shift.pop();
        }
    }

    fn container(&mut self, _id: Option<&Id>, bounds: Rectangle) {
        self.pending_box = Some(bounds);
    }

    fn scrollable(&mut self, _id: Option<&Id>, bounds: Rectangle, _content: Rectangle, translation: Vector, _state: &mut dyn Scrollable) {
        self.scrolled(bounds, translation);
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            let Some(at) = self.place(bounds) else { return };
            if let Some(it) = self.items.iter_mut().rev().find(|i| i.role == "entry" && i.bounds == at) {
                it.focused = true;
            }
        }
    }

    fn text_input(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn TextInput) {
        if let Some(r) = self.place(bounds) {
            self.items.push(Item { role: "entry", name: String::new(), value: state.text().chars().take(200).collect(), bounds: r, focused: false });
        }
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return;
        }
        let Some(r) = self.place(bounds) else { return };
        match self.button_round(r) {
            // a second line of words in the same button joins its name ("Install" + "Steam")
            Some(b) => match self.items.iter_mut().find(|i| i.role == "button" && i.bounds == b) {
                Some(it) if it.name.chars().count() < 120 => {
                    it.name.push(' ');
                    it.name.push_str(&words);
                }
                Some(_) => {}
                None => self.items.push(Item { role: "button", name: words, value: String::new(), bounds: b, focused: false }),
            },
            None => self.items.push(Item { role: "label", name: words, value: String::new(), bounds: r, focused: false }),
        }
    }
}

/// The map as the file holds it.
pub fn to_json(items: &[Item], window: Size) -> Value {
    let list: Vec<Value> = items
        .iter()
        .take(400)
        .map(|i| {
            json!({
                "role": i.role,
                "name": i.name.chars().take(120).collect::<String>(),
                "value": i.value,
                "box": [i.bounds.x.round() as i64, i.bounds.y.round() as i64, i.bounds.width.round() as i64, i.bounds.height.round() as i64],
                "focused": i.focused,
                "can_press": i.role == "button",
                "can_type": i.role == "entry",
            })
        })
        .collect();
    json!({"version": 1, "pid": std::process::id(), "at": now_ms(), "width": window.width.round() as i64, "height": window.height.round() as i64, "elements": list})
}

fn write(v: &Value) {
    let path = map_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

struct Mapped<'a, M> {
    content: Element<'a, M>,
}

/// An app's whole window, telling Hearth Pilot what's on it (see the top of this file). At rest it only passes
/// everything on.
pub fn mapped<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    Element::new(Mapped { content })
}

impl<'a, M: 'a> Widget<M, Theme, Renderer> for Mapped<'a, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        DIRTY.store(true, Ordering::Relaxed);
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation)
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        // after a new layout, drawn: write the map (only while Hearth Pilot is running; else it's left to the next
        // time, so a map is there soon after Hearth Pilot starts)
        // (also on your own mouse, keys or the window being focused: a window at rest, laid out before Hearth Pilot
        // started, is never drawn again by itself, so it maps as soon as anything happens to it)
        let moment = matches!(event, Event::Window(window::Event::RedrawRequested(_) | window::Event::Focused) | Event::Mouse(_) | Event::Keyboard(_) | Event::Touch(_));
        if moment {
            if DIRTY.load(Ordering::Relaxed) && pilot_running() {
                let b = layout.bounds();
                let mut c = Collect::new(Rectangle { x: 0.0, y: 0.0, width: b.width, height: b.height });
                self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut c);
                write(&to_json(&c.items, b.size()));
                DIRTY.store(false, Ordering::Relaxed);
            }
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        Rectangle { x, y, width: w, height: h }
    }

    #[test]
    fn a_buttons_words_name_the_button_and_its_box_is_the_buttons() {
        let mut c = Collect::new(r(0.0, 0.0, 1200.0, 800.0));
        // the window's column, then a button (its container) holding two lines of words
        c.container(None, r(0.0, 0.0, 1200.0, 800.0));
        c.traverse(&mut |op| {
            op.container(None, r(100.0, 300.0, 160.0, 40.0));
            op.traverse(&mut |op| {
                op.text(None, r(112.0, 304.0, 60.0, 16.0), "Install");
                op.text(None, r(112.0, 320.0, 50.0, 14.0), "Steam");
            });
            op.text(None, r(20.0, 20.0, 300.0, 30.0), "  Your   games ");
        });
        assert_eq!(c.items.len(), 2);
        assert_eq!((c.items[0].role, c.items[0].name.as_str(), c.items[0].bounds), ("button", "Install Steam", r(100.0, 300.0, 160.0, 40.0)));
        assert_eq!((c.items[1].role, c.items[1].name.as_str()), ("label", "Your games"));
        let v = to_json(&c.items, Size::new(1200.0, 800.0));
        assert_eq!(v["elements"][0]["box"], json!([100, 300, 160, 40]));
        assert_eq!(v["elements"][0]["can_press"], json!(true));
        assert_eq!(v["elements"][1]["can_press"], json!(false));
    }

    #[test]
    fn scrolled_lists_are_where_they_are_drawn_and_out_of_sight_is_left_out() {
        let mut c = Collect::new(r(0.0, 0.0, 800.0, 600.0));
        c.scrolled(r(0.0, 100.0, 800.0, 200.0), Vector::new(0.0, 500.0));
        c.traverse(&mut |op| {
            op.text(None, r(10.0, 650.0, 100.0, 20.0), "Row 30");
            op.text(None, r(10.0, 130.0, 100.0, 20.0), "Row 1");
        });
        assert_eq!(c.items.len(), 1, "Row 1 is scrolled out of sight");
        assert_eq!(c.items[0].bounds, r(10.0, 150.0, 100.0, 20.0));
    }
}
