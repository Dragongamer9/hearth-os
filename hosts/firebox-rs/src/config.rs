//! rc.xml, all of it: every setting in labwc-config(5), with that page's defaults. Read only, and read again on SIGHUP;
//! a file that can't be read leaves the settings from before. Written from the manual page.

use smithay::input::keyboard::Keysym;

use crate::{
    actions::{self, Action, Axes, Edge, Policy, Query, Set},
    keybinds::{parse_key, Mods},
    xml::Node,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFullscreen {
    No,
    Yes,
    Fullscreen,
    FullscreenForced,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    pub name: String,
    pub size: i32,
    pub weight: String,
    pub slant: String,
}

impl Default for Font {
    fn default() -> Self {
        Font { name: "sans".into(), size: 10, weight: "normal".into(), slant: "normal".into() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TitleButton {
    Icon,
    Menu,
    Iconify,
    Max,
    Close,
    Shade,
    Desk,
}

impl TitleButton {
    fn parse(s: &str) -> Option<TitleButton> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "icon" => TitleButton::Icon,
            "menu" => TitleButton::Menu,
            "iconify" => TitleButton::Iconify,
            "max" => TitleButton::Max,
            "close" => TitleButton::Close,
            "shade" => TitleButton::Shade,
            "desk" => TitleButton::Desk,
            _ => return None,
        })
    }
}

/// "icon:iconify,max,close": left of the colon, right of it.
pub fn title_layout(s: &str) -> Option<(Vec<TitleButton>, Vec<TitleButton>)> {
    let (l, r) = s.split_once(':')?;
    let side = |s: &str| s.split(',').filter_map(TitleButton::parse).collect::<Vec<_>>();
    Some((side(l), side(r)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    /// Shares of the free part of the screen, in percent.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Margin {
    pub output: Option<String>,
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

/// Where on a window or the desktop the pointer is (a <context>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Context {
    TitleBar,
    Title,
    Button(TitleButton),
    Border,
    Top,
    Bottom,
    Left,
    Right,
    TLCorner,
    TRCorner,
    BLCorner,
    BRCorner,
    Client,
    Frame,
    Root,
    All,
}

impl Context {
    pub fn parse(s: &str) -> Option<Context> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "titlebar" => Context::TitleBar,
            "title" => Context::Title,
            "icon" => Context::Button(TitleButton::Icon),
            "windowmenu" => Context::Button(TitleButton::Menu),
            "iconify" => Context::Button(TitleButton::Iconify),
            "maximize" => Context::Button(TitleButton::Max),
            "shade" => Context::Button(TitleButton::Shade),
            "alldesktops" => Context::Button(TitleButton::Desk),
            "close" => Context::Button(TitleButton::Close),
            "border" => Context::Border,
            "top" => Context::Top,
            "bottom" => Context::Bottom,
            "left" => Context::Left,
            "right" => Context::Right,
            "tlcorner" => Context::TLCorner,
            "trcorner" => Context::TRCorner,
            "blcorner" => Context::BLCorner,
            "brcorner" => Context::BRCorner,
            "client" => Context::Client,
            "frame" => Context::Frame,
            "root" | "desktop" => Context::Root,
            "all" => Context::All,
            _ => return None,
        })
    }

    /// Whether a binding for `self` works with the pointer on `at` (a title button is on the title bar, which is on the
    /// frame).
    pub fn holds(self, at: Context) -> bool {
        use Context::*;
        let edge = matches!(at, Top | Bottom | Left | Right | TLCorner | TRCorner | BLCorner | BRCorner);
        match self {
            All => true,
            Frame => at != Root,
            Border => edge,
            Top => matches!(at, Top | TLCorner | TRCorner),
            Bottom => matches!(at, Bottom | BLCorner | BRCorner),
            Left => matches!(at, Left | TLCorner | BLCorner),
            Right => matches!(at, Right | TRCorner | BRCorner),
            TitleBar => matches!(at, TitleBar | Title | Button(_)),
            c => c == at,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseWhen {
    Press,
    Release,
    Click,
    DoubleClick,
    Drag,
    Scroll,
}

/// Mouse buttons by their Linux number; scrolling has directions instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseWhat {
    Button(u32),
    Scroll(Edge),
}

pub fn mouse_button(s: &str) -> Option<u32> {
    Some(match s.to_ascii_lowercase().as_str() {
        "left" => 0x110,
        "right" => 0x111,
        "middle" => 0x112,
        "side" => 0x113,
        "extra" => 0x114,
        "forward" => 0x115,
        "back" => 0x116,
        "task" => 0x117,
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MouseBind {
    pub context: Context,
    pub what: MouseWhat,
    pub when: MouseWhen,
    pub mods: Mods,
    pub override_inhibition: bool,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyBind {
    pub mods: Mods,
    pub key: Keysym,
    pub on_release: bool,
    pub allow_when_locked: bool,
    pub override_inhibition: bool,
    pub layout_dependent: bool,
    pub actions: Vec<Action>,
}

/// A window rule's yes, no or default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindowRule {
    pub identifier: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub sandbox_engine: Option<String>,
    pub sandbox_app: Option<String>,
    pub match_once: bool,
    pub actions: Vec<Action>,
    /// None: this rule doesn't say. Some(None): "default".
    pub server_decoration: Option<Option<bool>>,
    pub skip_taskbar: Option<Option<bool>>,
    pub skip_switcher: Option<Option<bool>>,
    pub ignore_focus_request: Option<Option<bool>>,
    pub ignore_configure_request: Option<Option<bool>>,
    pub allow_always_on_top: Option<Option<bool>>,
    pub fixed_position: Option<Option<bool>>,
    pub client_icon: Option<Option<bool>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Curve {
    pub step: f64,
    pub points: Vec<f64>,
}

/// One <libinput><device>.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputDevice {
    /// touch, touchpad, non-touch, default, or a device's own name
    pub category: String,
    pub natural_scroll: Option<bool>,
    pub left_handed: Option<bool>,
    pub pointer_speed: Option<f64>,
    pub accel_profile: Option<String>,
    pub motion_curve: Option<Curve>,
    pub scroll_curve: Option<Curve>,
    pub fallback_curve: Option<Curve>,
    pub tap: Option<bool>,
    pub tap_button_map: Option<String>,
    pub tap_and_drag: Option<bool>,
    pub drag_lock: Option<String>,
    pub three_finger_drag: Option<String>,
    pub middle_emulation: Option<bool>,
    pub disable_while_typing: Option<bool>,
    pub click_method: Option<String>,
    pub clickfinger_button_map: Option<String>,
    pub scroll_method: Option<String>,
    pub scroll_button: Option<u32>,
    pub send_events: Option<String>,
    pub calibration: Option<[f32; 6]>,
    pub rotation_angle: Option<u32>,
    pub scroll_factor: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TouchDevice {
    pub name: Option<String>,
    pub output: Option<String>,
    pub mouse_emulation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tablet {
    pub output: Option<String>,
    pub rotate: i32,
    pub mouse_emulation: bool,
    /// left, top, width, height in millimetres (0: the rest)
    pub area: [f64; 4],
    pub map: Vec<(String, u32)>,
    pub relative: bool,
    pub sensitivity: f64,
    pub min_pressure: f64,
    pub max_pressure: f64,
}

impl Default for Tablet {
    fn default() -> Self {
        Tablet {
            output: None,
            rotate: 0,
            mouse_emulation: false,
            area: [0.0; 4],
            map: vec![("tip".into(), 0x110), ("stylus".into(), 0x111), ("stylus2".into(), 0x112), ("stylus3".into(), 0x113)],
            relative: false,
            sensitivity: 1.0,
            min_pressure: 0.0,
            max_pressure: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Always {
    Never,
    Always,
    Nonpixel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Switcher {
    pub show: bool,
    pub thumbnails: bool,
    /// None: every screen; Some(true): the pointer's; Some(false): the focused window's
    pub on_pointer_screen: Option<bool>,
    pub label: String,
    pub preview: bool,
    pub outlines: bool,
    pub unshade: bool,
    pub by_age: bool,
    pub all_desktops: bool,
    /// content, custom format, width in percent
    pub fields: Vec<(String, String, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// What couldn't be understood, in words, for the log.
    pub wrong: Vec<String>,
    // <core>
    pub server_decorations: bool,
    pub gap: i32,
    pub adaptive_sync: OnFullscreen,
    pub allow_tearing: OnFullscreen,
    pub auto_enable_outputs: bool,
    pub hdr: bool,
    pub reuse_output_mode: bool,
    pub xwayland_persistence: bool,
    pub primary_selection: bool,
    pub prompt_command: Option<String>,
    pub error_command: Option<String>,
    // <placement>
    pub placement: Policy,
    pub cascade_offset: Option<(i32, i32)>,
    // <windowSwitcher>
    pub switcher: Switcher,
    // <resistance>
    pub screen_edge_strength: i32,
    pub window_edge_strength: i32,
    pub unsnap_threshold: i32,
    pub unmaximize_threshold: i32,
    // <focus>
    pub follow_mouse: bool,
    pub follow_mouse_needs_movement: bool,
    pub raise_on_focus: bool,
    pub raise_on_focus_delay: u64,
    // <snapping>
    pub snap_inner: i32,
    pub snap_outer: i32,
    pub snap_corner: i32,
    pub snap_overlay: bool,
    pub snap_overlay_above: bool,
    pub snap_delay_inner: u64,
    pub snap_delay_outer: u64,
    pub top_maximize: bool,
    pub notify_region: bool,
    pub notify_edge: bool,
    pub regions: Vec<Region>,
    // <desktops>
    pub desktops: Vec<String>,
    pub initial_desktop: usize,
    pub desktop_popup_ms: u64,
    // <theme>
    pub theme_name: Option<String>,
    pub icon_theme: Option<String>,
    pub fallback_icon: String,
    pub title_buttons: (Vec<TitleButton>, Vec<TitleButton>),
    pub show_title: bool,
    pub corner_radius: i32,
    pub keep_border: bool,
    pub maximized_titlebar: bool,
    pub shadows: bool,
    pub shadows_on_tiled: bool,
    pub font_active: Font,
    pub font_inactive: Font,
    pub font_menu_header: Font,
    pub font_menu_item: Font,
    pub font_osd: Font,
    pub margins: Vec<Margin>,
    // <resize>
    pub resize_popup: Always,
    pub resize_draws: bool,
    pub resize_corner: Option<i32>,
    pub resize_minimum_area: i32,
    // <keyboard>
    pub numlock: Option<bool>,
    pub layout_per_window: bool,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    pub keys: Vec<KeyBind>,
    // <mouse>
    pub double_click_ms: u64,
    pub mouse: Vec<MouseBind>,
    pub touch: Vec<TouchDevice>,
    pub tablet: Tablet,
    pub devices: Vec<InputDevice>,
    pub scroll_factor: f64,
    pub rules: Vec<WindowRule>,
    pub menu_ignore_release_ms: u64,
    pub menu_icons: bool,
    pub magnifier: Magnifier,
    /// None: every privileged protocol is there for apps that aren't sandboxed.
    pub privileged: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Magnifier {
    /// -1: the whole screen
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    pub increment: f64,
    pub filter: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            wrong: Vec::new(),
            server_decorations: true,
            gap: 0,
            adaptive_sync: OnFullscreen::No,
            allow_tearing: OnFullscreen::No,
            auto_enable_outputs: true,
            hdr: false,
            reuse_output_mode: false,
            xwayland_persistence: false,
            primary_selection: true,
            prompt_command: None,
            error_command: None,
            placement: Policy::Cascade,
            cascade_offset: None,
            switcher: Switcher {
                show: true,
                thumbnails: false,
                on_pointer_screen: None,
                label: "%T".into(),
                preview: true,
                outlines: true,
                unshade: true,
                by_age: false,
                all_desktops: false,
                fields: vec![
                    ("icon".into(), String::new(), 5.0),
                    ("desktop_entry_name".into(), String::new(), 30.0),
                    ("title".into(), String::new(), 65.0),
                ],
            },
            screen_edge_strength: 20,
            window_edge_strength: 20,
            unsnap_threshold: 20,
            unmaximize_threshold: 150,
            follow_mouse: false,
            follow_mouse_needs_movement: true,
            raise_on_focus: false,
            raise_on_focus_delay: 0,
            snap_inner: 10,
            snap_outer: 10,
            snap_corner: 50,
            snap_overlay: true,
            snap_overlay_above: false,
            snap_delay_inner: 500,
            snap_delay_outer: 500,
            top_maximize: true,
            notify_region: true,
            notify_edge: true,
            regions: Vec::new(),
            desktops: vec!["Default".into()],
            initial_desktop: 0,
            desktop_popup_ms: 1000,
            theme_name: None,
            icon_theme: None,
            fallback_icon: "labwc".into(),
            title_buttons: title_layout("icon:iconify,max,close").unwrap(),
            show_title: true,
            corner_radius: 8,
            keep_border: true,
            maximized_titlebar: true,
            shadows: false,
            shadows_on_tiled: false,
            font_active: Font::default(),
            font_inactive: Font::default(),
            font_menu_header: Font::default(),
            font_menu_item: Font::default(),
            font_osd: Font::default(),
            margins: Vec::new(),
            resize_popup: Always::Never,
            resize_draws: true,
            resize_corner: None,
            resize_minimum_area: 8,
            numlock: None,
            layout_per_window: false,
            repeat_rate: 25,
            repeat_delay: 600,
            keys: Vec::new(),
            double_click_ms: 500,
            mouse: Vec::new(),
            touch: Vec::new(),
            tablet: Tablet::default(),
            devices: Vec::new(),
            scroll_factor: 1.0,
            rules: Vec::new(),
            menu_ignore_release_ms: 250,
            menu_icons: true,
            magnifier: Magnifier { width: 400, height: 400, scale: 2.0, increment: 0.2, filter: true },
            privileged: None,
        }
    }
}

fn act(name: &str) -> Action {
    let mut none = Vec::new();
    let n = Node { name: "action".into(), text: String::new(), kids: vec![Node { name: "name".into(), text: name.into(), kids: vec![] }] };
    actions::parse(&n, false, &mut none).unwrap_or(Action::None)
}

/// The keys there are without a <keybind>, or with <default/>.
fn default_keys() -> Vec<KeyBind> {
    let snap = |edge| vec![Action::SnapToEdge { edge, combine: true, toggle: false }];
    let run = |c: &str| vec![Action::Execute(c.into())];
    [
        ("A-Tab", vec![act("NextWindow")]),
        ("A-S-Tab", vec![act("PreviousWindow")]),
        ("W-Return", run("lab-sensible-terminal")),
        ("A-F4", vec![Action::Close]),
        ("W-a", vec![Action::Maximize(Set::Toggle, Axes::BOTH)]),
        ("W-d", vec![Action::ToggleShowDesktop]),
        ("W-Left", snap(Edge::Left)),
        ("W-Right", snap(Edge::Right)),
        ("W-Up", snap(Edge::Up)),
        ("W-Down", snap(Edge::Down)),
        ("A-Space", vec![Action::ShowMenu { menu: "client-menu".into(), at_cursor: false, x: None, y: None }]),
        ("XF86AudioLowerVolume", run("pactl set-sink-volume @DEFAULT_SINK@ -5%")),
        ("XF86AudioRaiseVolume", run("pactl set-sink-volume @DEFAULT_SINK@ +5%")),
        ("XF86AudioMute", run("pactl set-sink-mute @DEFAULT_SINK@ toggle")),
        ("XF86MonBrightnessUp", run("brightnessctl set +10%")),
        ("XF86MonBrightnessDown", run("brightnessctl set 10%-")),
    ]
    .into_iter()
    .filter_map(|(k, actions)| {
        let (mods, key) = parse_key(k)?;
        Some(KeyBind {
            mods,
            key,
            on_release: false,
            allow_when_locked: false,
            override_inhibition: false,
            layout_dependent: false,
            actions,
        })
    })
    .collect()
}

/// The mouse without a <mousebind>, or with <default/>.
fn default_mouse() -> Vec<MouseBind> {
    use Context as C;
    use MouseWhen::*;
    let (l, r, m) = (MouseWhat::Button(0x110), MouseWhat::Button(0x111), MouseWhat::Button(0x112));
    let front = || vec![Action::Focus, Action::Raise];
    let menu = |menu: &str, at_cursor| vec![Action::ShowMenu { menu: menu.into(), at_cursor, x: None, y: None }];
    let sup = Mods { logo: true, ..Mods::default() };
    let none = Mods::default();
    let max = |h, v| vec![Action::Maximize(Set::Toggle, Axes { horizontal: h, vertical: v })];
    let b = |context, mods, what, when, actions| MouseBind { context, what, when, mods, override_inhibition: false, actions };
    let go = |to| vec![Action::GoToDesktop { to, wrap: true, toggle: false }];
    use actions::DeskTarget as D;
    vec![
        b(C::Frame, sup, l, Press, front()),
        b(C::Frame, sup, l, Drag, vec![Action::Move]),
        b(C::Frame, sup, r, Press, front()),
        b(C::Frame, sup, r, Drag, vec![Action::Resize(None)]),
        b(C::Border, none, l, Press, front()),
        b(C::Border, none, l, Drag, vec![Action::Resize(None)]),
        b(C::TitleBar, none, l, Press, front()),
        b(C::TitleBar, none, r, Click, front()),
        b(C::TitleBar, none, MouseWhat::Scroll(Edge::Up), Scroll, vec![Action::Shade(Set::Off), Action::Focus]),
        b(C::TitleBar, none, MouseWhat::Scroll(Edge::Down), Scroll, vec![Action::Unfocus, Action::Shade(Set::On)]),
        b(C::Title, none, l, Drag, vec![Action::Move]),
        b(C::Title, none, l, DoubleClick, max(true, true)),
        b(C::Title, none, r, Click, menu("client-menu", true)),
        b(C::Button(TitleButton::Max), none, l, Click, max(true, true)),
        b(C::Button(TitleButton::Max), none, r, Click, max(true, false)),
        b(C::Button(TitleButton::Max), none, m, Click, max(false, true)),
        b(C::Button(TitleButton::Menu), none, l, Click, menu("client-menu", false)),
        b(C::Button(TitleButton::Menu), none, r, Click, menu("client-menu", false)),
        b(C::Button(TitleButton::Icon), none, l, Click, menu("client-menu", false)),
        b(C::Button(TitleButton::Icon), none, r, Click, menu("client-menu", false)),
        b(C::Button(TitleButton::Shade), none, l, Click, vec![Action::Shade(Set::Toggle)]),
        b(C::Button(TitleButton::Desk), none, l, Click, vec![Action::ToggleOmnipresent]),
        b(C::Button(TitleButton::Iconify), none, l, Click, vec![Action::Iconify]),
        b(C::Button(TitleButton::Close), none, l, Click, vec![Action::Close]),
        b(C::Client, none, l, Press, front()),
        b(C::Client, none, m, Press, front()),
        b(C::Client, none, r, Press, front()),
        b(C::Root, none, l, Press, menu("root-menu", true)),
        b(C::Root, none, r, Press, menu("root-menu", true)),
        b(C::Root, none, m, Press, menu("root-menu", true)),
        b(C::Root, none, MouseWhat::Scroll(Edge::Up), Scroll, go(D::Left)),
        b(C::Root, none, MouseWhat::Scroll(Edge::Down), Scroll, go(D::Right)),
    ]
}

/// Only a None action: an earlier binding for the same thing is taken away.
fn is_nothing(a: &[Action]) -> bool {
    a.iter().all(|a| *a == Action::None)
}

pub fn add_key(keys: &mut Vec<KeyBind>, k: KeyBind) {
    // A key's press and its release are two bindings (push to talk); a later one for the same takes its place.
    keys.retain(|b| !(b.mods == k.mods && b.key == k.key && b.on_release == k.on_release));
    if !is_nothing(&k.actions) {
        keys.push(k);
    }
}

fn add_mouse(mouse: &mut Vec<MouseBind>, m: MouseBind) {
    mouse.retain(|b| !(b.context == m.context && b.what == m.what && b.when == m.when && b.mods == m.mods));
    // kept even when it does nothing: "None" on the title bar's wheel means nothing happens there
    mouse.push(m);
}

fn mods_and<'a>(s: &'a str) -> Option<(Mods, &'a str)> {
    let (mods, last) = match s.rsplit_once('-') {
        Some((m, l)) if !l.is_empty() => (m, l),
        _ => ("", s),
    };
    let mut out = Mods::default();
    for m in mods.split('-').filter(|m| !m.is_empty()) {
        if !out.add(m) {
            return None;
        }
    }
    Some((out, last))
}

fn rule_word(n: &Node, name: &str) -> Option<Option<bool>> {
    n.text(name).map(|t| crate::xml::yes_no(&t))
}

fn percent(n: &Node, name: &str) -> Option<f64> {
    n.text(name)?.strip_suffix('%')?.trim().parse().ok()
}

fn words(n: Option<&Node>, name: &str) -> Option<String> {
    n.and_then(|n| n.text(name)).filter(|t| !t.is_empty())
}

pub fn parse(text: &str) -> Result<Config, String> {
    let root = crate::xml::read(text)?;
    if root.name != "labwc_config" && root.name != "openbox_config" {
        return Err(format!("it starts with <{}>, not <labwc_config>", root.name));
    }
    let mut c = Config::default();
    let mut wrong = Vec::new();

    if let Some(n) = root.child("core") {
        if let Some(d) = n.text("decoration") {
            c.server_decorations = d != "client";
        }
        c.gap = n.number("gap").unwrap_or(c.gap);
        let on = |k: &str, d| match n.text(k).map(|t| t.to_ascii_lowercase()).as_deref() {
            Some("fullscreen") => OnFullscreen::Fullscreen,
            Some("fullscreenforced") => OnFullscreen::FullscreenForced,
            Some(t) => match crate::xml::yes_no(t) {
                Some(true) => OnFullscreen::Yes,
                Some(false) => OnFullscreen::No,
                None => d,
            },
            None => d,
        };
        c.adaptive_sync = on("adaptivesync", c.adaptive_sync);
        c.allow_tearing = on("allowtearing", c.allow_tearing);
        c.auto_enable_outputs = n.yes("autoenableoutputs", c.auto_enable_outputs);
        c.hdr = n.yes("hdr", c.hdr);
        c.reuse_output_mode = n.yes("reuseoutputmode", c.reuse_output_mode);
        c.xwayland_persistence = n.yes("xwaylandpersistence", c.xwayland_persistence);
        c.primary_selection = n.yes("primaryselection", c.primary_selection);
        c.prompt_command = words(Some(n), "promptcommand");
        c.error_command = words(Some(n), "errorcommand");
    }
    if let Some(n) = root.child("placement") {
        c.placement = n.text("policy").and_then(|p| Policy::parse(&p)).unwrap_or(c.placement);
        if let Some(o) = n.child("cascadeoffset") {
            c.cascade_offset = o.number("x").zip(o.number("y"));
        }
    }
    if let Some(n) = root.child("windowswitcher") {
        let s = &mut c.switcher;
        let osd = n.child("osd");
        let either = |k: &str| osd.and_then(|o| o.text(k)).or_else(|| n.text(k));
        s.show = either("show").and_then(|t| crate::xml::yes_no(&t)).unwrap_or(s.show);
        s.thumbnails = either("style").is_some_and(|t| t.eq_ignore_ascii_case("thumbnail"));
        s.on_pointer_screen = match either("output").map(|t| t.to_ascii_lowercase()).as_deref() {
            Some("cursor") => Some(true),
            Some("focused") => Some(false),
            _ => None,
        };
        s.label = osd.and_then(|o| o.text("thumbnaillabelformat")).unwrap_or(s.label.clone());
        s.preview = n.yes("preview", s.preview);
        s.outlines = n.yes("outlines", s.outlines);
        s.unshade = n.yes("unshade", s.unshade);
        s.by_age = n.text("order").is_some_and(|o| o.eq_ignore_ascii_case("age"));
        s.all_desktops = n.yes("allworkspaces", s.all_desktops);
        let fields: Vec<_> = n
            .child("fields")
            .map(|f| {
                f.children("field")
                    .filter_map(|f| {
                        Some((f.text("content")?.to_ascii_lowercase(), f.text("format").unwrap_or_default(), percent(f, "width")?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !fields.is_empty() {
            s.fields = fields;
        }
    }
    if let Some(n) = root.child("resistance") {
        c.screen_edge_strength = n.number("screenedgestrength").unwrap_or(c.screen_edge_strength);
        c.window_edge_strength = n.number("windowedgestrength").unwrap_or(c.window_edge_strength);
        c.unsnap_threshold = n.number("unsnapthreshold").unwrap_or(c.unsnap_threshold);
        c.unmaximize_threshold = n.number("unmaximizethreshold").unwrap_or(c.unmaximize_threshold);
    }
    if let Some(n) = root.child("focus") {
        c.follow_mouse = n.yes("followmouse", c.follow_mouse);
        c.follow_mouse_needs_movement = n.yes("followmouserequiresmovement", c.follow_mouse_needs_movement);
        c.raise_on_focus = n.yes("raiseonfocus", c.raise_on_focus);
        c.raise_on_focus_delay = n.number("raiseonfocusdelay").unwrap_or(0);
    }
    if let Some(n) = root.child("snapping") {
        if let Some(r) = n.child("range") {
            let one = r.own_text().and_then(|t| t.parse().ok());
            c.snap_inner = r.number("inner").or(one).unwrap_or(c.snap_inner);
            c.snap_outer = r.number("outer").or(one).unwrap_or(c.snap_outer);
        }
        c.snap_corner = n.number("cornerrange").unwrap_or(c.snap_corner);
        c.top_maximize = n.yes("topmaximize", c.top_maximize);
        if let Some(o) = n.child("overlay") {
            c.snap_overlay = o.yes("enabled", c.snap_overlay);
            c.snap_overlay_above = o.text("placement").is_some_and(|p| p.eq_ignore_ascii_case("above"));
            if let Some(d) = o.child("delay") {
                c.snap_delay_inner = d.number("inner").unwrap_or(c.snap_delay_inner);
                c.snap_delay_outer = d.number("outer").unwrap_or(c.snap_delay_outer);
            }
        }
        match n.text("notifyclient").map(|t| t.to_ascii_lowercase()).as_deref() {
            Some("region") => c.notify_edge = false,
            Some("edge") => c.notify_region = false,
            Some("never") => (c.notify_edge, c.notify_region) = (false, false),
            _ => {}
        }
    }
    for r in root.children("regions").flat_map(|r| r.children("region")) {
        match (r.text("name"), percent(r, "x"), percent(r, "y"), percent(r, "width"), percent(r, "height")) {
            (Some(name), Some(x), Some(y), Some(width), Some(height)) if width > 0.0 && height > 0.0 => {
                c.regions.retain(|o| o.name != name);
                c.regions.push(Region { name, x, y, width, height });
            }
            _ => wrong.push(format!("region {:?}: it needs a name and x, y, width and height in %", r.text("name").unwrap_or_default())),
        }
    }
    if let Some(n) = root.child("desktops") {
        let names: Vec<String> =
            n.child("names").map(|n| n.children("name").map(|n| n.text.clone()).collect()).unwrap_or_default();
        let number = n.number::<usize>("number").unwrap_or(1).max(names.len()).clamp(1, crate::wm::MAX_DESKTOPS);
        let prefix = words(Some(n), "prefix").unwrap_or_else(|| "Workspace".into());
        c.desktops = (0..number)
            .map(|i| names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("{prefix} {}", i + 1)))
            .collect();
        c.desktop_popup_ms = n.number("popuptime").unwrap_or(c.desktop_popup_ms);
        if let Some(first) = words(Some(n), "initial") {
            c.initial_desktop = c
                .desktops
                .iter()
                .position(|d| *d == first)
                .or_else(|| first.parse::<usize>().ok().filter(|i| (1..=number).contains(i)).map(|i| i - 1))
                .unwrap_or(0);
        }
    }
    if let Some(n) = root.child("theme") {
        c.theme_name = words(Some(n), "name");
        c.icon_theme = words(Some(n), "icon");
        c.fallback_icon = words(Some(n), "fallbackappicon").unwrap_or(c.fallback_icon);
        if let Some(t) = n.child("titlebar") {
            if let Some(l) = t.text("layout") {
                match title_layout(&l) {
                    Some(l) => c.title_buttons = l,
                    None => wrong.push(format!("titlebar layout {l:?}: it needs one ':'")),
                }
            }
            c.show_title = t.yes("showtitle", c.show_title);
        }
        c.corner_radius = n.number("cornerradius").unwrap_or(c.corner_radius);
        c.keep_border = n.yes("keepborder", c.keep_border);
        c.maximized_titlebar = !n.text("maximizeddecoration").is_some_and(|t| t.eq_ignore_ascii_case("none"));
        c.shadows = n.yes("dropshadows", c.shadows);
        c.shadows_on_tiled = n.yes("dropshadowsontiled", c.shadows_on_tiled);
        for f in n.children("font") {
            let place = f.text("place").map(|p| p.to_ascii_lowercase());
            let set = |font: &mut Font| {
                if let Some(v) = f.text("name") {
                    font.name = v;
                }
                if let Some(v) = f.number("size") {
                    font.size = v;
                }
                if let Some(v) = f.text("weight") {
                    font.weight = v.to_ascii_lowercase();
                }
                if let Some(v) = f.text("slant") {
                    font.slant = v.to_ascii_lowercase();
                }
            };
            match place.as_deref() {
                None => [
                    &mut c.font_active,
                    &mut c.font_inactive,
                    &mut c.font_menu_header,
                    &mut c.font_menu_item,
                    &mut c.font_osd,
                ]
                .into_iter()
                .for_each(set),
                Some("activewindow") => set(&mut c.font_active),
                Some("inactivewindow") => set(&mut c.font_inactive),
                Some("menuheader") => set(&mut c.font_menu_header),
                Some("menuitem") => set(&mut c.font_menu_item),
                Some("onscreendisplay") => set(&mut c.font_osd),
                Some(p) => wrong.push(format!("font place {p:?}")),
            }
        }
    }
    for m in root.children("margin") {
        let side = |k: &str| m.number::<i32>(k).unwrap_or(0).max(0);
        c.margins.push(Margin {
            output: m.text("output"),
            top: side("top"),
            bottom: side("bottom"),
            left: side("left"),
            right: side("right"),
        });
    }
    if let Some(n) = root.child("resize") {
        c.resize_popup = match n.text("popupshow").map(|t| t.to_ascii_lowercase()).as_deref() {
            Some("always") => Always::Always,
            Some("nonpixel") => Always::Nonpixel,
            _ => Always::Never,
        };
        c.resize_draws = n.yes("drawcontents", c.resize_draws);
        c.resize_corner = n.number("cornerrange");
        c.resize_minimum_area = n.number("minimumarea").unwrap_or(c.resize_minimum_area);
    }

    // <keyboard>
    let keyboards: Vec<&Node> = root.children("keyboard").collect();
    let mut any_key = false;
    for n in &keyboards {
        c.numlock = n.maybe("numlock").or(c.numlock);
        c.layout_per_window = n.text("layoutscope").map(|t| t.eq_ignore_ascii_case("window")).unwrap_or(c.layout_per_window);
        c.repeat_rate = n.number("repeatrate").filter(|r| (0..=1000).contains(r)).unwrap_or(c.repeat_rate);
        c.repeat_delay = n.number("repeatdelay").filter(|d| (0..=10000).contains(d)).unwrap_or(c.repeat_delay);
        // in the order they're written: <default/> then the changes to it
        for k in &n.kids {
            match k.name.as_str() {
                "default" => default_keys().into_iter().for_each(|d| add_key(&mut c.keys, d)),
                "keybind" => {
                    any_key = true;
                    let spec = k.text("key").unwrap_or_default();
                    let Some((mods, key)) = parse_key(&spec) else {
                        wrong.push(format!("key {spec:?}"));
                        continue;
                    };
                    let actions = actions::parse_all(k, false, &mut wrong);
                    let bind = KeyBind {
                        mods,
                        key,
                        on_release: k.yes("onrelease", false),
                        allow_when_locked: k.yes("allowwhenlocked", false),
                        override_inhibition: k.yes("overrideinhibition", false),
                        layout_dependent: k.yes("layoutdependent", false),
                        actions,
                    };
                    add_key(&mut c.keys, bind);
                }
                _ => {}
            }
        }
    }
    if !any_key && c.keys.is_empty() {
        c.keys = default_keys();
    }

    // <mouse>
    let mut any_mouse = false;
    for n in root.children("mouse") {
        c.double_click_ms = n.number("doubleclicktime").filter(|t| *t > 0).unwrap_or(c.double_click_ms);
        c.scroll_factor = n.number("scrollfactor").unwrap_or(c.scroll_factor);
        for k in &n.kids {
            match k.name.as_str() {
                "default" => default_mouse().into_iter().for_each(|d| add_mouse(&mut c.mouse, d)),
                "context" => {
                    let name = k.text("name").unwrap_or_default();
                    let Some(context) = Context::parse(&name) else {
                        wrong.push(format!("mouse context {name:?}"));
                        continue;
                    };
                    for b in k.children("mousebind") {
                        any_mouse = true;
                        match mouse_bind(b, context, &mut wrong) {
                            Some(b) => add_mouse(&mut c.mouse, b),
                            None => wrong.push(format!("mousebind in {name}: button {:?}, action {:?}", b.text("button"), mouse_when(b))),
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if !any_mouse && c.mouse.is_empty() {
        c.mouse = default_mouse();
    }

    for t in root.children("touch") {
        c.touch.push(TouchDevice {
            name: words(Some(t), "devicename"),
            output: words(Some(t), "maptooutput"),
            mouse_emulation: t.yes("mouseemulation", false),
        });
    }
    if let Some(t) = root.child("tablet") {
        c.tablet.output = words(Some(t), "maptooutput");
        c.tablet.rotate = t.number("rotate").filter(|r| [0, 90, 180, 270].contains(r)).unwrap_or(0);
        c.tablet.mouse_emulation = t.yes("mouseemulation", false);
        if let Some(a) = t.child("area") {
            for (i, k) in ["left", "top", "width", "height"].iter().enumerate() {
                c.tablet.area[i] = a.number::<f64>(k).unwrap_or(0.0).max(0.0);
            }
        }
        for m in t.children("map") {
            if let (Some(b), Some(to)) = (m.text("button"), m.text("to").and_then(|t| mouse_button(&t))) {
                let b = b.to_ascii_lowercase();
                c.tablet.map.retain(|(o, _)| *o != b);
                c.tablet.map.push((b, to));
            }
        }
    }
    if let Some(t) = root.child("tablettool") {
        c.tablet.relative = t.text("motion").is_some_and(|m| m.eq_ignore_ascii_case("relative"));
        c.tablet.sensitivity = t.number("relativemotionsensitivity").unwrap_or(1.0);
        c.tablet.min_pressure = t.number::<f64>("minpressure").unwrap_or(0.0).clamp(0.0, 1.0);
        c.tablet.max_pressure = t.number::<f64>("maxpressure").unwrap_or(1.0).clamp(0.0, 1.0);
    }
    for d in root.children("libinput").flat_map(|l| l.children("device")) {
        let dev = input_device(d);
        c.devices.retain(|o| !o.category.eq_ignore_ascii_case(&dev.category));
        c.devices.push(dev);
    }
    for r in root.children("windowrules").flat_map(|r| r.children("windowrule")) {
        c.rules.push(WindowRule {
            identifier: r.text("identifier"),
            title: r.text("title"),
            kind: r.text("type"),
            sandbox_engine: r.text("sandboxengine"),
            sandbox_app: r.text("sandboxappid"),
            match_once: r.yes("matchonce", false),
            actions: actions::parse_all(r, false, &mut wrong),
            server_decoration: rule_word(r, "serverdecoration"),
            skip_taskbar: rule_word(r, "skiptaskbar"),
            skip_switcher: rule_word(r, "skipwindowswitcher"),
            ignore_focus_request: rule_word(r, "ignorefocusrequest"),
            ignore_configure_request: rule_word(r, "ignoreconfigurerequest"),
            allow_always_on_top: rule_word(r, "allowalwaysontop"),
            fixed_position: rule_word(r, "fixedposition"),
            client_icon: r.text("iconpriority").map(|t| Some(t.eq_ignore_ascii_case("client"))),
        });
    }
    if let Some(m) = root.child("menu") {
        c.menu_ignore_release_ms = m.number("ignorebuttonreleaseperiod").unwrap_or(c.menu_ignore_release_ms);
        c.menu_icons = m.yes("showicons", c.menu_icons);
    }
    if let Some(m) = root.child("magnifier") {
        let g = &mut c.magnifier;
        g.width = m.number("width").unwrap_or(g.width);
        g.height = m.number("height").unwrap_or(g.height);
        g.scale = m.number::<f64>("initscale").unwrap_or(g.scale).max(1.0);
        g.increment = m.number::<f64>("increment").unwrap_or(g.increment).max(0.0);
        g.filter = m.yes("usefilter", g.filter);
    }
    if let Some(p) = root.child("privilegedinterfaces") {
        c.privileged = Some(p.children("allow").map(|a| a.text.clone()).collect());
    }
    wrong.sort();
    wrong.dedup();
    c.wrong = wrong;
    Ok(c)
}

/// When a <mousebind> is meant: its "action" attribute. The <action>s inside it have the same name; those have words of
/// their own inside them.
fn mouse_when(b: &Node) -> Option<String> {
    b.children("action").find(|a| a.kids.is_empty() && !a.text.is_empty()).map(|a| a.text.to_ascii_lowercase())
}

fn mouse_bind(b: &Node, context: Context, wrong: &mut Vec<String>) -> Option<MouseBind> {
    let when = match mouse_when(b)?.as_str() {
        "press" => MouseWhen::Press,
        "release" => MouseWhen::Release,
        "click" => MouseWhen::Click,
        "doubleclick" => MouseWhen::DoubleClick,
        "drag" => MouseWhen::Drag,
        "scroll" => MouseWhen::Scroll,
        _ => return None,
    };
    let (mods, what) = if when == MouseWhen::Scroll {
        let d = b.text("direction")?;
        let (m, d) = mods_and(&d)?;
        (m, MouseWhat::Scroll(Edge::parse(d).filter(|e| e.is_plain())?))
    } else {
        let d = b.text("button")?;
        let (m, d) = mods_and(&d)?;
        (m, MouseWhat::Button(mouse_button(d)?))
    };
    Some(MouseBind {
        context,
        what,
        when,
        mods,
        override_inhibition: b.yes("overrideinhibition", false),
        actions: actions::parse_all(b, false, wrong),
    })
}

fn input_device(d: &Node) -> InputDevice {
    let curve = |k: &str| {
        let n = d.child(k)?;
        let step = n.number::<f64>("step").filter(|s| s.is_finite() && *s > 0.0)?;
        let points: Option<Vec<f64>> = n.text("points")?.split_whitespace().map(|p| p.parse::<f64>().ok()).collect();
        let points = points.filter(|p| (2..=32).contains(&p.len()) && p.iter().all(|v| v.is_finite() && *v >= 0.0))?;
        Some(Curve { step, points })
    };
    let low = |k: &str| words(Some(d), k).map(|t| t.to_ascii_lowercase());
    InputDevice {
        category: words(Some(d), "category").unwrap_or_else(|| "default".into()),
        natural_scroll: d.maybe("naturalscroll"),
        left_handed: d.maybe("lefthanded"),
        pointer_speed: d.number::<f64>("pointerspeed").map(|s| s.clamp(-1.0, 1.0)),
        accel_profile: low("accelprofile"),
        motion_curve: curve("motioncurve"),
        scroll_curve: curve("scrollcurve"),
        fallback_curve: curve("fallbackcurve"),
        tap: d.maybe("tap"),
        tap_button_map: low("tapbuttonmap"),
        tap_and_drag: d.maybe("tapanddrag"),
        drag_lock: low("draglock"),
        three_finger_drag: low("threefingerdrag"),
        middle_emulation: d.maybe("middleemulation"),
        disable_while_typing: d.maybe("disablewhiletyping"),
        click_method: low("clickmethod"),
        clickfinger_button_map: low("clickfingerbuttonmap"),
        scroll_method: low("scrollmethod"),
        scroll_button: d.number("scrollbutton"),
        send_events: low("sendeventsmode"),
        calibration: d.text("calibrationmatrix").and_then(|t| {
            let v: Vec<f32> = t.split_whitespace().filter_map(|p| p.parse().ok()).collect();
            v.try_into().ok()
        }),
        rotation_angle: d.number("rotationangle"),
        scroll_factor: d.number("scrollfactor").unwrap_or(1.0),
    }
}

impl Config {
    /// The bind for these keys: with its own modifiers, by the key itself or by what it types.
    pub fn key(&self, mods: Mods, raw: Keysym, typed: Keysym, on_release: bool) -> Option<&KeyBind> {
        let same = |b: &&KeyBind| b.on_release == on_release && b.mods == mods;
        self.keys
            .iter()
            .filter(same)
            .find(|b| b.key == raw)
            .or_else(|| self.keys.iter().filter(same).find(|b| b.key == typed))
            .or_else(|| {
                // Shift+1 written as "exclam": the shift that made it doesn't count
                let less = Mods { shift: false, ..mods };
                (mods.shift && typed != raw)
                    .then(|| self.keys.iter().find(|b| b.on_release == on_release && b.mods == less && b.key == typed))
                    .flatten()
            })
    }

    /// Mantel's lock command (Super+L's), asked for again when the lock screen went away while locked (lock.rs).
    pub fn lock_command(&self) -> Option<String> {
        let logo = Mods { logo: true, ..Mods::default() };
        let from_rc = self.key(logo, Keysym::l, Keysym::l, false).and_then(|b| {
            b.actions.iter().find_map(|a| match a {
                Action::Execute(c) if c.contains("lock") => Some(c.clone()),
                _ => None,
            })
        });
        from_rc.or_else(|| Some("hearth-mantel-ipc call lock lock".to_string()))
    }

    /// The region called that, on this free part of a screen: left, top, right, bottom.
    pub fn region(&self, name: &str) -> Option<&Region> {
        self.regions.iter().find(|r| r.name.eq_ignore_ascii_case(name))
    }

    /// What the mouse does here: the bindings of every context the pointer is in, the closest one's first.
    pub fn mouse_for(&self, at: Context, what: MouseWhat, when: MouseWhen, mods: Mods) -> Option<&MouseBind> {
        let rank = |c: Context| match c {
            c if c == at => 0,
            Context::Top | Context::Bottom | Context::Left | Context::Right => 1,
            Context::Border | Context::TitleBar => 2,
            Context::Frame => 3,
            _ => 4,
        };
        self.mouse
            .iter()
            .filter(|b| b.what == what && b.when == when && b.mods == mods && b.context.holds(at))
            .min_by_key(|b| rank(b.context))
    }
}

/// labwc's matching: glob(7), capitals don't matter.
pub fn glob(pattern: &str, s: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let s: Vec<char> = s.to_lowercase().chars().collect();
    fn class(p: &[char], c: char) -> Option<(bool, usize)> {
        // p starts after '['
        let not = matches!(p.first(), Some('!') | Some('^'));
        let mut i = not as usize;
        let from = i;
        let mut hit = false;
        while let Some(&x) = p.get(i) {
            if x == ']' && i > from {
                return Some((hit != not, i + 1));
            }
            if p.get(i + 1) == Some(&'-') && p.get(i + 2).is_some_and(|e| *e != ']') {
                hit |= (x..=p[i + 2]).contains(&c);
                i += 3;
            } else {
                hit |= x == c;
                i += 1;
            }
        }
        None
    }
    fn go(p: &[char], s: &[char]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some('*') => (0..=s.len()).any(|i| go(&p[1..], &s[i..])),
            Some('?') => !s.is_empty() && go(&p[1..], &s[1..]),
            Some('\\') if p.len() > 1 => s.first() == Some(&p[1]) && go(&p[2..], &s[1..]),
            Some('[') => match s.first() {
                Some(&c) => match class(&p[1..], c) {
                    Some((hit, n)) => hit && go(&p[1 + n..], &s[1..]),
                    None => c == '[' && go(&p[1..], &s[1..]),
                },
                None => false,
            },
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    go(&p, &s)
}

/// What a rule or a query is asked about a window.
#[derive(Debug, Clone, Default)]
pub struct WindowFacts {
    pub app_id: String,
    pub title: String,
    pub kind: String,
    pub shaded: bool,
    pub maximized: Axes,
    pub iconified: bool,
    pub focused: bool,
    pub omnipresent: bool,
    /// 1-based
    pub desktop: usize,
    pub tiled: Option<Edge>,
    pub tiled_region: Option<String>,
    pub decoration: actions::Decorations,
    pub output: String,
    pub sandbox_engine: Option<String>,
    pub sandbox_app: Option<String>,
}

/// Where the person is, for a query's relative words.
#[derive(Debug, Clone, Default)]
pub struct Around {
    /// 1-based, for "current", "left"...: what each word means now (None: nowhere)
    pub desktops: Vec<String>,
    pub current: usize,
    pub last: usize,
    pub occupied: Vec<bool>,
    pub output: String,
    pub output_left: Option<String>,
    pub output_right: Option<String>,
}

impl Around {
    /// The desktop a "to" means from here (1-based). None: no such one, or past the end without wrapping.
    pub fn desktop(&self, to: &actions::DeskTarget, wrap: bool) -> Option<usize> {
        use actions::DeskTarget as D;
        let n = self.desktops.len();
        let step = |back: bool, occupied: bool| {
            let mut at = self.current;
            for _ in 0..n {
                at = match (back, at) {
                    (true, 1) if !wrap => return None,
                    (true, 1) => n,
                    (true, a) => a - 1,
                    (false, a) if a >= n && !wrap => return None,
                    (false, a) if a >= n => 1,
                    (false, a) => a + 1,
                };
                if !occupied || self.occupied.get(at - 1).copied().unwrap_or(false) {
                    return Some(at);
                }
            }
            None
        };
        match to {
            D::Current => Some(self.current),
            D::Last => Some(self.last).filter(|l| (1..=n).contains(l)),
            D::Left => step(true, false),
            D::Right => step(false, false),
            D::LeftOccupied => step(true, true),
            D::RightOccupied => step(false, true),
            D::Number(k) => Some(*k).filter(|k| *k <= n),
            D::Name(name) => self.desktops.iter().position(|d| d == name).map(|i| i + 1),
        }
    }
}

pub fn matches_query(q: &Query, w: &WindowFacts, here: &Around) -> bool {
    let is = |want: &Option<bool>, now: bool| want.map_or(true, |v| v == now);
    q.identifier.as_ref().map_or(true, |p| glob(p, &w.app_id))
        && q.title.as_ref().map_or(true, |p| glob(p, &w.title))
        && q.kind.as_ref().map_or(true, |k| k.eq_ignore_ascii_case(&w.kind))
        && is(&q.shaded, w.shaded)
        && q.maximized.map_or(true, |m| m == w.maximized)
        && is(&q.iconified, w.iconified)
        && is(&q.focused, w.focused)
        && is(&q.omnipresent, w.omnipresent)
        && q.desktop.as_ref().map_or(true, |d| {
            if d.eq_ignore_ascii_case("other") {
                w.desktop != here.current
            } else {
                actions::DeskTarget::parse(d).and_then(|t| here.desktop(&t, false)) == Some(w.desktop)
            }
        })
        && match q.tiled {
            None => true,
            Some(None) => w.tiled.is_some(),
            Some(e) => w.tiled == e,
        }
        && q.tiled_region.as_ref().map_or(true, |p| w.tiled_region.as_ref().is_some_and(|r| glob(p, r)))
        && q.decoration.map_or(true, |d| d == w.decoration)
        && q.monitor.as_ref().map_or(true, |m| match m.to_ascii_lowercase().as_str() {
            "current" => w.output == here.output,
            "left" => here.output_left.as_ref() == Some(&w.output),
            "right" => here.output_right.as_ref() == Some(&w.output),
            _ => *m == w.output,
        })
}

pub fn matches_rule(r: &WindowRule, w: &WindowFacts) -> bool {
    let has = |want: &Option<String>, now: &str| want.as_ref().map_or(true, |p| glob(p, now));
    let any = r.identifier.is_some()
        || r.title.is_some()
        || r.kind.is_some()
        || r.sandbox_engine.is_some()
        || r.sandbox_app.is_some();
    any && has(&r.identifier, &w.app_id)
        && has(&r.title, &w.title)
        && r.kind.as_ref().map_or(true, |k| k.eq_ignore_ascii_case(&w.kind))
        && has(&r.sandbox_engine, w.sandbox_engine.as_deref().unwrap_or(""))
        && has(&r.sandbox_app, w.sandbox_app.as_deref().unwrap_or(""))
}

/// The last rule that says something about a property wins; "default" is the same as not saying.
pub fn rule_says(rules: &[WindowRule], w: &WindowFacts, what: impl Fn(&WindowRule) -> Option<Option<bool>>) -> Option<bool> {
    rules.iter().rev().filter(|r| matches_rule(r, w)).find_map(what).flatten()
}

/// A region or half of the free part of a screen: (left, top, right, bottom), with the gap between windows and edges.
pub fn half(edge: Edge, x: i32, y: i32, w: i32, h: i32, gap: i32) -> (i32, i32, i32, i32) {
    // Each window keeps half a gap to the middle, and a whole one to the screen's edge.
    let (l, t, r, b) = (x + gap, y + gap, x + w - gap, y + h - gap);
    let (ml, mr) = (x + (w - gap) / 2, x + (w + gap) / 2);
    let (mt, mb) = (y + (h - gap) / 2, y + (h + gap) / 2);
    use Edge::*;
    match edge {
        Left => (l, t, ml, b),
        Right => (mr, t, r, b),
        Up => (l, t, r, mt),
        Down => (l, mb, r, b),
        UpLeft => (l, t, ml, mt),
        UpRight => (mr, t, r, mt),
        DownLeft => (l, mb, ml, b),
        DownRight => (mr, mb, r, b),
        Center => (l, t, r, b),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The very file Mantel starts today's Firebox with.
    const MANTEL: &str = include_str!("../tests/mantel-rc.xml");

    #[test]
    fn mantels_rc_xml_is_understood_whole() {
        let c = parse(MANTEL).unwrap();
        assert_eq!(c.wrong, Vec::<String>::new());
        assert_eq!((c.gap, c.corner_radius, c.shadows), (6, 10, true));
        assert_eq!((c.snap_inner, c.snap_outer, c.snap_corner, c.snap_delay_inner), (12, 12, 60, 300));
        assert_eq!(c.regions.len(), 12);
        assert_eq!(c.desktops, vec!["Desktop 1", "Desktop 2", "Desktop 3", "Desktop 4"]);
        assert_eq!(c.desktop_popup_ms, 700);
        assert!(c.switcher.thumbnails && c.switcher.show);
        assert_eq!((c.font_active.size, c.font_active.weight.as_str(), c.font_osd.size), (10, "bold", 11));
        assert_eq!(c.rules.len(), 3);
        let logo = Mods { logo: true, ..Mods::default() };
        assert_eq!(c.key(logo, Keysym::Left, Keysym::Left, false).unwrap().actions,
            vec![Action::SnapToEdge { edge: Edge::Left, combine: false, toggle: false }]);
        assert_eq!(c.key(logo, Keysym::Up, Keysym::Up, false).unwrap().actions.len(), 5);
        // Mantel's own Super+A is on top of labwc's
        assert!(matches!(&c.key(logo, Keysym::a, Keysym::a, false).unwrap().actions[0], Action::Execute(c) if c.contains("quick")));
        assert!(c.lock_command().unwrap().contains("call lock lock"));
        let alt = Mods { alt: true, ..Mods::default() };
        assert!(matches!(c.key(alt, Keysym::Tab, Keysym::Tab, false).unwrap().actions[0], Action::Cycle { forward: true, .. }));
        assert_eq!(c.key(alt, Keysym::F4, Keysym::F4, false).unwrap().actions, vec![Action::Close]);
        // the wheel on a title bar does nothing, and the right button on Maximize opens the snap layouts
        let wheel = c.mouse_for(Context::Title, MouseWhat::Scroll(Edge::Up), MouseWhen::Scroll, Mods::default()).unwrap();
        assert_eq!(wheel.actions, vec![Action::None]);
        let right = c.mouse_for(Context::Button(TitleButton::Max), MouseWhat::Button(0x111), MouseWhen::Click, Mods::default());
        assert_eq!(right.unwrap().actions.len(), 2);
    }

    #[test]
    fn a_broken_file_is_refused() {
        assert!(parse("<labwc_config><keyboard>").is_err());
        assert!(parse("<html/>").is_err());
        assert_eq!(parse("<labwc_config/>").unwrap().keys, default_keys());
    }

    #[test]
    fn press_and_release_are_two_bindings_and_none_clears() {
        let c = parse("<labwc_config><keyboard>
            <keybind key='F9'><action name='Execute' command='down'/></keybind>
            <keybind key='F9' onRelease='yes'><action name='Execute' command='up'/></keybind>
            <keybind key='F8'><action name='Close'/></keybind><keybind key='F8'><action name='None'/></keybind>
            </keyboard></labwc_config>").unwrap();
        assert_eq!(c.keys.len(), 2);
    }

    #[test]
    fn a_mouse_bindings_action_isnt_the_action_inside_it() {
        let c = parse("<labwc_config><mouse><context name='Title'>
            <mousebind button='W-Left' action='DoubleClick'><action name='Close'/><action name='Raise'/></mousebind>
            <mousebind><button>Right</button><action>Click</action><action name='Iconify'/></mousebind>
            </context></mouse></labwc_config>").unwrap();
        assert_eq!(c.wrong, Vec::<String>::new());
        assert_eq!((c.mouse[0].when, c.mouse[0].mods.logo, c.mouse[0].actions.len()), (MouseWhen::DoubleClick, true, 2));
        assert_eq!((c.mouse[1].when, c.mouse[1].actions.clone()), (MouseWhen::Click, vec![Action::Iconify]));
    }

    #[test]
    fn globs() {
        assert!(glob("org.hearth.*", "org.Hearth.Files"));
        assert!(glob("top-*", "top-left") && !glob("top-*", "bottom-left"));
        assert!(glob("[a-c]?z", "bxz") && !glob("[!a-c]?z", "bxz"));
        assert!(glob("Task Manager (always on top)", "Task Manager (always on top)"));
        assert!(!glob("pill", "hearth-capture-pill"));
    }

    #[test]
    fn super_up_and_down_make_one_change() {
        let c = parse(MANTEL).unwrap();
        let logo = Mods { logo: true, ..Mods::default() };
        let run = |key, w: &WindowFacts| -> Vec<Action> {
            let here = Around::default();
            c.key(logo, key, key, false).unwrap().actions.iter().flat_map(|a| match a {
                Action::If(b) => {
                    let hit = b.queries.is_empty() || b.queries.iter().any(|q| matches_query(q, w, &here));
                    if hit { b.then.clone() } else { b.or_else.clone() }
                }
                a => vec![a.clone()],
            }).collect()
        };
        let mut w = WindowFacts::default();
        assert_eq!(run(Keysym::Up, &w), vec![Action::Maximize(Set::On, Axes::BOTH)]);
        assert_eq!(run(Keysym::Down, &w), vec![Action::Iconify]);
        w.tiled = Some(Edge::Left);
        assert_eq!(run(Keysym::Up, &w), vec![Action::SnapToRegion { region: "top-left".into(), toggle: false }]);
        w = WindowFacts { maximized: Axes::BOTH, ..Default::default() };
        assert_eq!(run(Keysym::Down, &w), vec![Action::Maximize(Set::Off, Axes::BOTH)]);
    }

    #[test]
    fn desktops_from_here() {
        use actions::DeskTarget as D;
        let here = Around { desktops: ["A", "B", "C", "D"].map(String::from).to_vec(), current: 1, last: 3,
            occupied: vec![true, false, false, true], ..Default::default() };
        assert_eq!(here.desktop(&D::Left, false), None);
        assert_eq!(here.desktop(&D::Left, true), Some(4));
        assert_eq!(here.desktop(&D::Right, false), Some(2));
        assert_eq!(here.desktop(&D::RightOccupied, false), Some(4));
        assert_eq!(here.desktop(&D::Last, false), Some(3));
        assert_eq!(here.desktop(&D::Name("C".into()), false), Some(3));
        assert_eq!(here.desktop(&D::Number(5), false), None);
    }
}
