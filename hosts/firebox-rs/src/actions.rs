//! What a key, a mouse button, a menu item or a window rule can do: the actions of labwc-actions(5), read from rc.xml
//! and menu.xml. Written from that manual page. Running them is act.rs.

use crate::xml::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
    Up,
    Down,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
    Center,
}

impl Edge {
    pub fn parse(s: &str) -> Option<Edge> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "left" => Edge::Left,
            "right" => Edge::Right,
            "up" | "top" => Edge::Up,
            "down" | "bottom" => Edge::Down,
            "up-left" | "top-left" => Edge::UpLeft,
            "up-right" | "top-right" => Edge::UpRight,
            "down-left" | "bottom-left" => Edge::DownLeft,
            "down-right" | "bottom-right" => Edge::DownRight,
            "center" => Edge::Center,
            _ => return None,
        })
    }

    /// Two directions put together: left half, then up, is the top left quarter.
    pub fn with(self, other: Edge) -> Option<Edge> {
        use Edge::*;
        Some(match (self, other) {
            (Left, Up) | (Up, Left) => UpLeft,
            (Left, Down) | (Down, Left) => DownLeft,
            (Right, Up) | (Up, Right) => UpRight,
            (Right, Down) | (Down, Right) => DownRight,
            _ => return None,
        })
    }

    pub fn is_plain(self) -> bool {
        matches!(self, Edge::Left | Edge::Right | Edge::Up | Edge::Down)
    }
}

/// Along which axes a window fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Axes {
    pub horizontal: bool,
    pub vertical: bool,
}

impl Axes {
    pub const BOTH: Axes = Axes { horizontal: true, vertical: true };
    pub const NONE: Axes = Axes { horizontal: false, vertical: false };

    pub fn parse(s: &str) -> Option<Axes> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "both" => Axes::BOTH,
            "horizontal" => Axes { horizontal: true, vertical: false },
            "vertical" => Axes { horizontal: false, vertical: true },
            "none" => Axes::NONE,
            _ => return None,
        })
    }
    pub fn any(self) -> bool {
        self.horizontal || self.vertical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Decorations {
    #[default]
    Full,
    Border,
    None,
}

impl Decorations {
    pub fn parse(s: &str) -> Option<Decorations> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "full" => Decorations::Full,
            "border" => Decorations::Border,
            "none" => Decorations::None,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Policy {
    Center,
    Automatic,
    Cursor,
    #[default]
    Cascade,
}

impl Policy {
    pub fn parse(s: &str) -> Option<Policy> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "center" => Policy::Center,
            "automatic" => Policy::Automatic,
            "cursor" => Policy::Cursor,
            "cascade" => Policy::Cascade,
            _ => return None,
        })
    }
}

/// A desktop's "to".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskTarget {
    Current,
    Last,
    Left,
    Right,
    LeftOccupied,
    RightOccupied,
    /// 1-based
    Number(usize),
    Name(String),
}

impl DeskTarget {
    pub fn parse(s: &str) -> Option<DeskTarget> {
        let s = s.trim();
        Some(match s.to_ascii_lowercase().as_str() {
            "" => return None,
            "current" => DeskTarget::Current,
            "last" => DeskTarget::Last,
            "left" => DeskTarget::Left,
            "right" => DeskTarget::Right,
            "left-occupied" => DeskTarget::LeftOccupied,
            "right-occupied" => DeskTarget::RightOccupied,
            _ => match s.parse::<usize>() {
                Ok(n) if n >= 1 => DeskTarget::Number(n),
                _ => DeskTarget::Name(s.to_string()),
            },
        })
    }
}

/// Another screen: its name, or the next one in a direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenTarget {
    pub name: Option<String>,
    pub direction: Option<Edge>,
    pub wrap: bool,
}

/// Which windows Alt+Tab goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CycleOver {
    pub all_desktops: Option<bool>,
    /// None: every screen; Some(true): the pointer's, Some(false): the focused window's.
    pub output_of_pointer: Option<bool>,
    pub same_app: bool,
}

/// A place in pixels, "center", or a share of the screen; negative ones count from the far edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Center,
    Pixels(i32, bool),
    Percent(f64, bool),
}

impl Place {
    pub fn parse(s: &str) -> Option<Place> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("center") {
            return Some(Place::Center);
        }
        let far = s.starts_with('-');
        if let Some(p) = s.strip_suffix('%') {
            return p.trim().parse::<f64>().ok().map(|v| Place::Percent(v.abs(), far));
        }
        s.parse::<i32>().ok().map(|v| Place::Pixels(v.abs(), far))
    }
    /// From the left (or top) of something `room` long, for a thing `size` long.
    pub fn at(self, room: i32, size: i32) -> i32 {
        match self {
            Place::Center => (room - size) / 2,
            Place::Pixels(v, false) => v,
            Place::Pixels(v, true) => room - size - v,
            Place::Percent(p, false) => (room as f64 * p / 100.0) as i32,
            Place::Percent(p, true) => room - size - (room as f64 * p / 100.0) as i32,
        }
    }
}

/// An amount that can be a share of the window's own size ("10%").
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Amount {
    Pixels(i32),
    Percent(f64),
}

impl Amount {
    fn parse(s: &str) -> Option<Amount> {
        let s = s.trim();
        match s.strip_suffix('%') {
            Some(p) => p.trim().parse().ok().map(Amount::Percent),
            None => s.parse().ok().map(Amount::Pixels),
        }
    }
    pub fn of(self, whole: i32) -> i32 {
        match self {
            Amount::Pixels(v) => v,
            Amount::Percent(p) => (whole as f64 * p / 100.0).round() as i32,
        }
    }
}

/// One <query>: every condition it names must be true.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    pub identifier: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub shaded: Option<bool>,
    pub maximized: Option<Axes>,
    pub iconified: Option<bool>,
    pub focused: Option<bool>,
    pub omnipresent: Option<bool>,
    pub desktop: Option<String>,
    /// "any" is Some(None)
    pub tiled: Option<Option<Edge>>,
    pub tiled_region: Option<String>,
    pub decoration: Option<Decorations>,
    pub monitor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Branches {
    pub queries: Vec<Query>,
    pub prompt: Option<String>,
    pub then: Vec<Action>,
    pub or_else: Vec<Action>,
    pub none: Vec<Action>,
}

/// On, off, or the other way round from now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    On,
    Off,
    Toggle,
}

impl Set {
    pub fn of(self, now: bool) -> bool {
        match self {
            Set::On => true,
            Set::Off => false,
            Set::Toggle => !now,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    Close,
    Kill,
    Debug,
    Execute(String),
    Exit,
    MoveToEdge { edge: Edge, snap_windows: bool },
    SnapToEdge { edge: Edge, combine: bool, toggle: bool },
    GrowToEdge(Edge),
    ShrinkToEdge(Edge),
    Cycle { forward: bool, at_once: bool, over: CycleOver },
    Reconfigure,
    ShowMenu { menu: String, at_cursor: bool, x: Option<Place>, y: Option<Place> },
    Maximize(Set, Axes),
    ToggleFullscreen,
    SetDecorations(Decorations, bool),
    ToggleDecorations,
    ToggleAlwaysOnTop,
    ToggleAlwaysOnBottom,
    ToggleOmnipresent,
    ToggleFloatingVideo,
    Focus,
    Unfocus,
    Iconify,
    Raise,
    Lower,
    Move,
    Resize(Option<Edge>),
    ResizeRelative { left: Amount, right: Amount, top: Amount, bottom: Amount },
    MoveTo { x: Option<Place>, y: Option<Place> },
    ResizeTo { width: Option<Amount>, height: Option<Amount> },
    MoveToCursor,
    MoveRelative { x: Amount, y: Amount },
    SendToDesktop { to: DeskTarget, follow: bool, wrap: bool },
    GoToDesktop { to: DeskTarget, wrap: bool, toggle: bool },
    SnapToRegion { region: String, toggle: bool },
    UnSnap,
    ToggleKeybinds,
    FocusOutput(ScreenTarget),
    MoveToOutput(ScreenTarget),
    FitToOutput,
    If(Branches),
    ForEach(Branches),
    VirtualOutputAdd(Option<String>),
    VirtualOutputRemove(Option<String>),
    AutoPlace(Policy),
    ToggleTearing,
    Shade(Set),
    ScrollWheelEmulation(Set),
    TabletMouseEmulation(Set),
    ToggleMagnify,
    ZoomIn,
    ZoomOut,
    ToggleShowDesktop,
    WarpCursor { to_window: bool, x: Place, y: Place },
    HideCursor,
    DebugToggleKeyStateIndicator,
    /// Firebox's own: another console (Ctrl+Alt+F1..F12), always there.
    VtSwitch(i32),
}

/// The names Firebox knows, for the check that none of the manual's is missing.
pub const NAMES: [&str; 63] = [
    "None", "Close", "Kill", "Debug", "Execute", "Exit", "MoveToEdge", "ToggleSnapToEdge", "SnapToEdge", "GrowToEdge",
    "ShrinkToEdge", "NextWindow", "PreviousWindow", "NextWindowImmediate", "PreviousWindowImmediate", "Reconfigure",
    "ShowMenu", "ToggleMaximize", "Maximize", "UnMaximize", "ToggleFullscreen", "SetDecorations", "ToggleDecorations",
    "ToggleAlwaysOnTop", "ToggleAlwaysOnBottom", "ToggleOmnipresent", "ToggleFloatingVideo", "Focus", "Unfocus",
    "Iconify", "Raise", "Lower", "Move", "Resize", "ResizeRelative", "MoveTo", "ResizeTo", "MoveToCursor",
    "MoveRelative", "SendToDesktop", "GoToDesktop", "ToggleSnapToRegion", "SnapToRegion", "UnSnap", "ToggleKeybinds",
    "FocusOutput", "MoveToOutput", "FitToOutput", "If", "ForEach", "VirtualOutputAdd", "VirtualOutputRemove",
    "AutoPlace", "ToggleTearing", "Shade", "Unshade", "ToggleShade", "ToggleMagnify", "ZoomIn", "ZoomOut",
    "ToggleShowDesktop", "WarpCursor", "HideCursor",
];

fn screen(a: &Node) -> ScreenTarget {
    ScreenTarget {
        name: a.text("output").filter(|s| !s.is_empty()),
        direction: a.text("direction").and_then(|d| Edge::parse(&d)),
        wrap: a.yes("wrap", false),
    }
}

fn query(q: &Node) -> Query {
    Query {
        identifier: q.text("identifier"),
        title: q.text("title"),
        kind: q.text("type"),
        shaded: q.maybe("shaded"),
        maximized: q.text("maximized").and_then(|s| Axes::parse(&s)),
        iconified: q.maybe("iconified"),
        focused: q.maybe("focused"),
        omnipresent: q.maybe("omnipresent"),
        desktop: q.text("desktop"),
        tiled: q.text("tiled").and_then(|s| {
            if s.eq_ignore_ascii_case("any") {
                Some(None)
            } else {
                Edge::parse(&s).map(Some)
            }
        }),
        tiled_region: q.text("tiled_region"),
        decoration: q.text("decoration").and_then(|s| Decorations::parse(&s)),
        monitor: q.text("monitor"),
    }
}

fn branches(a: &Node, inside: bool, wrong: &mut Vec<String>) -> Branches {
    let mut list = |tag: &str| a.child(tag).map(|n| parse_all(n, true, wrong)).unwrap_or_default();
    let _ = inside;
    Branches {
        then: list("then"),
        or_else: list("else"),
        none: list("none"),
        queries: a.children("query").map(query).collect(),
        prompt: a.child("prompt").and_then(|p| p.text("message").or_else(|| p.own_text())),
    }
}

/// Every <action> directly in `node`. `inside`: in an If or ForEach, where another one isn't taken.
pub fn parse_all(node: &Node, inside: bool, wrong: &mut Vec<String>) -> Vec<Action> {
    node.children("action").filter(|a| !a.kids.is_empty()).filter_map(|a| parse(a, inside, wrong)).collect()
}

pub fn parse(a: &Node, inside: bool, wrong: &mut Vec<String>) -> Option<Action> {
    let Some(name) = a.text("name") else {
        wrong.push("an action without a name".into());
        return None;
    };
    let edge = |wrong: &mut Vec<String>| {
        let e = a.text("direction").and_then(|d| Edge::parse(&d));
        if e.is_none() {
            wrong.push(format!("{name}: direction {:?}", a.text("direction").unwrap_or_default()));
        }
        e
    };
    let axes = || a.text("direction").and_then(|d| Axes::parse(&d)).filter(|x| x.any()).unwrap_or(Axes::BOTH);
    let number = |k: &str| a.text(k).and_then(|v| Amount::parse(&v));
    let zero = Amount::Pixels(0);
    let place = |k: &str| a.text(k).and_then(|v| Place::parse(&v));
    let to = |wrong: &mut Vec<String>| {
        let t = a.text("to").and_then(|t| DeskTarget::parse(&t));
        if t.is_none() {
            wrong.push(format!("{name}: no desktop to go to"));
        }
        t
    };
    let over = || CycleOver {
        all_desktops: a.text("workspace").map(|w| w.eq_ignore_ascii_case("all")),
        output_of_pointer: match a.text("output").map(|o| o.to_ascii_lowercase()).as_deref() {
            Some("cursor") => Some(true),
            Some("focused") => Some(false),
            _ => None,
        },
        same_app: a.text("identifier").is_some_and(|i| i.eq_ignore_ascii_case("current")),
    };
    let cycle = |forward, at_once| Action::Cycle { forward, at_once, over: over() };
    Some(match name.to_ascii_lowercase().as_str() {
        "none" => Action::None,
        "close" => Action::Close,
        "kill" => Action::Kill,
        "debug" => Action::Debug,
        "execute" => match a.text("command").or_else(|| a.text("execute")) {
            Some(c) => Action::Execute(c),
            None => {
                wrong.push("Execute without a command".into());
                return None;
            }
        },
        "exit" => Action::Exit,
        "movetoedge" => Action::MoveToEdge { edge: edge(wrong)?, snap_windows: a.yes("snapwindows", true) },
        "snaptoedge" => Action::SnapToEdge { edge: edge(wrong)?, combine: a.yes("combine", false), toggle: false },
        "togglesnaptoedge" => Action::SnapToEdge { edge: edge(wrong)?, combine: a.yes("combine", false), toggle: true },
        "growtoedge" => Action::GrowToEdge(edge(wrong)?),
        "shrinktoedge" => Action::ShrinkToEdge(edge(wrong)?),
        "nextwindow" => cycle(true, false),
        "previouswindow" => cycle(false, false),
        "nextwindowimmediate" => cycle(true, true),
        "previouswindowimmediate" => cycle(false, true),
        "reconfigure" => Action::Reconfigure,
        "showmenu" => {
            let at = a.child("position");
            let place = |k: &str| at.and_then(|p| p.text(k)).or_else(|| a.text(&format!("{k}.position"))).and_then(|v| Place::parse(&v));
            Action::ShowMenu {
                menu: a.text("menu").unwrap_or_default(),
                at_cursor: a.yes("atcursor", true),
                x: place("x"),
                y: place("y"),
            }
        }
        "togglemaximize" => Action::Maximize(Set::Toggle, axes()),
        "maximize" => Action::Maximize(Set::On, axes()),
        "unmaximize" => Action::Maximize(Set::Off, axes()),
        "togglefullscreen" => Action::ToggleFullscreen,
        "setdecorations" => Action::SetDecorations(
            a.text("decorations").and_then(|d| Decorations::parse(&d)).unwrap_or_default(),
            a.yes("forcessd", false),
        ),
        "toggledecorations" => Action::ToggleDecorations,
        "togglealwaysontop" => Action::ToggleAlwaysOnTop,
        "togglealwaysonbottom" => Action::ToggleAlwaysOnBottom,
        "toggleomnipresent" => Action::ToggleOmnipresent,
        "togglefloatingvideo" => Action::ToggleFloatingVideo,
        "focus" => Action::Focus,
        "unfocus" => Action::Unfocus,
        "iconify" => Action::Iconify,
        "raise" => Action::Raise,
        "lower" => Action::Lower,
        "move" => Action::Move,
        "resize" => Action::Resize(a.text("direction").and_then(|d| Edge::parse(&d))),
        "resizerelative" => Action::ResizeRelative {
            left: number("left").unwrap_or(zero),
            right: number("right").unwrap_or(zero),
            top: number("top").unwrap_or(zero),
            bottom: number("bottom").unwrap_or(zero),
        },
        "moveto" => Action::MoveTo { x: place("x"), y: place("y") },
        "resizeto" => Action::ResizeTo { width: number("width"), height: number("height") },
        "movetocursor" => Action::MoveToCursor,
        "moverelative" => Action::MoveRelative { x: number("x").unwrap_or(zero), y: number("y").unwrap_or(zero) },
        "sendtodesktop" => Action::SendToDesktop { to: to(wrong)?, follow: a.yes("follow", true), wrap: a.yes("wrap", true) },
        "gotodesktop" => Action::GoToDesktop { to: to(wrong)?, wrap: a.yes("wrap", true), toggle: a.yes("toggle", false) },
        n @ ("snaptoregion" | "togglesnaptoregion") => match a.text("region") {
            Some(region) => Action::SnapToRegion { region, toggle: n.starts_with("toggle") },
            None => {
                wrong.push(format!("{name} without a region"));
                return None;
            }
        },
        "unsnap" => Action::UnSnap,
        "togglekeybinds" => Action::ToggleKeybinds,
        "focusoutput" => Action::FocusOutput(screen(a)),
        "movetooutput" => Action::MoveToOutput(screen(a)),
        "fittooutput" => Action::FitToOutput,
        n @ ("if" | "foreach") => {
            // as labwc has it ("action 'If' cannot be a child action")
            if inside {
                wrong.push(format!("{name} can't be inside another If or ForEach"));
                return None;
            }
            let b = branches(a, true, wrong);
            if n == "if" {
                Action::If(b)
            } else {
                Action::ForEach(b)
            }
        }
        "virtualoutputadd" => Action::VirtualOutputAdd(a.text("output_name")),
        "virtualoutputremove" => Action::VirtualOutputRemove(a.text("output_name")),
        "autoplace" => Action::AutoPlace(a.text("policy").and_then(|p| Policy::parse(&p)).unwrap_or(Policy::Automatic)),
        "toggletearing" => Action::ToggleTearing,
        "shade" => Action::Shade(Set::On),
        "unshade" => Action::Shade(Set::Off),
        "toggleshade" => Action::Shade(Set::Toggle),
        "enablescrollwheelemulation" => Action::ScrollWheelEmulation(Set::On),
        "disablescrollwheelemulation" => Action::ScrollWheelEmulation(Set::Off),
        "togglescrollwheelemulation" => Action::ScrollWheelEmulation(Set::Toggle),
        "enabletabletmouseemulation" => Action::TabletMouseEmulation(Set::On),
        "disabletabletmouseemulation" => Action::TabletMouseEmulation(Set::Off),
        "toggletabletmouseemulation" => Action::TabletMouseEmulation(Set::Toggle),
        "togglemagnify" => Action::ToggleMagnify,
        "zoomin" => Action::ZoomIn,
        "zoomout" => Action::ZoomOut,
        "toggleshowdesktop" => Action::ToggleShowDesktop,
        "warpcursor" => Action::WarpCursor {
            to_window: a.text("to").is_some_and(|t| t.eq_ignore_ascii_case("window")),
            x: place("x").unwrap_or(Place::Center),
            y: place("y").unwrap_or(Place::Center),
        },
        "hidecursor" => Action::HideCursor,
        "debugtogglekeystateindicator" => Action::DebugToggleKeyStateIndicator,
        _ => {
            wrong.push(format!("no action is called {name}"));
            return None;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(xml: &str) -> (Option<Action>, Vec<String>) {
        let mut wrong = Vec::new();
        let n = crate::xml::read(xml).unwrap();
        (parse(&n, false, &mut wrong), wrong)
    }

    #[test]
    fn every_action_in_the_manual_is_known() {
        for n in NAMES {
            let (a, wrong) = one(&format!("<action name=\"{n}\" direction=\"left\" to=\"1\" region=\"x\" command=\"y\"/>"));
            assert!(a.is_some(), "{n}: {wrong:?}");
        }
        assert!(one("<action name=\"Nonsense\"/>").0.is_none());
    }

    #[test]
    fn attributes_and_elements_are_the_same() {
        let want = Some(Action::Execute("foot -T 'x'".into()));
        assert_eq!(one("<action name=\"Execute\" command=\"foot -T 'x'\"/>").0, want);
        assert_eq!(one("<action><name>Execute</name><command>foot -T 'x'</command></action>").0, want);
    }

    #[test]
    fn mantels_super_down() {
        let (a, wrong) = one(
            "<action name=\"If\"><query tiled=\"left\"/><query tiled_region=\"top-left\"/><query maximized=\"both\"/>
             <else><action name=\"Iconify\"/></else></action>",
        );
        assert!(wrong.is_empty());
        let Some(Action::If(b)) = a else { panic!() };
        assert_eq!(b.queries.len(), 3);
        assert_eq!(b.queries[0].tiled, Some(Some(Edge::Left)));
        assert_eq!(b.queries[1].tiled_region.as_deref(), Some("top-left"));
        assert_eq!(b.queries[2].maximized, Some(Axes::BOTH));
        assert_eq!(b.or_else, vec![Action::Iconify]);
        assert!(b.then.is_empty());
    }

    #[test]
    fn an_if_inside_an_if_is_refused() {
        let (a, wrong) = one("<action name=\"If\"><then><action name=\"If\"/><action name=\"Close\"/></then></action>");
        let Some(Action::If(b)) = a else { panic!() };
        assert_eq!(b.then, vec![Action::Close]);
        assert_eq!(wrong.len(), 1);
    }

    #[test]
    fn places() {
        assert_eq!(Place::parse("-0").unwrap().at(1000, 200), 800);
        assert_eq!(Place::parse("10%").unwrap().at(1000, 200), 100);
        assert_eq!(Place::parse("-10%").unwrap().at(1000, 200), 700);
        assert_eq!(Place::parse("center").unwrap().at(1000, 200), 400);
        assert_eq!(Edge::Left.with(Edge::Up), Some(Edge::UpLeft));
        assert_eq!(Edge::Left.with(Edge::Right), None);
    }
}
