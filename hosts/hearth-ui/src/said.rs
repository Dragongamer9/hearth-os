//! What happens in an app's window, for the one log (`onelog`, os-bases/scratch/LOGS.md): what was pressed, by the words that stand on it.
//! `watch` goes round everything a window shows (ui::edges does it, so nearly every app has it) and only passes on, until something in it took
//! a click: then the control under the pointer is looked up. At rest, and while nothing is pressed, it does nothing.

use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{tree, Id, Tree};
use iced::advanced::{layout, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{mouse, touch, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use crate::onelog;

static PRESSED: Mutex<Option<Instant>> = Mutex::new(None);
/// The press that's on now did its thing already.
static DONE: AtomicBool = AtomicBool::new(false);
static PAGE: Mutex<String> = Mutex::new(String::new());

/// The page that's open, by its own id (never a name of somebody's): said with what's pressed on it.
pub fn page(id: &str) {
    let mut p = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if *p != id {
        *p = id.into();
    }
}

/// Somebody pressed something a moment ago: what's done now is their doing.
pub fn just_pressed() -> bool {
    PRESSED.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_secs() < 3)
}

/// Pressed with the keys or the controller: `texts` stand on the control that had the focus.
pub fn pressed(texts: Vec<String>) {
    *PRESSED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    if texts.is_empty() {
        return;
    }
    onelog::pressed(texts, &PAGE.lock().unwrap_or_else(|e| e.into_inner()));
}

/// How tall a control can be: something taller took the click for what's in it, and has no name of its own.
const TALLEST: f32 = 240.0;

struct Spot {
    under: bool,
    tall: f32,
    texts: Vec<String>,
}

/// Looks for what's under the pointer: every box it's in, with the words inside.
struct Under {
    at: Option<Point>,
    next: Option<(Rectangle, Option<Vector>)>,
    open: Vec<usize>,
    spots: Vec<Spot>,
}

impl Operation for Under {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let was = self.at;
        let opened = self.next.take().map(|(b, moved)| {
            let under = self.at.is_some_and(|p| b.contains(p));
            // (what's in a page that's scrolled is where it would be if it weren't)
            self.at = if under { self.at.map(|p| moved.map_or(p, |m| p + m)) } else { None };
            self.spots.push(Spot { under, tall: b.height, texts: Vec::new() });
            self.open.push(self.spots.len() - 1);
        });
        operate(self);
        if opened.is_some() {
            self.open.pop();
        }
        self.at = was;
    }
    fn container(&mut self, _: Option<&Id>, bounds: Rectangle) {
        self.next = Some((bounds, None));
    }
    fn scrollable(&mut self, _: Option<&Id>, bounds: Rectangle, _: Rectangle, moved: Vector, _: &mut dyn Scrollable) {
        self.next = Some((bounds, Some(moved)));
    }
    fn text(&mut self, _: Option<&Id>, _: Rectangle, text: &str) {
        for i in &self.open {
            let t = &mut self.spots[*i].texts;
            if t.len() < 6 {
                t.push(text.chars().take(200).collect());
            }
        }
    }
}

impl Under {
    /// The words on the topmost control under the pointer. What's drawn later is on top, and a box comes before what's in it.
    fn words(self) -> Vec<String> {
        self.spots.into_iter().rev().find(|s| s.under && !s.texts.is_empty()).filter(|s| s.tall <= TALLEST).map(|s| s.texts).unwrap_or_default()
    }
}

struct Watch<'a, M> {
    content: Element<'a, M>,
}

pub fn watch<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let content = content.into();
    if !onelog::on() {
        return content;
    }
    Element::new(Watch { content })
}

impl<'a, M: 'a> Widget<M, Theme, Renderer> for Watch<'a, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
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
        // (a button does what it does when it's let go, a row of a list as it's pressed: whichever it is, it's one line)
        let down = matches!(event, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }));
        let up = matches!(event, Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. }));
        if up || down {
            // (before it's passed on: what the press starts asks whether somebody pressed)
            *PRESSED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        let did = !shell.is_empty();
        let now = if down {
            DONE.store(did, Ordering::Relaxed);
            did
        } else {
            up && !DONE.swap(false, Ordering::Relaxed) && (did || shell.is_event_captured())
        };
        if now {
            if let Some(at) = cursor.position() {
                let mut u = Under { at: Some(at), next: None, open: Vec::new(), spots: Vec::new() };
                self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut u);
                pressed(u.words());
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

// ------------------------------------------------------------------ what's done, and what's saved

/// A program an app ran, by its name and its first word: what went wrong always, what worked when it was a change or somebody's doing.
pub fn ran(cmd: &[String], words: &str, o: &crate::run::Output, ms: u64) {
    if !onelog::on() {
        return;
    }
    let kind = crate::run::kind_of(cmd);
    let wrong = !o.ok || o.out.trim_start().starts_with("error: ");
    if !wrong && kind != crate::run::Kind::Change && (kind == crate::run::Kind::Read || !just_pressed()) {
        return;
    }
    let mut w = cmd.iter().skip_while(|x| matches!(x.rsplit('/').next(), Some("python3" | "timeout" | "nice" | "pkexec" | "env")) || x.starts_with('-') || x.chars().all(|c| c.is_ascii_digit()));
    let Some(prog) = w.next() else { return };
    let verb = w.next().filter(|v| (2..=30).contains(&v.len()) && v.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !v.starts_with('-')).map(|v| format!(" {v}")).unwrap_or_default();
    let name = prog.rsplit('/').next().unwrap_or("");
    let what = if words.is_empty() { format!("{name}{verb}") } else { format!("{words}: {name}{verb}") };
    onelog::asked(what, prog.starts_with('/').then(|| prog.clone()), if wrong { Some(o.why()).filter(|w| !w.is_empty()).unwrap_or_else(|| format!("it ended with {}", o.code)) } else { String::new() }, ms);
}

/// A value as it may be written: switches, numbers and short words of Hearth's own. Anything else can be theirs.
fn plain(key: &str, v: Option<&serde_json::Value>) -> String {
    use serde_json::Value as V;
    let theirs = ["path", "wallpaper", "place", "city", "town", "lat", "lon", "text", "note", "word", "name", "title", "url", "home", "custom", "key", "code", "pass"].iter().any(|w| key.to_ascii_lowercase().contains(w));
    match v {
        None | Some(V::Null) => "not set".into(),
        Some(V::Bool(b)) => b.to_string(),
        Some(V::Number(n)) if !theirs => n.to_string(),
        Some(V::String(s)) if !theirs && s.len() <= 32 && !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "#:_-".contains(c)) => s.clone(),
        Some(V::String(s)) if s.is_empty() => "the usual".into(),
        Some(V::Array(_) | V::Object(_)) => "(a list)".into(),
        _ => "(their own)".into(),
    }
}

/// settings_file.rs calls it for each file it changed.
pub fn saved(file: &std::path::Path, was: &serde_json::Map<String, serde_json::Value>, now: &serde_json::Map<String, serde_json::Value>) {
    let f = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut keys: Vec<&String> = was.keys().chain(now.keys()).filter(|k| was.get(*k) != now.get(*k)).collect();
    keys.sort();
    keys.dedup();
    // (a key can be somebody's word too: only those that look like Hearth's)
    let said: Vec<String> = keys.iter().filter(|k| k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).take(8).map(|k| format!("{k} was {}, now {}", plain(k, was.get(*k)), plain(k, now.get(*k)))).collect();
    let more = keys.len() - said.len();
    if !keys.is_empty() {
        onelog::noted(format!("a setting is saved in {f}: {}{}", said.join("; "), if more > 0 { format!(" (and {more} more)") } else { String::new() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::widget::operation::Operation as O;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        Rectangle { x, y, width: w, height: h }
    }

    #[test]
    fn the_control_under_the_pointer_by_its_words() {
        let look = |at: Point| {
            let mut u = Under { at: Some(at), next: None, open: vec![], spots: vec![] };
            O::container(&mut u, None, r(0.0, 0.0, 800.0, 600.0));
            u.traverse(&mut |o| {
                // a row: words on the left, a switch without any on the right
                o.container(None, r(0.0, 100.0, 800.0, 60.0));
                o.traverse(&mut |o| {
                    o.container(None, r(10.0, 110.0, 300.0, 40.0));
                    o.traverse(&mut |o| {
                        o.text(None, r(10.0, 110.0, 100.0, 20.0), "Night light");
                        o.text(None, r(10.0, 130.0, 100.0, 20.0), "Warmer colors");
                    });
                    o.container(None, r(700.0, 110.0, 50.0, 20.0));
                    o.traverse(&mut |_| {});
                });
                o.container(None, r(0.0, 200.0, 100.0, 30.0));
                o.traverse(&mut |o| o.text(None, r(0.0, 200.0, 100.0, 30.0), "Under it"));
                // a window over it all, drawn later
                o.container(None, r(0.0, 190.0, 200.0, 60.0));
                o.traverse(&mut |o| o.text(None, r(0.0, 190.0, 100.0, 30.0), "Over it"));
            });
            u.words()
        };
        assert_eq!(look(Point::new(720.0, 120.0)), ["Night light", "Warmer colors"], "on the switch: the row's words");
        assert_eq!(look(Point::new(20.0, 120.0)), ["Night light", "Warmer colors"]);
        assert_eq!(look(Point::new(20.0, 210.0)), ["Over it"], "the topmost one");
        assert!(look(Point::new(500.0, 500.0)).is_empty(), "the bare page has no name");
    }

    #[test]
    fn values_that_can_be_somebodys_are_not_written() {
        use serde_json::json;
        assert_eq!(plain("nightLight", Some(&json!(true))), "true");
        assert_eq!(plain("look", Some(&json!("steam"))), "steam");
        assert_eq!(plain("wallpaper", Some(&json!("/home/chris/me.png"))), "(their own)");
        assert_eq!(plain("weatherPlace", Some(&json!("Denver"))), "(their own)");
        assert_eq!(plain("greeting", Some(&json!("hello my love"))), "(their own)");
        assert_eq!(plain("pins", Some(&json!(["a"]))), "(a list)");
        assert_eq!(plain("look", None), "not set");
    }
}
