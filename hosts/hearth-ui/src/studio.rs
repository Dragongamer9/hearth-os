//! Drag and drop in every Hearth app (drag-drop board 3, "The same in every app"; board 2's side panel for any part).
//! The rules are in studio_model.rs; this is how it looks and how it's done with the pointer, built once here so every
//! Hearth app made with hearth-ui has all of it.
//!
//! Works as Blocks does on the desktop (the owner, Dec 22, 2026: "everyhting needs to be inder the new one"): the app's
//! window steps back whole, its blocks sit beside it (Describe it on top of them), the tools along the top, so nothing
//! being edited is covered. Drag a part and the others make room (Alt: anywhere, over them too); drag any edge along its
//! whole length, or a corner; − takes a part away and Blocks keeps it under Taken away; Undo, Redo, Done.
//! The parts are outlined (dashed, accent) with what each is and its size ("SIDEBAR · 216 px · DRAG ITS EDGE"); the
//! app's blocks: Find a block, All / Buttons / Panes / Info / Your own, MAKE YOUR OWN; the toolbar: Undo, Redo, Snap to
//! grid · 8 px, Guides, Layers, Start from, Menus…, Blocks, Cancel, Try it, Done. A block is dragged into any bar (a lit line where it lands) or anywhere in the
//! window; a placed block is dragged anywhere else; a part is dragged anywhere in its page (not only to its sides) and
//! sized by its edges, with a guide and a note when it lines up with something ("Preview: 514 px · lined up with
//! Search"). Right-click any part › Customize opens board 2's side panel for it (Look, Shows, Does, Place, When, Motion),
//! and every setting there is applied to the part as you go.
//!
//! Nothing is written until Keep this (hearth-layout app-keep: settings_file, atomic, a .bak, merged); Cancel and Esc
//! leave everything as it was kept; Try it uses the app as it would be, still without keeping it. What's kept can never
//! stop an app from starting: a page whose kept part can't be read is the app's own page.
//!
//! Light at rest: none of this is drawn or measured unless the app is being edited or has something kept here.

use crate::blocks::{self, PageDef};
use crate::describe::{DMsg, Describe};
use crate::run;
use crate::studio_model::{self as sm, Add, Anchors, Draft, PageDraft, Session, Side, Style, R};
use crate::theme::Pal;
use crate::ui::{self, t, tm, ts, G};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{tree, Tree};
use iced::advanced::{overlay, Clipboard, Renderer as _, Shell, Widget};
use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::text::Wrapping;
use iced::widget::{column, container, mouse_area, opaque, pin, row, scrollable, slider, stack, text_input, Column, Row, Space};
use iced::{keyboard, mouse, Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Shadow, Size, Task, Theme, Vector};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The guides' blue (board 3: the line and the note when an edge lines up).
pub const BLUE: Color = Color::from_rgb(0.36, 0.62, 0.95);

// ------------------------------------------------------------------ each app's own blocks

/// One block in the app's blocks window: its id (the app's action, pane or info by that id), its name, its icon.
#[derive(Debug, Clone, Copy)]
pub struct Tile {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: G,
}

pub const fn tile(id: &'static str, title: &'static str, icon: G) -> Tile {
    Tile { id, title, icon }
}

/// One of the app's menus, for Menus…: its id (the zone "menu:<id>"), its name, its items (id, name) in their order.
#[derive(Debug, Clone, Copy)]
pub struct MenuDef {
    pub id: &'static str,
    pub title: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

/// What an app has to drag in (its blocks window): its buttons (its own actions), its panes (its own views), its info
/// (its own values), the page panes go in, the bars that hand over their pieces one by one (so a block lands between
/// them), and its menus.
#[derive(Debug, Clone, Copy)]
pub struct Kit {
    /// as the blocks window says it: "Files" ("Files' blocks", "drag into Files")
    pub name: &'static str,
    pub buttons: &'static [Tile],
    pub panes: &'static [Tile],
    pub info: &'static [Tile],
    pub pane_page: &'static str,
    pub bars: &'static [(&'static str, &'static str)],
    pub menus: &'static [MenuDef],
}

/// The right-click menu every part has (outside editing), for Menus…
pub const PART_MENU: MenuDef = MenuDef { id: "part", title: "The right-click menu on any part", items: &[("customize", "Customize…"), ("edit-layout", "Edit layout"), ("hide-this", "Hide this"), ("describe-it", "Describe it…")] };

impl Kit {
    fn possessive(&self) -> String {
        if self.name.ends_with('s') { format!("{}'", self.name) } else { format!("{}'s", self.name) }
    }
    fn button(&self, id: &str) -> Option<&'static Tile> {
        self.buttons.iter().find(|t| t.id == id)
    }
    fn tile_of(&self, block: &str) -> Option<&'static Tile> {
        match block.split_once(':') {
            Some(("act", id)) => self.buttons.iter().find(|t| t.id == id),
            Some(("pane", id)) => self.panes.iter().find(|t| t.id == id),
            Some(("info", id)) => self.info.iter().find(|t| t.id == id),
            _ => None,
        }
    }
}

/// The glyph by its name (studio_model ICONS).
pub fn glyph_of(name: &str) -> Option<G> {
    Some(match name {
        "check" => G::Check,
        "arrow" => G::Arrow,
        "plus" => G::Plus,
        "close" => G::Close,
        "search" => G::Search,
        "gear" => G::Gear,
        "chevron" => G::Chevron,
        "dots" => G::Dots,
        "folder" => G::Folder,
        "leaf" => G::Leaf,
        "stop" => G::Stop,
        "play" => G::Play,
        "grid" => G::Grid,
        "pulse" => G::Pulse,
        "list" => G::List,
        "clock" => G::Clock,
        "users" => G::Users,
        "rocket" => G::Rocket,
        "cog" => G::Cog,
        "down" => G::Down,
        "home" => G::Home,
        "wifi" => G::Wifi,
        "bt" => G::Bt,
        "display" => G::Display,
        "palette" => G::Palette,
        "power" => G::Power,
        "shield" => G::Shield,
        "user" => G::User,
        "pad" => G::Pad,
        "server" => G::Server,
        "link" => G::Link,
        "update" => G::Update,
        "access" => G::Access,
        "store" => G::Store,
        "sound" => G::Sound,
        "drive" => G::Drive,
        "moon" => G::Moon,
        "info" => G::Info,
        "camera" => G::Camera,
        "keyboard" => G::Keyboard,
        "mouse" => G::Mouse,
        "menu" => G::Menu,
        "doc" => G::Doc,
        "columns" => G::Columns,
        "asterisk" => G::Asterisk,
        "sync" => G::Sync,
        "pencil" => G::Pencil,
        "help" => G::Help,
        "bell" => G::Bell,
        "tasks" => G::Tasks,
        "reliability" => G::Reliability,
        _ => return None,
    })
}

// ------------------------------------------------------------------ where everything was drawn

/// One thing drawn and where (window coordinates): kind 0 a page (id ""), 1 one of its parts, 2 a block dragged in
/// (id its uid, `part` its bar), 3 a piece of a bar (id the piece's, `part` its bar).
#[derive(Debug, Clone)]
pub struct Rec {
    pub at: Instant,
    pub kind: u8,
    pub page: &'static str,
    pub part: &'static str,
    pub id: String,
    pub title: String,
    pub rect: Rectangle,
}

/// Where the parts were drawn the last time the window being edited was drawn (only while it's edited): what was
/// drawn in the last frame (a part no longer drawn is passed over).
#[derive(Debug, Default)]
pub struct Geo {
    pub recs: Vec<Rec>,
}

fn rr(r: Rectangle) -> R {
    R::new(r.x, r.y, r.width, r.height)
}
fn rect(r: R) -> Rectangle {
    Rectangle { x: r.x, y: r.y, width: r.w.max(0.0), height: r.h.max(0.0) }
}

impl Geo {
    fn put(&mut self, kind: u8, page: &'static str, part: &'static str, id: &str, title: &str, r: Rectangle) {
        let g = Instant::now();
        match self.recs.iter_mut().find(|x| x.kind == kind && x.page == page && x.part == part && x.id == id) {
            Some(x) => {
                x.at = g;
                x.rect = r;
                if x.title != title {
                    x.title = title.to_string();
                }
            }
            None => self.recs.push(Rec { at: g, kind, page, part, id: id.to_string(), title: title.to_string(), rect: r }),
        }
    }
    fn now(&self) -> impl Iterator<Item = &Rec> {
        let last = self.recs.iter().map(|r| r.at).max();
        self.recs.iter().filter(move |r| last.map(|l| l.duration_since(r.at) < Duration::from_millis(60)).unwrap_or(false) && r.rect.width > 0.5 && r.rect.height > 0.5)
    }
    /// The outermost page drawn (the one editing sits over).
    pub fn root(&self) -> Option<&'static str> {
        self.now().filter(|r| r.kind == 0).max_by(|a, b| rr(a.rect).area().total_cmp(&rr(b.rect).area())).map(|r| r.page)
    }
    pub fn page(&self, page: &str) -> Option<R> {
        self.now().find(|r| r.kind == 0 && r.page == page).map(|r| rr(r.rect))
    }
    pub fn part(&self, page: &str, id: &str) -> Option<R> {
        self.now().find(|r| r.kind == 1 && r.page == page && r.id == id).map(|r| rr(r.rect))
    }
    pub fn add(&self, page: &str, uid: &str) -> Option<R> {
        self.now().find(|r| r.kind == 2 && r.page == page && r.id == uid).map(|r| rr(r.rect))
    }
    fn pages(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = Vec::new();
        for r in self.now().filter(|r| r.kind == 0) {
            if !v.contains(&r.page) {
                v.push(r.page);
            }
        }
        v
    }
    /// A part that holds a whole other page (Files' panes, with the sidebar, folder and preview in them).
    fn holder(&self, r: &Rec) -> bool {
        let me = rr(r.rect);
        self.now().any(|o| o.kind == 0 && o.page != r.page && me.holds(&rr(o.rect)) || (o.kind == 0 && o.page != r.page && (rr(o.rect).w - me.w).abs() < 2.0 && (rr(o.rect).h - me.h).abs() < 2.0 && (o.rect.x - me.x).abs() < 2.0 && (o.rect.y - me.y).abs() < 2.0))
    }
    fn hash(&self) -> u64 {
        let mut h: u64 = 1469598103934665603;
        for r in self.now() {
            for v in [r.kind as i64, r.rect.x as i64, r.rect.y as i64, r.rect.width as i64, r.rect.height as i64, r.id.len() as i64] {
                h = (h ^ v as u64).wrapping_mul(1099511628211);
            }
        }
        h
    }
    /// The lines an edge can line up with: every other part's, block's and bar piece's left and right edges (or top
    /// and bottom), with what it is.
    fn lines(&self, across: bool, skip: &str) -> Vec<(f32, String)> {
        let mut v = Vec::new();
        for r in self.now().filter(|r| r.kind != 0 && r.id != skip) {
            let name = short(&r.title);
            if across {
                v.push((r.rect.x, name.clone()));
                v.push((r.rect.x + r.rect.width, name));
            } else {
                v.push((r.rect.y, name.clone()));
                v.push((r.rect.y + r.rect.height, name));
            }
        }
        v
    }
}

/// "The navigation pane" → "Navigation pane" (labels and notes).
fn short(title: &str) -> String {
    let s = title.strip_prefix("The ").or_else(|| title.strip_prefix("the ")).unwrap_or(title);
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

thread_local! {
    /// The pages that sit in something that scrolls with no height of their own (the G15 app's): their parts are kept
    /// from the page's top only, so the page is as tall as what's in it (Dec 22: laid out in a scroll, a page like that
    /// had no height at all, and everything in it was gone the moment a part was sized).
    static LOOSE: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}
fn set_loose(page: &'static str, on: bool) {
    LOOSE.with(|l| {
        let mut l = l.borrow_mut();
        match (l.iter().position(|p| *p == page), on) {
            (None, true) => l.push(page),
            (Some(i), false) => {
                l.remove(i);
            }
            _ => {}
        }
    });
}
fn is_loose(page: &str) -> bool {
    LOOSE.with(|l| l.borrow().iter().any(|p| *p == page))
}

/// Records where its content was drawn (while the window is being edited).
struct Spot<'a, M> {
    content: Element<'a, M>,
    geo: &'a RefCell<Geo>,
    kind: u8,
    page: &'static str,
    part: &'static str,
    id: String,
    title: String,
}

fn spot<'a, M: 'a>(d: &'a Describe, kind: u8, page: &'static str, part: &'static str, id: &str, title: &str, content: Element<'a, M>) -> Element<'a, M> {
    if d.st.is_none() {
        return content;
    }
    Element::new(Spot { content, geo: &d.geo, kind, page, part, id: id.to_string(), title: title.to_string() })
}

impl<'a, M: 'a> Widget<M, Theme, Renderer> for Spot<'a, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        if self.kind == 0 {
            set_loose(self.page, !limits.max().height.is_finite());
        }
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        if let Ok(mut g) = self.geo.try_borrow_mut() {
            g.put(self.kind, self.page, self.part, &self.id, &self.title, layout.bounds());
        }
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport)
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
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport)
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

// ------------------------------------------------------------------ parts anywhere: a page laid out by its parts' places

/// Where one child of [`Free`] goes.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// by its four edges, with a width or height it keeps (Look › Width: Fixed)
    At(Anchors, Option<f32>, Option<f32>),
    /// the app's grid place, until it's moved (x, y, w, h of 12)
    Grid(u8, u8, u8, u8),
}

impl Place {
    fn resolve(&self, w: f32, h: f32) -> R {
        match *self {
            Place::At(a, fw, fh) => {
                let mut r = a.resolve(w, h);
                if let Some(fw) = fw {
                    r.w = fw.min(w - r.x).max(sm::MIN.min(w));
                }
                if let Some(fh) = fh {
                    r.h = fh.min(h - r.y).max(sm::MIN.min(h));
                }
                r
            }
            Place::Grid(x, y, gw, gh) => {
                let c = |v: u8, len: f32, n: u8| (v as f32 * len / n as f32).round();
                let x0 = c(x, w, blocks::COLS);
                let y0 = c(y, h, blocks::ROWS);
                R::new(x0, y0, c(x + gw, w, blocks::COLS) - x0, c(y + gh, h, blocks::ROWS) - y0)
            }
        }
    }
}

/// How tall a page with no height of its own must be for these places.
fn tall_enough(places: &[Place]) -> f32 {
    let mut h: f32 = 0.0;
    let mut open = false;
    for p in places {
        match p {
            Place::At(a, _, fh) => {
                h = h.max(match (a.t.end, a.b.end) {
                    (_, false) => a.b.px as f32,
                    (false, true) => a.t.px as f32 + fh.unwrap_or(sm::MIN) + a.b.px as f32,
                    (true, true) => a.t.px as f32,
                });
                open |= a.b.end;
            }
            Place::Grid(..) => open = true,
        }
    }
    if open { h.max(640.0) } else { h.max(sm::MIN) }
}

/// Children anywhere in it, each at its place (worked out when it's laid out, so a window resized keeps every part
/// where its edges say), drawn in their order (later on top).
struct Free<'a, M> {
    kids: Vec<Element<'a, M>>,
    places: Vec<Place>,
    height: Length,
}

impl<'a, M: 'a> Widget<M, Theme, Renderer> for Free<'a, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, self.height)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // in a scroll, with no height given: as tall as its parts go
        let height = if limits.max().height.is_finite() || matches!(self.height, Length::Fixed(_)) { self.height } else { Length::Fixed(tall_enough(&self.places)) };
        let limits = limits.width(Length::Fill).height(height);
        let size = limits.resolve(Length::Fill, height, Size::ZERO);
        let nodes = self
            .kids
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(self.places.iter())
            .map(|((k, t), p)| {
                let r = p.resolve(size.width, size.height);
                let s = Size::new(r.w.max(0.0), r.h.max(0.0));
                k.as_widget_mut().layout(t, renderer, &layout::Limits::new(s, s)).move_to(Point::new(r.x, r.y))
            })
            .collect();
        layout::Node::with_children(size, nodes)
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let Some(vp) = layout.bounds().intersection(viewport) else { return };
        let ls: Vec<Layout<'_>> = layout.children().collect();
        let n = self.kids.len().min(ls.len()).min(tree.children.len());
        // the pointer only for what's on top where it is (like iced's stack)
        let mut top = None;
        for i in (0..n).rev() {
            if cursor.is_over(ls[i].bounds()) && self.kids[i].as_widget().mouse_interaction(&tree.children[i], ls[i], cursor, &vp, renderer) != mouse::Interaction::None {
                top = Some(i);
                break;
            }
        }
        for i in 0..n {
            let c = match top {
                Some(j) if i < j => mouse::Cursor::Unavailable,
                _ => cursor,
            };
            let (k, t, l) = (&self.kids[i], &tree.children[i], ls[i]);
            if i == 0 {
                k.as_widget().draw(t, renderer, theme, style, l, c, &vp);
            } else {
                renderer.with_layer(vp, |r| k.as_widget().draw(t, r, theme, style, l, c, &vp));
            }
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
        let mut cursor = cursor;
        let ls: Vec<Layout<'_>> = layout.children().collect();
        let n = self.kids.len().min(ls.len()).min(tree.children.len());
        for i in (0..n).rev() {
            let l = ls[i];
            self.kids[i].as_widget_mut().update(&mut tree.children[i], event, l, cursor, renderer, clipboard, shell, viewport);
            if shell.is_event_captured() {
                return;
            }
            if cursor.is_over(l.bounds()) && !cursor.is_levitating() && self.kids[i].as_widget().mouse_interaction(&tree.children[i], l, cursor, viewport, renderer) != mouse::Interaction::None {
                cursor = cursor.levitate();
            }
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let ls: Vec<Layout<'_>> = layout.children().collect();
        let n = self.kids.len().min(ls.len()).min(tree.children.len());
        for i in (0..n).rev() {
            let m = self.kids[i].as_widget().mouse_interaction(&tree.children[i], ls[i], cursor, viewport, renderer);
            if m != mouse::Interaction::None {
                return m;
            }
        }
        mouse::Interaction::None
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(&mut self.kids, tree, layout, renderer, viewport, translation)
    }
}

// ------------------------------------------------------------------ a part or block in its look (board 2's Look, When, Does, Motion)

/// How a part or block is drawn, worked out from its [`Style`] once per view.
#[derive(Debug, Clone, Copy, Default)]
struct Paint {
    bg: Option<Color>,
    radius: f32,
    border: Option<(Color, f32)>,
    shadow: Option<Shadow>,
    hover: Option<(Color, Option<Color>)>,
    pressed: Option<Color>,
    /// the page's own colour (a fade-in starts from it)
    page: Color,
}

/// A part or block in its look: its size (Fit, Fixed, Fill), the space around it and inside it, its fill, see-through,
/// corners, edge, shadow, the look when it's pointed at or pressed, shown only on hover (When), what a press, right-click,
/// middle-click, scroll or hover does (Does), and how it appears and bounces (Motion).
struct Dress<'a, M> {
    content: Element<'a, M>,
    width: Length,
    height: Length,
    around: Padding,
    inside: Padding,
    paint: Paint,
    hover_only: bool,
    /// press, right, middle, scroll, hover
    on: [Option<M>; 5],
    motion: &'static str,
    bounce: bool,
    stamp: u64,
    editing: bool,
}

#[derive(Default)]
struct DressState {
    hovered: bool,
    pressed: bool,
    born: Option<Instant>,
    stamp: u64,
    bumped: Option<Instant>,
}

const APPEAR: f32 = 0.22;
const BOUNCE: f32 = 0.45;

impl<'a, M: Clone + 'a> Widget<M, Theme, Renderer> for Dress<'a, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DressState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(DressState { stamp: self.stamp, ..DressState::default() })
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let pad = Padding { top: self.around.top + self.inside.top, right: self.around.right + self.inside.right, bottom: self.around.bottom + self.inside.bottom, left: self.around.left + self.inside.left };
        let content = &mut self.content;
        let child = &mut tree.children[0];
        layout::padded(limits, self.width, self.height, pad, |l| content.as_widget_mut().layout(child, renderer, l))
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let st = tree.state.downcast_ref::<DressState>();
        let b = layout.bounds();
        let inner = Rectangle { x: b.x + self.around.left, y: b.y + self.around.top, width: (b.width - self.around.left - self.around.right).max(0.0), height: (b.height - self.around.top - self.around.bottom).max(0.0) };
        let hovered = cursor.is_over(inner);
        if self.hover_only && !hovered && !self.editing {
            return;
        }
        let now = Instant::now();
        let t_in = st.born.map(|b| (now.duration_since(b).as_secs_f32() / APPEAR).min(1.0)).unwrap_or(if self.motion.is_empty() || self.motion == "none" { 1.0 } else { 0.0 });
        let lift = st.bumped.map(|b| now.duration_since(b).as_secs_f32() / BOUNCE).filter(|x| *x < 1.0).map(|x| -(x * std::f32::consts::PI).sin() * 6.0).unwrap_or(0.0);
        let (dy, scale) = match self.motion {
            "slide" => ((1.0 - t_in) * 14.0, 1.0),
            "pop" => (0.0, 0.85 + 0.15 * t_in),
            _ => (0.0, 1.0),
        };
        let draw_all = |r: &mut Renderer| {
            let mut bg = self.paint.bg;
            let mut border = self.paint.border;
            if st.pressed && hovered {
                if let Some(c) = self.paint.pressed {
                    bg = Some(c);
                }
            } else if hovered {
                if let Some((c, line)) = self.paint.hover {
                    bg = Some(c);
                    if line.is_some() {
                        border = line.map(|l| (l, border.map(|b| b.1).unwrap_or(1.0)));
                    }
                }
            }
            if bg.is_some() || border.is_some() || self.paint.shadow.is_some() {
                let (bc, bw) = border.unwrap_or((Color::TRANSPARENT, 0.0));
                r.fill_quad(
                    renderer::Quad { bounds: inner, border: Border { color: bc, width: bw, radius: self.paint.radius.into() }, shadow: self.paint.shadow.unwrap_or_default(), snap: true },
                    Background::Color(bg.unwrap_or(Color::TRANSPARENT)),
                );
            }
            self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap_or(layout), cursor, viewport);
            if self.motion == "fade" && t_in < 1.0 {
                r.with_layer(inner, |r2| r2.fill_quad(renderer::Quad { bounds: inner, ..renderer::Quad::default() }, Background::Color(Pal::a(self.paint.page, 1.0 - t_in))));
            }
        };
        if dy != 0.0 || lift != 0.0 || scale != 1.0 {
            let c = Vector::new(inner.x + inner.width / 2.0, inner.y + inner.height / 2.0);
            let tr = iced::Transformation::translate(c.x, c.y + dy + lift) * iced::Transformation::scale(scale) * iced::Transformation::translate(-c.x, -c.y);
            renderer.with_transformation(tr, |r| draw_all(r));
        } else {
            draw_all(renderer);
        }
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(l) = layout.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], l, renderer, operation)
        }
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let b = layout.bounds();
        let over = cursor.is_over(b);
        {
            let st = tree.state.downcast_mut::<DressState>();
            if let Event::Window(iced::window::Event::RedrawRequested(_)) = event {
                let now = Instant::now();
                if st.born.is_none() {
                    st.born = Some(now);
                    if !self.motion.is_empty() && self.motion != "none" {
                        shell.request_redraw();
                    }
                } else if st.born.map(|x| now.duration_since(x).as_secs_f32() < APPEAR).unwrap_or(false) {
                    shell.request_redraw();
                }
                if self.bounce && st.stamp != self.stamp {
                    st.stamp = self.stamp;
                    st.bumped = Some(now);
                }
                if st.bumped.map(|x| now.duration_since(x).as_secs_f32() < BOUNCE).unwrap_or(false) {
                    shell.request_redraw();
                }
            }
            if let Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
                if over != st.hovered {
                    st.hovered = over;
                    if !self.editing {
                        if over {
                            if let Some(m) = &self.on[4] {
                                shell.publish(m.clone());
                            }
                        }
                        if self.paint.hover.is_some() || self.hover_only {
                            shell.request_redraw();
                        }
                    }
                }
            }
        }
        if !self.editing && over {
            // its own right-click, middle-click and scroll, when it has them, before the part's own
            let mine = match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => self.on[1].clone(),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => self.on[2].clone(),
                Event::Mouse(mouse::Event::WheelScrolled { .. }) => self.on[3].clone(),
                _ => None,
            };
            if let Some(m) = mine {
                shell.publish(m);
                shell.capture_event();
                return;
            }
        }
        if let Some(l) = layout.children().next() {
            self.content.as_widget_mut().update(&mut tree.children[0], event, l, cursor, renderer, clipboard, shell, viewport);
        }
        let st = tree.state.downcast_mut::<DressState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                st.pressed = true;
                if self.paint.pressed.is_some() {
                    shell.request_redraw();
                }
                if !self.editing && !shell.is_event_captured() {
                    if let Some(m) = &self.on[0] {
                        shell.publish(m.clone());
                        shell.capture_event();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if st.pressed {
                    st.pressed = false;
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let own = layout.children().next().map(|l| self.content.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, renderer)).unwrap_or_default();
        if own == mouse::Interaction::None && !self.editing && self.on[0].is_some() && cursor.is_over(layout.bounds()) {
            return mouse::Interaction::Pointer;
        }
        own
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let l = layout.children().next()?;
        self.content.as_widget_mut().overlay(&mut tree.children[0], l, renderer, viewport, translation)
    }
}

/// What a block starts as (a button looks like one of Hearth's buttons until it's given its own look).
#[derive(Clone, Copy, PartialEq)]
enum Base {
    Part,
    Button,
    Plain,
    Pane,
}

fn paint(p: &Pal, s: &Style, base: Base) -> Paint {
    let see = 1.0 - s.see as f32 / 100.0;
    let own_bg = match base {
        Base::Pane => Some(p.panel),
        _ => None,
    };
    let mut bg = match blocks::colour(&s.fill) {
        Some(c) => Some(Pal::a(c, see)),
        None if s.see > 0 => Some(Pal::a(own_bg.unwrap_or(p.panel), see)),
        None => own_bg,
    };
    if s.blur {
        // iced can't blur what's under it: frosted instead (a lighter, less see-through fill)
        let b = bg.unwrap_or(Pal::a(p.panel, 0.6));
        bg = Some(Color { a: b.a.max(0.82), ..Pal::mix(b, p.text, 0.06) });
    }
    let radius = s.corners.map(|c| c as f32).unwrap_or(match base {
        Base::Button => p.r(6.0),
        Base::Pane => p.r(10.0),
        _ => 0.0,
    });
    let edge_c = blocks::colour(&s.edge_colour);
    let edge_w = if s.edge_w > 0 { s.edge_w as f32 } else { 1.0 };
    let border = match s.edge {
        "none" => None,
        "line" => Some((edge_c.unwrap_or(p.line), edge_w)),
        "glow" => Some((edge_c.unwrap_or(p.accent), edge_w)),
        _ => match base {
            Base::Button | Base::Pane => Some((p.line, 1.0)),
            _ => None,
        },
    };
    let mut shadow = match s.shadow {
        "soft" => Some(Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.35), offset: Vector::new(0.0, 4.0), blur_radius: 12.0 }),
        "deep" => Some(Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.55), offset: Vector::new(0.0, 10.0), blur_radius: 28.0 }),
        _ => None,
    };
    if s.edge == "glow" {
        shadow = Some(Shadow { color: Pal::a(edge_c.unwrap_or(p.accent), 0.7), offset: Vector::new(0.0, 0.0), blur_radius: 14.0 });
    }
    let lit = |c: Option<Color>, k: f32| c.map(|c| Pal::mix(c, Color::WHITE, k)).unwrap_or(Pal::a(p.text, k * 0.8));
    let hover = match s.hover {
        "same" => None,
        "lighter" => Some((lit(bg, 0.08), None)),
        "accent" => Some((Pal::a(p.accent, 0.20), Some(p.accent))),
        "own" => blocks::colour(&s.hover_fill).map(|c| (c, None)),
        _ => match base {
            Base::Button => Some((p.hover(), None)),
            _ => None,
        },
    };
    let pressed = match s.pressed {
        "same" => None,
        "darker" => Some(bg.map(|c| Pal::mix(c, Color::BLACK, 0.25)).unwrap_or(Color::from_rgba(0.0, 0.0, 0.0, 0.22))),
        "own" => blocks::colour(&s.pressed_fill),
        _ => match base {
            Base::Button => Some(Pal::mix(p.hover(), Color::BLACK, 0.15)),
            _ => None,
        },
    };
    Paint { bg, radius, border, shadow, hover, pressed, page: p.bg }
}

/// What a press (or right-click, middle-click, scroll, hover) is set to do, as a message (None: its own).
fn does<M>(s: &Style, i: usize, mp: &Mp<'_, M>) -> Option<M> {
    let a = s.does[i].as_str();
    if a.is_empty() {
        return None;
    }
    Some(mp(DMsg::Studio(SMsg::Do(a.to_string()))))
}

type Mp<'a, M> = Rc<dyn Fn(DMsg) -> M + 'a>;

#[allow(clippy::too_many_arguments)]
fn dress<'a, M: Clone + 'a>(p: &Pal, s: &Style, base: Base, content: Element<'a, M>, press: Option<M>, mp: &Mp<'a, M>, editing: bool, stamp: u64, showing: bool) -> Element<'a, M> {
    // a part keeps the size the app gives it (a bar stays its own height) until it's given one
    let own = content.as_widget().size();
    let width = match s.wmode {
        "fixed" if s.w > 0 => Length::Fixed(s.w as f32 + s.around[1] as f32 + s.around[3] as f32),
        "fill" => Length::Fill,
        "fit" => Length::Shrink,
        _ => match base {
            Base::Part => own.width,
            Base::Pane => Length::Fill,
            _ => Length::Shrink,
        },
    };
    let height = if s.h > 0 {
        Length::Fixed(s.h as f32 + s.around[0] as f32 + s.around[2] as f32)
    } else {
        match base {
            Base::Part => own.height,
            Base::Pane => Length::Fill,
            _ => Length::Shrink,
        }
    };
    let inside = match (s.inside, base) {
        (Some(i), _) => Padding::from(i as f32),
        (None, Base::Button) => Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 },
        (None, Base::Pane) => Padding::from(12.0),
        _ => Padding::ZERO,
    };
    let around = Padding { top: s.around[0] as f32, right: s.around[1] as f32, bottom: s.around[2] as f32, left: s.around[3] as f32 };
    let mut on: [Option<M>; 5] = [does(s, 0, mp).or(press), does(s, 1, mp), does(s, 2, mp), does(s, 3, mp), does(s, 4, mp)];
    if s.does[0] == "none" {
        on[0] = None;
    }
    let content = if showing { content } else { Space::new().into() };
    Element::new(Dress { content, width, height, around, inside, paint: paint(p, s, base), hover_only: s.when == "hover", on, motion: s.motion, bounce: s.bounce, stamp, editing })
}

// ------------------------------------------------------------------ editing: the state

/// What's picked: one of a page's own parts, or a block dragged in (by its uid).
#[derive(Debug, Clone, PartialEq)]
pub enum Sel {
    Part(&'static str, &'static str),
    Add(&'static str, String),
}

impl Sel {
    pub fn page(&self) -> &'static str {
        match self {
            Sel::Part(p, _) | Sel::Add(p, _) => p,
        }
    }
    fn key(&self) -> String {
        match self {
            Sel::Part(p, id) => format!("{p}/{id}"),
            Sel::Add(p, u) => format!("{p}/+{u}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pop {
    None,
    Layers,
    Start,
    Menus,
    /// a narrow window: what the toolbar has no room for
    More,
}

/// A picker opened in the side panel (its list under its row).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expand {
    None,
    Icon,
    Font,
    Open(usize),
    Panel(usize),
    Source,
    Pages,
}

#[derive(Debug, Clone)]
pub enum DragKind {
    /// a block from the blocks window: what it is, its name
    Tile(String, String),
    Add(&'static str, String),
    Part(&'static str, &'static str),
    /// an edge, or a corner (two of them)
    Side(Sel, Side, Option<Side>),
}

/// Where a block being dragged would land.
#[derive(Debug, Clone)]
pub enum Target {
    /// in a bar, after one of its pieces ("" at its start); the lit line, and what the note says
    Bar { page: &'static str, part: &'static str, after: String, line: Rectangle, say: String },
    /// free in a page, at this place in it (and where that is on the screen)
    Free { page: &'static str, at: R, abs: Rectangle },
    /// beside or in place of a part of the page, the others making room: every part's place then, its own, and what
    /// the note says
    Dock { page: &'static str, rects: Vec<(Sel, R)>, at: R, abs: Rectangle, say: String },
}

#[derive(Debug, Clone)]
pub struct Guide {
    pub line: Rectangle,
    pub note: String,
    pub at: Point,
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub kind: DragKind,
    pub from: (f32, f32),
    pub before: Draft,
    pub moved: bool,
    /// what's dragged, as it was picked up (window coordinates), and its page
    pub start: R,
    pub page: R,
    pub target: Option<Target>,
    pub guide: Option<Guide>,
    /// every part of its page as it was then (page-relative), and the lines an edge can line up with (across, down):
    /// each move is worked out from these, so nothing drifts and an edge never sticks to itself
    pub rects: Vec<(Sel, R)>,
    pub lines: [Vec<(f32, String)>; 2],
}

/// One time editing the app: the model's [`Session`] and how it's shown.
pub struct Studio {
    pub s: Session,
    /// the page the editing sits over (the app's outermost page), and the one keys act on
    pub root: &'static str,
    pub focus: &'static str,
    pub pick: Option<Sel>,
    pub panel: bool,
    pub tab: usize,
    pub menu: Option<(Sel, f32, f32)>,
    pub moveto: bool,
    pub drag: Option<Drag>,
    pub pointer: (f32, f32),
    /// the app's blocks, beside the window that stepped back
    pub win_open: bool,
    /// Describe it was asked for: its box stays open however narrow the window; and did its last answer move parts
    /// (Undo takes both back)
    pub say: bool,
    pub said_moved: bool,
    /// Alt is held: a part goes anywhere, over the others too
    pub free: bool,
    pub find: String,
    pub kind: usize,
    pub pop: Pop,
    pub expand: Expand,
    pub trying: bool,
    pub start: &'static str,
    pub look: Option<Style>,
    pub note: String,
    pub bad: bool,
    /// Keep this asked hearth-layout to write (the only write; tests count it)
    pub writes: u32,
    pub own_name: String,
    pub last_key: String,
    pub busy: bool,
    /// what the geometry was when the view was last made (a change makes it again)
    pub seen: u64,
    pub refresh: bool,
    pub staged: bool,
}

/// What editing is told (inside [`DMsg::Studio`]).
#[derive(Debug, Clone)]
pub enum SMsg {
    /// Edit layout: the page in front (or this one), this part picked
    Start(Option<&'static str>, Option<&'static str>),
    Tick,
    Refresh,
    Press(Sel, f32, f32),
    PressNothing,
    Move(f32, f32),
    Release,
    RMenu(Sel, f32, f32),
    CloseMenu,
    MoveToOpen,
    GrabTile(String, String),
    /// an edge or a corner pressed, at (x, y)
    GrabEdge(Sel, Side, Option<Side>, f32, f32),
    /// Alt held or let go
    Free(bool),
    /// Describe it, here: open, ready to type in; its words; make it; stop; send what it can't do yet as an idea
    Say,
    SayText(String),
    SayMake,
    SayStop,
    SaySend,
    /// something taken away, back in the window
    BringBack(Sel),
    Find(String),
    Kind(usize),
    WinToggle,
    Undo,
    Redo,
    Snap,
    Grid,
    Guides,
    Pop(Pop),
    Layer(Sel, i16),
    Eye(Sel),
    StartFrom(&'static str),
    MenuMove(&'static str, usize, i32),
    MenuHide(&'static str, String),
    Cancel,
    Try,
    Back,
    Keep,
    Kept(run::Output),
    Customize(Sel),
    ClosePanel,
    Tab(usize),
    Expand(Expand),
    Set(Sel, F),
    Reset(Sel),
    CopyLook(Sel),
    PasteLook(Sel),
    Duplicate(Sel),
    MoveTo(Sel, String),
    Hide(Sel),
    TakeOut(Sel),
    OwnName(String),
    SaveOwn(Sel),
    ApplyAll(Sel),
    /// one of the app's own buttons pressed (the app runs it: [`act`])
    Act(&'static str),
    /// what a part's Does says: act:…, run:…, panel:…
    Do(String),
    /// Hide this (right-click, not editing): kept straight away, with Undo
    HideNow(&'static str, &'static str),
    Key(K),
    /// CI's pictures: the window as it is while a block is dragged, a pane sized, a part customized
    Stage(&'static str),
}

/// A key while editing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum K {
    Esc,
    Undo,
    Redo,
    Delete,
    Next,
    Prev,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Wider,
    Narrower,
    Taller,
    Shorter,
}

/// One setting of board 2's side panel.
#[derive(Debug, Clone)]
pub enum F {
    WMode(&'static str),
    W(String),
    H(String),
    Around(usize, String),
    Inside(f32),
    Fill(String),
    See(f32),
    Blur(bool),
    Corners(f32),
    Edge(&'static str),
    EdgeColour(String),
    EdgeW(String),
    Shadow(&'static str),
    Icon(&'static str),
    IconColour(String),
    IconSize(String),
    Words(String),
    Font(&'static str),
    FontSize(String),
    Weight(&'static str),
    Show(&'static str),
    Hover(&'static str),
    HoverFill(String),
    Pressed(&'static str),
    PressedFill(String),
    Shows(&'static str),
    Source(String),
    Picture(String),
    Does(usize, String),
    Layer(&'static str),
    When(&'static str),
    Page(String),
    Motion(&'static str),
    Bounce(bool),
    /// Place: x, y, width, height in px (in its page)
    X(String),
    Y(String),
    PW(String),
    PH(String),
    /// Place: to a side of its page (an edge is only a snap you can use) or free
    Snap(&'static str),
}

/// A press of one of the app's own buttons (a block dragged in from its blocks window): the app takes it before
/// handing the rest to Describe (`if let Some(id) = studio::act(&dm) { … }`).
pub fn act(m: &DMsg) -> Option<&'static str> {
    match m {
        DMsg::Studio(SMsg::Act(id)) => Some(id),
        _ => None,
    }
}

fn num(s: &str, max: u16) -> Option<u16> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
    if d.is_empty() {
        return Some(0);
    }
    d.parse::<u32>().ok().map(|n| n.min(max as u32) as u16)
}

/// One setting applied to a look (true when it's one the place handles instead).
fn apply(s: &mut Style, f: &F) {
    match f {
        F::WMode(m) => {
            s.wmode = m;
            if *m == "fixed" && s.w == 0 {
                s.w = 160;
            }
        }
        F::W(v) => {
            if let Some(n) = num(v, sm::MAX_PX) {
                s.w = n;
                if n > 0 {
                    s.wmode = "fixed";
                }
            }
        }
        F::H(v) => {
            if let Some(n) = num(v, sm::MAX_PX) {
                s.h = n;
            }
        }
        F::Around(i, v) => {
            if let Some(n) = num(v, 400) {
                if *i < 4 {
                    s.around[*i] = n;
                }
            }
        }
        F::Inside(v) => s.inside = Some(v.round().clamp(0.0, 200.0) as u16),
        F::Fill(c) => {
            if sm::colour_ok(c) {
                s.fill = c.to_lowercase();
            }
        }
        F::See(v) => s.see = v.round().clamp(0.0, 100.0) as u8,
        F::Blur(b) => s.blur = *b,
        F::Corners(v) => s.corners = Some(v.round().clamp(0.0, 48.0) as u8),
        F::Edge(e) => s.edge = e,
        F::EdgeColour(c) => {
            if sm::colour_ok(c) {
                s.edge_colour = c.to_lowercase();
            }
        }
        F::EdgeW(v) => {
            if let Some(n) = num(v, 8) {
                s.edge_w = n as u8;
            }
        }
        F::Shadow(x) => s.shadow = x,
        F::Icon(x) => s.icon = x,
        F::IconColour(c) => {
            if sm::colour_ok(c) {
                s.icon_colour = c.to_lowercase();
            }
        }
        F::IconSize(v) => {
            if let Some(n) = num(v, 96) {
                s.icon_size = n as u8;
            }
        }
        F::Words(w) => s.words = w.chars().take(120).collect(),
        F::Font(x) => s.font = x,
        F::FontSize(v) => {
            if let Some(n) = num(v, 72) {
                s.font_size = n as u8;
            }
        }
        F::Weight(x) => s.weight = x,
        F::Show(x) => s.show = x,
        F::Hover(x) => s.hover = x,
        F::HoverFill(c) => {
            if sm::colour_ok(c) {
                s.hover_fill = c.to_lowercase();
                s.hover = "own";
            }
        }
        F::Pressed(x) => s.pressed = x,
        F::PressedFill(c) => {
            if sm::colour_ok(c) {
                s.pressed_fill = c.to_lowercase();
                s.pressed = "own";
            }
        }
        F::Shows(x) => s.shows = x,
        F::Source(x) => s.source = x.clone(),
        F::Picture(x) => s.picture = x.chars().take(400).filter(|c| *c != '\0').collect(),
        F::Does(i, a) => {
            if *i < 5 && (sm::action_ok(a) || a.starts_with("run:")) {
                s.does[*i] = a.chars().take(404).filter(|c| *c != '\n' && *c != '\r' && *c != '\0').collect();
            }
        }
        F::Layer(x) => s.layer = x,
        F::When(x) => s.when = x,
        F::Page(p) => {
            if let Some(i) = s.pages.iter().position(|x| x == p) {
                s.pages.remove(i);
            } else if s.pages.len() < 32 {
                s.pages.push(p.clone());
            }
            if !s.pages.is_empty() {
                s.when = "pages";
            }
        }
        F::Motion(x) => s.motion = x,
        F::Bounce(b) => s.bounce = *b,
        F::X(_) | F::Y(_) | F::PW(_) | F::PH(_) | F::Snap(_) => {}
    }
}

/// The text fields (each keystroke one step for Undo would be too many: one step a field).
fn typed(f: &F) -> Option<&'static str> {
    Some(match f {
        F::W(_) => "w",
        F::H(_) => "h",
        F::Around(..) => "around",
        F::Fill(_) => "fill",
        F::EdgeColour(_) => "edgec",
        F::EdgeW(_) => "edgew",
        F::IconColour(_) => "iconc",
        F::IconSize(_) => "icons",
        F::Words(_) => "words",
        F::FontSize(_) => "fonts",
        F::HoverFill(_) => "hoverc",
        F::PressedFill(_) => "pressc",
        F::Picture(_) => "pic",
        F::Does(..) => "does",
        F::X(_) | F::Y(_) | F::PW(_) | F::PH(_) => "place",
        F::Inside(_) | F::See(_) | F::Corners(_) => "slider",
        _ => return None,
    })
}

fn style_of(d: &Draft, sel: &Sel) -> Style {
    match sel {
        Sel::Part(p, id) => d.page(p).and_then(|x| x.part(id)).map(|x| x.style.clone()).unwrap_or_default(),
        Sel::Add(p, u) => d.page(p).and_then(|x| x.add(u)).map(|x| x.style.clone()).unwrap_or_default(),
    }
}

fn style_mut<'s>(d: &'s mut Draft, sel: &Sel) -> Option<&'s mut Style> {
    match sel {
        Sel::Part(p, id) => Some(&mut d.page_mut(p).part_mut(id).style),
        Sel::Add(p, u) => d.page_mut(p).add_mut(u).map(|a| &mut a.style),
    }
}

/// The default size of a block dropped free (px).
fn free_size(block: &str, page: R) -> (f32, f32) {
    if block.starts_with("pane:") {
        ((page.w * 0.34).clamp(240.0, 520.0), (page.h * 0.7).clamp(200.0, 720.0))
    } else if block == "own:spacer" {
        (48.0, 32.0)
    } else if block.starts_with("info:") || block == "own:count" || block == "own:words" {
        (180.0, 34.0)
    } else {
        (176.0, 36.0)
    }
}

impl Describe {
    /// The page as it's laid out here: being edited or tried, the draft; else what's kept.
    pub fn studio_page(&self, page: &str) -> Option<&PageDraft> {
        match &self.st {
            Some(st) => st.s.draft.page(page),
            None => self.studio_kept.page(page),
        }
    }

    /// Is the window being edited (Edit layout, not Try it)?
    pub fn studio_editing(&self) -> bool {
        self.st.as_ref().map(|s| !s.trying).unwrap_or(false)
    }

    /// The app's values for its info blocks and {count}-style words, set each time its view is made.
    pub fn values(&self, v: Vec<(&'static str, String)>) {
        if let Ok(mut x) = self.values.try_borrow_mut() {
            *x = v;
        }
    }

    fn value(&self, id: &str) -> String {
        self.values.borrow().iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_default()
    }

    /// Does the app need to make this pane (one of its panes is placed in its window, or it's being dragged in)?
    pub fn wants_pane(&self, id: &str) -> bool {
        let block = format!("pane:{id}");
        let page = self.kit.map(|k| k.pane_page).unwrap_or("");
        let placed = self.studio_page(page).map(|p| p.adds.iter().any(|a| a.block == block && !a.hidden)).unwrap_or(false);
        placed && !self.panes_closed.borrow().contains(&block)
    }

    fn grid_pages(&self) -> Vec<&'static str> {
        self.pages.iter().filter(|p| self.kept.pointer(&format!("/layout/blocks/{}", p.id)).is_some()).map(|p| p.id).collect()
    }

    fn end_studio(&mut self) {
        self.st = None;
        self.arr = None;
        if let Ok(mut g) = self.geo.try_borrow_mut() {
            g.recs.clear();
        }
    }

    fn st_start(&mut self, focus: Option<&'static str>, pick: Option<&'static str>) -> Task<DMsg> {
        let shown: Vec<&'static str> = self.ed.shown().into_iter().filter(|p| self.pages.iter().any(|d| d.id == *p)).collect();
        let focus = focus.filter(|p| self.pages.iter().any(|d| d.id == *p)).or(shown.first().copied()).or(self.pages.first().map(|p| p.id));
        let Some(focus) = focus else { return Task::none() };
        if let Some(st) = self.st.as_mut() {
            st.focus = focus;
            st.trying = false;
            if let Some(id) = pick {
                st.pick = Some(Sel::Part(focus, id));
            }
            return Task::none();
        }
        let root = shown.last().copied().unwrap_or(focus);
        self.open = false;
        self.result = None;
        self.error.clear();
        self.said.clear();
        self.ed.menu = None;
        self.ed.note = None;
        let kept = Draft::read(self.kept.get("layout").unwrap_or(&Value::Null));
        self.st = Some(Studio {
            s: Session::new(kept),
            root,
            focus,
            pick: pick.map(|id| Sel::Part(focus, id)),
            panel: false,
            tab: 0,
            menu: None,
            moveto: false,
            drag: None,
            pointer: (0.0, 0.0),
            free: false,
            say: false,
            said_moved: false,
            win_open: true,
            find: String::new(),
            kind: 0,
            pop: Pop::None,
            expand: Expand::None,
            trying: false,
            start: "hearth",
            look: None,
            note: String::new(),
            bad: false,
            writes: 0,
            own_name: String::new(),
            last_key: String::new(),
            busy: false,
            seen: 0,
            refresh: false,
            staged: false,
        });
        let placed = self.laid(focus).cloned().or_else(|| self.pages.iter().find(|p| p.id == focus).map(blocks::defaults)).unwrap_or_default();
        self.arr = Some(crate::describe::Arrange { page: focus, placed, undo: Vec::new(), pick: None, grab: None });
        Task::perform(run::after(90), |_| DMsg::Studio(SMsg::Tick))
    }

    /// Where a block being dragged would land (and the guide when it lines up), from where things were drawn.
    fn target_at(&self, x: f32, y: f32, block: &str, skip: &str) -> (Option<Target>, Option<Guide>) {
        let Some(st) = self.st.as_ref() else { return (None, None) };
        let geo = self.geo.borrow();
        let pane = block.starts_with("pane:");
        // the smallest part under the pointer (not one that holds a whole page)
        let under = geo
            .now()
            .filter(|r| r.kind == 1 && r.rect.contains(Point::new(x, y)) && !geo.holder(r) && self.pages.iter().any(|p| p.id == r.page))
            .min_by(|a, b| rr(a.rect).area().total_cmp(&rr(b.rect).area()))
            .cloned();
        if let (false, Some(u)) = (pane, under.as_ref()) {
            let bar = rr(u.rect);
            if bar.is_bar() {
                let part: &'static str = self.pages.iter().find(|p| p.id == u.page).and_then(|p| p.blocks.iter().find(|b| b.id == u.id)).map(|b| b.id).unwrap_or("");
                let across = bar.across();
                let mut pieces: Vec<&Rec> = geo.now().filter(|r| (r.kind == 3 || r.kind == 2) && r.page == u.page && r.part == part && r.id != skip).collect();
                pieces.sort_by(|a, b| if across { a.rect.x.total_cmp(&b.rect.x) } else { a.rect.y.total_cmp(&b.rect.y) });
                let rs: Vec<R> = pieces.iter().map(|r| rr(r.rect)).collect();
                let strip = !self.kit.map(|k| k.bars.contains(&(u.page, part))).unwrap_or(false);
                let (i, mut line) = sm::drop_at(&rs, across, x, y, bar);
                if strip && rs.is_empty() {
                    line = if across { bar.right() - 10.0 } else { bar.bottom() - 10.0 };
                }
                let after = if i == 0 { String::new() } else { pieces[i - 1].id.clone() };
                let name = short(&u.title).to_lowercase();
                let say = if i == 0 && !strip {
                    format!("Drop: {name}, at the start")
                } else if i == 0 {
                    format!("Drop: {name}, at the end")
                } else {
                    format!("Drop: {name}, after {}", short(&pieces[i - 1].title).to_lowercase())
                };
                let lr = if across { Rectangle { x: line - 1.5, y: bar.y + 6.0, width: 3.0, height: (bar.h - 12.0).max(8.0) } } else { Rectangle { x: bar.x + 6.0, y: line - 1.5, width: (bar.w - 12.0).max(8.0), height: 3.0 } };
                return (Some(Target::Bar { page: u.page, part, after, line: lr, say }), None);
            }
        }
        if pane && !st.free {
            // a pane: beside a part of its page, which makes room for it (never on top of one)
            let Some(page) = self.kit.map(|k| k.pane_page) else { return (None, None) };
            let Some(pr) = geo.page(page).filter(|pr| pr.contains(x, y)) else { return (None, None) };
            drop(geo);
            let slots = self.slots(page);
            let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
            let Some(sm::Dock::Beside(j, side)) = sm::dock_at(&rs, None, false, x - pr.x, y - pr.y) else { return (None, None) };
            let (w, h) = free_size(block, pr);
            let at = sm::make_room(&mut rs, j, side, w, h);
            let say = format!("Drop: {} {}", side_word(side), self.sel_title(&slots[j].0).to_lowercase());
            let rects = slots.iter().map(|s| s.0.clone()).zip(rs).collect();
            return (Some(Target::Dock { page, rects, at, abs: Rectangle { x: pr.x + at.x, y: pr.y + at.y, width: at.w, height: at.h }, say }), None);
        }
        // free in a page: the pane's own page for a pane, else the page under the pointer
        let page: Option<&'static str> = if pane {
            self.kit.map(|k| k.pane_page).filter(|p| geo.page(p).is_some())
        } else {
            under.as_ref().map(|u| u.page).or_else(|| geo.now().filter(|r| r.kind == 0 && r.rect.contains(Point::new(x, y))).min_by(|a, b| rr(a.rect).area().total_cmp(&rr(b.rect).area())).map(|r| r.page))
        };
        let Some(page) = page else { return (None, None) };
        let Some(pr) = geo.page(page) else { return (None, None) };
        let (w, h) = free_size(block, pr);
        let mut at = sm::dropped(x - pr.x, y - pr.y, w, h, R::new(0.0, 0.0, pr.w, pr.h), st.s.grid());
        let mut guide = None;
        if st.s.guides {
            let lines: Vec<(f32, String)> = geo.lines(true, skip).into_iter().map(|(v, n)| (v - pr.x, n)).collect();
            if let Some((v, n)) = sm::align(at.x, &lines) {
                at.x = v;
                guide = Some((v, n.to_string()));
            } else if let Some((v, n)) = sm::align(at.right(), &lines) {
                at.x = v - at.w;
                guide = Some((v, n.to_string()));
            }
        }
        let abs = Rectangle { x: pr.x + at.x, y: pr.y + at.y, width: at.w, height: at.h };
        let g = guide.map(|(v, n)| Guide { line: Rectangle { x: pr.x + v, y: pr.y, width: 1.0, height: pr.h }, note: format!("Lined up with {n}"), at: Point::new(pr.x + v + 6.0, abs.y + abs.height + 6.0) });
        (Some(Target::Free { page, at, abs }), g)
    }

    /// Every part and free pane of a page that's showing, where it is now (page-relative): what makes room when one of
    /// them is moved, sized or taken away.
    fn slots(&self, page: &'static str) -> Vec<(Sel, R)> {
        let mut v: Vec<(Sel, R)> = self.page_rects(page).into_iter().map(|(id, r)| (Sel::Part(page, id), r)).collect();
        let geo = self.geo.borrow();
        let Some(pr) = geo.page(page) else { return v };
        // one the app isn't showing now (a banner with nothing to say) has no place to give or take
        if v.iter().any(|(s, _)| matches!(s, Sel::Part(_, id) if geo.part(page, id).is_some())) {
            v.retain(|(s, _)| matches!(s, Sel::Part(_, id) if geo.part(page, id).is_some()));
        }
        for a in self.studio_page(page).map(|p| p.adds.as_slice()).unwrap_or(&[]) {
            if a.hidden || !a.into.is_empty() || !a.block.starts_with("pane:") {
                continue;
            }
            if let Some(r) = geo.add(page, &a.uid) {
                v.push((Sel::Add(page, a.uid.clone()), R::new(r.x - pr.x, r.y - pr.y, r.w, r.h)));
            }
        }
        v
    }

    /// The part a new or returning one goes beside when nothing else says where: the biggest that isn't a bar.
    fn biggest(rs: &[R]) -> Option<usize> {
        (0..rs.len()).filter(|i| !rs[*i].is_bar()).max_by(|a, b| rs[*a].area().total_cmp(&rs[*b].area()))
    }

    /// A drag picked up at (x, y): what it needs to know of how things were.
    fn drag(&self, kind: DragKind, from: (f32, f32)) -> Drag {
        let sel = match &kind {
            DragKind::Part(p, id) => Some(Sel::Part(p, id)),
            DragKind::Add(p, u) => Some(Sel::Add(p, u.clone())),
            DragKind::Side(s, ..) => Some(s.clone()),
            DragKind::Tile(..) => None,
        };
        let before = self.st.as_ref().map(|s| s.s.draft.clone()).unwrap_or_default();
        let mut d = Drag { kind, from, before, moved: false, start: R::default(), page: R::default(), target: None, guide: None, rects: Vec::new(), lines: [Vec::new(), Vec::new()] };
        let Some(sel) = sel else { return d };
        d.rects = self.slots(sel.page());
        let geo = self.geo.borrow();
        let skip = match &sel {
            Sel::Part(p, id) => {
                d.start = geo.part(p, id).unwrap_or_default();
                id.to_string()
            }
            Sel::Add(p, u) => {
                d.start = geo.add(p, u).unwrap_or_default();
                u.clone()
            }
        };
        d.page = geo.page(sel.page()).unwrap_or_default();
        d.lines = [geo.lines(true, &skip), geo.lines(false, &skip)];
        d
    }

    /// A block pressed, not dragged: it goes where it fits (a pane beside the biggest part, a button at the end of the
    /// app's bar); a pane that's already in the window is picked instead of put there twice.
    fn place_block(&mut self, block: String, title: String) {
        if self.have_pane(&block) {
            return;
        }
        let pane = block.starts_with("pane:");
        let page = self.kit.map(|k| k.pane_page).unwrap_or("");
        if pane {
            let slots = self.slots(page);
            let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
            let Some(pr) = self.geo.borrow().page(page) else { return };
            let Some(j) = Self::biggest(&rs) else { return };
            let (w, h) = free_size(&block, pr);
            let side = if rs[j].w >= rs[j].h { Side::Right } else { Side::Bottom };
            let at = sm::make_room(&mut rs, j, side, w, h);
            let rects = slots.iter().map(|s| s.0.clone()).zip(rs).collect();
            self.drop_new(block, title, Target::Dock { page, rects, at, abs: Rectangle::default(), say: String::new() });
            return;
        }
        let bar = {
            let geo = self.geo.borrow();
            let at = self.kit.and_then(|k| k.bars.iter().find(|b| geo.part(b.0, b.1).is_some())).map(|b| {
                let (p, id) = (&b.0, &b.1);
                let r = geo.part(p, id).unwrap_or_default();
                let mut last: Vec<&Rec> = geo.now().filter(|x| (x.kind == 3 || x.kind == 2) && x.page == *p && x.part == *id).collect();
                last.sort_by(|a, b| if r.across() { a.rect.x.total_cmp(&b.rect.x) } else { a.rect.y.total_cmp(&b.rect.y) });
                (*p, *id, last.last().map(|x| x.id.clone()).unwrap_or_default())
            });
            at
        };
        match bar {
            Some((page, part, after)) => self.drop_new(block, title, Target::Bar { page, part, after, line: Rectangle::default(), say: String::new() }),
            None => {
                if let Some(st) = self.st.as_mut() {
                    st.note = "Drag it to where you'd like it.".into();
                }
            }
        }
    }

    /// Is this pane in the window already? Then it's picked (and shown, if it was taken away).
    fn have_pane(&mut self, block: &str) -> bool {
        if !block.starts_with("pane:") {
            return false;
        }
        let page = self.kit.map(|k| k.pane_page).unwrap_or("");
        let Some((uid, hidden, title)) = self.studio_page(page).and_then(|p| p.adds.iter().find(|a| a.block == block)).map(|a| (a.uid.clone(), a.hidden, a.title.clone())) else { return false };
        if hidden {
            self.bring_back(&Sel::Add(page, uid.clone()));
        }
        if let Some(st) = self.st.as_mut() {
            st.pick = Some(Sel::Add(page, uid));
            if !hidden {
                st.note = format!("{title} is already here: drag it to move it.");
            }
        }
        true
    }

    /// A new block put where `t` says: one step for Undo.
    fn drop_new(&mut self, block: String, title: String, t: Target) {
        let Some(st) = self.st.as_mut() else { return };
        let uid = st.s.uid();
        let mut add = Add { uid: uid.clone(), block: block.clone(), title, ..Add::default() };
        let mut others: Vec<(Sel, R)> = Vec::new();
        let (page, pr) = match t {
            Target::Bar { page, part, after, .. } => {
                add.into = part.to_string();
                add.after = after;
                (page, R::default())
            }
            Target::Free { page, at, .. } => {
                let pr = self.geo.borrow().page(page).unwrap_or_default();
                add.at = Some(Anchors::from_rect(at, pr.w, pr.h));
                (page, pr)
            }
            Target::Dock { page, rects, at, .. } => {
                let pr = self.geo.borrow().page(page).unwrap_or_default();
                add.at = Some(Anchors::from_rect(at, pr.w, pr.h));
                others = rects;
                (page, pr)
            }
        };
        let Some(st) = self.st.as_mut() else { return };
        if let Some(own) = block.strip_prefix("mine:").and_then(|id| st.s.draft.own.iter().find(|o| o.id == id)) {
            add.style = own.style.clone();
        }
        st.s.change(|d| {
            put_slots(d, page, &others, pr);
            d.page_mut(page).adds.push(add);
        });
        st.pick = Some(Sel::Add(page, uid));
        if block == "own:words" || block == "own:button" {
            // Count · words · spacer: pick what it is right away; Button · runs anything: what it does
            st.panel = true;
            st.tab = if block == "own:words" { 1 } else { 2 };
        }
    }

    /// A part or pane taken away (or only hidden): the ones beside it grow into its place.
    fn take_away(&mut self, sel: &Sel, out: bool) {
        let page = sel.page();
        let laid = self.studio_page(page).map(|p| p.moved()).unwrap_or(false);
        let slots = self.slots(page);
        let pr = self.geo.borrow().page(page).unwrap_or_default();
        let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
        let closed = laid && slots.iter().position(|s| s.0 == *sel).map(|i| sm::close_gap(&mut rs, i, &[])).unwrap_or(false);
        let others: Vec<(Sel, R)> = if closed { slots.iter().map(|s| s.0.clone()).zip(rs).filter(|x| x.0 != *sel).collect() } else { Vec::new() };
        let Some(st) = self.st.as_mut() else { return };
        st.menu = None;
        st.s.change(|d| {
            put_slots(d, page, &others, pr);
            match sel {
                Sel::Part(p, id) => d.page_mut(p).part_mut(id).hidden = true,
                Sel::Add(p, u) if out => {
                    let pd = d.page_mut(p);
                    let after = pd.add(u).map(|a| a.after.clone()).unwrap_or_default();
                    pd.adds.retain(|a| a.uid != *u);
                    for x in pd.adds.iter_mut().filter(|x| x.after == *u) {
                        x.after = after.clone();
                    }
                }
                Sel::Add(p, u) => {
                    if let Some(a) = d.page_mut(p).add_mut(u) {
                        a.hidden = true;
                    }
                }
            }
        });
        st.note = "Taken away: Undo brings it back, and Blocks keeps it under Taken away.".into();
        if st.pick.as_ref() == Some(sel) {
            st.panel = false;
            st.pick = None;
        }
    }

    /// Something taken away shown again: on the side the app had it, the others making room.
    fn bring_back(&mut self, sel: &Sel) {
        let page = sel.page();
        let pr = self.geo.borrow().page(page).unwrap_or_default();
        let laid = self.studio_page(page).map(|p| p.moved()).unwrap_or(false);
        let slots = self.slots(page);
        let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
        let was = match sel {
            Sel::Part(_, id) => self.pages.iter().find(|p| p.id == page).and_then(|p| p.blocks.iter().find(|b| b.id == *id)).map(|b| Place::Grid(b.x, b.y, b.w, b.h).resolve(pr.w, pr.h)),
            Sel::Add(_, u) => self.studio_page(page).and_then(|p| p.add(u)).filter(|a| a.into.is_empty()).and_then(|a| a.at).map(|a| a.resolve(pr.w, pr.h)),
        };
        let mut at = None;
        if let (true, Some(w), Some(j)) = (laid, was, Self::biggest(&rs)) {
            let side = if w.is_bar() && w.across() {
                if w.y < pr.h / 2.0 { Side::Top } else { Side::Bottom }
            } else if w.x + w.w / 2.0 < pr.w / 2.0 {
                Side::Left
            } else {
                Side::Right
            };
            at = Some(sm::make_room(&mut rs, j, side, w.w, w.h));
        }
        let mut all: Vec<(Sel, R)> = slots.iter().map(|s| s.0.clone()).zip(rs).collect();
        match at {
            Some(r) => all.push((sel.clone(), r)),
            None => all.clear(),
        }
        let Some(st) = self.st.as_mut() else { return };
        st.s.change(|d| {
            put_slots(d, page, &all, pr);
            match sel {
                Sel::Part(p, id) => d.page_mut(p).part_mut(id).hidden = false,
                Sel::Add(p, u) => {
                    if let Some(a) = d.page_mut(p).add_mut(u) {
                        a.hidden = false;
                    }
                }
            }
        });
        st.pick = Some(sel.clone());
        st.note.clear();
    }

    /// Part `sel` put where `f` says among the parts of its page (their places now, its own number): one step for Undo.
    fn rearrange(&mut self, sel: &Sel, f: impl FnOnce(&mut Vec<R>, usize, R) -> bool) {
        let page = sel.page();
        let slots = self.slots(page);
        let Some(i) = slots.iter().position(|s| s.0 == *sel) else { return };
        let pr = self.geo.borrow().page(page).unwrap_or_default();
        let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
        if !f(&mut rs, i, R::new(0.0, 0.0, pr.w, pr.h)) {
            return;
        }
        let rects: Vec<(Sel, R)> = slots.iter().map(|s| s.0.clone()).zip(rs).collect();
        if let Some(st) = self.st.as_mut() {
            st.s.change(|d| put_slots(d, page, &rects, pr));
        }
    }

    /// Each part of a page where it is now (page-relative), for sizing one against its neighbours.
    fn page_rects(&self, page: &'static str) -> Vec<(&'static str, R)> {
        let Some(def) = self.pages.iter().find(|p| p.id == page) else { return Vec::new() };
        let geo = self.geo.borrow();
        let Some(pr) = geo.page(page) else { return Vec::new() };
        let pd = self.studio_page(page);
        def.blocks
            .iter()
            .filter(|b| !pd.and_then(|p| p.part(b.id)).map(|x| x.hidden).unwrap_or(false))
            .map(|b| {
                let r = geo.part(page, b.id).map(|r| R::new(r.x - pr.x, r.y - pr.y, r.w, r.h)).unwrap_or_else(|| Place::Grid(b.x, b.y, b.w, b.h).resolve(pr.w, pr.h));
                (b.id, r)
            })
            .collect()
    }

    fn sel_title(&self, sel: &Sel) -> String {
        match sel {
            Sel::Part(p, id) => self.pages.iter().find(|d| d.id == *p).and_then(|d| d.blocks.iter().find(|b| b.id == *id)).map(|b| short(b.title)).unwrap_or_default(),
            Sel::Add(p, u) => self.studio_page(p).and_then(|x| x.add(u)).map(|a| a.title.clone()).unwrap_or_default(),
        }
    }

    /// A drag goes on: the pointer is at (x, y).
    fn st_move(&mut self, x: f32, y: f32) {
        let Some(st) = self.st.as_mut() else { return };
        st.pointer = (x, y);
        let Some(dr) = st.drag.as_mut() else { return };
        if matches!(dr.kind, DragKind::Tile(..)) && !dr.moved && dr.page.w < 0.0 {
            // picked up beside the window: where the pointer is now is where it was picked up
            dr.from = (x, y);
            dr.page.w = 0.0;
            return;
        }
        if !dr.moved && (x - dr.from.0).abs() + (y - dr.from.1).abs() < 4.0 {
            return;
        }
        dr.moved = true;
        match dr.kind.clone() {
            DragKind::Tile(block, _) => {
                let (t, g) = self.target_at(x, y, &block, "");
                if let Some(dr) = self.st.as_mut().and_then(|s| s.drag.as_mut()) {
                    dr.target = t;
                    dr.guide = g;
                }
            }
            DragKind::Add(page, uid) => {
                if self.is_slot(&Sel::Add(page, uid.clone())) {
                    self.part_to(&Sel::Add(page, uid), x, y);
                    return;
                }
                let block = self.studio_page(page).and_then(|p| p.add(&uid)).map(|a| a.block.clone()).unwrap_or_default();
                let (t, g) = self.target_at(x, y, &block, &uid);
                if let Some(dr) = self.st.as_mut().and_then(|s| s.drag.as_mut()) {
                    dr.target = t;
                    dr.guide = g;
                }
            }
            DragKind::Part(page, id) => self.part_to(&Sel::Part(page, id), x, y),
            DragKind::Side(sel, a, b) => self.side_to(&sel, a, b, x, y),
        }
    }

    /// Is it one of the page's parts or free panes (moved and sized with the others making room)?
    fn is_slot(&self, sel: &Sel) -> bool {
        self.st.as_ref().and_then(|s| s.drag.as_ref()).map(|d| d.rects.iter().any(|r| r.0 == *sel)).unwrap_or(false)
    }

    /// A part or pane dragged to (x, y): beside the part under the pointer or in its place, the others making room as it
    /// goes; with Alt held, anywhere, over the others too.
    fn part_to(&mut self, sel: &Sel, x: f32, y: f32) {
        let page = sel.page();
        let titles = |d: &Describe, s: &Sel| d.sel_title(s);
        let Some((rects, before, pr, start, from, lines)) = self.st.as_ref().and_then(|s| s.drag.as_ref()).map(|d| (d.rects.clone(), d.before.clone(), d.page, d.start, d.from, d.lines[0].clone())) else { return };
        let Some(i) = rects.iter().position(|r| r.0 == *sel) else { return };
        let mut rs: Vec<R> = rects.iter().map(|r| r.1).collect();
        let whole = R::new(0.0, 0.0, pr.w, pr.h);
        let (free, grid, guides) = self.st.as_ref().map(|s| (s.free, s.s.grid(), s.s.guides)).unwrap_or((false, None, false));
        let (mut target, mut guide) = (None, None);
        if free {
            let s0 = R::new(start.x - pr.x, start.y - pr.y, start.w, start.h);
            let mut r = sm::moved(s0, x - from.0, y - from.1, whole, grid);
            if guides {
                let lines: Vec<(f32, String)> = lines.into_iter().map(|(v, n)| (v - pr.x, n)).collect();
                let hit = sm::align(r.x, &lines).map(|(v, n)| (v, v, n.to_string())).or_else(|| sm::align(r.right(), &lines).map(|(v, n)| (v - r.w, v, n.to_string())));
                if let Some((nx, v, n)) = hit {
                    r.x = nx;
                    guide = Some(Guide { line: Rectangle { x: pr.x + v, y: pr.y, width: 1.0, height: pr.h }, note: format!("Lined up with {n}"), at: Point::new(pr.x + v + 6.0, pr.y + r.bottom() + 6.0) });
                }
            }
            rs[i] = r;
        } else {
            let (px, py) = ((x - pr.x).clamp(1.0, (pr.w - 1.0).max(1.0)), (y - pr.y).clamp(1.0, (pr.h - 1.0).max(1.0)));
            let bar = rs[i].is_bar() && rs[i].across();
            if let Some(d) = sm::dock_at(&rs, Some(i), bar, px, py) {
                let me = titles(self, sel);
                let say = match d {
                    sm::Dock::Swap(j) => format!("{me} and {} change places", titles(self, &rects[j].0).to_lowercase()),
                    sm::Dock::Beside(j, side) => format!("{me}: {} {}", side_word(side), titles(self, &rects[j].0).to_lowercase()),
                };
                sm::dock(&mut rs, i, d);
                let at = rs[i];
                target = Some(Target::Dock { page, rects: Vec::new(), at, abs: Rectangle { x: pr.x + at.x, y: pr.y + at.y, width: at.w, height: at.h }, say });
            }
        }
        let now: Vec<(Sel, R)> = rects.iter().map(|r| r.0.clone()).zip(rs).collect();
        let changed = free || target.is_some();
        let Some(st) = self.st.as_mut() else { return };
        // from how it was when it was picked up, never from the last move
        st.s.live(|d| {
            *d = before;
            if changed {
                put_slots(d, page, &now, pr);
            }
            if free {
                // it goes over the rest (Layers can put it back under)
                let pd = d.page_mut(page);
                let top = pd.parts.iter().map(|x| x.z).chain(pd.adds.iter().map(|x| x.z)).max().unwrap_or(0);
                match sel {
                    Sel::Part(_, id) => pd.part_mut(id).z = (top + 1).min(999),
                    Sel::Add(_, u) => {
                        if let Some(a) = pd.add_mut(u) {
                            a.z = (top + 1).min(999);
                        }
                    }
                }
            }
        });
        if let Some(dr) = st.drag.as_mut() {
            dr.target = target;
            dr.guide = guide;
        }
    }

    /// An edge (or a corner: two) dragged to (x, y): it follows the pointer, the side across from it stays, and what's
    /// against it makes room; on the grid, lined up when near.
    fn side_to(&mut self, sel: &Sel, side: Side, second: Option<Side>, x: f32, y: f32) {
        let page = sel.page();
        let Some((rects, before, pr, start, from, lines)) = self.st.as_ref().and_then(|s| s.drag.as_ref()).map(|d| (d.rects.clone(), d.before.clone(), d.page, d.start, d.from, d.lines.clone())) else { return };
        let (grid, guides) = self.st.as_ref().map(|s| (s.s.grid(), s.s.guides)).unwrap_or((None, false));
        let whole = R::new(0.0, 0.0, pr.w, pr.h);
        let slot = rects.iter().position(|r| r.0 == *sel);
        // (a button in a bar isn't one of the page's parts: only its own size changes)
        let mut rs: Vec<R> = match slot {
            Some(_) => rects.iter().map(|r| r.1).collect(),
            None => vec![R::new(start.x - pr.x, start.y - pr.y, start.w, start.h)],
        };
        let i = slot.unwrap_or(0);
        let mut with = None;
        let mut line = Rectangle::default();
        for sd in std::iter::once(side).chain(second) {
            let across = matches!(sd, Side::Left | Side::Right);
            let was = sm::side_of(&rs[i], sd);
            let (d, origin) = if across { (x - from.0, pr.x) } else { (y - from.1, pr.y) };
            let mut v = sm::snap(was + d, grid);
            if guides {
                // every line but its own
                let near: Vec<(f32, String)> = lines[if across { 0 } else { 1 }].iter().map(|(v, n)| (v - origin, n.clone())).filter(|(v, _)| (v - was).abs() > 2.0).collect();
                if let Some((a, n)) = sm::align(v, &near) {
                    v = a;
                    with = Some(n.to_string());
                }
            }
            let v = if sd == Side::Bottom && is_loose(page) && slot.is_some() { sm::push_down(&mut rs, i, v) } else { sm::size_side(&mut rs, i, sd, v, whole) };
            line = if across { Rectangle { x: pr.x + v, y: pr.y, width: 1.0, height: pr.h } } else { Rectangle { x: pr.x, y: pr.y + v, width: pr.w, height: 1.0 } };
        }
        let r = rs[i];
        let across = matches!(side, Side::Left | Side::Right);
        let now: Vec<(Sel, R)> = if slot.is_some() { rects.iter().map(|r| r.0.clone()).zip(rs).collect() } else { Vec::new() };
        let title = self.sel_title(sel);
        let Some(st) = self.st.as_mut() else { return };
        st.s.live(|d| {
            *d = before;
            put_slots(d, page, &now, pr);
            if let (None, Sel::Add(_, uid)) = (slot, sel) {
                if let Some(a) = d.page_mut(page).add_mut(uid) {
                    if a.into.is_empty() {
                        a.at = Some(Anchors::from_rect(r, pr.w, pr.h));
                    } else if across {
                        a.style.wmode = "fixed";
                        a.style.w = r.w.round() as u16;
                    } else {
                        a.style.h = r.h.round() as u16;
                    }
                }
            }
        });
        let size = if second.is_some() { format!("{} × {} px", r.w.round() as i64, r.h.round() as i64) } else { format!("{} px", (if across { r.w } else { r.h }).round() as i64) };
        let note = match &with {
            Some(n) => format!("{title}: {size} · lined up with {n}"),
            None => format!("{title}: {size}"),
        };
        if let Some(dr) = st.drag.as_mut() {
            dr.guide = Some(Guide { line, note, at: if across { Point::new(line.x - 6.0, y) } else { Point::new(x, line.y + 8.0) } });
        }
    }

    /// The app's pages for your AI, its parts where they are now (not only where the app first puts them).
    pub(crate) fn studio_catalog(&self) -> Value {
        let mut c = blocks::catalog(self.pages);
        if self.st.is_none() {
            return c;
        }
        for def in self.pages {
            let Some(pr) = self.geo.borrow().page(def.id).filter(|r| r.w > 0.0 && r.h > 0.0) else { continue };
            let now = self.page_rects(def.id);
            let Some(list) = c["pages"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x["id"] == def.id)).and_then(|x| x["blocks"].as_array_mut()) else { continue };
            for b in list {
                let Some((_, r)) = now.iter().find(|x| b["id"] == x.0) else { continue };
                let (cols, rows) = (blocks::COLS as f32, blocks::ROWS as f32);
                let (x, y) = ((r.x / pr.w * cols).round().min(cols - 1.0), (r.y / pr.h * rows).round().min(rows - 1.0));
                b["x"] = json!(x as i64);
                b["y"] = json!(y as i64);
                b["w"] = json!((r.w / pr.w * cols).round().clamp(1.0, cols - x) as i64);
                b["h"] = json!((r.h / pr.h * rows).round().clamp(1.0, rows - y) as i64);
            }
        }
        c
    }

    /// Describe it answered while the app is being edited: the parts it moves, sizes, hides or brings back go into the
    /// draft with the others making room (one step for Undo); the rest of its answer is shown as it's tried.
    pub(crate) fn studio_said(&mut self) {
        if self.st.is_none() {
            return;
        }
        let Some(pages) = self.result.as_mut().filter(|r| r["kind"] == "app").and_then(|r| r.get_mut("layout")).and_then(Value::as_object_mut).and_then(|l| l.remove("blocks")) else {
            if let Some(st) = self.st.as_mut() {
                st.said_moved = false;
            }
            return;
        };
        let mut todo: Vec<(&'static str, Vec<(Sel, R)>, R, Vec<(&'static str, bool)>, bool)> = Vec::new();
        for def in self.pages {
            let Some(want) = pages.get(def.id).and_then(Value::as_object) else { continue };
            let Some(pr) = self.geo.borrow().page(def.id) else { continue };
            if want.is_empty() {
                // the page as the app has it
                todo.push((def.id, Vec::new(), pr, Vec::new(), true));
                continue;
            }
            let slots = self.slots(def.id);
            let mut rs: Vec<R> = slots.iter().map(|s| s.1).collect();
            let whole = R::new(0.0, 0.0, pr.w, pr.h);
            let (mut gone, mut moved): (Vec<usize>, bool) = (Vec::new(), false);
            let mut hide: Vec<(&'static str, bool)> = Vec::new();
            for b in def.blocks {
                let Some(w) = want.get(b.id).and_then(Value::as_object) else { continue };
                let i = slots.iter().position(|s| s.0 == Sel::Part(def.id, b.id));
                match (w.get("hidden").and_then(Value::as_bool), i) {
                    (Some(true), Some(i)) => {
                        if gone.len() + 1 < rs.len() {
                            moved |= sm::close_gap(&mut rs, i, &gone);
                            rs[i] = R::new(-10000.0, -10000.0, 0.0, 0.0);
                            gone.push(i);
                            hide.push((b.id, true));
                        }
                        continue;
                    }
                    (Some(false), None) => {
                        hide.push((b.id, false));
                        continue;
                    }
                    _ => {}
                }
                let n = |k: &str| w.get(k).and_then(Value::as_f64).map(|v| v as f32);
                if let (Some(i), Some(x), Some(y), Some(ww), Some(hh)) = (i, n("x"), n("y"), n("w"), n("h")) {
                    let (cw, ch) = (pr.w / blocks::COLS as f32, pr.h / blocks::ROWS as f32);
                    let to = R::new(x * cw, y * ch, ww * cw, hh * ch);
                    // only what it really changes (a small AI repeats the rest as it was, a square out)
                    let r = rs[i];
                    if (to.x - r.x).abs() > cw || (to.y - r.y).abs() > ch || (to.w - r.w).abs() > cw || (to.h - r.h).abs() > ch {
                        sm::toward(&mut rs, i, to, whole);
                        moved = true;
                    }
                }
            }
            let rects: Vec<(Sel, R)> = if moved { slots.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(i, s)| (s.0.clone(), rs[i])).collect() } else { Vec::new() };
            todo.push((def.id, rects, pr, hide, false));
        }
        let mut back: Vec<Sel> = Vec::new();
        if let Some(st) = self.st.as_mut() {
            st.said_moved = st.s.change(|d| {
                for (page, rects, pr, hide, whole) in &todo {
                    if *whole {
                        for p in d.page_mut(page).parts.iter_mut() {
                            p.at = None;
                            p.hidden = false;
                        }
                        continue;
                    }
                    put_slots(d, page, rects, *pr);
                    for (id, on) in hide {
                        if *on {
                            d.page_mut(page).part_mut(id).hidden = true;
                        } else {
                            back.push(Sel::Part(*page, *id));
                        }
                    }
                }
            });
        }
        for s in back {
            self.bring_back(&s);
            if let Some(st) = self.st.as_mut() {
                // (its own step in Undo's list: taken together with the rest)
                if st.said_moved {
                    st.s.join();
                }
                st.said_moved = true;
            }
        }
    }

    fn st_release(&mut self) -> Task<DMsg> {
        let Some(st) = self.st.as_mut() else { return Task::none() };
        let Some(dr) = st.drag.take() else { return Task::none() };
        match dr.kind {
            DragKind::Tile(block, title) => match (dr.moved, dr.target) {
                (false, _) => self.place_block(block, title),
                (true, Some(t)) => {
                    if !self.have_pane(&block) {
                        self.drop_new(block, title, t);
                    }
                }
                (true, None) => {}
            },
            // a part or pane that moved with the others making room: as it's shown, one step for Undo
            DragKind::Add(page, uid) if dr.rects.iter().any(|r| r.0 == Sel::Add(page, uid.clone())) => {
                st.s.settle(dr.before);
            }
            DragKind::Add(page, uid) => {
                if let (true, Some(t)) = (dr.moved, dr.target) {
                    let pr = match &t {
                        Target::Free { page, .. } | Target::Dock { page, .. } => self.geo.borrow().page(page).unwrap_or_default(),
                        _ => R::default(),
                    };
                    let st = self.st.as_mut().expect("editing");
                    st.s.change(|d| {
                        let Some(mut a) = d.page(page).and_then(|p| p.add(&uid)).cloned() else { return };
                        d.page_mut(page).adds.retain(|x| x.uid != uid);
                        // what was after it follows the one before it
                        let before = a.after.clone();
                        for x in d.page_mut(page).adds.iter_mut().filter(|x| x.after == uid) {
                            x.after = before.clone();
                        }
                        let to = match t {
                            Target::Bar { page: tp, part, after, .. } => {
                                a.into = part.to_string();
                                a.after = after;
                                a.at = None;
                                tp
                            }
                            Target::Free { page: tp, at, .. } | Target::Dock { page: tp, at, .. } => {
                                a.into.clear();
                                a.after.clear();
                                a.at = Some(Anchors::from_rect(at, pr.w, pr.h));
                                tp
                            }
                        };
                        d.page_mut(to).adds.push(a);
                    });
                    let now = st.s.draft.pages.iter().find(|x| x.1.add(&uid).is_some()).map(|x| x.0.clone());
                    let np = now.and_then(|n| self.pages.iter().find(|d| d.id == n).map(|d| d.id));
                    if let (Some(np), Some(st)) = (np, self.st.as_mut()) {
                        st.pick = Some(Sel::Add(np, uid));
                    }
                }
            }
            DragKind::Part(..) | DragKind::Side(..) => {
                st.s.settle(dr.before);
            }
        }
        Task::none()
    }

    fn st_key(&mut self, k: K) -> Task<DMsg> {
        let Some(st) = self.st.as_mut() else { return Task::none() };
        match k {
            K::Esc => {
                if let Some(dr) = st.drag.take() {
                    // what's being dragged goes back where it was
                    st.s.live(|d| *d = dr.before);
                } else if st.menu.is_some() || st.pop != Pop::None || st.expand != Expand::None {
                    st.menu = None;
                    st.pop = Pop::None;
                    st.expand = Expand::None;
                } else if st.panel {
                    st.panel = false;
                } else {
                    return self.studio(SMsg::Cancel);
                }
            }
            K::Undo => return self.studio(SMsg::Undo),
            K::Redo => return self.studio(SMsg::Redo),
            K::Enter => {
                if let Some(p) = st.pick.clone() {
                    return self.studio(SMsg::Customize(p));
                }
            }
            K::Delete => {
                if let Some(p) = st.pick.clone() {
                    return self.studio(SMsg::TakeOut(p));
                }
            }
            K::Next | K::Prev => {
                let page = st.pick.as_ref().map(|p| p.page()).unwrap_or(st.focus);
                let Some(def) = self.pages.iter().find(|p| p.id == page) else { return Task::none() };
                let ids: Vec<&'static str> = def.blocks.iter().map(|b| b.id).filter(|id| !st.s.draft.page(page).and_then(|p| p.part(id)).map(|x| x.hidden).unwrap_or(false)).collect();
                if ids.is_empty() {
                    return Task::none();
                }
                let cur = match &st.pick {
                    Some(Sel::Part(_, id)) => ids.iter().position(|x| x == id),
                    _ => None,
                };
                let n = ids.len();
                let i = match (cur, k) {
                    (None, K::Prev) => n - 1,
                    (None, _) => 0,
                    (Some(i), K::Prev) => (i + n - 1) % n,
                    (Some(i), _) => (i + 1) % n,
                };
                st.pick = Some(Sel::Part(page, ids[i]));
            }
            K::Left | K::Right | K::Up | K::Down | K::Wider | K::Narrower | K::Taller | K::Shorter => {
                let Some(sel) = st.pick.clone() else { return Task::none() };
                let g = st.s.grid.max(1) as f32;
                let on = sel.page();
                self.rearrange(&sel, |rs, i, page| {
                    let go = match k {
                        K::Left => Some(Side::Left),
                        K::Right => Some(Side::Right),
                        K::Up => Some(Side::Top),
                        K::Down => Some(Side::Bottom),
                        _ => None,
                    };
                    if let Some(side) = go {
                        // past the part that way: the two change places (a bar goes to that side of it)
                        let Some(j) = sm::next_to(rs, i, side) else { return false };
                        let bar = |r: &R| r.is_bar() && r.across();
                        let d = if bar(&rs[i]) != bar(&rs[j]) {
                            let (b, other) = if bar(&rs[i]) { (i, j) } else { (j, i) };
                            if !matches!(side, Side::Top | Side::Bottom) {
                                return false;
                            }
                            let to = if b == i { side } else if side == Side::Top { Side::Bottom } else { Side::Top };
                            sm::dock(rs, b, sm::Dock::Beside(other, to));
                            return true;
                        } else {
                            sm::Dock::Swap(j)
                        };
                        sm::dock(rs, i, d);
                        return true;
                    }
                    // bigger or smaller: the edge that can move, the others making room
                    let (a, b, n) = match k {
                        K::Wider => (Side::Right, Side::Left, g),
                        K::Narrower => (Side::Right, Side::Left, -g),
                        K::Taller => (Side::Bottom, Side::Top, g),
                        _ => (Side::Bottom, Side::Top, -g),
                    };
                    let (side, to) = if sm::side_moves(&rs[i], a, page) { (a, sm::side_of(&rs[i], a) + n) } else { (b, sm::side_of(&rs[i], b) - n) };
                    if !sm::side_moves(&rs[i], side, page) {
                        return false;
                    }
                    let was = rs[i];
                    if side == Side::Bottom && is_loose(on) {
                        sm::push_down(rs, i, to);
                    } else {
                        sm::size_side(rs, i, side, to, page);
                    }
                    rs[i] != was
                });
            }
        }
        Task::none()
    }

    /// What a part's Does says to do.
    fn st_do(&mut self, a: &str) -> Task<DMsg> {
        if let Some(id) = a.strip_prefix("act:") {
            if let Some(t) = self.kit.and_then(|k| k.button(id)) {
                return Task::done(DMsg::Studio(SMsg::Act(t.id)));
            }
        } else if let Some(c) = a.strip_prefix("run:") {
            // Button · runs anything: the person's own command, started and left to run
            run::detached(&["sh", "-c", c]);
        } else if let Some(p) = a.strip_prefix("panel:") {
            // Show a panel: one of the app's panes placed in the window, shown or put away (not a setting)
            let b = format!("pane:{p}");
            let mut c = self.panes_closed.borrow_mut();
            if let Some(i) = c.iter().position(|x| *x == b) {
                c.remove(i);
            } else {
                c.push(b);
            }
        }
        Task::none()
    }

    /// Editing (drag and drop): every message of board 3 and board 2's side panel.
    pub(crate) fn studio(&mut self, m: SMsg) -> Task<DMsg> {
        match m {
            SMsg::Start(f, p) => return self.st_start(f, p),
            SMsg::Say => {
                let go = if self.st.is_none() { self.st_start(None, None) } else { Task::none() };
                if let Some(st) = self.st.as_mut() {
                    st.trying = false;
                    st.panel = false;
                    st.win_open = true;
                    st.say = true;
                }
                return Task::batch([go, iced::widget::operation::focus(SAY_ID)]);
            }
            SMsg::SayText(s) => return self.update(DMsg::Text(s)),
            SMsg::SayMake => {
                // another ask starts from what's shown: the last answer stays unless it's undone
                if let Some(st) = self.st.as_mut() {
                    st.note.clear();
                }
                return self.update(DMsg::Make);
            }
            SMsg::SayStop => return self.update(DMsg::Cancel),
            SMsg::SaySend => return self.update(DMsg::Send),
            SMsg::Act(_) => return Task::none(),
            SMsg::Do(a) => return self.st_do(&a),
            SMsg::Kept(o) => {
                if o.ok {
                    self.reload_kept();
                    self.result = None;
                    let editing = self.st.is_some();
                    self.end_studio();
                    if editing {
                        self.said = "Kept. Edit layout again any time; Undo is in Describe it's box.".into();
                    } else if self.ed.note.is_some() {
                        return self.note_later();
                    }
                } else if let Some(st) = self.st.as_mut() {
                    st.busy = false;
                    st.bad = true;
                    st.note = if o.err.contains("No such file") { "Keeping it needs hearth-layout, which comes with Hearth OS.".into() } else { format!("It couldn't be kept: {}", o.why()) };
                } else {
                    self.ed.note = self.ed.note.take().map(|(p, _)| (p, o.why()));
                }
                return Task::none();
            }
            SMsg::HideNow(page, id) => {
                let mut s = Session::new(Draft::read(self.kept.get("layout").unwrap_or(&Value::Null)));
                s.change(|d| d.page_mut(page).part_mut(id).hidden = true);
                let title = self.pages.iter().find(|p| p.id == page).and_then(|p| p.blocks.iter().find(|b| b.id == id)).map(|b| b.title).unwrap_or(id);
                let Some(c) = s.keep_change(&self.grid_pages()) else { return Task::none() };
                self.ed.note = Some((page, format!("{} is hidden.", short(title))));
                return Task::perform(run::spawn(self.keep_cmd_studio(&c)), |o| DMsg::Studio(SMsg::Kept(o)));
            }
            SMsg::Move(x, y) => {
                self.st_move(x, y);
                return Task::none();
            }
            SMsg::Release => return self.st_release(),
            SMsg::Key(k) => return self.st_key(k),
            SMsg::Stage(w) => return self.stage(w),
            _ => {}
        }
        let geo_page = |d: &Describe, p: &str| d.geo.borrow().page(p);
        let Some(st) = self.st.as_mut() else { return Task::none() };
        match m {
            SMsg::Tick => {
                st.refresh = false;
                // editing sits over the outermost page drawn (the whole window)
                if let Some(r) = self.geo.try_borrow().ok().and_then(|g| g.root()).filter(|r| self.pages.iter().any(|p| p.id == *r)) {
                    st.root = r;
                }
                if !st.staged && !st.say && self.geo.try_borrow().ok().and_then(|g| g.page(st.root)).map(|r| r.w < 1000.0).unwrap_or(false) {
                    // a narrow window: the app first, its blocks when they're asked for (▤ Blocks)
                    st.win_open = false;
                }
                // CI's pictures: HEARTH_STUDIO_STAGE=<app>:<drag|size|customize|menu|move> shows that moment, once,
                // when the window has been drawn
                if !st.staged {
                    st.staged = true;
                    if let Ok(v) = std::env::var("HEARTH_STUDIO_STAGE") {
                        if let Some((app, what)) = v.split_once(':') {
                            let what: &'static str = match what {
                                "drag" => "drag",
                                "size" => "size",
                                "customize" => "customize",
                                "menu" => "menu",
                                "move" => "move",
                                _ => "",
                            };
                            if app == self.app && !what.is_empty() {
                                return Task::perform(run::after(900), move |_| DMsg::Studio(SMsg::Stage(what)));
                            }
                        }
                    }
                }
            }
            SMsg::Refresh => {
                if !st.refresh {
                    st.refresh = true;
                    return Task::perform(run::after(40), |_| DMsg::Studio(SMsg::Tick));
                }
            }
            SMsg::Press(sel, x, y) => {
                st.menu = None;
                st.pop = Pop::None;
                st.moveto = false;
                st.pointer = (x, y);
                if st.panel && st.pick.as_ref() != Some(&sel) {
                    st.expand = Expand::None;
                }
                st.pick = Some(sel.clone());
                st.focus = sel.page();
                let kind = match &sel {
                    Sel::Part(p, id) => DragKind::Part(p, id),
                    Sel::Add(p, u) => DragKind::Add(p, u.clone()),
                };
                let dr = self.drag(kind, (x, y));
                if let Some(st) = self.st.as_mut() {
                    st.drag = Some(dr);
                }
            }
            SMsg::PressNothing => {
                st.pick = None;
                st.menu = None;
                st.pop = Pop::None;
                st.expand = Expand::None;
            }
            SMsg::RMenu(sel, x, y) => {
                st.pick = Some(sel.clone());
                st.menu = Some((sel, x, y));
                st.moveto = false;
                st.pop = Pop::None;
            }
            SMsg::CloseMenu => {
                st.menu = None;
                st.moveto = false;
            }
            SMsg::MoveToOpen => st.moveto = !st.moveto,
            SMsg::GrabTile(block, title) => {
                let p = st.pointer;
                st.note.clear();
                let mut dr = self.drag(DragKind::Tile(block, title), p);
                dr.page = R::new(0.0, 0.0, -1.0, 0.0);
                if let Some(st) = self.st.as_mut() {
                    st.drag = Some(dr);
                }
            }
            SMsg::GrabEdge(sel, side, second, x, y) => {
                st.pick = Some(sel.clone());
                st.focus = sel.page();
                st.menu = None;
                st.pop = Pop::None;
                st.pointer = (x, y);
                let dr = self.drag(DragKind::Side(sel, side, second), (x, y));
                if let Some(st) = self.st.as_mut() {
                    st.drag = Some(dr);
                }
            }
            SMsg::Free(on) => {
                if st.free != on {
                    st.free = on;
                    if st.drag.as_ref().map(|d| d.moved).unwrap_or(false) {
                        let (x, y) = st.pointer;
                        self.st_move(x, y);
                    }
                }
            }
            SMsg::BringBack(sel) => self.bring_back(&sel),
            SMsg::Find(s) => st.find = s.chars().take(60).collect(),
            SMsg::Kind(k) => st.kind = k.min(4),
            SMsg::WinToggle => {
                // the blocks and a part's settings share the side: Blocks shows the blocks
                st.win_open = !st.win_open || st.panel;
                st.panel = false;
            }
            SMsg::Undo => {
                if self.result.take().is_some() {
                    // the last thing done was Describe it's: its changes and what it moved, together
                    if st.said_moved {
                        st.s.undo();
                    }
                    st.said_moved = false;
                    st.note = "Undone.".into();
                } else if !st.s.undo() {
                    st.note = "Nothing to undo.".into();
                } else {
                    st.note.clear();
                }
                st.last_key.clear();
            }
            SMsg::Redo => {
                if !st.s.redo() {
                    st.note = "Nothing to redo.".into();
                } else {
                    st.note.clear();
                }
                st.last_key.clear();
            }
            SMsg::Snap => st.s.snap = !st.s.snap,
            SMsg::Grid => {
                let i = sm::GRIDS.iter().position(|g| *g == st.s.grid).map(|i| (i + 1) % sm::GRIDS.len()).unwrap_or(0);
                st.s.grid = sm::GRIDS[i];
                st.s.snap = true;
            }
            SMsg::Guides => st.s.guides = !st.s.guides,
            SMsg::Pop(p) => st.pop = if st.pop == p { Pop::None } else { p },
            SMsg::Layer(sel, dz) => {
                st.s.change(|d| match &sel {
                    Sel::Part(p, id) => {
                        let z = &mut d.page_mut(p).part_mut(id).z;
                        *z = (*z + dz).clamp(-999, 999);
                    }
                    Sel::Add(p, u) => {
                        if let Some(a) = d.page_mut(p).add_mut(u) {
                            a.z = (a.z + dz).clamp(-999, 999);
                        }
                    }
                });
            }
            SMsg::Eye(sel) => {
                let hidden = match &sel {
                    Sel::Part(p, id) => st.s.draft.page(p).and_then(|x| x.part(id)).map(|x| x.hidden).unwrap_or(false),
                    Sel::Add(p, u) => st.s.draft.page(p).and_then(|x| x.add(u)).map(|x| x.hidden).unwrap_or(false),
                };
                if hidden {
                    self.bring_back(&sel);
                } else {
                    self.take_away(&sel, false);
                }
            }
            SMsg::StartFrom(kind) => {
                let pages: Vec<&'static str> = self.geo.borrow().pages();
                let mut made: Vec<(&'static str, PageDraft)> = Vec::new();
                let kept = self.st.as_ref().map(|s| s.s.kept.clone()).unwrap_or_default();
                for page in pages {
                    let rects = self.page_rects(page);
                    let Some(pr) = geo_page(self, page) else { continue };
                    let ids: Vec<&str> = rects.iter().map(|x| x.0).collect();
                    let rs: Vec<R> = rects.iter().map(|x| x.1).collect();
                    made.push((page, sm::start_from(kind, kept.page(page), &ids, &rs, pr.w, pr.h)));
                }
                let Some(st) = self.st.as_mut() else { return Task::none() };
                st.s.change(|d| {
                    if kind == "kept" {
                        d.pages = kept.pages.clone();
                        d.menus = kept.menus.clone();
                        d.hidden_items = kept.hidden_items.clone();
                        return;
                    }
                    for (p, pd) in made {
                        *d.page_mut(p) = pd;
                    }
                });
                st.start = kind;
                st.pop = Pop::None;
                st.pick = None;
            }
            SMsg::MenuMove(menu, i, dir) => {
                let menus: &'static [MenuDef] = self.kit.map(|k| k.menus).unwrap_or(&[]);
                let Some(def) = menus.iter().chain(std::iter::once(&PART_MENU)).find(|m| m.id == menu) else { return Task::none() };
                let Some(st) = self.st.as_mut() else { return Task::none() };
                let mut order: Vec<String> = order_of(&st.s.draft, def);
                let j = i as i32 + dir;
                if i < order.len() && j >= 0 && (j as usize) < order.len() {
                    order.swap(i, j as usize);
                    st.s.change(|d| match d.menus.iter_mut().find(|m| m.0 == menu) {
                        Some(m) => m.1 = order,
                        None => d.menus.push((menu.to_string(), order)),
                    });
                }
            }
            SMsg::MenuHide(_menu, item) => {
                st.s.change(|d| {
                    if let Some(i) = d.hidden_items.iter().position(|x| *x == item) {
                        d.hidden_items.remove(i);
                    } else {
                        d.hidden_items.push(item);
                    }
                });
            }
            SMsg::Cancel => {
                if self.busy {
                    let _ = self.update(DMsg::Cancel);
                }
                self.result = None;
                self.end_studio();
                self.said = "Nothing was changed.".into();
            }
            SMsg::Try => {
                st.trying = true;
                st.menu = None;
                st.pop = Pop::None;
                st.panel = false;
            }
            SMsg::Back => st.trying = false,
            SMsg::Keep => {
                let grid = self.grid_pages();
                let Some(st) = self.st.as_ref() else { return Task::none() };
                if st.busy {
                    return Task::none();
                }
                // what Describe it changed (the app's own ways, its bars' pieces, new buttons) goes with it, in one write
                let said = self.trying().map(|r| (r.get("layout").cloned().unwrap_or(json!({})), r.get("features").cloned().unwrap_or(json!([]))));
                let change = match (st.s.keep_change(&grid), said) {
                    (c, None) => c,
                    (None, Some((l, f))) => Some(json!({"layout": l, "features": f})),
                    (Some(mut c), Some((l, f))) => {
                        if let (Some(to), Some(from)) = (c.get_mut("layout").and_then(Value::as_object_mut), l.as_object()) {
                            for (k, v) in from {
                                to.entry(k.clone()).or_insert_with(|| v.clone());
                            }
                        }
                        c["features"] = f;
                        Some(c)
                    }
                };
                match change {
                    None => self.end_studio(),
                    Some(c) => {
                        let cmd = self.keep_cmd_studio(&c);
                        if let Some(st) = self.st.as_mut() {
                            st.writes += 1;
                            st.busy = true;
                            st.note = "Keeping it…".into();
                            st.bad = false;
                        }
                        return Task::perform(run::spawn(cmd), |o| DMsg::Studio(SMsg::Kept(o)));
                    }
                }
            }
            SMsg::Customize(sel) => {
                st.pick = Some(sel);
                st.panel = true;
                st.menu = None;
                st.pop = Pop::None;
                st.expand = Expand::None;
            }
            SMsg::ClosePanel => {
                st.panel = false;
                st.expand = Expand::None;
            }
            SMsg::Tab(i) => {
                st.tab = i.min(5);
                st.expand = Expand::None;
            }
            SMsg::Expand(e) => st.expand = if st.expand == e { Expand::None } else { e },
            SMsg::Set(sel, f) => return self.st_set(sel, f),
            SMsg::Reset(sel) => {
                st.s.change(|d| match &sel {
                    Sel::Part(p, id) => {
                        let pt = d.page_mut(p).part_mut(id);
                        pt.style = Style::default();
                    }
                    Sel::Add(p, u) => {
                        if let Some(a) = d.page_mut(p).add_mut(u) {
                            a.style = Style::default();
                        }
                    }
                });
            }
            SMsg::CopyLook(sel) => {
                st.look = Some(style_of(&st.s.draft, &sel).look_of());
                st.menu = None;
                st.note = "Its look is copied: Paste a look on any part.".into();
            }
            SMsg::PasteLook(sel) => {
                if let Some(l) = st.look.clone() {
                    st.s.change(|d| {
                        if let Some(s) = style_mut(d, &sel) {
                            *s = s.with_look(&l);
                        }
                    });
                }
                st.menu = None;
            }
            SMsg::Duplicate(sel) => {
                st.menu = None;
                if let Sel::Add(p, u) = sel {
                    let uid = st.s.uid();
                    st.s.change(|d| {
                        let Some(mut a) = d.page(p).and_then(|x| x.add(&u)).cloned() else { return };
                        a.after = u.clone();
                        a.uid = uid.clone();
                        if let Some(at) = a.at.as_mut() {
                            at.l.px = at.l.px.saturating_add(16);
                            at.r.px = if at.r.end { at.r.px.saturating_sub(16) } else { at.r.px.saturating_add(16) };
                            at.t.px = at.t.px.saturating_add(16);
                            at.b.px = if at.b.end { at.b.px.saturating_sub(16) } else { at.b.px.saturating_add(16) };
                        }
                        d.page_mut(p).adds.push(a);
                    });
                    st.pick = Some(Sel::Add(p, uid));
                }
            }
            SMsg::MoveTo(sel, to) => {
                st.menu = None;
                st.moveto = false;
                match sel {
                    Sel::Add(p, u) => {
                        let to_part: Option<&'static str> = self.pages.iter().find(|d| d.id == p).and_then(|d| d.blocks.iter().find(|b| b.id == to)).map(|b| b.id);
                        let pr = geo_page(self, p).unwrap_or_default();
                        let Some(st) = self.st.as_mut() else { return Task::none() };
                        st.s.change(|d| {
                            if let Some(a) = d.page_mut(p).add_mut(&u) {
                                match to_part {
                                    Some(part) => {
                                        a.into = part.to_string();
                                        a.after = String::new();
                                        a.at = None;
                                    }
                                    None => {
                                        a.into.clear();
                                        a.after.clear();
                                        let (w, h) = free_size(&a.block, pr);
                                        a.at = Some(Anchors::from_rect(R::new(((pr.w - w) / 2.0).max(0.0), ((pr.h - h) / 2.0).max(0.0), w, h), pr.w, pr.h));
                                    }
                                }
                            }
                        });
                    }
                    Sel::Part(..) => {
                        let side = match to.as_str() {
                            "left" => Side::Left,
                            "right" => Side::Right,
                            "top" => Side::Top,
                            _ => Side::Bottom,
                        };
                        let free = to == "free";
                        self.rearrange(&sel, |rs, i, page| {
                            if free {
                                let c = rs[i];
                                rs[i] = R::new(((page.w - c.w) / 2.0).max(0.0), ((page.h - c.h) / 2.0).max(0.0), c.w, c.h);
                                return true;
                            }
                            // on that side of the biggest part, which makes room
                            let Some(j) = (0..rs.len()).filter(|j| *j != i && !rs[*j].is_bar()).max_by(|a, b| rs[*a].area().total_cmp(&rs[*b].area())) else { return false };
                            sm::dock(rs, i, sm::Dock::Beside(j, side));
                            true
                        });
                    }
                }
            }
            SMsg::Hide(sel) => self.take_away(&sel, false),
            SMsg::TakeOut(sel) => self.take_away(&sel, true),
            SMsg::OwnName(s) => st.own_name = s.chars().take(60).collect(),
            SMsg::SaveOwn(sel) => {
                let name = if st.own_name.trim().is_empty() { "My block".to_string() } else { st.own_name.trim().to_string() };
                let (block, style) = match &sel {
                    Sel::Add(p, u) => st.s.draft.page(p).and_then(|x| x.add(u)).map(|a| (a.block.clone(), a.style.clone())).unwrap_or_default(),
                    Sel::Part(..) => ("own:words".to_string(), style_of(&st.s.draft, &sel).look_of()),
                };
                let block = if block.starts_with("mine:") { "own:button".to_string() } else { block };
                if st.s.draft.own.len() >= sm::MAX_OWN {
                    st.note = "You have 32 blocks of your own: take one out first.".into();
                } else {
                    let n = st.s.draft.own.len() + 1;
                    let id = format!("own{n}");
                    st.s.change(|d| d.own.push(sm::Own { id, name: name.clone(), block, style }));
                    st.note = format!("\"{name}\" is in Your own.");
                    st.own_name.clear();
                }
            }
            SMsg::ApplyAll(sel) => {
                // the look onto every other part (or every block in the same bar)
                let look = style_of(&st.s.draft, &sel).look_of();
                let page = sel.page();
                let ids: Vec<&'static str> = self.pages.iter().find(|d| d.id == page).map(|d| d.blocks.iter().map(|b| b.id).collect()).unwrap_or_default();
                let Some(st) = self.st.as_mut() else { return Task::none() };
                st.s.change(|d| match &sel {
                    Sel::Part(..) => {
                        for id in &ids {
                            let s = &mut d.page_mut(page).part_mut(id).style;
                            *s = s.with_look(&look);
                        }
                    }
                    Sel::Add(p, u) => {
                        let bar = d.page(p).and_then(|x| x.add(u)).map(|a| a.into.clone()).unwrap_or_default();
                        for a in d.page_mut(p).adds.iter_mut().filter(|a| a.into == bar) {
                            a.style = a.style.with_look(&look);
                        }
                    }
                });
            }
            _ => {}
        }
        Task::none()
    }

    /// hearth-layout app-keep with this change (the app's name and blocks in its env, as Describe it's).
    fn keep_cmd_studio(&self, change: &Value) -> Vec<String> {
        vec![
            "env".into(),
            format!("HEARTH_DESCRIBE_APP={}", self.name),
            format!("HEARTH_APP_BLOCKS={}", blocks::catalog(self.pages)),
            crate::describe::layout_program(),
            "app-keep".into(),
            self.app.into(),
            change.to_string(),
        ]
    }

    fn st_set(&mut self, sel: Sel, f: F) -> Task<DMsg> {
        let place = matches!(f, F::X(_) | F::Y(_) | F::PW(_) | F::PH(_) | F::Snap(_));
        if place {
            if let F::Snap(to) = &f {
                return self.studio(SMsg::MoveTo(sel, to.to_string()));
            }
            let page = sel.page();
            let pr = self.geo.borrow().page(page).unwrap_or_default();
            let cur = match &sel {
                Sel::Part(_, id) => self.page_rects(page).into_iter().find(|x| x.0 == *id).map(|x| x.1),
                Sel::Add(p, u) => self.geo.borrow().add(p, u).map(|r| R::new(r.x - pr.x, r.y - pr.y, r.w, r.h)),
            };
            let Some(mut r) = cur else { return Task::none() };
            let v = |s: &str| num(s, sm::MAX_PX).map(|n| n as f32);
            match &f {
                F::X(s) => r.x = v(s).unwrap_or(r.x).min((pr.w - r.w).max(0.0)),
                F::Y(s) => r.y = v(s).unwrap_or(r.y).min((pr.h - r.h).max(0.0)),
                F::PW(s) => r.w = v(s).unwrap_or(r.w).clamp(sm::MIN, pr.w.max(sm::MIN)),
                F::PH(s) => r.h = v(s).unwrap_or(r.h).clamp(sm::MIN, pr.h.max(sm::MIN)),
                _ => {}
            }
            let key = format!("place:{}", sel.key());
            // one of the page's parts: made this big with the others making room, or put exactly there
            let slots = self.slots(page);
            if let Some(i) = slots.iter().position(|x| x.0 == sel) {
                let mut rs: Vec<R> = slots.iter().map(|x| x.1).collect();
                match &f {
                    F::PW(_) | F::PH(_) => sm::size_to(&mut rs, i, r.w, r.h, R::new(0.0, 0.0, pr.w, pr.h)),
                    _ => rs[i] = r,
                }
                let rects: Vec<(Sel, R)> = slots.iter().map(|x| x.0.clone()).zip(rs).collect();
                let Some(st) = self.st.as_mut() else { return Task::none() };
                if st.last_key == key {
                    st.s.live(|d| put_slots(d, page, &rects, pr));
                } else {
                    st.s.change(|d| put_slots(d, page, &rects, pr));
                }
                st.last_key = key;
                return Task::none();
            }
            let a = Anchors::from_rect(r, pr.w, pr.h);
            let Some(st) = self.st.as_mut() else { return Task::none() };
            let same = st.last_key == key;
            let f2 = |d: &mut Draft| match &sel {
                Sel::Part(p, id) => d.page_mut(p).part_mut(id).at = Some(a),
                Sel::Add(p, u) => {
                    if let Some(x) = d.page_mut(p).add_mut(u) {
                        if x.into.is_empty() {
                            x.at = Some(a);
                        } else {
                            x.style.w = r.w as u16;
                            x.style.wmode = "fixed";
                            x.style.h = r.h as u16;
                        }
                    }
                }
            };
            if same { st.s.live(f2) } else { st.s.change(f2); }
            st.last_key = key;
            return Task::none();
        }
        let Some(st) = self.st.as_mut() else { return Task::none() };
        // Shows › A spacer: the block becomes a spacer (and back to words)
        if let (F::Shows(x), Sel::Add(p, u)) = (&f, &sel) {
            let x: &'static str = *x;
            let (p, u) = (*p, u.clone());
            st.s.change(|d| {
                if let Some(a) = d.page_mut(p).add_mut(&u) {
                    let own = a.block.starts_with("own:");
                    if own {
                        a.block = match x {
                            "spacer" => "own:spacer".into(),
                            "count" => "own:count".into(),
                            _ if a.block == "own:spacer" || a.block == "own:count" => "own:words".into(),
                            _ => a.block.clone(),
                        };
                    }
                    a.style.shows = if x == "spacer" { "" } else { x };
                }
            });
            st.last_key.clear();
            return Task::none();
        }
        let key = typed(&f).map(|k| format!("{k}:{}", sel.key()));
        let same = key.is_some() && key.as_deref() == Some(st.last_key.as_str());
        let f2 = |d: &mut Draft| {
            if let Some(s) = style_mut(d, &sel) {
                apply(s, &f);
            }
        };
        if same {
            st.s.live(f2);
        } else {
            st.s.change(f2);
        }
        st.last_key = key.unwrap_or_default();
        Task::none()
    }

    /// CI's pictures (HEARTH_STUDIO_STAGE): the moment shown as it is while it's done with the pointer.
    fn stage(&mut self, what: &'static str) -> Task<DMsg> {
        // the bar with the most pieces (the command bar), the pieces in it, a pane dragged in, the parts down the side
        let (bar, pieces, pane, sides, items) = {
            let geo = self.geo.borrow();
            let mut bars: Vec<Rec> = geo.now().filter(|r| r.kind == 1 && rr(r.rect).is_bar() && rr(r.rect).across() && !geo.holder(r)).cloned().collect();
            bars.sort_by_key(|b| std::cmp::Reverse(geo.now().filter(|x| x.kind == 3 && x.page == b.page && x.part == b.id).count() * 1000 + (b.rect.y as usize).min(999)));
            let bar = bars.first().cloned();
            let mut pieces: Vec<Rec> = bar.as_ref().map(|b| geo.now().filter(|x| x.kind == 3 && x.page == b.page && x.part == b.id).cloned().collect()).unwrap_or_default();
            pieces.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
            let pane = geo.now().filter(|r| r.kind == 2 && r.part.is_empty()).max_by(|a, b| rr(a.rect).area().total_cmp(&rr(b.rect).area())).cloned();
            let mut sides: Vec<Rec> = geo.now().filter(|r| r.kind == 1 && !geo.holder(r) && !rr(r.rect).is_bar()).cloned().collect();
            sides.sort_by(|a, b| b.rect.x.total_cmp(&a.rect.x));
            let items: Vec<Rec> = geo.now().filter(|r| r.kind == 3).cloned().collect();
            (bar, pieces, pane, sides, items)
        };
        let part_sel = |d: &Describe, r: &Rec| -> Option<Sel> {
            let pg = d.pages.iter().find(|x| x.id == r.page)?;
            pg.blocks.iter().find(|b| b.id == r.id).map(|b| Sel::Part(pg.id, b.id))
        };
        let first_button = self.kit.and_then(|k| k.buttons.first().copied());
        match what {
            "drag" => {
                // one of the app's buttons dragged into its command bar, between two of its pieces (after Sort when
                // it has one), the lit line where it lands
                let Some(bar) = bar else { return Task::none() };
                let Some(b) = first_button else { return Task::none() };
                let y = bar.rect.y + bar.rect.height * 0.5;
                let x = match pieces.iter().position(|p| p.title == "Sort") {
                    Some(i) => pieces[i].rect.x + pieces[i].rect.width + 2.0,
                    None if pieces.len() >= 2 => {
                        let n = pieces.len() / 2;
                        (pieces[n - 1].rect.x + pieces[n - 1].rect.width + pieces[n].rect.x) / 2.0
                    }
                    None => bar.rect.x + bar.rect.width * 0.36,
                };
                let dr = self.drag(DragKind::Tile(format!("act:{}", b.id), b.title.to_string()), (x - 40.0, y - 60.0));
                if let Some(st) = self.st.as_mut() {
                    st.pointer = (x - 40.0, y - 60.0);
                    st.drag = Some(dr);
                }
                self.st_move(x, y);
            }
            "size" => {
                // a pane's left edge dragged (else the rightmost part's), lined up with a piece of a bar left of it
                let (sel, r) = match &pane {
                    Some(pr) => match self.pages.iter().find(|x| x.id == pr.page) {
                        Some(pg) => (Sel::Add(pg.id, pr.id.clone()), pr.rect),
                        None => return Task::none(),
                    },
                    None => match sides.iter().find(|r| r.rect.x > 8.0).or(sides.first()).and_then(|r| part_sel(self, r).map(|s| (s, r.rect))) {
                        Some(x) => x,
                        None => return Task::none(),
                    },
                };
                let left = r.x > 8.0;
                let side = if left { Side::Left } else { Side::Right };
                let edge = if left { r.x } else { r.x + r.width };
                let to = items.iter().map(|i| i.rect.x).filter(|x| (*x < edge - 20.0 && *x > edge - 420.0) || (!left && *x > edge + 20.0 && *x < edge + 300.0)).max_by(|a, b| a.total_cmp(b)).map(|x| x + 2.0).unwrap_or(if left { edge - 64.0 } else { edge + 48.0 });
                let y = r.y + r.height * 0.5;
                let _ = self.studio(SMsg::GrabEdge(sel, side, None, edge, y));
                self.st_move(to, y);
            }
            "customize" | "menu" => {
                let Some(sel) = bar.as_ref().and_then(|b| part_sel(self, b)) else { return Task::none() };
                if what == "menu" {
                    let r = bar.map(|b| b.rect).unwrap_or_default();
                    return self.studio(SMsg::RMenu(sel, r.x + r.width * 0.45, r.y + r.height * 0.6));
                }
                if let Some(st) = self.st.as_mut() {
                    st.s.change(|d| {
                        if let Some(s) = style_mut(d, &sel) {
                            s.corners = Some(12);
                            s.edge = "line";
                            s.edge_colour = "#ff7a2f".into();
                            s.fill = "#3b2a1d".into();
                            s.see = 15;
                            s.around = [6, 8, 6, 8];
                        }
                    });
                }
                return self.studio(SMsg::Customize(sel));
            }
            "move" => {
                // a part moved off its side, anywhere in the window
                let Some(r) = sides.iter().find(|r| r.rect.x < 40.0).or(sides.last()).cloned() else { return Task::none() };
                let Some(sel) = part_sel(self, &r) else { return Task::none() };
                let (x, y) = (r.rect.x + 40.0, r.rect.y + 40.0);
                let _ = self.studio(SMsg::Press(sel, x, y));
                // to the far side of its page: the others make room
                let pr = self.geo.borrow().page(r.page).unwrap_or_default();
                self.st_move(pr.x + if r.rect.x > pr.x + pr.w / 2.0 { pr.w * 0.04 } else { pr.w * 0.96 }, y + 48.0);
            }
            _ => {}
        }
        Task::none()
    }
}

fn side_word(s: Side) -> &'static str {
    match s {
        Side::Left => "left of",
        Side::Right => "right of",
        Side::Top => "above",
        Side::Bottom => "under",
    }
}

/// These parts and panes of a page at these places (page-relative; the page's size). One that has a width or height
/// of its own set (Look) keeps being told its size, so the two agree.
fn put_slots(d: &mut Draft, page: &str, rects: &[(Sel, R)], pr: R) {
    if rects.is_empty() {
        return;
    }
    let pd = d.page_mut(page);
    let h = if is_loose(page) { f32::INFINITY } else { pr.h };
    for (sel, r) in rects {
        // whole pixels outwards: a title as wide as its words, a fraction narrower, wrapped (G15: "Your")
        let r = &R::new(r.x.floor(), r.y.floor(), r.right().ceil() - r.x.floor(), r.bottom().ceil() - r.y.floor());
        let at = Some(Anchors::from_rect(*r, pr.w, h));
        match sel {
            Sel::Part(_, id) => {
                let pt = pd.part_mut(id);
                pt.at = at;
                let s = &mut pt.style;
                if s.wmode == "fixed" && s.w > 0 {
                    s.w = (r.w - s.around[1] as f32 - s.around[3] as f32).round().max(1.0) as u16;
                }
                if s.h > 0 {
                    s.h = (r.h - s.around[0] as f32 - s.around[2] as f32).round().max(1.0) as u16;
                }
            }
            Sel::Add(_, u) => {
                if let Some(a) = pd.add_mut(u) {
                    a.at = at;
                }
            }
        }
    }
}

fn d_id(pages: &[PageDef], id: &str) -> &'static str {
    pages.iter().find(|p| p.id == id).map(|p| p.id).unwrap_or("")
}

/// A menu's items in the order the draft has them (the rest after, as the app has them).
fn order_of(d: &Draft, m: &MenuDef) -> Vec<String> {
    let mut out: Vec<String> = d.menu(m.id).cloned().unwrap_or_default().into_iter().filter(|i| m.items.iter().any(|x| x.0 == i.as_str())).collect();
    for (id, _) in m.items {
        if !out.iter().any(|x| x.as_str() == *id) {
            out.push(id.to_string());
        }
    }
    out
}

// ------------------------------------------------------------------ the parts and blocks as they're drawn

/// {count}, {time} and the app's other values in a block's words.
fn fill_words(d: &Describe, words: &str, source: &str) -> String {
    let mut s = words.replace("{count}", &d.value(source)).replace("{time}", &crate::time::clock(crate::time::now()));
    if let Some(k) = d.kit {
        for i in k.info {
            let key = format!("{{{}}}", i.id);
            if s.contains(&key) {
                s = s.replace(&key, &d.value(i.id));
            }
        }
    }
    s
}

struct Clock(Color, f32, iced::Font);
impl<M> canvas::Program<M> for Clock {
    type State = ();
    fn update(&self, _s: &mut (), event: &canvas::Event, _b: Rectangle, _c: mouse::Cursor) -> Option<canvas::Action<M>> {
        if let Event::Window(iced::window::Event::RedrawRequested(_)) = event {
            return Some(canvas::Action::request_redraw_at(iced::time::Instant::now() + Duration::from_secs(15)));
        }
        None
    }
    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        f.fill_text(canvas::Text { content: crate::time::clock(crate::time::now()), position: Point::new(0.0, b.height / 2.0), color: self.0, size: iced::Pixels(self.1), font: self.2, align_y: iced::alignment::Vertical::Center, ..canvas::Text::default() });
        vec![f.into_geometry()]
    }
}

/// The text a block shows, in its font (made here, so Look › Font is really its font).
fn faced<R2>(s: &Style, f: impl FnOnce() -> R2) -> R2 {
    let face = if s.font.is_empty() || s.font == "Inter" { None } else { Some(s.font) };
    let w = match s.weight {
        "light" => Some(iced::font::Weight::Light),
        "medium" => Some(iced::font::Weight::Medium),
        "bold" => Some(iced::font::Weight::Bold),
        _ => None,
    };
    let scale = if s.font_size > 0 { s.font_size as f32 / 13.0 } else { 1.0 };
    ui::with_style(face, scale, w, f)
}

/// A part's own content made in its font (Look › Font, its size and weight): the app makes a part's view inside this.
pub fn made<'a, M: 'a>(d: &Describe, page: &str, id: &str, f: impl FnOnce() -> Element<'a, M>) -> Element<'a, M> {
    match d.studio_page(page).and_then(|p| p.part(id)) {
        Some(p) if !p.style.font.is_empty() || !p.style.weight.is_empty() || p.style.font_size > 0 => faced(&p.style, f),
        _ => f(),
    }
}

/// Icon and words (Look › ICON AND WORDS; Show: Icon, Words or Both).
fn icon_words<'a, M: 'a>(p: &Pal, s: &Style, icon: Option<G>, words: String, base_colour: Color) -> Element<'a, M> {
    let ic = if s.icon.is_empty() { icon } else { glyph_of(s.icon) };
    let ic_c = blocks::colour(&s.icon_colour).unwrap_or(base_colour);
    let ic_sz = if s.icon_size > 0 { s.icon_size as f32 } else { 14.0 };
    let show = if s.show.is_empty() { if words.is_empty() { "icon" } else if ic.is_some() && s.icon.is_empty() { "words" } else { "both" } } else { s.show };
    faced(s, || {
        let mut r = Row::new().spacing(7.0).align_y(iced::Center);
        if matches!(show, "icon" | "both") {
            if let Some(g) = ic {
                r = r.push(ui::glyph(g, ic_c, ic_sz, 1.8));
            }
        }
        if matches!(show, "words" | "both") && !words.is_empty() {
            r = r.push(tm(words, 13.0, p.text).wrapping(Wrapping::None));
        }
        r.into()
    })
}

/// A part of one of the app's pages, as the person set it: hidden, in its look, its icon and words over it, the
/// blocks dragged into it (when it's a bar that doesn't hand over its pieces one by one), recorded while editing.
pub(crate) fn part_el<'a, M: Clone + 'a>(d: &'a Describe, pal: &Pal, page: &'static str, id: &'static str, title: &'static str, across: bool, el: Element<'a, M>, map: Mp<'a, M>) -> Element<'a, M> {
    let p = *pal;
    let part = d.studio_page(page).and_then(|x| x.part(id));
    if part.map(|x| x.hidden).unwrap_or(false) {
        return Space::new().into();
    }
    let def = Style::default();
    let s = part.map(|x| &x.style).unwrap_or(&def);
    let editing = d.studio_editing();
    let showing = editing || visible_now(d, s, "");
    let mut body = el;
    // Look › ICON AND WORDS and Shows on a part: a line over it with them
    let shows_more = !s.icon.is_empty() || !s.words.is_empty() || matches!(s.shows, "count" | "clock" | "list" | "picture" | "words");
    if shows_more {
        let head = shows_el(d, &p, s, None, String::new(), true);
        let own = body.as_widget().size();
        body = column![container(head).padding(Padding { top: 6.0, right: 10.0, bottom: 4.0, left: 10.0 }), body].width(own.width).height(own.height).into();
    }
    // blocks dragged into it, at its end (a bar whose pieces aren't handed over one by one)
    let strip_bar = !d.kit.map(|k| k.bars.contains(&(page, id))).unwrap_or(false);
    if strip_bar {
        let own: [&str; 0] = [];
        let adds: Vec<&Add> = d.studio_page(page).map(|x| x.in_bar(id, &own)).unwrap_or_default();
        if !adds.is_empty() {
            let els: Vec<Element<'a, M>> = adds.into_iter().map(|a| add_el(d, &p, page, a, None, map.clone())).collect();
            let own = body.as_widget().size();
            body = if across {
                row![container(body).width(Length::Fill), Row::with_children(els).spacing(6.0).align_y(iced::Center).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 6.0 })].align_y(iced::Center).width(Length::Fill).height(own.height).into()
            } else {
                column![container(body).height(Length::Fill), Column::with_children(els).spacing(6.0).padding(Padding { top: 6.0, right: 0.0, bottom: 8.0, left: 0.0 })].width(own.width).height(Length::Fill).into()
            };
        }
    }
    let dressed = dress(&p, s, Base::Part, body, None, &map, editing, 0, showing);
    spot(d, 1, page, "", id, title, dressed)
}

/// Is it shown now (When: always, on hover, only when there's something to show, only on some pages)?
fn visible_now(d: &Describe, s: &Style, value: &str) -> bool {
    match s.when {
        "something" => !value.trim().is_empty() && value.trim() != "0",
        "pages" if !s.pages.is_empty() => {
            let shown = d.ed.shown();
            s.pages.iter().any(|p| shown.contains(&p.as_str()))
        }
        _ => true,
    }
}

/// What a block (or a part's line) shows: Shows › words, a count, a clock, a picture, a list; else its icon and words.
fn shows_el<'a, M: 'a>(d: &Describe, p: &Pal, s: &Style, icon: Option<G>, words: String, part: bool) -> Element<'a, M> {
    let colour = blocks::colour(&s.icon_colour).unwrap_or(if part { p.muted } else { p.text });
    match s.shows {
        "count" => {
            let w = if s.words.is_empty() { "{count}".to_string() } else { s.words.clone() };
            icon_words(p, s, icon, fill_words(d, &w, &s.source), colour)
        }
        "clock" => {
            let size = if s.font_size > 0 { s.font_size as f32 } else { 13.0 };
            let font = faced(s, || ui::weight(iced::font::Weight::Medium));
            let c: Element<'a, M> = canvas::Canvas::new(Clock(p.text, size, font)).width(Length::Fixed(size * 5.6)).height(Length::Fixed(size * 1.6)).into();
            match if s.icon.is_empty() { None } else { glyph_of(s.icon) } {
                Some(g) => row![ui::glyph(g, colour, if s.icon_size > 0 { s.icon_size as f32 } else { 14.0 }, 1.8), c].spacing(7.0).align_y(iced::Center).into(),
                None => c,
            }
        }
        "picture" if !s.picture.is_empty() => {
            let path = if let Some(rest) = s.picture.strip_prefix("~/") { crate::paths::home().join(rest) } else { std::path::PathBuf::from(&s.picture) };
            let h = if s.h > 0 { s.h as f32 } else { 96.0 };
            iced::widget::image(iced::widget::image::Handle::from_path(path)).height(Length::Fixed(h)).content_fit(iced::ContentFit::Contain).into()
        }
        "list" => {
            let mut c = Column::new().spacing(3.0);
            if let Some(k) = d.kit {
                for i in k.info {
                    let v = d.value(i.id);
                    c = c.push(faced(s, || row![t(i.title, 12.0, p.muted).wrapping(Wrapping::None), Space::new().width(Length::Fill), tm(v, 12.0, p.text).wrapping(Wrapping::None)].spacing(10.0)));
                }
            }
            c.into()
        }
        _ => {
            let w = if !s.words.is_empty() { fill_words(d, &s.words, &s.source) } else { words };
            icon_words(p, s, icon, w, colour)
        }
    }
}

/// A block dragged in from the blocks window, drawn: one of the app's buttons (a press runs it), a pane (the app's
/// view), info (its value), or one made here (Button · runs anything, a count, words, a spacer, a saved own one).
fn add_el<'a, M: Clone + 'a>(d: &'a Describe, pal: &Pal, page: &'static str, a: &Add, pane: Option<&dyn Fn(&str) -> Option<Element<'a, M>>>, map: Mp<'a, M>) -> Element<'a, M> {
    let p = *pal;
    let s = &a.style;
    let editing = d.studio_editing();
    let tile = d.kit.and_then(|k| k.tile_of(&a.block));
    let (kind, id) = a.block.split_once(':').unwrap_or(("", ""));
    let source = if s.source.is_empty() && kind == "info" { id.to_string() } else { s.source.clone() };
    let value = if source.is_empty() { String::new() } else { d.value(&source) };
    let showing = editing || visible_now(d, s, if s.when == "something" { &value } else { "x" });
    let mut press: Option<M> = None;
    let (content, base): (Element<'a, M>, Base) = match (kind, a.block.as_str()) {
        ("pane", _) => {
            let title = a.title.to_uppercase();
            let inner: Element<'a, M> = match pane.and_then(|f| f(&a.block)) {
                Some(el) => el,
                None => container(t(format!("{} shows here in {}.", a.title, d.kit.map(|k| k.name).unwrap_or("the app")), 12.0, p.muted)).padding(8.0).into(),
            };
            let head: Element<'a, M> = if s.shows.is_empty() && s.icon.is_empty() && s.words.is_empty() {
                ts(title, 11.0, p.muted).wrapping(Wrapping::None).into()
            } else {
                shows_el(d, &p, s, tile.map(|t| t.icon), a.title.clone(), true)
            };
            (column![head, container(inner).width(Length::Fill).height(Length::Fill)].spacing(10.0).into(), Base::Pane)
        }
        (_, "own:spacer") => {
            let w = if s.w > 0 { s.w as f32 } else { 32.0 };
            let h = if s.h > 0 { s.h as f32 } else { 24.0 };
            let sp: Element<'a, M> = if editing {
                container(t("space", 10.0, Pal::a(p.muted, 0.7))).center_x(Length::Fixed(w)).center_y(Length::Fixed(h)).style(ui::boxed(Pal::a(p.accent, 0.06), 4.0, Some((Pal::a(p.accent, 0.35), 1.0)))).into()
            } else {
                Space::new().width(Length::Fixed(w)).height(Length::Fixed(h)).into()
            };
            (sp, Base::Plain)
        }
        ("act", id) => {
            if let Some(t) = d.kit.and_then(|k| k.button(id)) {
                press = Some(map(DMsg::Studio(SMsg::Act(t.id))));
            }
            (shows_el(d, &p, s, tile.map(|t| t.icon), a.title.clone(), false), Base::Button)
        }
        ("info", _) => {
            let w = if s.words.is_empty() { format!("{}: {}", a.title, value) } else { fill_words(d, &s.words, &source) };
            let st2 = Style { words: String::new(), ..s.clone() };
            let el = if s.shows.is_empty() || s.shows == "words" { icon_words(&p, &st2, None, w, p.text) } else { shows_el(d, &p, s, None, w, false) };
            (el, Base::Plain)
        }
        (_, "own:count") => {
            let w = if s.words.is_empty() { format!("{} {}", value, a.title) } else { fill_words(d, &s.words, &source) };
            let st2 = Style { words: String::new(), ..s.clone() };
            (if s.shows.is_empty() || s.shows == "count" { icon_words(&p, &st2, None, w, p.text) } else { shows_el(d, &p, s, None, w, false) }, Base::Plain)
        }
        (_, "own:words") => {
            let w = if s.words.is_empty() { a.title.clone() } else { fill_words(d, &s.words, &source) };
            let st2 = Style { words: String::new(), ..s.clone() };
            (if s.shows.is_empty() || s.shows == "words" { icon_words(&p, &st2, None, w, p.text) } else { shows_el(d, &p, s, None, w, false) }, Base::Plain)
        }
        ("mine", id) => {
            let own = d.st.as_ref().map(|x| &x.s.draft.own).unwrap_or(&d.studio_kept.own).iter().find(|o| o.id == id).cloned();
            let made_of = own.as_ref().map(|o| o.block.clone()).unwrap_or_default();
            if let Some(t) = made_of.strip_prefix("act:").and_then(|i| d.kit.and_then(|k| k.button(i))) {
                press = Some(map(DMsg::Studio(SMsg::Act(t.id))));
            }
            let base = if made_of.starts_with("act:") || made_of == "own:button" { Base::Button } else { Base::Plain };
            (shows_el(d, &p, s, None, a.title.clone(), false), base)
        }
        _ => (shows_el(d, &p, s, Some(G::Play), a.title.clone(), false), Base::Button),
    };
    let stamp = {
        let mut h: u64 = 7;
        for b in value.bytes() {
            h = h.wrapping_mul(31).wrapping_add(b as u64);
        }
        h
    };
    let el = dress(&p, s, base, content, press, &map, editing, stamp, showing);
    spot(d, 2, page, crate::studio::static_part(d, page, &a.into), &a.uid, &a.title, el)
}

/// A part's id as the app has it (a &'static str), from its name in what's kept.
pub(crate) fn static_part(d: &Describe, page: &str, id: &str) -> &'static str {
    d.pages.iter().find(|p| p.id == page).and_then(|p| p.blocks.iter().find(|b| b.id == id)).map(|b| b.id).unwrap_or("")
}

/// A bar's own pieces handed over one by one (the app's toolbar, its address bar…), with the blocks dragged into it
/// between them, each piece recorded while editing so a block lands between them. The app lays them out as before.
pub fn pieces<'a, M: Clone + 'a>(d: &'a Describe, pal: &Pal, page: &'static str, part: &'static str, items: Vec<(&'static str, &'static str, Element<'a, M>)>, map: impl Fn(DMsg) -> M + Clone + 'a) -> Vec<Element<'a, M>> {
    let pd = d.studio_page(page);
    let no_adds = pd.map(|p| p.adds.iter().all(|a| a.into != part)).unwrap_or(true);
    if d.st.is_none() && no_adds {
        return items.into_iter().map(|x| x.2).collect();
    }
    let mp: Mp<'a, M> = Rc::new(map);
    let ids: Vec<&str> = items.iter().map(|x| x.0).collect();
    let adds: Vec<Add> = pd.map(|p| p.in_bar(part, &ids).into_iter().cloned().collect()).unwrap_or_default();
    let mut out: Vec<Element<'a, M>> = Vec::new();
    let mut placed: Vec<String> = Vec::new();
    let push_after = |after: &str, out: &mut Vec<Element<'a, M>>, placed: &mut Vec<String>| {
        let mut cur = after.to_string();
        loop {
            let next: Vec<&Add> = adds.iter().filter(|a| a.after == cur && !placed.contains(&a.uid)).collect();
            let Some(a) = next.first() else { break };
            placed.push(a.uid.clone());
            out.push(add_el(d, pal, page, a, None, mp.clone()));
            cur = a.uid.clone();
        }
    };
    push_after("", &mut out, &mut placed);
    for (id, title, el) in items {
        out.push(spot(d, 3, page, part, id, title, el));
        push_after(id, &mut out, &mut placed);
    }
    for a in &adds {
        if !placed.contains(&a.uid) {
            out.push(add_el(d, pal, page, a, None, mp.clone()));
        }
    }
    out
}

/// A page laid out here (studio): the app's own view with the parts as the person set them and the blocks free in it
/// over it, or, once a part was moved, every part at its place (anywhere in the page, not only its sides), by layer;
/// while editing, the page in edit (outlines, labels, the blocks window, the toolbar) when it's the window's own.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render<'a, M: Clone + 'a>(
    d: &'a Describe,
    pal: &Pal,
    page: &'static str,
    h: Length,
    original: impl FnOnce() -> Element<'a, M>,
    take: &dyn Fn(&'static str) -> Element<'a, M>,
    pane: &dyn Fn(&str) -> Option<Element<'a, M>>,
    map: Mp<'a, M>,
) -> Element<'a, M> {
    let p = *pal;
    let def = d.pages.iter().find(|x| x.id == page);
    let pd = d.studio_page(page);
    let moved = pd.map(|x| x.moved()).unwrap_or(false);
    let mut free: Vec<&Add> = pd.map(|x| x.adds.iter().filter(|a| a.into.is_empty() && a.at.is_some() && !a.hidden && !d.panes_closed.borrow().contains(&a.block)).collect()).unwrap_or_default();
    free.sort_by_key(|a| (a.style.layer == "under") as i8 * -1 + a.z.signum() as i8);
    let body: Element<'a, M> = match def {
        Some(def) if moved => {
            let mut parts: Vec<(i16, &'static str)> = def.blocks.iter().map(|b| (pd.and_then(|x| x.part(b.id)).map(|x| x.z + if x.style.layer == "under" { -500 } else if x.style.layer == "above" { 500 } else { 0 }).unwrap_or(0), b.id)).collect();
            parts.sort_by_key(|x| x.0);
            let mut kids: Vec<Element<'a, M>> = Vec::new();
            let mut places: Vec<Place> = Vec::new();
            let mut adds_under: Vec<&Add> = Vec::new();
            let mut adds_over: Vec<&Add> = Vec::new();
            for a in &free {
                if a.style.layer == "under" || a.z < 0 {
                    adds_under.push(*a);
                } else {
                    adds_over.push(*a);
                }
            }
            for a in adds_under {
                places.push(Place::At(a.at.unwrap_or_default(), None, None));
                kids.push(container(add_el(d, &p, page, a, Some(pane), map.clone())).width(Length::Fill).height(Length::Fill).clip(true).into());
            }
            for (_, id) in parts {
                let Some(b) = def.blocks.iter().find(|x| x.id == id) else { continue };
                let part = pd.and_then(|x| x.part(id));
                if part.map(|x| x.hidden).unwrap_or(false) {
                    continue;
                }
                let s = part.map(|x| &x.style);
                let fw = s.filter(|s| s.wmode == "fixed" && s.w > 0).map(|s| s.w as f32 + s.around[1] as f32 + s.around[3] as f32);
                let fh = s.filter(|s| s.h > 0).map(|s| s.h as f32 + s.around[0] as f32 + s.around[2] as f32);
                places.push(match part.and_then(|x| x.at) {
                    Some(a) => Place::At(a, fw, fh),
                    None => Place::Grid(b.x, b.y, b.w, b.h),
                });
                kids.push(container(take(b.id)).width(Length::Fill).height(Length::Fill).clip(true).into());
            }
            for a in adds_over {
                places.push(Place::At(a.at.unwrap_or_default(), None, None));
                kids.push(container(add_el(d, &p, page, a, Some(pane), map.clone())).width(Length::Fill).height(Length::Fill).clip(true).into());
            }
            Element::new(Free { kids, places, height: h })
        }
        _ => {
            let el = original();
            if free.is_empty() {
                el
            } else {
                let mut kids: Vec<Element<'a, M>> = Vec::new();
                let mut places: Vec<Place> = Vec::new();
                for a in &free {
                    places.push(Place::At(a.at.unwrap_or_default(), None, None));
                    kids.push(container(add_el(d, &p, page, a, Some(pane), map.clone())).width(Length::Fill).height(Length::Fill).clip(true).into());
                }
                stack![el, Element::new(Free { kids, places, height: Length::Fill })].height(h).into()
            }
        }
    };
    let title = def.map(|x| x.title).unwrap_or("");
    let body = spot(d, 0, page, "", "", title, body);
    match &d.st {
        Some(st) if st.root == page && !st.trying => editor(d, &p, body, map),
        Some(st) if st.root == page => trying_bar(&p, body, map),
        _ => body,
    }
}

// ------------------------------------------------------------------ the window being edited

/// The app's window stepped back while it's edited (as the desktop does in Blocks): drawn smaller, whole, with the
/// tools around it and its blocks beside it, so nothing that's being edited is ever covered. Places are kept in the
/// app's own size; this turns them into where they're drawn, and the pointer back.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stage {
    /// the edited page's corner in the window, and its size
    o: (f32, f32),
    w: f32,
    h: f32,
    /// how much smaller it's drawn, and where (from its corner)
    k: f32,
    off: (f32, f32),
    /// the room beside it (its blocks, or a part's settings), 0 when there's none
    side: f32,
    /// too narrow for the blocks to sit beside it: they come over it, and go while something's dragged
    narrow: bool,
}

/// The toolbar's height over the stage, and the line's under it.
const STAGE_TOP: f32 = 66.0;
const STAGE_FOOT: f32 = 46.0;
const STAGE_EDGE: f32 = 14.0;
const BLOCKS_W: f32 = 316.0;

impl Stage {
    fn of(root: R, blocks: bool, panel: bool) -> Stage {
        let narrow = root.w < 1000.0;
        let side = if panel { 600.0_f32.min(root.w * 0.56) } else if blocks { BLOCKS_W.min(root.w * 0.9) } else { 0.0 };
        let beside = if side > 0.0 && !narrow { side + STAGE_EDGE } else { 0.0 };
        if root.w < 200.0 || root.h < 200.0 {
            // not drawn yet (or no room to step back in)
            return Stage { o: (root.x, root.y), w: root.w, h: root.h, k: 1.0, off: (0.0, 0.0), side, narrow };
        }
        let (aw, ah) = (root.w - 2.0 * STAGE_EDGE - beside, root.h - STAGE_TOP - STAGE_FOOT);
        let k = (aw / root.w).min(ah / root.h).clamp(0.2, 1.0);
        Stage { o: (root.x, root.y), w: root.w, h: root.h, k, off: (STAGE_EDGE + (aw - root.w * k) / 2.0, STAGE_TOP + (ah - root.h * k) / 2.0), side, narrow }
    }
    /// Where something of the app's is drawn (window coordinates).
    fn to(&self, r: Rectangle) -> Rectangle {
        Rectangle { x: self.o.0 + self.off.0 + (r.x - self.o.0) * self.k, y: self.o.1 + self.off.1 + (r.y - self.o.1) * self.k, width: r.width * self.k, height: r.height * self.k }
    }
    /// The place in the app under a place in the window.
    fn back(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.o.0 - self.off.0) / self.k + self.o.0, (y - self.o.1 - self.off.1) / self.k + self.o.1)
    }
    fn all(&self) -> Rectangle {
        self.to(Rectangle { x: self.o.0, y: self.o.1, width: self.w, height: self.h })
    }
}

/// What the editor draws over the page (outlines, the lit line, the guide), in window coordinates.
#[derive(Debug, Clone, Copy)]
enum Mark {
    Dash(Rectangle, Color),
    Fill(Rectangle, Color),
    Ring(Rectangle, Color, f32),
    /// a grip on an edge or a corner of the one picked
    Dot(Rectangle, Color, Color),
}

/// An edge or a corner that can be dragged, and where to take hold of it.
#[derive(Debug, Clone)]
struct Grip {
    at: Rectangle,
    sel: Sel,
    a: Side,
    b: Option<Side>,
}

impl Grip {
    fn cursor(&self) -> mouse::Interaction {
        match (self.a, self.b) {
            (Side::Left, Some(Side::Top)) | (Side::Right, Some(Side::Bottom)) => mouse::Interaction::ResizingDiagonallyDown,
            (_, Some(_)) => mouse::Interaction::ResizingDiagonallyUp,
            (Side::Left | Side::Right, None) => mouse::Interaction::ResizingHorizontally,
            _ => mouse::Interaction::ResizingVertically,
        }
    }
}

/// Where to take hold of a thing drawn at `r` (window coordinates): the whole length of each of its edges that can move,
/// and, on the one picked, its corners (first, so they win over the edges).
fn grips_of(sel: &Sel, r: Rectangle, moves: [bool; 4], picked: bool) -> Vec<Grip> {
    let [l, rt, tp, bt] = moves;
    let mut v = Vec::new();
    // outside it a little, inside no more than a quarter of it, so its middle can always be picked up
    let reach: f32 = if picked { 10.0 } else { 5.0 };
    let (ix, iy) = (reach.min(r.width / 4.0), reach.min(r.height / 4.0));
    let g = |x: f32, y: f32, w: f32, h: f32, a: Side, b: Option<Side>| Grip { at: Rectangle { x, y, width: w, height: h }, sel: sel.clone(), a, b };
    let (x1, y1) = (r.x + r.width, r.y + r.height);
    if picked {
        let c = reach + 2.0;
        for (on, x, y, a, b) in [(l && tp, r.x, r.y, Side::Left, Side::Top), (rt && tp, x1, r.y, Side::Right, Side::Top), (l && bt, r.x, y1, Side::Left, Side::Bottom), (rt && bt, x1, y1, Side::Right, Side::Bottom)] {
            if on {
                v.push(g(x - c, y - c, c + ix, c + iy, a, Some(b)));
                let q = v.len() - 1;
                if a == Side::Right {
                    v[q].at.x = x - ix;
                }
                if b == Side::Bottom {
                    v[q].at.y = y - iy;
                }
            }
        }
    }
    if l {
        v.push(g(r.x - reach, r.y, reach + ix, r.height, Side::Left, None));
    }
    if rt {
        v.push(g(x1 - ix, r.y, reach + ix, r.height, Side::Right, None));
    }
    if tp {
        v.push(g(r.x, r.y - reach, r.width, reach + iy, Side::Top, None));
    }
    if bt {
        v.push(g(r.x, y1 - iy, r.width, reach + iy, Side::Bottom, None));
    }
    v
}

/// The page being edited: presses on its parts pick them, start moving them and open their right-click menu (the app
/// itself doesn't take them while it's edited), keys edit, and what's drawn over it is drawn.
struct Board<'a, M> {
    content: Element<'a, M>,
    stage: Stage,
    back: Color,
    edge: Color,
    grips: Vec<Grip>,
    hits: Vec<(Rectangle, Sel)>,
    marks: Vec<Mark>,
    on: Rc<dyn Fn(SMsg) -> M + 'a>,
    geo: &'a RefCell<Geo>,
    seen: u64,
}

#[derive(Default)]
struct BoardState {
    seen: u64,
    asked: bool,
    primed: bool,
    /// which part the pointer is over (drawn again only when it changes)
    over: Option<usize>,
}

fn key_of(key: &keyboard::Key, m: keyboard::Modifiers) -> Option<K> {
    use keyboard::key::Named as N;
    use keyboard::Key as Kk;
    Some(match key.as_ref() {
        Kk::Named(N::Escape) => K::Esc,
        Kk::Character(c) if m.command() && c.eq_ignore_ascii_case("z") && m.shift() => K::Redo,
        Kk::Character(c) if m.command() && c.eq_ignore_ascii_case("z") => K::Undo,
        Kk::Character(c) if m.command() && c.eq_ignore_ascii_case("y") => K::Redo,
        Kk::Named(N::Delete) => K::Delete,
        Kk::Named(N::Tab) => if m.shift() { K::Prev } else { K::Next },
        Kk::Named(N::Enter) => K::Enter,
        Kk::Named(N::ArrowLeft) => if m.shift() { K::Narrower } else { K::Left },
        Kk::Named(N::ArrowRight) => if m.shift() { K::Wider } else { K::Right },
        Kk::Named(N::ArrowUp) => if m.shift() { K::Shorter } else { K::Up },
        Kk::Named(N::ArrowDown) => if m.shift() { K::Taller } else { K::Down },
        _ => return None,
    })
}

impl<'a, M: Clone + 'a> Widget<M, Theme, Renderer> for Board<'a, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BoardState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(BoardState::default())
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // laid out at its own size, as when it isn't edited; only drawn smaller
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        let st = self.stage;
        let _ = viewport;
        // what's behind the stepped-back window
        renderer.fill_quad(renderer::Quad { bounds: b, ..renderer::Quad::default() }, Background::Color(self.back));
        // the app as it is, smaller, without the pointer (it isn't used while it's edited)
        let tr = iced::Transformation::translate(b.x + st.off.0 - b.x * st.k, b.y + st.off.1 - b.y * st.k) * iced::Transformation::scale(st.k);
        renderer.with_layer(st.all(), |r| {
            r.with_transformation(tr, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, mouse::Cursor::Unavailable, &b));
        });
        renderer.with_layer(b, |r| {
            let all = st.all();
            r.fill_quad(renderer::Quad { bounds: all, border: Border { color: self.edge, width: 1.0, radius: 4.0.into() }, ..renderer::Quad::default() }, Background::Color(Color::TRANSPARENT));
            for m in &self.marks {
                match *m {
                    Mark::Fill(rc, c) => r.fill_quad(renderer::Quad { bounds: rc, ..renderer::Quad::default() }, Background::Color(c)),
                    Mark::Ring(rc, c, w) => r.fill_quad(renderer::Quad { bounds: rc, border: Border { color: c, width: w, radius: 4.0.into() }, ..renderer::Quad::default() }, Background::Color(Color::TRANSPARENT)),
                    Mark::Dot(rc, c, line) => r.fill_quad(renderer::Quad { bounds: rc, border: Border { color: line, width: 1.0, radius: (rc.width.min(rc.height) / 2.0).into() }, ..renderer::Quad::default() }, Background::Color(c)),
                    Mark::Dash(rc, c) => dashes(r, rc, c),
                }
            }
            // the part under the pointer, lit a little: what a press would pick
            if let Some(pt) = cursor.position_over(b) {
                if let Some((rc, _)) = self.hits.iter().find(|(r, _)| r.contains(pt)) {
                    r.fill_quad(renderer::Quad { bounds: *rc, ..renderer::Quad::default() }, Background::Color(Color { a: 0.07, ..self.edge }));
                }
            }
        });
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        // a new view (something was dragged): it's drawn, then measured once more, so the outlines never stay where the
        // parts were (until Dec 22 they did, till the pointer moved again)
        tree.state.downcast_mut::<BoardState>().primed = false;
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation)
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        {
            // what was drawn changed since the view was made (a part grew, the window was resized): made again
            let st = tree.state.downcast_mut::<BoardState>();
            if st.seen != self.seen {
                st.seen = self.seen;
                st.asked = false;
            }
            let now = self.geo.try_borrow().map(|g| g.hash()).unwrap_or(self.seen);
            if now != self.seen && !st.asked {
                st.asked = true;
                shell.publish((self.on)(SMsg::Refresh));
            }
            if let Event::Window(iced::window::Event::Resized(_)) = event {
                shell.publish((self.on)(SMsg::Refresh));
            }
            // drawn once: one more frame, so what was drawn is measured and everything put over it in its place
            if let Event::Window(iced::window::Event::RedrawRequested(_)) = event {
                if !st.primed {
                    st.primed = true;
                    shell.request_redraw();
                }
            }
        }
        let b = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                let Some(pt) = cursor.position_over(b) else { return };
                let hit = self.hits.iter().find(|(r, _)| r.contains(pt)).map(|(_, s)| s.clone());
                let grip = self.grips.iter().find(|g| g.at.contains(pt)).cloned();
                let (x, y) = self.stage.back(pt.x, pt.y);
                let m = match (btn, hit) {
                    (mouse::Button::Left, _) if grip.is_some() => grip.map(|g| SMsg::GrabEdge(g.sel, g.a, g.b, x, y)),
                    (mouse::Button::Left, Some(s)) => Some(SMsg::Press(s, x, y)),
                    (mouse::Button::Left, None) => Some(SMsg::PressNothing),
                    (mouse::Button::Right, Some(s)) => Some(SMsg::RMenu(s, x, y)),
                    (mouse::Button::Right, None) => Some(SMsg::CloseMenu),
                    _ => None,
                };
                if let Some(m) = m {
                    shell.publish((self.on)(m));
                }
                shell.capture_event();
                return;
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) if cursor.is_over(b) => {
                shell.capture_event();
                return;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let over = cursor.position_over(b).and_then(|pt| self.hits.iter().position(|(r, _)| r.contains(pt)));
                let st = tree.state.downcast_mut::<BoardState>();
                if st.over != over {
                    st.over = over;
                    shell.request_redraw();
                }
                return;
            }
            // the app isn't used while it's edited: nothing the pointer does reaches it
            Event::Mouse(_) | Event::Touch(_) => return,
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => shell.publish((self.on)(SMsg::Free(m.alt()))),
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if let Some(k) = key_of(key, *modifiers) {
                    shell.publish((self.on)(SMsg::Key(k)));
                    shell.capture_event();
                    return;
                }
            }
            _ => {}
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, mouse::Cursor::Unavailable, renderer, clipboard, shell, viewport);
    }
    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        match cursor.position_over(layout.bounds()) {
            Some(pt) if self.grips.iter().any(|g| g.at.contains(pt)) => self.grips.iter().find(|g| g.at.contains(pt)).map(|g| g.cursor()).unwrap_or_default(),
            Some(pt) if self.hits.iter().any(|(r, _)| r.contains(pt)) => mouse::Interaction::Grab,
            _ => mouse::Interaction::None,
        }
    }
    fn overlay<'b>(&'b mut self, _tree: &'b mut Tree, _layout: Layout<'b>, _renderer: &Renderer, _viewport: &Rectangle, _translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        // none of the app's own lists or menus open over its editing
        None
    }
}

/// A dashed outline (6 on, 4 off, 1.5 px).
fn dashes(r: &mut Renderer, rc: Rectangle, c: Color) {
    let (on, off, w): (f32, f32, f32) = (6.0, 4.0, 1.5);
    let q = |r: &mut Renderer, x: f32, y: f32, ww: f32, hh: f32| r.fill_quad(renderer::Quad { bounds: Rectangle { x, y, width: ww, height: hh }, ..renderer::Quad::default() }, Background::Color(c));
    let mut x = rc.x;
    while x < rc.x + rc.width {
        let len = on.min(rc.x + rc.width - x);
        q(r, x, rc.y, len, w);
        q(r, x, rc.y + rc.height - w, len, w);
        x += on + off;
    }
    let mut y = rc.y;
    while y < rc.y + rc.height {
        let len = on.min(rc.y + rc.height - y);
        q(r, rc.x, y, w, len);
        q(r, rc.x + rc.width - w, y, w, len);
        y += on + off;
    }
}

/// A little caps label in the accent ("COMMAND BAR · 48 px").
fn label<'a, M: 'a>(p: &Pal, s: String) -> Element<'a, M> {
    container(ts(s, 10.5, p.ink).wrapping(Wrapping::None)).padding(Padding { top: 2.0, right: 7.0, bottom: 2.0, left: 7.0 }).style(ui::boxed(p.accent, 3.0, None)).into()
}

/// A note in the guides' blue ("Preview: 514 px · lined up with Search", "Drop: command bar, after Sort").
fn note<'a, M: 'a>(p: &Pal, s: String) -> Element<'a, M> {
    container(t(s, 13.0, p.text).wrapping(Wrapping::None)).padding(Padding { top: 5.0, right: 10.0, bottom: 5.0, left: 10.0 }).style(ui::boxed(Pal::mix(p.bg, BLUE, 0.14), 5.0, Some((BLUE, 1.0)))).into()
}

/// A toolbar button (board 1 and 3's: dark, rounded; Keep this in the accent).
fn tbtn<'a, M: Clone + 'a>(p: &Pal, label: String, on: bool, primary: bool, msg: Option<M>) -> Element<'a, M> {
    let p = *p;
    let fg = if primary { p.ink } else if msg.is_none() { p.muted } else if on { p.accent } else { p.text };
    let bg = if primary { p.accent } else { Pal::mix(p.panel, p.text, 0.04) };
    let c = container(tm(label, 14.0, fg).wrapping(Wrapping::None)).padding(Padding { top: 7.0, right: 14.0, bottom: 7.0, left: 14.0 }).style(ui::boxed(bg, p.r(8.0), Some((if primary { p.accent } else if on { Pal::a(p.accent, 0.6) } else { Pal::a(p.line, 0.9) }, 1.0))));
    match msg {
        Some(m) => mouse_area(c).on_press(m).interaction(mouse::Interaction::Pointer).into(),
        None => c.into(),
    }
}

fn vsep<'a, M: 'a>(p: &Pal) -> Element<'a, M> {
    container(Space::new()).width(Length::Fixed(1.0)).height(Length::Fixed(26.0)).style(ui::boxed(p.line, 0.0, None)).into()
}

/// A part's label: what it is and its size, as board 3 has them.
fn part_label(title: &str, r: &R) -> String {
    let name = short(title).to_uppercase();
    if r.is_bar() && r.across() {
        format!("{name} · {} px", r.h.round() as i64)
    } else if !r.across() && r.w <= 420.0 {
        format!("{name} · {} px · DRAG ITS EDGE", r.w.round() as i64)
    } else {
        format!("{name} · {} × {}", r.w.round() as i64, r.h.round() as i64)
    }
}

/// The page being edited, with everything board 3 puts over it.
fn editor<'a, M: Clone + 'a>(d: &'a Describe, p: &Pal, body: Element<'a, M>, map: Mp<'a, M>) -> Element<'a, M> {
    let p = *p;
    let Some(st) = d.st.as_ref() else { return body };
    let geo = d.geo.borrow();
    let root = geo.page(st.root).unwrap_or_default();
    let (ox, oy) = (root.x, root.y);
    let stage = Stage::of(root, st.win_open, st.panel && st.pick.is_some());
    let sm_ = {
        let m = map.clone();
        Rc::new(move |x: SMsg| m(DMsg::Studio(x))) as Rc<dyn Fn(SMsg) -> M + 'a>
    };
    let s = |x: SMsg| sm_(x);
    // what can be picked: blocks dragged in first (they're small), then the parts, smallest first
    let mut hits: Vec<(Rectangle, Sel)> = Vec::new();
    let mut grips: Vec<Grip> = Vec::new();
    let mut marks: Vec<Mark> = Vec::new();
    let mut layer: Vec<Element<'a, M>> = Vec::new();
    let at = |e: Element<'a, M>, x: f32, y: f32| -> Element<'a, M> { pin(e).x(x - ox).y(y - oy).into() };
    let dragging = st.drag.as_ref().map(|d| d.moved).unwrap_or(false);
    let soft = Pal::a(p.accent, 0.45);
    let mut found: Vec<(Rectangle, Sel, String, R, bool)> = Vec::new();
    for r in geo.now().filter(|r| r.kind == 2) {
        if let Some(pg) = d.pages.iter().find(|x| x.id == r.page) {
            found.push((r.rect, Sel::Add(pg.id, r.id.clone()), r.title.clone(), geo.page(r.page).unwrap_or_default(), !r.part.is_empty()));
        }
    }
    let small_first = |v: &mut Vec<(Rectangle, Sel, String, R, bool)>| v.sort_by(|a, b| rr(a.0).area().total_cmp(&rr(b.0).area()));
    small_first(&mut found);
    let mut parts: Vec<(Rectangle, Sel, String, R, bool)> = Vec::new();
    for r in geo.now().filter(|r| r.kind == 1 && d.pages.iter().any(|x| x.id == r.page)) {
        let Some(id) = d.pages.iter().find(|x| x.id == r.page).and_then(|x| x.blocks.iter().find(|b| b.id == r.id)).map(|b| b.id) else { continue };
        if geo.holder(r) {
            continue;
        }
        parts.push((r.rect, Sel::Part(d_id(d.pages, r.page), id), r.title.clone(), geo.page(r.page).unwrap_or_default(), false));
    }
    small_first(&mut parts);
    found.extend(parts);
    for (raw, sel, title, page, in_bar) in &found {
        let (raw, app) = (*raw, rr(*raw));
        let r = stage.to(raw);
        let picked = st.pick.as_ref() == Some(sel);
        hits.push((r, sel.clone()));
        // a button in a bar is only made wider or narrower, from its right edge
        let moves = if *in_bar { [false, picked, false, false] } else { [Side::Left, Side::Right, Side::Top, Side::Bottom].map(|x| sm::side_moves(&app, x, *page)) };
        let g = grips_of(sel, r, moves, picked);
        if picked {
            // the one picked: the ring, its grips, its name with what it is now, and − to take it away
            marks.push(Mark::Fill(r, Pal::a(p.accent, 0.07)));
            marks.push(Mark::Ring(r, p.accent, 3.0));
            let ink = Color { a: 0.35, ..Color::BLACK };
            let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
            for x in &g {
                let edge = |s: Side| match s {
                    Side::Left => r.x,
                    Side::Right => r.x + r.width,
                    Side::Top => r.y,
                    Side::Bottom => r.y + r.height,
                };
                let (dx, dy, w, h) = match (x.a, x.b) {
                    (a, Some(b)) => (edge(a), edge(b), 14.0, 14.0),
                    (a @ (Side::Left | Side::Right), None) => (edge(a), cy, 10.0, 30.0_f32.min(r.height / 2.0).max(10.0)),
                    (a, None) => (cx, edge(a), 30.0_f32.min(r.width / 2.0).max(10.0), 10.0),
                };
                marks.push(Mark::Dot(Rectangle { x: dx - w / 2.0, y: dy - h / 2.0, width: w, height: h }, Color::WHITE, ink));
            }
            if !dragging {
                let words = format!("{} · {} × {} · Options", short(title), app.w.round() as i64, app.h.round() as i64);
                let w = words.chars().count() as f32 * 7.2 + 22.0;
                let chip = mouse_area(container(tm(words, 13.0, p.ink).wrapping(Wrapping::None)).padding(Padding { top: 4.0, right: 11.0, bottom: 4.0, left: 11.0 }).style(ui::boxed(p.accent, 13.0, None)))
                    .on_press(s(SMsg::RMenu(sel.clone(), app.x + app.w / 2.0, app.y)))
                    .interaction(mouse::Interaction::Pointer);
                let all = stage.all();
                let y = if r.y - 34.0 >= oy + STAGE_TOP - 26.0 { r.y - 34.0 } else { (r.y + r.height + 8.0).min(all.y + all.height - 30.0) };
                layer.push(at(chip.into(), (r.x + (r.width - w) / 2.0).clamp(ox + 4.0, (ox + root.w - w - 4.0).max(ox + 4.0)), y));
                let minus = mouse_area(container(container(Space::new()).width(Length::Fixed(11.0)).height(Length::Fixed(3.0)).style(ui::boxed(Color::from_rgb8(0x1b, 0x1b, 0x22), 1.5, None))).center_x(Length::Fixed(26.0)).center_y(Length::Fixed(26.0)).style(ui::boxed(Color::from_rgb8(0xf2, 0xf2, 0xf5), 13.0, Some((ink, 1.0)))))
                    .on_press(s(SMsg::TakeOut(sel.clone())))
                    .interaction(mouse::Interaction::Pointer);
                // on its corner, clear of the corner's own grip
                layer.push(at(minus.into(), (r.x + 14.0).min(r.x + r.width - 26.0).max(r.x - 13.0), r.y + 8.0_f32.min((r.height - 26.0).max(0.0) / 2.0)));
            }
            grips.splice(0..0, g);
        } else {
            marks.push(Mark::Dash(r, soft));
            // its name, quietly, where there's room for it
            let name = part_label(title, &app);
            let w = name.chars().count() as f32 * 7.0 + 16.0;
            if !dragging && !*in_bar && r.width >= w && r.height >= 44.0 {
                layer.push(at(label(&p, name), r.x + 5.0, r.y + r.height - 23.0));
            }
            grips.extend(g);
        }
    }
    // the drag: the lit line where it lands, the place the others have made for it, the guide and its note
    if let Some(dr) = st.drag.as_ref().filter(|d| d.moved) {
        // where a note may go to: up to the blocks beside the stage
        let room = if stage.side > 0.0 && !stage.narrow { let all = stage.all(); (all.x + all.width).min(ox + root.w) } else { ox + root.w };
        let hand = stage.to(Rectangle { x: st.pointer.0, y: st.pointer.1, width: 0.0, height: 0.0 });
        match &dr.target {
            Some(Target::Bar { line, say, .. }) => {
                let l = stage.to(*line);
                let l = Rectangle { width: l.width.max(3.0), height: l.height.max(3.0), ..l };
                marks.push(Mark::Fill(l, p.accent));
                marks.push(Mark::Fill(Rectangle { x: l.x - 2.0, y: l.y - 2.0, width: l.width + 4.0, height: l.height + 4.0 }, Pal::a(p.accent, 0.25)));
                let w = say.chars().count() as f32 * 7.2 + 24.0;   // (never under the blocks beside the stage)
                layer.push(at(note(&p, say.clone()), (l.x + 14.0).clamp(ox + 4.0, (room - w - 4.0).max(ox + 4.0)), l.y + l.height + 10.0));
            }
            Some(Target::Free { abs, .. }) => {
                let a = stage.to(*abs);
                marks.push(Mark::Fill(a, Pal::a(p.accent, 0.08)));
                marks.push(Mark::Dash(a, p.accent));
            }
            Some(Target::Dock { abs, say, .. }) => {
                let a = stage.to(*abs);
                marks.push(Mark::Fill(a, Pal::a(p.accent, 0.28)));
                marks.push(Mark::Ring(a, p.accent, 3.0));
                let w = say.chars().count() as f32 * 7.2 + 24.0;
                layer.push(at(note(&p, say.clone()), (a.x + (a.width - w) / 2.0).clamp(ox + 4.0, (room - w - 4.0).max(ox + 4.0)), a.y + (a.height / 2.0 - 40.0).max(4.0)));
            }
            None => {}
        }
        if let Some(g) = &dr.guide {
            let l = stage.to(g.line);
            marks.push(Mark::Fill(Rectangle { width: l.width.max(1.0), height: l.height.max(1.0), ..l }, BLUE));
            let w = (g.note.chars().count() as f32 * 7.2 + 24.0).min(520.0);
            let q = stage.to(Rectangle { x: g.at.x, y: g.at.y, width: 0.0, height: 0.0 });
            let x = if matches!(dr.kind, DragKind::Side(..)) && q.x - w >= ox + 8.0 { q.x - w } else { q.x + 12.0 };
            layer.push(at(note(&p, g.note.clone()), x.min(room - w).max(ox), q.y));
        }
        let ghost = match &dr.kind {
            DragKind::Tile(block, title) => Some((block.clone(), title.clone())),
            DragKind::Add(pg, u) => d.studio_page(pg).and_then(|x| x.add(u)).map(|a| (a.block.clone(), a.title.clone())),
            DragKind::Part(pg, id) if !st.free => Some((String::new(), d.sel_title(&Sel::Part(pg, id)))),
            _ => None,
        };
        if let Some((block, title)) = ghost {
            layer.push(at(ghost_el(&p, &block, title), hand.x + 12.0, hand.y + 14.0));
        }
    }
    // beside it: the app's blocks, or the picked part's settings (Right-click any part › Customize)
    let side_h = (root.h - STAGE_TOP - STAGE_EDGE).max(200.0);
    let side_x = (root.w - stage.side - STAGE_EDGE).max(0.0);
    if st.panel && st.pick.is_some() {
        if let Some(sel) = st.pick.clone() {
            let panel = side_panel(d, st, &p, &sel, &sm_);
            layer.push(pin(container(panel).width(Length::Fixed(stage.side)).height(Length::Fixed(side_h))).x(side_x).y(STAGE_TOP).into());
        }
    } else if st.win_open && !(stage.narrow && dragging) {
        layer.push(pin(container(blocks_window(d, st, &p, &sm_)).width(Length::Fixed(stage.side)).height(Length::Fixed(side_h))).x(side_x).y(STAGE_TOP).into());
    }
    // the toolbar along the top (what it opens under it), and one line under the window saying what to do
    let mut head = Column::new().spacing(8.0).align_x(iced::Center).push(opaque(toolbar(st, &p, root.w, &sm_)));
    if st.pop != Pop::None {
        head = head.push(opaque(pop_el(d, st, &p, &sm_)));
    }
    layer.push(container(head).width(Length::Fill).align_x(iced::Center).padding(Padding { top: 10.0, right: 8.0, bottom: 0.0, left: 8.0 }).into());
    let say = if !st.note.is_empty() {
        st.note.clone()
    } else if matches!(st.drag.as_ref().map(|d| &d.kind), Some(DragKind::Part(..))) {
        "The others make room. Hold Alt to put it anywhere, over them too. Esc puts it back.".to_string()
    } else {
        "Drag a part to move it · drag any edge to size it · press or drag a block to add it · right-click for more".to_string()
    };
    let foot = container(t(say, 13.0, if st.bad { p.danger } else { p.text }).wrapping(Wrapping::None)).padding(Padding { top: 5.0, right: 14.0, bottom: 5.0, left: 14.0 }).style(ui::boxed(Pal::a(p.panel, 0.95), 14.0, Some((if st.bad { p.danger } else { p.line }, 1.0))));
    let foot_w = if stage.narrow || stage.side <= 0.0 { root.w } else { side_x };
    layer.push(container(container(foot).width(Length::Fixed(foot_w.max(50.0))).align_x(iced::Center).clip(true)).height(Length::Fill).align_y(iced::Bottom).padding(Padding { top: 0.0, right: 0.0, bottom: 9.0, left: 0.0 }).into());
    // the right-click menu
    if let Some((sel, mx, my)) = &st.menu {
        let m = part_menu(d, st, &p, sel, &sm_);
        let q = stage.to(Rectangle { x: *mx, y: *my, width: 0.0, height: 0.0 });
        let x = (q.x - ox).min(root.w - 260.0).max(0.0);
        let y = (q.y - oy).min(root.h - if st.moveto { 420.0 } else { 270.0 }).max(0.0);
        layer.push(pin(opaque(m)).x(x).y(y).into());
    }
    // while something's dragged: everything the pointer does goes to it
    if let Some(dr) = &st.drag {
        let m1 = sm_.clone();
        let cur = match &dr.kind {
            DragKind::Side(sel, a, b) => Grip { at: Rectangle::default(), sel: sel.clone(), a: *a, b: *b }.cursor(),
            _ => mouse::Interaction::Grabbing,
        };
        layer.push(
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_move(move |pt: Point| {
                    let (x, y) = stage.back(pt.x + ox, pt.y + oy);
                    m1(SMsg::Move(x, y))
                })
                .on_release(s(SMsg::Release))
                .interaction(cur)
                .into(),
        );
    }
    let seen = geo.hash();
    drop(geo);
    let board = Element::new(Board { content: body, stage, back: Pal::mix(p.bg, Color::BLACK, 0.45), edge: p.accent, grips, hits, marks, on: sm_.clone(), geo: &d.geo, seen });
    stack![board, stack(layer).width(Length::Fill).height(Length::Fill)].into()
}

/// What's dragged, following the pointer: tilted a little, with a shadow.
fn ghost_el<'a, M: 'a>(p: &Pal, block: &str, title: String) -> Element<'a, M> {
    struct Tilt(Color, Color, f32);
    impl<M> canvas::Program<M> for Tilt {
        type State = ();
        fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
            let mut f = Frame::new(renderer, b.size());
            f.with_save(|f| {
                f.translate(Vector::new(b.width / 2.0, b.height / 2.0));
                f.rotate(-0.035);
                let sz = Size::new(b.width - 12.0, b.height - 12.0);
                let tl = Point::new(-sz.width / 2.0, -sz.height / 2.0);
                f.fill(&Path::rounded_rectangle(Point::new(tl.x + 3.0, tl.y + 5.0), sz, 8.0.into()), Color::from_rgba(0.0, 0.0, 0.0, 0.35));
                f.fill(&Path::rounded_rectangle(tl, sz, 8.0.into()), self.0);
                f.stroke(&Path::rounded_rectangle(tl, sz, 8.0.into()), canvas::Stroke::default().with_color(self.1).with_width(self.2));
            });
            vec![f.into_geometry()]
        }
    }
    let p = *p;
    let w = (title.chars().count() as f32 * 7.6 + 64.0).clamp(120.0, 320.0);
    let sq = if block.starts_with("own:") || block.starts_with("mine:") { p.accent } else { p.accent };
    let face: Element<'a, M> = container(row![container(Space::new()).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)).style(ui::boxed(sq, 3.0, None)), t(title, 14.0, p.text).wrapping(Wrapping::None)].spacing(10.0).align_y(iced::Center))
        .center_y(Length::Fill)
        .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 20.0 })
        .into();
    stack![canvas::Canvas::new(Tilt(Pal::mix(p.panel, p.accent, 0.10), p.accent, 1.5)).width(Length::Fixed(w)).height(Length::Fixed(46.0)), face].width(Length::Fixed(w)).height(Length::Fixed(46.0)).into()
}

/// Trying it: the app as it would be, still not kept, with a bar to go back, cancel or keep.
fn trying_bar<'a, M: Clone + 'a>(p: &Pal, body: Element<'a, M>, map: Mp<'a, M>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| map(DMsg::Studio(x));
    let bar = container(
        row![
            t("Trying it · nothing is kept until Done", 13.0, p.text).wrapping(Wrapping::None),
            tbtn(&p, "Back to editing".into(), false, false, Some(s(SMsg::Back))),
            tbtn(&p, "Cancel".into(), false, false, Some(s(SMsg::Cancel))),
            tbtn(&p, "Done".into(), false, true, Some(s(SMsg::Keep))),
        ]
        .spacing(10.0)
        .align_y(iced::Center),
    )
    .padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 16.0 })
    .style(ui::boxed(p.panel, p.r(12.0), Some((p.accent, 1.5))));
    stack![body, container(opaque(bar)).width(Length::Fill).height(Length::Fill).align_x(iced::Center).align_y(iced::Bottom).padding(16.0)].into()
}

/// The toolbar: Undo, Redo, Snap to grid · 8 px, Guides, Layers, Start from, Menus…, Blocks, Cancel, Try it, Done. A
/// narrow window keeps the ones that matter and has the rest under More.
fn toolbar<'a, M: Clone + 'a>(st: &'a Studio, p: &Pal, width: f32, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let wide = width >= 1700.0; // (Dec 22, "the blocks are confusing": in most windows only what's needed is out, the rest under More)
    let mut r = Row::new().spacing(8.0).align_y(iced::Center);
    r = r.push(tbtn(&p, "↶ Undo".into(), false, false, if st.s.undo.is_empty() { None } else { Some(s(SMsg::Undo)) }));
    r = r.push(tbtn(&p, "↷ Redo".into(), false, false, if st.s.redo.is_empty() { None } else { Some(s(SMsg::Redo)) }));
    r = r.push(vsep(&p));
    if wide {
        for e in tools(st, &p, sm_) {
            r = r.push(e);
        }
    } else {
        r = r.push(tbtn(&p, "More ▾".into(), st.pop == Pop::More, false, Some(s(SMsg::Pop(Pop::More)))));
    }
    r = r.push(tbtn(&p, "▤ Blocks".into(), st.win_open && !st.panel, false, Some(s(SMsg::WinToggle))));
    r = r.push(vsep(&p));
    r = r.push(tbtn(&p, "Cancel".into(), false, false, Some(s(SMsg::Cancel))));
    r = r.push(tbtn(&p, "Try it".into(), false, false, Some(s(SMsg::Try))));
    r = r.push(tbtn(&p, if st.busy { "Keeping…".into() } else { "Done".into() }, false, true, if st.busy { None } else { Some(s(SMsg::Keep)) }));
    container(r).padding(Padding { top: 6.0, right: 8.0, bottom: 6.0, left: 8.0 }).style(ui::boxed(Pal::a(p.bg2, 0.97), p.r(12.0), Some((p.line, 1.0)))).into()
}

/// Snap to grid, Guides, Layers, Start from, Menus…: in the toolbar, or under More.
fn tools<'a, M: Clone + 'a>(st: &'a Studio, p: &Pal, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Vec<Element<'a, M>> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let start = sm::STARTS.iter().find(|x| x.0 == st.start).map(|x| x.1).unwrap_or("Hearth");
    let start = if start.len() > 18 { start.split(' ').next().unwrap_or(start) } else { start };
    let fg = if st.s.snap { p.accent } else { p.text };
    let snap = container(
        row![
            mouse_area(tm("▦ Snap to grid", 14.0, fg).wrapping(Wrapping::None)).on_press(s(SMsg::Snap)).interaction(mouse::Interaction::Pointer),
            mouse_area(tm(format!(" · {} px", st.s.grid), 14.0, fg).wrapping(Wrapping::None)).on_press(s(SMsg::Grid)).interaction(mouse::Interaction::Pointer)
        ]
        .align_y(iced::Center),
    )
    .padding(Padding { top: 7.0, right: 14.0, bottom: 7.0, left: 14.0 })
    .style(ui::boxed(Pal::mix(p.panel, p.text, 0.04), p.r(8.0), Some((if st.s.snap { Pal::a(p.accent, 0.6) } else { Pal::a(p.line, 0.9) }, 1.0))));
    vec![
        snap.into(),
        tbtn(&p, "┼ Guides".into(), st.s.guides, false, Some(s(SMsg::Guides))),
        tbtn(&p, "◫ Layers".into(), st.pop == Pop::Layers, false, Some(s(SMsg::Pop(Pop::Layers)))),
        tbtn(&p, format!("Start from: {start} ▾"), st.pop == Pop::Start, false, Some(s(SMsg::Pop(Pop::Start)))),
        tbtn(&p, "Menus…".into(), st.pop == Pop::Menus, false, Some(s(SMsg::Pop(Pop::Menus)))),
    ]
}

/// The toolbar's pop-ups: Layers, Start from, Menus….
fn pop_el<'a, M: Clone + 'a>(d: &'a Describe, st: &'a Studio, p: &Pal, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let small = |label: &'static str, m: M| -> Element<'a, M> {
        mouse_area(container(t(label, 12.0, p.text)).padding(Padding { top: 2.0, right: 8.0, bottom: 2.0, left: 8.0 }).style(ui::boxed(Color::TRANSPARENT, 4.0, Some((p.line, 1.0))))).on_press(m).interaction(mouse::Interaction::Pointer).into()
    };
    let mut c = Column::new().spacing(6.0).width(Length::Fixed(560.0));
    match st.pop {
        Pop::Layers => {
            c = c.push(ts("LAYERS · top first · the eye hides or shows", 11.0, p.muted));
            let pages = d.geo.borrow().pages();
            for pg in pages.iter().rev() {
                let Some(def) = d.pages.iter().find(|x| x.id == *pg) else { continue };
                c = c.push(tm(def.title, 13.0, p.muted));
                let pd = st.s.draft.page(pg);
                let mut rows: Vec<(i16, Sel, String, bool)> = Vec::new();
                for b in def.blocks {
                    let part = pd.and_then(|x| x.part(b.id));
                    let z = part.map(|x| x.z + if x.style.layer == "under" { -500 } else if x.style.layer == "above" { 500 } else { 0 }).unwrap_or(0);
                    rows.push((z, Sel::Part(def.id, b.id), short(b.title), part.map(|x| x.hidden).unwrap_or(false)));
                }
                for a in pd.map(|x| x.adds.iter().collect::<Vec<_>>()).unwrap_or_default() {
                    rows.push((a.z + 1, Sel::Add(def.id, a.uid.clone()), format!("{} (yours)", a.title), a.hidden));
                }
                rows.sort_by(|a, b| b.0.cmp(&a.0));
                for (_, sel, name, hidden) in rows {
                    let picked = st.pick.as_ref() == Some(&sel);
                    c = c.push(
                        row![
                            mouse_area(container(t(if hidden { "◌" } else { "◉" }, 14.0, if hidden { p.muted } else { p.accent })).width(Length::Fixed(22.0))).on_press(s(SMsg::Eye(sel.clone()))).interaction(mouse::Interaction::Pointer),
                            mouse_area(container(t(name, 13.0, if picked { p.accent } else if hidden { p.muted } else { p.text }).wrapping(Wrapping::None)).width(Length::Fill)).on_press(s(SMsg::Customize(sel.clone()))).interaction(mouse::Interaction::Pointer),
                            small("Up", s(SMsg::Layer(sel.clone(), 1))),
                            small("Down", s(SMsg::Layer(sel, -1))),
                        ]
                        .spacing(8.0)
                        .align_y(iced::Center),
                    );
                }
            }
        }
        Pop::Start => {
            c = c.push(ts("START FROM · a ready-made layout (Undo has the one before)", 11.0, p.muted));
            for (id, name) in sm::STARTS {
                let on = st.start == *id;
                c = c.push(mouse_area(container(t(*name, 13.0, if on { p.accent } else { p.text })).padding(Padding { top: 5.0, right: 8.0, bottom: 5.0, left: 8.0 }).width(Length::Fill).style(ui::boxed(if on { Pal::a(p.accent, 0.10) } else { Color::TRANSPARENT }, 6.0, None))).on_press(s(SMsg::StartFrom(id))).interaction(mouse::Interaction::Pointer));
            }
        }
        Pop::Menus => {
            let name = d.kit.map(|k| k.possessive()).unwrap_or_else(|| format!("{}'s", d.name));
            c = c.push(ts(format!("MENUS · {} menus: their items in order, Up and Down to move, Hide to take one out", name.to_uppercase()), 11.0, p.muted));
            let menus: Vec<&MenuDef> = d.kit.map(|k| k.menus.iter().collect::<Vec<&MenuDef>>()).unwrap_or_default().into_iter().chain(std::iter::once(&PART_MENU)).collect();
            for m in menus {
                c = c.push(tm(m.title, 13.0, p.text));
                let order = order_of(&st.s.draft, m);
                let n = order.len();
                for (i, id) in order.into_iter().enumerate() {
                    let label = m.items.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or("");
                    let hidden = st.s.draft.hidden_items.contains(&id);
                    let mut r = Row::new().spacing(8.0).align_y(iced::Center).push(container(t(label, 13.0, if hidden { p.muted } else { p.text })).width(Length::Fill));
                    if i > 0 {
                        r = r.push(small("Up", s(SMsg::MenuMove(m.id, i, -1))));
                    }
                    if i + 1 < n {
                        r = r.push(small("Down", s(SMsg::MenuMove(m.id, i, 1))));
                    }
                    if m.id != PART_MENU.id {
                        r = r.push(small(if hidden { "Show" } else { "Hide" }, s(SMsg::MenuHide(m.id, id.clone()))));
                    }
                    c = c.push(container(r).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 12.0 }));
                }
            }
        }
        Pop::More => {
            for e in tools(st, &p, sm_) {
                c = c.push(e);
            }
            c = c.width(Length::Shrink);
        }
        Pop::None => {}
    }
    container(scrollable(c).height(Length::Shrink)).max_height(420.0).padding(12.0).style(ui::boxed(Pal::a(p.panel, 0.98), p.r(12.0), Some((p.line, 1.0)))).into()
}

/// The right-click menu on a part while editing (board 2's).
fn part_menu<'a, M: Clone + 'a>(d: &'a Describe, st: &'a Studio, p: &Pal, sel: &Sel, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let item = |label: String, c: Color, m: Option<M>| -> Element<'a, M> {
        let e = container(t(label, 14.0, if m.is_some() { c } else { p.muted }).wrapping(Wrapping::None)).padding(Padding { top: 7.0, right: 16.0, bottom: 7.0, left: 14.0 }).width(Length::Fill);
        match m {
            Some(m) => mouse_area(e).on_press(m).interaction(mouse::Interaction::Pointer).into(),
            None => e.into(),
        }
    };
    let is_add = matches!(sel, Sel::Add(..));
    let mut c = Column::new().width(Length::Fixed(240.0));
    c = c.push(item("Customize…".into(), p.text, Some(s(SMsg::Customize(sel.clone())))));
    c = c.push(item("Copy its look".into(), p.text, Some(s(SMsg::CopyLook(sel.clone())))));
    c = c.push(item("Paste a look".into(), p.text, st.look.as_ref().map(|_| s(SMsg::PasteLook(sel.clone())))));
    c = c.push(item("Duplicate".into(), p.text, if is_add { Some(s(SMsg::Duplicate(sel.clone()))) } else { None }));
    c = c.push(item(format!("Move to {}", if st.moveto { "▾" } else { "›" }), p.text, Some(s(SMsg::MoveToOpen))));
    if st.moveto {
        let page = sel.page();
        let mut targets: Vec<(String, String)> = Vec::new();
        if is_add {
            if let Some(def) = d.pages.iter().find(|x| x.id == page) {
                let geo = d.geo.borrow();
                for b in def.blocks {
                    if geo.part(page, b.id).map(|r| r.is_bar()).unwrap_or(false) {
                        targets.push((b.id.to_string(), short(b.title)));
                    }
                }
            }
            targets.push((String::new(), "Free in the window".into()));
        } else {
            for (k, n) in [("left", "The left side"), ("right", "The right side"), ("top", "The top"), ("bottom", "The bottom"), ("free", "Free, in the middle")] {
                targets.push((k.to_string(), n.to_string()));
            }
        }
        for (k, n) in targets {
            c = c.push(container(item(format!("› {n}"), p.text, Some(s(SMsg::MoveTo(sel.clone(), k))))).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 14.0 }));
        }
    }
    c = c.push(item("Take it away".into(), p.danger, Some(s(SMsg::TakeOut(sel.clone())))));
    container(c).padding(6.0).style(ui::boxed(Pal::a(p.panel, 0.99), p.r(12.0), Some((p.line, 1.0)))).into()
}

/// The app's own blocks window: "Files' blocks", "drag into Files", Find a block (the count), All, Buttons, Panes,
/// Info, Your own, and the blocks to drag in.
/// The box Describe it is typed in (focused when it's asked for).
const SAY_ID: &str = "hearth-blocks-say";

/// Describe it, at the top of the blocks: your words, what it changed, and what it needs that Hearth can't do yet.
fn say_box<'a, M: Clone + 'a>(d: &'a Describe, p: &Pal, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let input = text_input("What should change?", &d.text)
        .id(SAY_ID)
        .on_input({
            let m = sm_.clone();
            move |x| m(SMsg::SayText(x))
        })
        .on_submit(s(SMsg::SayMake))
        .size(13.0)
        .padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 10.0 });
    let go = if d.busy { tbtn(&p, "Stop".into(), false, false, Some(s(SMsg::SayStop))) } else { tbtn(&p, "Make it".into(), false, true, if d.text.trim().is_empty() { None } else { Some(s(SMsg::SayMake)) }) };
    let mut c = Column::new().spacing(8.0).push(row![ui::glyph(G::Asterisk, p.accent, 13.0, 2.0), tm("Describe it", 13.0, p.text)].spacing(7.0).align_y(iced::Center)).push(row![input, go].spacing(8.0).align_y(iced::Center));
    let small = |x: String, col: Color| -> Element<'a, M> { t(x, 12.0, col).into() };
    if d.busy {
        c = c.push(small(crate::describe::wait_line(d.secs, &d.wait), if d.secs >= 20 { p.warn } else { p.muted }));
    } else if !d.error.is_empty() {
        c = c.push(small(d.error.clone(), p.danger));
    } else if let Some(r) = &d.result {
        let list = |k: &str| -> Vec<String> { r.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default() };
        if r["kind"] == "app" {
            let what = list("changes");
            c = c.push(small(if what.is_empty() { "Done. Undo takes it back.".into() } else { format!("{}. Undo takes it back.", what.join(" · ").trim_end_matches('.')) }, p.good));
        } else {
            c = c.push(small(format!("Hearth can't do this yet: it needs {}.", list("needs").join(", ")), p.warn));
            c = if d.said.is_empty() { c.push(tbtn(&p, "Send the idea to Hearth's makers".into(), false, false, Some(s(SMsg::SaySend)))) } else { c.push(small(d.said.clone(), p.good)) };
        }
    } else if !d.said.is_empty() {
        c = c.push(small(d.said.clone(), p.muted));
    } else {
        c = c.push(small("Like: \"the sidebar on the right\" or \"hide the status bar\"".into(), p.muted));
    }
    container(c).width(Length::Fill).padding(11.0).style(ui::boxed(Pal::a(p.accent, 0.07), p.r(10.0), Some((Pal::a(p.accent, 0.35), 1.0)))).into()
}

fn blocks_window<'a, M: Clone + 'a>(d: &'a Describe, st: &'a Studio, p: &Pal, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let kit = d.kit;
    let name = kit.map(|k| k.name).unwrap_or(d.name);
    let poss = kit.map(|k| k.possessive()).unwrap_or_else(|| format!("{name}'s"));
    let own_kinds: [(&str, &str); 2] = [("own:button", "Button · runs anything"), ("own:words", "Count · words · spacer")];
    let mine: Vec<(String, String)> = st.s.draft.own.iter().map(|o| (format!("mine:{}", o.id), o.name.clone())).collect();
    let n_all = kit.map(|k| k.buttons.len() + k.panes.len() + k.info.len()).unwrap_or(0) + own_kinds.len() + mine.len();
    let q = st.find.to_lowercase();
    let hit = |title: &str| q.is_empty() || title.to_lowercase().contains(&q);
    let tile_el = |block: String, title: String, own: bool| -> Element<'a, M> {
        let sq: Element<'a, M> = match kit.and_then(|k| k.tile_of(&block)) {
            Some(tile) => ui::glyph(tile.icon, if own { p.accent } else { Pal::mix(p.text, p.bg, 0.12) }, 18.0, 1.7),
            None => ui::glyph(if own { G::Pencil } else { G::Grid }, if own { p.accent } else { Pal::mix(p.text, p.bg, 0.12) }, 18.0, 1.7),
        };
        let c = container(column![sq, t(title.clone(), 12.5, p.text).wrapping(Wrapping::None)].spacing(8.0).align_x(iced::Center))
            .center_x(Length::Fill)
            .padding(Padding { top: 12.0, right: 6.0, bottom: 11.0, left: 6.0 })
            .style(ui::boxed(Pal::mix(p.panel, p.text, 0.035), p.r(8.0), Some((if own { Pal::a(p.accent, 0.25) } else { Pal::a(p.line, 0.9) }, 1.0))));
        mouse_area(c).on_press(s(SMsg::GrabTile(block, title))).interaction(mouse::Interaction::Grab).into()
    };
    let grid = |tiles: Vec<Element<'a, M>>| -> Element<'a, M> {
        let mut c = Column::new().spacing(8.0);
        let mut it = tiles.into_iter();
        loop {
            let Some(a) = it.next() else { break };
            let b: Element<'a, M> = it.next().unwrap_or_else(|| Space::new().width(Length::Fill).into());
            c = c.push(row![container(a).width(Length::FillPortion(1)), container(b).width(Length::FillPortion(1))].spacing(8.0));
        }
        c.into()
    };
    let head = |s2: &'static str| -> Element<'a, M> { container(ts(s2, 11.0, p.muted).wrapping(Wrapping::None)).padding(Padding { top: 6.0, right: 0.0, bottom: 2.0, left: 0.0 }).into() };
    let mut body = Column::new().spacing(8.0);
    let k = st.kind;
    // what was taken away, first: a press puts it back
    let mut gone: Vec<Element<'a, M>> = Vec::new();
    for pg in d.geo.borrow().pages() {
        let Some(def) = d.pages.iter().find(|x| x.id == pg) else { continue };
        let Some(pd) = st.s.draft.page(pg) else { continue };
        let parts = def.blocks.iter().filter(|b| pd.part(b.id).map(|x| x.hidden).unwrap_or(false)).map(|b| (Sel::Part(def.id, b.id), short(b.title)));
        let adds = pd.adds.iter().filter(|a| a.hidden).map(|a| (Sel::Add(def.id, a.uid.clone()), a.title.clone()));
        for (sel, name) in parts.chain(adds).filter(|x| hit(&x.1)) {
            let c = container(row![t("+", 15.0, p.accent), t(name, 13.0, p.text).wrapping(Wrapping::None)].spacing(9.0).align_y(iced::Center)).width(Length::Fill).padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 12.0 }).style(ui::boxed(Pal::a(p.accent, 0.10), p.r(8.0), Some((Pal::a(p.accent, 0.35), 1.0))));
            gone.push(mouse_area(c).on_press(s(SMsg::BringBack(sel))).interaction(mouse::Interaction::Pointer).into());
        }
    }
    if !gone.is_empty() {
        body = body.push(head("TAKEN AWAY · PRESS TO PUT IT BACK")).push(Column::with_children(gone).spacing(6.0));
    }
    if let Some(kit) = kit {
        if k == 0 || k == 1 {
            let tiles: Vec<Element<'a, M>> = kit.buttons.iter().filter(|x| hit(x.title)).map(|x| tile_el(format!("act:{}", x.id), x.title.to_string(), false)).collect();
            if !tiles.is_empty() {
                body = body.push(head("BUTTONS")).push(grid(tiles));
            }
        }
        if k == 0 || k == 2 {
            let tiles: Vec<Element<'a, M>> = kit.panes.iter().filter(|x| hit(x.title)).map(|x| tile_el(format!("pane:{}", x.id), x.title.to_string(), false)).collect();
            if !tiles.is_empty() {
                body = body.push(head("PANES")).push(grid(tiles));
            }
        }
        if k == 0 || k == 3 {
            let tiles: Vec<Element<'a, M>> = kit.info.iter().filter(|x| hit(x.title)).map(|x| tile_el(format!("info:{}", x.id), x.title.to_string(), false)).collect();
            if !tiles.is_empty() {
                body = body.push(head("INFO")).push(grid(tiles));
            }
        }
    }
    if k == 0 || k == 4 {
        let tiles: Vec<Element<'a, M>> = mine.iter().filter(|x| hit(&x.1)).map(|x| tile_el(x.0.clone(), x.1.clone(), true)).collect();
        if !tiles.is_empty() {
            body = body.push(head("YOUR OWN")).push(grid(tiles));
        }
        let tiles: Vec<Element<'a, M>> = own_kinds.iter().filter(|x| hit(x.1)).map(|x| tile_el(x.0.to_string(), x.1.to_string(), true)).collect();
        if !tiles.is_empty() {
            body = body.push(head("MAKE YOUR OWN")).push(grid(tiles));
        }
    }
    let kinds = ["All", "Buttons", "Panes", "Info", "Your own"];
    let mut kr = Row::new().spacing(6.0);
    for (i, kname) in kinds.iter().enumerate() {
        let on = i == st.kind;
        kr = kr.push(mouse_area(container(t(*kname, 12.0, if on { p.ink } else { p.muted }).wrapping(Wrapping::None)).padding(Padding { top: 4.0, right: 9.0, bottom: 4.0, left: 9.0 }).style(ui::boxed(if on { p.accent } else { Color::TRANSPARENT }, 6.0, Some((if on { p.accent } else { p.line }, 1.0))))).on_press(s(SMsg::Kind(i))).interaction(mouse::Interaction::Pointer));
    }
    let find = text_input(&format!("⌕ Find a block ({n_all})"), &st.find).on_input({
        let m = sm_.clone();
        move |x| m(SMsg::Find(x))
    })
    .size(13.0)
    .padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 10.0 });
    let title = row![
        container(Space::new()).width(Length::Fixed(12.0)).height(Length::Fixed(12.0)).style(ui::boxed(p.accent, 6.0, None)),
        ts(format!("{poss} blocks"), 14.0, p.text).wrapping(Wrapping::None),
        Space::new().width(Length::Fill),
        mouse_area(t("  ✕", 13.0, p.muted)).on_press(s(SMsg::WinToggle)).interaction(mouse::Interaction::Pointer),
    ]
    .spacing(10.0)
    .align_y(iced::Center);
    let col = column![
        container(title).padding(Padding { top: 12.0, right: 14.0, bottom: 12.0, left: 14.0 }),
        ui::hline(Pal::a(p.line, 0.8)),
        container(column![container(say_box(d, &p, sm_)).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 0.0 }), find, kr.wrap(), scrollable(container(body).padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::Fill)].spacing(12.0)).height(Length::Fill).padding(Padding { top: 12.0, right: 6.0, bottom: 12.0, left: 14.0 })
    ];
    opaque(container(col).width(Length::Fill).height(Length::Fill).style(ui::boxed(Pal::a(p.bg2, 0.98), p.r(12.0), Some((p.line, 1.0)))))
}

// ------------------------------------------------------------------ board 2's side panel, for any part

fn seg<'a, M: Clone + 'a>(p: &Pal, opts: &[(&'static str, &'static str)], cur: &str, f: impl Fn(&'static str) -> M) -> Element<'a, M> {
    let p = *p;
    let mut r = Row::new().spacing(0.0);
    for (v, label) in opts {
        let on = *v == cur;
        r = r.push(mouse_area(container(t(*label, 12.5, if on { p.ink } else { p.muted }).wrapping(Wrapping::None)).padding(Padding { top: 4.0, right: 9.0, bottom: 4.0, left: 9.0 }).style(ui::boxed(if on { p.accent } else { Color::TRANSPARENT }, 4.0, None))).on_press(f(*v)).interaction(mouse::Interaction::Pointer));
    }
    container(r).padding(1.0).style(ui::boxed(Color::TRANSPARENT, 5.0, Some((p.line, 1.0)))).into()
}

fn field<'a, M: Clone + 'a>(p: &Pal, value: String, suffix: &'static str, w: f32, on: impl Fn(String) -> M + 'a) -> Element<'a, M> {
    let p = *p;
    let i = text_input("", &value).on_input(on).size(12.5).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 8.0 }).width(Length::Fixed(w));
    if suffix.is_empty() {
        i.into()
    } else {
        row![i, t(suffix, 12.0, p.muted)].spacing(4.0).align_y(iced::Center).into()
    }
}

fn swatch<'a, M: Clone + 'a>(p: &Pal, c: Color, on: bool, m: M) -> Element<'a, M> {
    let p = *p;
    mouse_area(container(Space::new()).width(Length::Fixed(20.0)).height(Length::Fixed(20.0)).style(ui::boxed(c, 4.0, Some((if on { p.text } else { p.line }, if on { 2.0 } else { 1.0 }))))).on_press(m).interaction(mouse::Interaction::Pointer).into()
}

fn hexs(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// board 2's side panel for the picked part or block: its name, where it is, Reset; Look, Shows, Does, Place, When,
/// Motion; Save as my own block…, Copy its look, Apply to every bar item.
fn side_panel<'a, M: Clone + 'a>(d: &'a Describe, st: &'a Studio, p: &Pal, sel: &Sel, sm_: &Rc<dyn Fn(SMsg) -> M + 'a>) -> Element<'a, M> {
    let p = *p;
    let s = |x: SMsg| sm_(x);
    let sty = style_of(&st.s.draft, sel);
    let set = {
        let sel = sel.clone();
        let m = sm_.clone();
        Rc::new(move |f: F| m(SMsg::Set(sel.clone(), f)))
    };
    let title = d.sel_title(sel);
    let page_title = d.pages.iter().find(|x| x.id == sel.page()).map(|x| x.title).unwrap_or("");
    let where_ = match sel {
        Sel::Part(..) => format!("· a part of {}", short(page_title).to_lowercase()),
        Sel::Add(pg, u) => match d.studio_page(pg).and_then(|x| x.add(u)) {
            Some(a) if !a.into.is_empty() => format!("· in the {}", d.pages.iter().find(|x| x.id == *pg).and_then(|x| x.blocks.iter().find(|b| b.id == a.into)).map(|b| short(b.title).to_lowercase()).unwrap_or_default()),
            _ => "· free in the window".to_string(),
        },
    };
    let row_ = |label: &'static str, right: Element<'a, M>| -> Element<'a, M> { row![container(t(label, 13.0, p.text)).width(Length::Fixed(118.0)), Space::new().width(Length::Fill), right].spacing(10.0).align_y(iced::Center).padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 0.0 }).into() };
    let head = |x: &'static str| -> Element<'a, M> { container(ts(x, 11.0, p.muted).wrapping(Wrapping::None)).padding(Padding { top: 10.0, right: 0.0, bottom: 2.0, left: 0.0 }).into() };
    let mut c = Column::new().spacing(9.0);
    let picker_item = |label: String, on: bool, m: M| -> Element<'a, M> {
        mouse_area(container(t(label, 12.5, if on { p.accent } else { p.text }).wrapping(Wrapping::None)).padding(Padding { top: 3.0, right: 8.0, bottom: 3.0, left: 8.0 }).style(ui::boxed(if on { Pal::a(p.accent, 0.12) } else { Color::TRANSPARENT }, 4.0, Some((Pal::a(p.line, 0.7), 1.0))))).on_press(m).interaction(mouse::Interaction::Pointer).into()
    };
    let is_add = matches!(sel, Sel::Add(..));
    let pages_list: Vec<&'static PageDef> = d.pages.iter().collect();
    let action_label = |a: &str| -> String {
        if a.is_empty() {
            "Its own".into()
        } else if a == "none" {
            "Nothing".into()
        } else if let Some(id) = a.strip_prefix("act:") {
            format!("Open: {}", d.kit.and_then(|k| k.button(id)).map(|t| t.title).unwrap_or(id))
        } else if let Some(c2) = a.strip_prefix("run:") {
            format!("Run: {}", ui::fit(c2, 24))
        } else if let Some(pn) = a.strip_prefix("panel:") {
            format!("Show a panel: {}", d.kit.and_then(|k| k.panes.iter().find(|t| t.id == pn)).map(|t| t.title).unwrap_or(pn))
        } else {
            a.to_string()
        }
    };
    match st.tab {
        0 => {
            // Look
            c = c.push(head("SIZE AND PLACE"));
            let st1 = set.clone();
            let st2 = set.clone();
            c = c.push(row_("Width", row![seg(&p, &[("fit", "Fit"), ("fixed", "Fixed"), ("fill", "Fill")], sty.wmode, move |v| st1(F::WMode(v))), field(&p, if sty.w > 0 { sty.w.to_string() } else { String::new() }, "px", 64.0, move |v| st2(F::W(v)))].spacing(8.0).align_y(iced::Center).into()));
            let st3 = set.clone();
            c = c.push(row_("Height", field(&p, if sty.h > 0 { sty.h.to_string() } else { String::new() }, "px", 64.0, move |v| st3(F::H(v)))));
            let mut around = Row::new().spacing(6.0).align_y(iced::Center);
            for (i, arrow) in ["↑", "→", "↓", "←"].iter().enumerate() {
                let stx = set.clone();
                around = around.push(row![t(*arrow, 12.0, p.muted), field(&p, sty.around[i].to_string(), "", 44.0, move |v| stx(F::Around(i, v)))].spacing(3.0).align_y(iced::Center));
            }
            c = c.push(row_("Space around it", around.into()));
            let st4 = set.clone();
            let inside = sty.inside.unwrap_or(0) as f32;
            c = c.push(row_("Space inside", row![slider(0.0..=48.0, inside, move |v| st4(F::Inside(v))).step(1.0_f32).width(Length::Fixed(170.0)), t(format!("{} px", inside as i64), 12.0, p.muted)].spacing(10.0).align_y(iced::Center).into()));
            c = c.push(head("BACKGROUND AND EDGE"));
            let mut fills = Row::new().spacing(6.0).align_y(iced::Center);
            for col in [Color::TRANSPARENT, p.panel2, p.accent, Color::from_rgb8(0x3a, 0x5b, 0xa8), Color::from_rgb8(0xe0, 0x6a, 0x8c)] {
                let hx = if col.a == 0.0 { String::new() } else { hexs(col) };
                let on = sty.fill == hx;
                let stx = set.clone();
                fills = fills.push(swatch(&p, if col.a == 0.0 { p.bg } else { col }, on, stx(F::Fill(hx))));
            }
            let st5 = set.clone();
            fills = fills.push(field(&p, if sty.fill.is_empty() { String::new() } else { sty.fill.to_uppercase() }, "", 84.0, move |v| st5(F::Fill(v))));
            c = c.push(row_("Fill", fills.into()));
            let st6 = set.clone();
            c = c.push(row_("See-through", row![slider(0.0..=100.0, sty.see as f32, move |v| st6(F::See(v))).step(1.0_f32).width(Length::Fixed(170.0)), t(format!("{} %", sty.see), 12.0, p.muted)].spacing(10.0).align_y(iced::Center).into()));
            let st7 = set.clone();
            c = c.push(row_("Blur behind it", iced::widget::toggler(sty.blur).on_toggle(move |b| st7(F::Blur(b))).size(18.0).into()));
            let st8 = set.clone();
            let corners = sty.corners.unwrap_or(0) as f32;
            c = c.push(row_("Corners", row![slider(0.0..=48.0, corners, move |v| st8(F::Corners(v))).step(1.0_f32).width(Length::Fixed(170.0)), t(if corners >= 24.0 { "Round".to_string() } else { format!("{} px", corners as i64) }, 12.0, p.muted)].spacing(10.0).align_y(iced::Center).into()));
            let st9 = set.clone();
            let st10 = set.clone();
            let st11 = set.clone();
            let edge_c = blocks::colour(&sty.edge_colour).unwrap_or(p.accent);
            c = c.push(row_(
                "Edge",
                row![
                    seg(&p, &[("none", "None"), ("line", "Line"), ("glow", "Glow")], if sty.edge.is_empty() { "none" } else { sty.edge }, move |v| st9(F::Edge(v))),
                    swatch(&p, edge_c, false, st10(F::EdgeColour(if sty.edge_colour.is_empty() { hexs(p.accent) } else if sty.edge_colour == hexs(p.accent) { "#5b8cff".into() } else { hexs(p.accent) }))),
                    field(&p, if sty.edge_w > 0 { sty.edge_w.to_string() } else { "1".into() }, "px", 40.0, move |v| st11(F::EdgeW(v)))
                ]
                .spacing(8.0)
                .align_y(iced::Center)
                .into(),
            ));
            let st12 = set.clone();
            c = c.push(row_("Shadow", seg(&p, &[("none", "None"), ("soft", "Soft"), ("deep", "Deep")], if sty.shadow.is_empty() { "none" } else { sty.shadow }, move |v| st12(F::Shadow(v)))));
            c = c.push(head("ICON AND WORDS"));
            let ic_label = if sty.icon.is_empty() { "None".to_string() } else { short(sty.icon) };
            let ic_c = blocks::colour(&sty.icon_colour).unwrap_or(p.accent);
            let st13 = set.clone();
            let st14 = set.clone();
            c = c.push(row_(
                "Icon",
                row![
                    mouse_area(container(row![container(Space::new()).width(Length::Fixed(12.0)).height(Length::Fixed(12.0)).style(ui::boxed(ic_c, 3.0, None)), t(format!("{ic_label} ▾"), 12.5, p.text)].spacing(6.0).align_y(iced::Center)).padding(Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 }).style(ui::boxed(Color::TRANSPARENT, 5.0, Some((p.line, 1.0))))).on_press(s(SMsg::Expand(Expand::Icon))).interaction(mouse::Interaction::Pointer),
                    swatch(&p, ic_c, false, st13(F::IconColour(if sty.icon_colour.is_empty() || sty.icon_colour == hexs(p.accent) { hexs(p.text) } else { hexs(p.accent) }))),
                    field(&p, if sty.icon_size > 0 { sty.icon_size.to_string() } else { "16".into() }, "px", 40.0, move |v| st14(F::IconSize(v)))
                ]
                .spacing(8.0)
                .align_y(iced::Center)
                .into(),
            ));
            if st.expand == Expand::Icon {
                let mut w = Row::new().spacing(6.0);
                for name in sm::ICONS.iter().copied() {
                    let g = glyph_of(name);
                    let on = sty.icon == name;
                    let stx = set.clone();
                    let inner: Element<'a, M> = match g {
                        Some(g) => ui::glyph(g, if on { p.accent } else { p.text }, 16.0, 1.8),
                        None => t("none", 11.0, p.muted).into(),
                    };
                    w = w.push(mouse_area(container(inner).padding(5.0).style(ui::boxed(if on { Pal::a(p.accent, 0.15) } else { Color::TRANSPARENT }, 4.0, Some((p.line, 1.0))))).on_press(stx(F::Icon(name))).interaction(mouse::Interaction::Pointer));
                }
                c = c.push(w.wrap());
            }
            let st15 = set.clone();
            c = c.push(row_("Words", text_input("Words · {count}", &sty.words).on_input(move |v| st15(F::Words(v))).size(12.5).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 8.0 }).width(Length::Fixed(220.0)).into()));
            let st16 = set.clone();
            let st17 = set.clone();
            let font = if sty.font.is_empty() { "Its own" } else { sty.font };
            c = c.push(row_(
                "Font",
                row![
                    mouse_area(container(t(format!("{font} ▾"), 12.5, p.text).wrapping(Wrapping::None)).padding(Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 }).style(ui::boxed(Color::TRANSPARENT, 5.0, Some((p.line, 1.0))))).on_press(s(SMsg::Expand(Expand::Font))).interaction(mouse::Interaction::Pointer),
                    field(&p, if sty.font_size > 0 { sty.font_size.to_string() } else { "13".into() }, "", 40.0, move |v| st16(F::FontSize(v))),
                    seg(&p, &[("light", "Light"), ("medium", "Medium"), ("bold", "Bold")], sty.weight, move |v| st17(F::Weight(v)))
                ]
                .spacing(8.0)
                .align_y(iced::Center)
                .into(),
            ));
            if st.expand == Expand::Font {
                let mut w = Row::new().spacing(6.0);
                for f in sm::FONTS.iter().copied() {
                    let stx = set.clone();
                    w = w.push(picker_item(if f.is_empty() { "Its own".into() } else { f.to_string() }, sty.font == f, stx(F::Font(f))));
                }
                c = c.push(w.wrap());
            }
            let st18 = set.clone();
            c = c.push(row_("Show", seg(&p, &[("icon", "Icon"), ("words", "Words"), ("both", "Both")], sty.show, move |v| st18(F::Show(v)))));
            c = c.push(head("WHEN IT'S POINTED AT · PRESSED"));
            let st19 = set.clone();
            let st20 = set.clone();
            let mut hover = Row::new().spacing(8.0).align_y(iced::Center).push(seg(&p, &[("same", "Same"), ("lighter", "Lighter"), ("accent", "Accent"), ("own", "Own…")], sty.hover, move |v| st19(F::Hover(v))));
            if sty.hover == "own" {
                hover = hover.push(field(&p, sty.hover_fill.to_uppercase(), "", 80.0, move |v| st20(F::HoverFill(v))));
            }
            c = c.push(row_("Hover look", hover.into()));
            let st21 = set.clone();
            let st22 = set.clone();
            let mut pressed = Row::new().spacing(8.0).align_y(iced::Center).push(seg(&p, &[("same", "Same"), ("darker", "Darker"), ("own", "Own…")], sty.pressed, move |v| st21(F::Pressed(v))));
            if sty.pressed == "own" {
                pressed = pressed.push(field(&p, sty.pressed_fill.to_uppercase(), "", 80.0, move |v| st22(F::PressedFill(v))));
            }
            c = c.push(row_("Pressed look", pressed.into()));
            c = c.push(head("THE OTHER TABS"));
            c = c.push(t("Shows: what's in it (a count, a list, a picture, a clock…) · Does: press, right-click, middle-click, scroll, hover — open, run, show a panel, nothing · Place: where it is in the window, its size, above or under the rest · When: always, only on hover, only when there's something to show, only on some pages · Motion: how it appears, bounces when something new comes", 12.0, p.muted));
        }
        1 => {
            // Shows
            c = c.push(head("WHAT'S IN IT"));
            let st1 = set.clone();
            let opts: &[(&'static str, &'static str)] = &[("", "Its own"), ("words", "Words"), ("count", "A count"), ("clock", "A clock"), ("picture", "A picture"), ("list", "A list")];
            c = c.push(row_("Shows", seg(&p, opts, sty.shows, move |v| st1(F::Shows(v)))));
            if let Sel::Add(pg, u) = sel {
                if d.studio_page(pg).and_then(|x| x.add(u)).map(|a| a.block.starts_with("own:")).unwrap_or(false) {
                    let stx = sm_.clone();
                    let (pg2, u2) = (*pg, u.clone());
                    c = c.push(row_("Or make it", picker_item("A spacer (empty space)".into(), d.studio_page(pg).and_then(|x| x.add(u)).map(|a| a.block == "own:spacer").unwrap_or(false), stx(SMsg::Set(Sel::Add(pg2, u2), F::Shows("spacer"))))));
                }
            }
            if matches!(sty.shows, "count" | "words" | "list" | "") {
                let mut w = Row::new().spacing(6.0);
                if let Some(k) = d.kit {
                    for i in k.info {
                        let stx = set.clone();
                        w = w.push(picker_item(format!("{} ({})", i.title, ui::fit(&d.value(i.id), 14)), sty.source == i.id, stx(F::Source(i.id.to_string()))));
                    }
                }
                c = c.push(row_("What it counts", t("one of the app's own values ({count} in Words)", 12.0, p.muted).into()));
                c = c.push(w.wrap());
            }
            if sty.shows == "picture" {
                let stx = set.clone();
                c = c.push(row_("The picture", text_input("~/Pictures/a-picture.png", &sty.picture).on_input(move |v| stx(F::Picture(v))).size(12.5).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 8.0 }).width(Length::Fixed(260.0)).into()));
            }
            let stw = set.clone();
            c = c.push(row_("Words", text_input("Words · {count} · {time}", &sty.words).on_input(move |v| stw(F::Words(v))).size(12.5).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 8.0 }).width(Length::Fixed(260.0)).into()));
            c = c.push(t("Words can hold {count} (what it counts), {time}, and any of the app's own values by name.", 12.0, p.muted));
        }
        2 => {
            // Does
            c = c.push(head("WHAT IT DOES WHEN IT'S…"));
            for (i, (_, name)) in [("press", "Pressed"), ("right", "Right-clicked"), ("middle", "Middle-clicked"), ("scroll", "Scrolled on"), ("hover", "Pointed at")].iter().enumerate() {
                let cur = sty.does[i].clone();
                let mut r = Row::new().spacing(6.0).align_y(iced::Center);
                let s1 = set.clone();
                let s2 = set.clone();
                let s3 = set.clone();
                r = r.push(picker_item("Its own".into(), cur.is_empty(), s1(F::Does(i, String::new()))));
                r = r.push(picker_item("Nothing".into(), cur == "none", s2(F::Does(i, "none".into()))));
                r = r.push(picker_item("Open ▾".into(), cur.starts_with("act:"), s(SMsg::Expand(Expand::Open(i)))));
                r = r.push(picker_item("Run".into(), cur.starts_with("run:"), s3(F::Does(i, if cur.starts_with("run:") { cur.clone() } else { "run:".into() }))));
                r = r.push(picker_item("Show a panel ▾".into(), cur.starts_with("panel:"), s(SMsg::Expand(Expand::Panel(i)))));
                c = c.push(row_(*name, t(action_label(&cur), 12.0, p.muted).into()));
                c = c.push(r.wrap());
                if cur.starts_with("run:") {
                    let s4 = set.clone();
                    c = c.push(text_input("a command, like: notify-send Hello", cur.strip_prefix("run:").unwrap_or("")).on_input(move |v| s4(F::Does(i, format!("run:{v}")))).size(12.5).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 8.0 }));
                }
                if st.expand == Expand::Open(i) {
                    let mut w = Row::new().spacing(6.0);
                    if let Some(k) = d.kit {
                        for b in k.buttons {
                            let sx = set.clone();
                            let v = format!("act:{}", b.id);
                            w = w.push(picker_item(b.title.to_string(), cur == v, sx(F::Does(i, v))));
                        }
                    }
                    c = c.push(w.wrap());
                }
                if st.expand == Expand::Panel(i) {
                    let mut w = Row::new().spacing(6.0);
                    if let Some(k) = d.kit {
                        for b in k.panes {
                            let sx = set.clone();
                            let v = format!("panel:{}", b.id);
                            w = w.push(picker_item(b.title.to_string(), cur == v, sx(F::Does(i, v))));
                        }
                    }
                    c = c.push(w.wrap());
                }
            }
        }
        3 => {
            // Place
            c = c.push(head("WHERE IT IS"));
            let (pr, r) = {
                let geo = d.geo.borrow();
                let pr = geo.page(sel.page()).unwrap_or_default();
                let r = match sel {
                    Sel::Part(pg, id) => geo.part(pg, id),
                    Sel::Add(pg, u) => geo.add(pg, u),
                }
                .map(|r| R::new(r.x - pr.x, r.y - pr.y, r.w, r.h))
                .unwrap_or_default();
                (pr, r)
            };
            let _ = pr;
            let mut snaps = Row::new().spacing(6.0);
            let opts: &[(&'static str, &'static str)] = if is_add { &[("free", "Free in the window")] } else { &[("left", "Left"), ("right", "Right"), ("top", "Top"), ("bottom", "Bottom"), ("free", "Floating anywhere")] };
            for (k2, n) in opts {
                let sx = set.clone();
                snaps = snaps.push(picker_item(n.to_string(), false, sx(F::Snap(*k2))));
            }
            c = c.push(row_("Put it", snaps.wrap().into()));
            if let Sel::Add(pg, _) = sel {
                if let Some(def) = d.pages.iter().find(|x| x.id == *pg) {
                    let mut bars = Row::new().spacing(6.0);
                    let geo = d.geo.borrow();
                    for b in def.blocks {
                        if geo.part(pg, b.id).map(|r| r.is_bar()).unwrap_or(false) {
                            bars = bars.push(picker_item(short(b.title), false, s(SMsg::MoveTo(sel.clone(), b.id.to_string()))));
                        }
                    }
                    c = c.push(row_("In a bar", bars.wrap().into()));
                }
            }
            let (s1, s2, s3, s4) = (set.clone(), set.clone(), set.clone(), set.clone());
            c = c.push(row_("Across, down", row![field(&p, (r.x.round() as i64).to_string(), "px", 60.0, move |v| s1(F::X(v))), field(&p, (r.y.round() as i64).to_string(), "px", 60.0, move |v| s2(F::Y(v)))].spacing(10.0).into()));
            c = c.push(row_("Width, height", row![field(&p, (r.w.round() as i64).to_string(), "px", 60.0, move |v| s3(F::PW(v))), field(&p, (r.h.round() as i64).to_string(), "px", 60.0, move |v| s4(F::PH(v)))].spacing(10.0).into()));
            let s5 = set.clone();
            c = c.push(row_("Layer", seg(&p, &[("", "As it is"), ("above", "Above the rest"), ("under", "Under the rest")], sty.layer, move |v| s5(F::Layer(v)))));
            c = c.push(t("Drag it anywhere in the window, or its edges to size it; an edge of the window is only a place it can snap to.", 12.0, p.muted));
        }
        4 => {
            // When
            c = c.push(head("WHEN IT SHOWS"));
            let s1 = set.clone();
            c = c.push(row_("Shows", seg(&p, &[("", "Always"), ("hover", "Only on hover"), ("something", "When there's something to show"), ("pages", "On some pages")], sty.when, move |v| s1(F::When(if v == "always" { "" } else { v })))));
            if sty.when == "pages" {
                let mut w = Row::new().spacing(6.0);
                for pg in pages_list {
                    let sx = set.clone();
                    w = w.push(picker_item(pg.title.to_string(), sty.pages.iter().any(|x| x == pg.id), sx(F::Page(pg.id.to_string()))));
                }
                c = c.push(t("Only while one of these is on the screen:", 12.0, p.muted));
                c = c.push(w.wrap());
            }
        }
        _ => {
            // Motion
            c = c.push(head("MOTION"));
            let s1 = set.clone();
            c = c.push(row_("How it appears", seg(&p, &[("none", "At once"), ("fade", "Fades in"), ("slide", "Slides in"), ("pop", "Pops in")], if sty.motion.is_empty() { "none" } else { sty.motion }, move |v| s1(F::Motion(v)))));
            let s2 = set.clone();
            c = c.push(row_("Bounces when something new comes", iced::widget::toggler(sty.bounce).on_toggle(move |b| s2(F::Bounce(b))).size(18.0).into()));
        }
    }
    // the buttons at the bottom
    let own_name = text_input("Its name", &st.own_name).on_input({
        let m = sm_.clone();
        move |v| m(SMsg::OwnName(v))
    })
    .size(12.5)
    .padding(Padding { top: 5.0, right: 6.0, bottom: 5.0, left: 8.0 })
    .width(Length::Fixed(130.0));
    let foot = Row::new()
        .push(own_name)
        .push(tbtn(&p, "Save as my own block…".into(), false, false, Some(s(SMsg::SaveOwn(sel.clone())))))
        .push(tbtn(&p, "Copy its look".into(), false, false, Some(s(SMsg::CopyLook(sel.clone())))))
        .push(tbtn(&p, if is_add { "Apply to every bar item".into() } else { "Apply to every part".into() }, false, false, Some(s(SMsg::ApplyAll(sel.clone())))))
        .spacing(8.0)
        .align_y(iced::Center)
        .wrap();
    let tabs = ["Look", "Shows", "Does", "Place", "When", "Motion"];
    let mut tr = Row::new().spacing(6.0);
    for (i, n) in tabs.iter().enumerate() {
        let on = i == st.tab;
        tr = tr.push(mouse_area(container(t(*n, 12.5, if on { p.ink } else { p.muted }).wrapping(Wrapping::None)).padding(Padding { top: 5.0, right: 11.0, bottom: 5.0, left: 11.0 }).style(ui::boxed(if on { p.accent } else { Color::TRANSPARENT }, 6.0, Some((if on { p.accent } else { p.line }, 1.0))))).on_press(s(SMsg::Tab(i))).interaction(mouse::Interaction::Pointer));
    }
    let header = row![
        container(Space::new()).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)).style(ui::boxed(p.accent, 3.0, None)),
        ts(title, 15.0, p.text).wrapping(Wrapping::None),
        t(where_, 13.0, p.muted).wrapping(Wrapping::None),
        Space::new().width(Length::Fill),
        tbtn(&p, "Reset".into(), false, false, Some(s(SMsg::Reset(sel.clone())))),
        mouse_area(t("✕", 14.0, p.muted)).on_press(s(SMsg::ClosePanel)).interaction(mouse::Interaction::Pointer),
    ]
    .spacing(10.0)
    .align_y(iced::Center);
    opaque(
        container(column![container(header).padding(Padding { top: 12.0, right: 14.0, bottom: 12.0, left: 16.0 }), ui::hline(Pal::a(p.line, 0.8)), container(column![tr, scrollable(c).height(Length::Fill), foot].spacing(12.0)).padding(Padding { top: 12.0, right: 16.0, bottom: 14.0, left: 16.0 }).height(Length::Fill)].height(Length::Fill))
            .height(Length::Fill)
            .style(ui::boxed(Pal::a(p.bg2, 0.985), p.r(12.0), Some((p.line, 1.0)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: &[PageDef] = &[PageDef { id: "window", title: "Hearth Files", blocks: &[blocks::bl("toolbar", "The toolbar", 0, 0, 12, 1), blocks::bl("sidebar", "The sidebar", 0, 1, 2, 11), blocks::bl("folder", "The folder", 2, 1, 10, 11)] }];
    const KIT: Kit = Kit { name: "Files", buttons: &[tile("sort-downloads", "Sort my Downloads", G::Down)], panes: &[tile("preview", "Preview", G::Info)], info: &[tile("count", "Items here", G::List)], pane_page: "window", bars: &[("window", "toolbar")], menus: &[] };

    fn editing() -> Describe {
        let dir = std::env::temp_dir().join(format!("hearth-studio-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut d = Describe::new("files", "Hearth Files").with_pages(PAGES).with_kit(&KIT);
        let _ = d.studio(SMsg::Start(Some("window"), None));
        // where it was drawn (as the window draws it: 1200 × 800)
        let mut g = d.geo.borrow_mut();
        g.put(0, "window", "", "", "Hearth Files", Rectangle { x: 0.0, y: 0.0, width: 1200.0, height: 800.0 });
        g.put(1, "window", "", "toolbar", "The toolbar", Rectangle { x: 216.0, y: 0.0, width: 984.0, height: 48.0 });
        g.put(1, "window", "", "sidebar", "The sidebar", Rectangle { x: 0.0, y: 0.0, width: 216.0, height: 800.0 });
        g.put(1, "window", "", "folder", "The folder", Rectangle { x: 216.0, y: 48.0, width: 984.0, height: 752.0 });
        g.put(3, "window", "toolbar", "new", "New", Rectangle { x: 226.0, y: 8.0, width: 70.0, height: 32.0 });
        g.put(3, "window", "toolbar", "sort", "Sort", Rectangle { x: 306.0, y: 8.0, width: 70.0, height: 32.0 });
        g.put(3, "window", "toolbar", "view", "View", Rectangle { x: 386.0, y: 8.0, width: 70.0, height: 32.0 });
        drop(g);
        d
    }

    #[test]
    fn a_block_dropped_on_a_bar_lands_where_its_lit_line_is() {
        let mut d = editing();
        let _ = d.studio(SMsg::GrabTile("act:sort-downloads".into(), "Sort my Downloads".into()));
        let _ = d.studio(SMsg::Move(330.0, 10.0));
        let _ = d.studio(SMsg::Move(384.0, 24.0));
        match d.st.as_ref().and_then(|s| s.drag.as_ref()).and_then(|x| x.target.clone()) {
            Some(Target::Bar { part, after, say, line, .. }) => {
                assert_eq!((part, after.as_str()), ("toolbar", "sort"));
                assert_eq!(say, "Drop: toolbar, after sort");
                assert!((line.x + 1.5 - 381.0).abs() < 0.01, "between Sort and View: {line:?}");
            }
            t => panic!("not on the bar: {t:?}"),
        }
        let _ = d.studio(SMsg::Release);
        let a = &d.st.as_ref().unwrap().s.draft.page("window").unwrap().adds[0];
        assert_eq!((a.block.as_str(), a.into.as_str(), a.after.as_str()), ("act:sort-downloads", "toolbar", "sort"));
        assert_eq!(d.st.as_ref().unwrap().writes, 0, "nothing written until Keep this");
        assert!(!crate::describe::kept_file("files").exists());
    }

    fn at(d: &Describe, id: &str) -> R {
        d.studio_page("window").unwrap().part(id).unwrap().at.unwrap().resolve(1200.0, 800.0)
    }

    #[test]
    fn a_pane_dropped_goes_beside_a_part_and_an_edge_follows_the_pointer() {
        let mut d = editing();
        let _ = d.studio(SMsg::GrabTile("pane:preview".into(), "Preview".into()));
        let _ = d.studio(SMsg::Move(1300.0, 400.0));
        let _ = d.studio(SMsg::Move(1150.0, 413.0));
        let Some(Target::Dock { at: to, say, .. }) = d.st.as_ref().unwrap().drag.as_ref().unwrap().target.clone() else { panic!("beside the folder") };
        assert_eq!(say, "Drop: right of folder");
        let _ = d.studio(SMsg::Release);
        assert!((at(&d, "folder").right() - to.x).abs() < 1.0, "the folder made room: nothing lies under the pane");
        let _ = d.studio(SMsg::Undo);
        // the sidebar's edge dragged from where it was taken hold of, lined up with the toolbar's Sort
        let _ = d.studio(SMsg::GrabEdge(Sel::Part("window", "sidebar"), Side::Right, None, 218.0, 400.0));
        let _ = d.studio(SMsg::Move(305.0, 400.0));
        assert_eq!(at(&d, "sidebar").w, 306.0, "lined up with Sort's left edge (306), not the grid's 304");
        assert_eq!((at(&d, "folder").x, at(&d, "toolbar").x), (306.0, 306.0), "what's against it makes room");
        assert_eq!(d.st.as_ref().unwrap().drag.as_ref().unwrap().guide.as_ref().unwrap().note, "Sidebar: 306 px · lined up with Sort");
        let _ = d.studio(SMsg::Release);
        assert_eq!(d.st.as_ref().unwrap().s.undo.len(), 1, "one drag, one step");
        let _ = d.studio(SMsg::Undo);
        assert!(d.studio_page("window").and_then(|p| p.part("sidebar")).and_then(|p| p.at).is_none(), "as it was");
    }

    // The owner, Dec 22: a left edge dragged left used to make the part grow to the right.
    #[test]
    fn a_left_edge_goes_the_way_its_dragged() {
        let mut d = editing();
        let _ = d.studio(SMsg::GrabEdge(Sel::Part("window", "folder"), Side::Left, None, 216.0, 400.0));
        let _ = d.studio(SMsg::Move(120.0, 400.0));
        let _ = d.studio(SMsg::Release);
        let f = at(&d, "folder");
        assert_eq!((f.x, f.right()), (120.0, 1200.0));
        assert_eq!(at(&d, "sidebar").w, 120.0);
    }

    #[test]
    fn a_part_moved_makes_the_others_make_room_and_cancel_keeps_nothing() {
        let mut d = editing();
        let _ = d.studio(SMsg::Press(Sel::Part("window", "sidebar"), 100.0, 400.0));
        let _ = d.studio(SMsg::Move(700.0, 430.0));
        let _ = d.studio(SMsg::Move(1150.0, 430.0));
        let _ = d.studio(SMsg::Release);
        assert_eq!((at(&d, "sidebar").x, at(&d, "sidebar").w), (984.0, 216.0), "on the right, as wide as it was");
        assert_eq!((at(&d, "folder").x, at(&d, "folder").w), (0.0, 984.0), "the folder took its place");
        // Esc while something's dragged puts it back
        let _ = d.studio(SMsg::Press(Sel::Part("window", "folder"), 500.0, 400.0));
        let _ = d.studio(SMsg::Move(1100.0, 430.0));
        let _ = d.studio(SMsg::Key(K::Esc));
        assert!(d.st.is_some() && at(&d, "folder").x == 0.0);
        // with Alt: anywhere, over the others
        let _ = d.studio(SMsg::Free(true));
        let _ = d.studio(SMsg::Press(Sel::Part("window", "sidebar"), 100.0, 400.0));
        let _ = d.studio(SMsg::Move(500.0, 400.0));
        let _ = d.studio(SMsg::Release);
        assert_eq!(at(&d, "sidebar").x, 400.0);
        let _ = d.studio(SMsg::Free(false));
        let n = d.st.as_ref().unwrap().s.undo.len();
        let _ = d.studio(SMsg::Set(Sel::Part("window", "folder"), F::Corners(14.0)));
        let _ = d.studio(SMsg::Set(Sel::Part("window", "folder"), F::Words("Downloads · {count}".into())));
        let _ = d.studio(SMsg::Set(Sel::Part("window", "folder"), F::Words("Downloads · {count} here".into())));
        assert_eq!(d.st.as_ref().unwrap().s.undo.len(), n + 2, "typing is one step");
        let _ = d.studio(SMsg::Cancel);
        assert!(d.st.is_none() && d.arr.is_none());
        assert!(d.studio_page("window").is_none(), "nothing kept");
        assert!(!crate::describe::kept_file("files").exists());
    }

    #[test]
    fn a_block_pressed_goes_where_it_fits_and_once() {
        let mut d = editing();
        for _ in 0..2 {
            let _ = d.studio(SMsg::GrabTile("pane:preview".into(), "Preview".into()));
            let _ = d.studio(SMsg::Release);
        }
        let _ = d.studio(SMsg::GrabTile("act:sort-downloads".into(), "Sort my Downloads".into()));
        let _ = d.studio(SMsg::Release);
        let adds = &d.studio_page("window").unwrap().adds;
        assert_eq!(adds.len(), 2, "one preview, however often it's pressed, and one button");
        assert_eq!((adds[1].into.as_str(), adds[1].after.as_str()), ("toolbar", "view"), "at the end of the bar");
    }

    #[test]
    fn taken_away_and_put_back() {
        let mut d = editing();
        let _ = d.studio(SMsg::TakeOut(Sel::Part("window", "sidebar")));
        assert!(d.studio_page("window").unwrap().part("sidebar").unwrap().hidden);
        let _ = d.studio(SMsg::BringBack(Sel::Part("window", "sidebar")));
        assert!(!d.studio_page("window").unwrap().part("sidebar").unwrap().hidden);
    }

    #[test]
    fn describe_it_moves_the_parts_right_there() {
        let mut d = editing();
        d.result = Some(json!({"ok": true, "kind": "app", "changes": ["the sidebar is on the right"], "layout": {"density": "roomy", "blocks": {"window": {
            "sidebar": {"x": 9, "y": 0, "w": 3, "h": 12}, "folder": {"x": 0, "y": 1, "w": 9, "h": 11}, "toolbar": {"x": 0, "y": 0, "w": 9, "h": 1}}}}}));
        d.studio_said();
        assert!(at(&d, "sidebar").x > 800.0, "{:?}", at(&d, "sidebar"));
        assert!(!sm::over(&["sidebar", "folder", "toolbar"].map(|x| at(&d, x))), "nothing over anything");
        assert_eq!(d.knob("density"), "roomy", "the rest is shown as it's tried");
        let _ = d.studio(SMsg::Undo);
        assert!(d.result.is_none() && d.studio_page("window").and_then(|p| p.part("sidebar")).and_then(|p| p.at).is_none(), "one Undo takes all of it back");
    }

    #[test]
    fn the_window_steps_back_and_nothing_covers_it() {
        for (w, h) in [(1920.0, 1040.0), (1200.0, 800.0), (1000.0, 700.0), (820.0, 600.0)] {
            let root = R::new(0.0, 0.0, w, h);
            for (blocks, panel) in [(true, false), (false, false), (true, true)] {
                let st = Stage::of(root, blocks, panel);
                let a = st.all();
                assert!(a.x >= 0.0 && a.y >= STAGE_TOP - 0.5 && a.y + a.height <= h - STAGE_FOOT + 0.5, "{w} x {h}: {a:?}");
                if !st.narrow && st.side > 0.0 {
                    assert!(a.x + a.width <= w - st.side - STAGE_EDGE + 0.5, "{w} x {h}: under what's beside it");
                }
                let (x, y) = st.back(a.x + a.width / 2.0, a.y + a.height / 2.0);
                assert!((x - w / 2.0).abs() < 0.5 && (y - h / 2.0).abs() < 0.5, "the pointer finds what's under it");
            }
        }
    }

    #[test]
    fn every_edge_can_be_taken_hold_of_along_all_of_it() {
        let r = Rectangle { x: 100.0, y: 100.0, width: 200.0, height: 300.0 };
        let g = grips_of(&Sel::Part("window", "sidebar"), r, [true, true, true, true], true);
        let hit = |x: f32, y: f32| g.iter().find(|q| q.at.contains(Point::new(x, y))).map(|q| (q.a, q.b));
        assert_eq!(hit(299.0, 130.0), Some((Side::Right, None)));
        assert_eq!(hit(299.0, 370.0), Some((Side::Right, None)));
        assert_eq!(hit(299.0, 399.0), Some((Side::Right, Some(Side::Bottom))), "a corner sizes both ways");
        assert_eq!(hit(101.0, 101.0), Some((Side::Left, Some(Side::Top))));
        assert_eq!(hit(200.0, 250.0), None, "its middle picks it up");
        assert!(grips_of(&Sel::Part("window", "sidebar"), r, [false; 4], true).is_empty(), "the window's own edges can't be dragged");
    }

    #[test]
    fn keep_this_asks_hearth_layout_once_with_the_change() {
        let mut d = editing();
        let _ = d.studio(SMsg::Set(Sel::Part("window", "toolbar"), F::Shadow("soft")));
        let grid = d.grid_pages();
        let c = d.st.as_ref().unwrap().s.keep_change(&grid).unwrap();
        assert_eq!(c["layout"]["studio"]["pages"]["window"]["parts"]["toolbar"]["style"]["shadow"], "soft");
        let cmd = d.keep_cmd_studio(&c);
        assert!(cmd.iter().any(|x| x == "app-keep") && cmd.last().unwrap().contains("\"shadow\":\"soft\""));
        let _ = d.studio(SMsg::Keep);
        assert_eq!(d.st.as_ref().unwrap().writes, 1);
        assert!(d.st.as_ref().unwrap().busy);
    }

    #[test]
    fn every_setting_applies_to_the_look() {
        let mut s = Style::default();
        for f in [F::WMode("fixed"), F::W("158".into()), F::H("30".into()), F::Around(0, "7".into()), F::Inside(12.0), F::Fill("#3B2A1D".into()), F::See(15.0), F::Blur(true), F::Corners(14.0), F::Edge("line"), F::EdgeColour("#ff7a2f".into()), F::EdgeW("1".into()), F::Shadow("soft"), F::Icon("down"), F::IconColour("#ff7a2f".into()), F::IconSize("16".into()), F::Words("Downloads · {count}".into()), F::Font("Inter"), F::FontSize("14".into()), F::Weight("medium"), F::Show("both"), F::Hover("lighter"), F::Pressed("darker"), F::Shows("count"), F::Source("count".into()), F::Does(0, "act:sort-downloads".into()), F::Does(1, "run:notify-send hi".into()), F::Layer("above"), F::Page("window".into()), F::Motion("pop"), F::Bounce(true)] {
            apply(&mut s, &f);
        }
        assert_eq!((s.wmode, s.w, s.h, s.around[0], s.inside, s.fill.as_str(), s.see, s.blur, s.corners), ("fixed", 158, 30, 7, Some(12), "#3b2a1d", 15, true, Some(14)));
        assert_eq!((s.edge, s.edge_colour.as_str(), s.edge_w, s.shadow, s.icon, s.icon_size, s.font, s.font_size, s.weight, s.show), ("line", "#ff7a2f", 1, "soft", "down", 16, "Inter", 14, "medium", "both"));
        assert_eq!((s.hover, s.pressed, s.shows, s.source.as_str(), s.layer, s.when, s.motion, s.bounce), ("lighter", "darker", "count", "count", "above", "pages", "pop", true));
        assert_eq!(s.does[1], "run:notify-send hi");
        assert!(Style::read(&s.to_json()).is_ok(), "everything set is kept the way hearth-layout checks it");
        let p = crate::theme::load();
        let pt = paint(&p, &s, Base::Part);
        assert!(pt.bg.map(|c| (c.a - 0.85).abs() < 0.2).unwrap_or(false) && pt.radius == 14.0 && pt.border.is_some() && pt.shadow.is_some() && pt.hover.is_some() && pt.pressed.is_some());
        apply(&mut s, &F::Fill("orange".into()));
        assert_eq!(s.fill, "#3b2a1d", "not a colour: left as it was");
    }

    #[test]
    fn a_part_menu_can_be_reordered() {
        let mut d = editing();
        let _ = d.studio(SMsg::MenuMove("part", 0, 1));
        let order = order_of(&d.st.as_ref().unwrap().s.draft, &PART_MENU);
        assert_eq!(order[0], "edit-layout");
        assert_eq!(order[1], "customize");
    }
}
