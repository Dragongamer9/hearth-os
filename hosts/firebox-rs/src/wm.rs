//! Hearth's window management on top of Anvil's: minimizing (Mantel's taskbar and Show desktop), activating, closing,
//! snapping to the screen's edges (dragging a window there, or Super+Left/Right/Up), Alt/Super+Tab, Mantel's
//! keyboard shortcuts from rc.xml, the taskbar list (foreign_toplevel.rs), the autostart, and a small status file
//! for tests and Hearth ($XDG_RUNTIME_DIR/firebox-rs.json: the screens, Mantel's layer surfaces and the
//! windows). After every round of client requests `hearth_tick` runs.

use std::{
    cell::{RefCell, RefMut},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use smithay::{
    desktop::{layer_map_for_output, space::SpaceElement, WindowSurface},
    output::Output,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::protocol::wl_output::WlOutput,
    },
    utils::{IsAlive, Logical, Point, Rectangle, Size, SERIAL_COUNTER},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};
use tracing::{info, warn};

use crate::{
    focus::KeyboardFocusTarget,
    actions::{Axes, CycleOver, Decorations, Edge, Policy},
    config::Config,
    foreign_toplevel::{ToplevelInfo, ToplevelRequest},
    layout,
    shell::{FullscreenSurface, WindowElement},
    state::{Backend, HearthState},
};

/// Each window's number for the taskbar (in its user data).
struct ToplevelId(u64);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// What Firebox knows about a window that the app doesn't.
#[derive(Debug, Clone, Default)]
pub struct WinData {
    /// Its virtual desktop, 1-based (None until it has been seen).
    pub desktop: Option<usize>,
    /// On every desktop.
    pub omnipresent: bool,
    /// Half or a quarter of the screen, or one of rc.xml's regions. Kept while it's maximized or full screen: it goes
    /// back there.
    pub tiled: Option<Edge>,
    pub region: Option<String>,
    pub max: Axes,
    /// Its own place and size (frame included), from before it was snapped, maximized or full screen.
    pub own: Option<Rectangle<i32, Logical>>,
    /// 1: above the others, -1: below them.
    pub level: i8,
    pub decorations: Decorations,
    /// ToggleKeybinds: the app gets every key.
    pub keys_off: bool,
    pub tearing: Option<bool>,
    /// Minimized by Show desktop, so it comes back with the others.
    pub by_show_desktop: bool,
    pub rules_done: bool,
}

/// A window's data. Hold it only as long as the line that asks: two at once would be a panic.
pub fn data(w: &WindowElement) -> RefMut<'_, WinData> {
    w.user_data().insert_if_missing(|| RefCell::new(WinData::default()));
    w.user_data().get::<RefCell<WinData>>().unwrap().borrow_mut()
}

pub fn desktop_of(w: &WindowElement) -> Option<usize> {
    data(w).desktop
}

fn set_desktop(w: &WindowElement, n: usize) {
    data(w).desktop = Some(n);
}

/// Firebox's virtual desktops: their names (from rc.xml's <desktops>, as labwc has them) and the one you're on.
/// Windows on the others are kept aside (unmapped, like minimized ones) until you go there.
#[derive(Debug, Clone, PartialEq)]
pub struct Workspaces {
    pub names: Vec<String>,
    /// 0-based.
    pub active: usize,
    /// The one before (1-based; 0: none yet).
    pub last: usize,
}

impl Workspaces {
    pub fn new(names: Vec<String>) -> Workspaces {
        let names = if names.is_empty() { vec!["Desktop 1".to_string()] } else { names.into_iter().take(MAX_DESKTOPS).collect() };
        Workspaces { names, active: 0, last: 0 }
    }
    /// A new desktop's name: "Desktop N" with the next free number.
    pub fn next_name(&self) -> String {
        let mut k = self.names.len() + 1;
        while self.names.iter().any(|x| x == &format!("Desktop {k}")) {
            k += 1;
        }
        format!("Desktop {k}")
    }
    /// Where a window on desktop `on` goes when desktop `removed` goes (1-based both).
    pub fn after_removal(on: usize, removed: usize) -> usize {
        if on > removed || (on == removed && on > 1) {
            on - 1
        } else {
            on
        }
    }
}

pub const MAX_DESKTOPS: usize = 20;

#[derive(Debug, Clone)]
pub struct Minimized {
    pub window: WindowElement,
    pub location: Point<i32, Logical>,
    pub output: Option<Output>,
}

pub fn window_id(w: &WindowElement) -> u64 {
    w.user_data()
        .insert_if_missing(|| ToplevelId(NEXT_ID.fetch_add(1, Ordering::Relaxed)));
    w.user_data().get::<ToplevelId>().map(|i| i.0).unwrap_or(0)
}

pub fn title_and_app_id(w: &WindowElement) -> (String, String) {
    match w.0.underlying_surface() {
        WindowSurface::Wayland(t) => with_states(t.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .map(|d| {
                    let d = d.lock().unwrap();
                    (d.title.clone().unwrap_or_default(), d.app_id.clone().unwrap_or_default())
                })
                .unwrap_or_default()
        }),
        #[cfg(feature = "xwayland")]
        WindowSurface::X11(x) => (x.title(), x.class()),
    }
}

pub fn is_maximized(w: &WindowElement) -> bool {
    match w.0.underlying_surface() {
        WindowSurface::Wayland(t) => t.current_state().states.contains(xdg_toplevel::State::Maximized),
        #[cfg(feature = "xwayland")]
        WindowSurface::X11(x) => x.is_maximized(),
    }
}

pub fn is_fullscreen(w: &WindowElement) -> bool {
    match w.0.underlying_surface() {
        WindowSurface::Wayland(t) => t.current_state().states.contains(xdg_toplevel::State::Fullscreen),
        #[cfg(feature = "xwayland")]
        WindowSurface::X11(x) => x.is_fullscreen(),
    }
}

/// An X11 window that isn't a real window (menus, tooltips: override-redirect) never goes on the taskbar.
fn is_taskbar_window(w: &WindowElement) -> bool {
    match w.0.underlying_surface() {
        WindowSurface::Wayland(_) => true,
        #[cfg(feature = "xwayland")]
        WindowSurface::X11(x) => !x.is_override_redirect(),
    }
}

/// "dialog" or "normal", as a query's or a rule's type says it.
pub fn kind(w: &WindowElement) -> &'static str {
    match w.0.underlying_surface() {
        WindowSurface::Wayland(t) => {
            use smithay::wayland::shell::xdg::SurfaceCachedState;
            let fixed = with_states(t.wl_surface(), |s| {
                let mut g = s.cached_state.get::<SurfaceCachedState>();
                let c = g.current();
                c.min_size.w > 0 && c.min_size.h > 0 && c.min_size == c.max_size
            });
            if t.parent().is_some() || fixed { "dialog" } else { "normal" }
        }
        #[cfg(feature = "xwayland")]
        WindowSurface::X11(x) => {
            use smithay::xwayland::xwm::WmWindowType as T;
            match x.window_type() {
                Some(T::Dialog) => "dialog",
                Some(T::DropdownMenu) => "dropdown_menu",
                Some(T::Menu) => "menu",
                Some(T::Notification) => "notification",
                Some(T::PopupMenu) => "popup_menu",
                Some(T::Splash) => "splash",
                Some(T::Toolbar) => "toolbar",
                Some(T::Tooltip) => "tooltip",
                Some(T::Utility) => "utility",
                _ => "normal",
            }
        }
    }
}

impl<B: Backend + 'static> HearthState<B> {
    /// The part of a screen windows get: without Mantel's bar and dock (their exclusive zones) and rc.xml's margins.
    pub fn work_area(&self, output: &Output) -> Rectangle<i32, Logical> {
        let geo = self.space.output_geometry(output).unwrap_or_default();
        let zone = layer_map_for_output(output).non_exclusive_zone();
        let free = Rectangle::new(geo.loc + zone.loc, zone.size);
        layout::without_margins(free, &output.name(), &self.config.margins)
    }

    /// Every window, on every desktop, minimized ones too.
    pub fn every_window(&self) -> Vec<WindowElement> {
        self.space
            .elements()
            .filter(|w| is_taskbar_window(w))
            .cloned()
            .chain(self.minimized.iter().chain(self.elsewhere.iter()).map(|m| m.window.clone()))
            .collect()
    }

    /// A window's place and size with its frame, also when it isn't on the screen right now.
    pub fn frame_of(&self, w: &WindowElement) -> Option<Rectangle<i32, Logical>> {
        self.space.element_geometry(w).or_else(|| {
            let m = self.minimized.iter().chain(self.elsewhere.iter()).find(|m| &m.window == w)?;
            Some(Rectangle::new(m.location, SpaceElement::geometry(w).size))
        })
    }

    pub fn area_for(&self, w: &WindowElement) -> Option<Rectangle<i32, Logical>> {
        self.output_for(w).map(|o| self.work_area(&o))
    }

    /// The other windows that can be seen now.
    pub fn other_frames(&self, w: &WindowElement) -> Vec<Rectangle<i32, Logical>> {
        self.space
            .elements()
            .filter(|o| *o != w && is_taskbar_window(o))
            .filter_map(|o| self.space.element_geometry(o))
            .collect()
    }

    pub fn output_for(&self, w: &WindowElement) -> Option<Output> {
        // The screen its middle is on; it can hang over onto another.
        let frame = self.space.element_geometry(w);
        let middle = frame.map(|g| Point::from((g.loc.x + g.size.w / 2, g.loc.y + g.size.h / 2)).to_f64());
        middle
            .and_then(|p| self.space.output_under(p).next().cloned())
            .or_else(|| self.space.outputs_for_element(w).first().cloned())
            .or_else(|| {
                let m = self.minimized.iter().chain(self.elsewhere.iter()).find(|m| &m.window == w)?;
                m.output.clone().filter(|o| self.space.outputs().any(|x| x == o))
            })
            .or_else(|| self.space.outputs().next().cloned())
    }

    pub fn focused_window(&self) -> Option<WindowElement> {
        let focus = self.seat.get_keyboard()?.current_focus()?;
        match focus {
            KeyboardFocusTarget::Window(win) => self.space.elements().find(|e| e.0 == win).cloned(),
            _ => None,
        }
    }

    fn find_window(&self, id: u64) -> Option<WindowElement> {
        self.space
            .elements()
            .find(|w| window_id(w) == id)
            .cloned()
            .or_else(|| self.minimized.iter().find(|m| window_id(&m.window) == id).map(|m| m.window.clone()))
            .or_else(|| self.elsewhere.iter().find(|m| window_id(&m.window) == id).map(|m| m.window.clone()))
    }

    pub fn window_by_id(&self, id: u64) -> Option<WindowElement> {
        self.find_window(id)
    }

    /// Every window as Mantel's taskbar sees it, in the order they opened.
    pub fn toplevel_infos(&self) -> Vec<ToplevelInfo> {
        let focused = self.focused_window();
        let mut out: Vec<ToplevelInfo> = self
            .space
            .elements()
            .filter(|w| w.alive() && is_taskbar_window(w))
            .map(|w| {
                let (title, app_id) = title_and_app_id(w);
                ToplevelInfo {
                    id: window_id(w),
                    title,
                    app_id,
                    maximized: is_maximized(w),
                    minimized: false,
                    activated: focused.as_ref() == Some(w),
                    fullscreen: is_fullscreen(w),
                    output: self.space.outputs_for_element(w).first().cloned(),
                }
            })
            .collect();
        out.extend(self.minimized.iter().filter(|m| m.window.alive()).map(|m| {
            let (title, app_id) = title_and_app_id(&m.window);
            ToplevelInfo {
                id: window_id(&m.window),
                title,
                app_id,
                maximized: is_maximized(&m.window),
                minimized: true,
                activated: false,
                fullscreen: false,
                output: m.output.clone(),
            }
        }));
        // Windows on the other desktops are still on the taskbar (as on labwc and KWin), neither minimized nor in front.
        out.extend(self.elsewhere.iter().filter(|m| m.window.alive()).map(|m| {
            let (title, app_id) = title_and_app_id(&m.window);
            ToplevelInfo {
                id: window_id(&m.window),
                title,
                app_id,
                maximized: is_maximized(&m.window),
                minimized: false,
                activated: false,
                fullscreen: is_fullscreen(&m.window),
                output: m.output.clone(),
            }
        }));
        out.sort_by_key(|i| i.id);
        out
    }

    // ---------------------------------------------------------------------------------------- virtual desktops

    /// Every window gets the desktop it opened on (the one you're on), once.
    fn desktop_sweep(&mut self) {
        let here = self.workspaces.active + 1;
        for w in self.space.elements().filter(|w| is_taskbar_window(w)) {
            if desktop_of(w).is_none() {
                set_desktop(w, here);
            }
        }
        for m in &self.minimized {
            if desktop_of(&m.window).is_none() {
                set_desktop(&m.window, here);
            }
        }
        self.elsewhere.retain(|m| m.window.alive());
    }

    /// Takes a window off the screen until its desktop is shown again.
    fn hide_on_other_desktop(&mut self, w: &WindowElement) {
        let Some(location) = self.space.element_location(w) else { return };
        let output = self.output_for(w);
        for o in self.space.outputs().cloned().collect::<Vec<_>>() {
            if let Some(fs) = o.user_data().get::<FullscreenSurface>() {
                if fs.peek().as_ref() == Some(w) {
                    fs.clear();
                    self.backend_data.reset_buffers(&o);
                }
            }
        }
        self.space.unmap_elem(w);
        w.set_activate(false);
        self.elsewhere.push(Minimized { window: w.clone(), location, output });
    }

    fn show_from_other_desktop(&mut self, w: &WindowElement) {
        let Some(pos) = self.elsewhere.iter().position(|m| &m.window == w) else { return };
        let m = self.elsewhere.remove(pos);
        m.window.0.on_commit();
        self.space.map_element(m.window.clone(), m.location, false);
        if is_fullscreen(&m.window) {
            if let Some(o) = m.output.clone().or_else(|| self.space.outputs().next().cloned()) {
                o.user_data().insert_if_missing(FullscreenSurface::default);
                o.user_data().get::<FullscreenSurface>().unwrap().set(m.window.clone());
                self.backend_data.reset_buffers(&o);
            }
        }
    }

    /// Goes to desktop `n` (1-based): its windows come back, the others step aside. False when there's no such one.
    pub fn go_desktop(&mut self, n: usize) -> bool {
        if n == 0 || n > self.workspaces.names.len() || self.lock.locked {
            return false;
        }
        self.desktop_sweep();
        if n == self.workspaces.active + 1 {
            return true;
        }
        let leaving: Vec<WindowElement> = self
            .space
            .elements()
            .filter(|w| is_taskbar_window(w) && desktop_of(w).is_some_and(|d| d != n) && !data(w).omnipresent)
            .cloned()
            .collect();
        for w in &leaving {
            self.hide_on_other_desktop(w);
        }
        let coming: Vec<WindowElement> = self
            .elsewhere
            .iter()
            .filter(|m| desktop_of(&m.window) == Some(n))
            .map(|m| m.window.clone())
            .collect();
        for w in &coming {
            self.show_from_other_desktop(w);
        }
        self.workspaces.last = self.workspaces.active + 1;
        self.workspaces.active = n - 1;
        info!(desktop = n, name = %self.workspaces.names[n - 1], away = leaving.len(), back = coming.len(), "desktop switched");
        self.focus_top_window();
        true
    }

    /// Puts a window on desktop `n` (1-based) without going there (unless `follow`).
    pub fn move_to_desktop(&mut self, w: &WindowElement, n: usize, follow: bool) -> bool {
        if n == 0 || n > self.workspaces.names.len() {
            return false;
        }
        self.desktop_sweep();
        set_desktop(w, n);
        let here = self.workspaces.active + 1;
        let mapped = self.space.elements().any(|e| e == w);
        if n != here && mapped {
            let was_focused = self.focused_window().as_ref() == Some(w);
            self.hide_on_other_desktop(w);
            if was_focused {
                self.focus_top_window();
            }
        } else if n == here {
            self.show_from_other_desktop(w);
        }
        if follow {
            self.go_desktop(n);
            self.activate_window(w);
        }
        true
    }

    pub fn add_desktop(&mut self, name: Option<String>) -> usize {
        if self.workspaces.names.len() >= MAX_DESKTOPS {
            return self.workspaces.names.len();
        }
        let name = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| self.workspaces.next_name());
        self.workspaces.names.push(name.chars().take(60).collect());
        info!(count = self.workspaces.names.len(), "desktop added");
        self.workspaces.names.len()
    }

    /// Removes desktop `n` (1-based); its windows go to the one before it. Never the last one.
    pub fn remove_desktop(&mut self, n: usize) -> bool {
        let count = self.workspaces.names.len();
        if count <= 1 || n == 0 || n > count {
            return false;
        }
        self.desktop_sweep();
        let all: Vec<WindowElement> = self
            .space
            .elements()
            .filter(|w| is_taskbar_window(w))
            .cloned()
            .chain(self.minimized.iter().map(|m| m.window.clone()))
            .chain(self.elsewhere.iter().map(|m| m.window.clone()))
            .collect();
        for w in &all {
            if let Some(d) = desktop_of(w) {
                set_desktop(w, Workspaces::after_removal(d, n));
            }
        }
        self.workspaces.names.remove(n - 1);
        let here = self.workspaces.active + 1;
        let new_here = Workspaces::after_removal(here, n);
        // Shown again from scratch: whatever is now on the desktop you're on comes back.
        self.workspaces.active = usize::MAX - 1;
        let target = new_here;
        let leaving: Vec<WindowElement> = self.space.elements().filter(|w| is_taskbar_window(w)).cloned().collect();
        for w in &leaving {
            if desktop_of(w) != Some(target) {
                self.hide_on_other_desktop(w);
            }
        }
        let coming: Vec<WindowElement> =
            self.elsewhere.iter().filter(|m| desktop_of(&m.window) == Some(target)).map(|m| m.window.clone()).collect();
        for w in &coming {
            self.show_from_other_desktop(w);
        }
        self.workspaces.active = target - 1;
        info!(removed = n, count = self.workspaces.names.len(), "desktop removed");
        self.focus_top_window();
        true
    }

    pub fn rename_desktop(&mut self, n: usize, name: &str) -> bool {
        let name: String = name.trim().chars().take(60).collect();
        match self.workspaces.names.get_mut(n.wrapping_sub(1)) {
            Some(slot) if !name.is_empty() => {
                *slot = name;
                true
            }
            _ => false,
        }
    }

    /// The desktops for Mantel: [{name, active}].
    pub fn desktops_json(&self) -> serde_json::Value {
        serde_json::Value::Array(
            self.workspaces
                .names
                .iter()
                .enumerate()
                .map(|(i, n)| serde_json::json!({ "name": n, "active": i == self.workspaces.active }))
                .collect(),
        )
    }

    /// A new window gets the keyboard once it shows something (its first picture).
    pub fn focus_new_window(&mut self, surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface) {
        struct FocusedOnce;
        let Some(w) = self.window_for_surface(surface) else { return };
        if w.user_data().get::<FocusedOnce>().is_some() || SpaceElement::bbox(&w).size.w <= 0 {
            return;
        }
        w.user_data().insert_if_missing(|| FocusedOnce);
        self.activate_window(&w);
    }

    /// Raises a window and gives it the keyboard (bringing it back first when it's minimized).
    pub fn activate_window(&mut self, w: &WindowElement) {
        // On another desktop: go there first (as KWin does when you click it on the taskbar).
        if self.elsewhere.iter().any(|m| &m.window == w) {
            if let Some(d) = desktop_of(w) {
                self.go_desktop(d);
            }
            self.show_from_other_desktop(w);
        }
        if let Some(d) = desktop_of(w).filter(|d| *d != self.workspaces.active + 1) {
            if self.minimized.iter().any(|m| &m.window == w) {
                self.go_desktop(d);
            }
        }
        if let Some(pos) = self.minimized.iter().position(|m| &m.window == w) {
            let m = self.minimized.remove(pos);
            m.window.0.on_commit();
            self.space.map_element(m.window.clone(), m.location, true);
        }
        self.raise_window(w);
        self.focus_window(w);
    }

    /// The keyboard to a window, without changing which is on top.
    pub fn focus_window(&mut self, w: &WindowElement) {
        for o in self.space.elements() {
            if o != w {
                o.set_activate(false);
            }
        }
        w.set_activate(true);
        if let Some(k) = self.seat.get_keyboard() {
            k.set_focus(self, Some(KeyboardFocusTarget::from(w.clone())), SERIAL_COUNTER.next_serial());
        }
    }

    pub fn raise_window(&mut self, w: &WindowElement) {
        self.space.raise_element(w, false);
        #[cfg(feature = "xwayland")]
        if let (Some(x), Some(xwm)) = (w.0.x11_surface(), self.xwm.as_mut()) {
            let _ = xwm.raise_window(x);
        }
    }

    /// Under the others (of its own level): everything else is raised past it, in the order it was.
    pub fn lower_window(&mut self, w: &WindowElement) {
        let others: Vec<WindowElement> = self.space.elements().filter(|o| *o != w).cloned().collect();
        for o in &others {
            self.space.raise_element(o, false);
        }
    }

    /// 1: always on top, -1: always below, 0: like the others. Smithay sorts by this number first.
    pub fn set_level(&mut self, w: &WindowElement, level: i8) {
        data(w).level = level;
        let shell = smithay::desktop::space::RenderZindex::Shell as i16;
        w.0.override_z_index((shell + level as i16) as u8);
        self.raise_window(w);
    }

    /// Puts a window somewhere without changing which is on top (Smithay's map_element raises it).
    fn put(&mut self, w: &WindowElement, at: Point<i32, Logical>) {
        if let Some(m) = self.minimized.iter_mut().chain(self.elsewhere.iter_mut()).find(|m| &m.window == w) {
            m.location = at;
            return;
        }
        let above: Vec<WindowElement> = self.space.elements().skip_while(|o| *o != w).skip(1).cloned().collect();
        self.space.map_element(w.clone(), at, false);
        for o in &above {
            self.space.raise_element(o, false);
        }
    }

    pub fn move_window(&mut self, w: &WindowElement, at: Point<i32, Logical>) {
        if is_fullscreen(w) || data(w).max == Axes::BOTH {
            return;
        }
        self.put(w, at);
        #[cfg(feature = "xwayland")]
        if w.is_x11() {
            if let Some(f) = self.frame_of(w) {
                self.set_frame(w, f);
            }
        }
    }

    /// A window's place and size, frame included, and the app is told what it is now.
    fn set_frame(&mut self, w: &WindowElement, f: Rectangle<i32, Logical>) {
        let e = w.extents();
        let inside = Size::from(((f.size.w - e.left - e.right).max(1), (f.size.h - e.top - e.bottom).max(1)));
        let (max, tiled, region) = {
            let d = data(w);
            (d.max, d.tiled, d.region.is_some())
        };
        match w.0.underlying_surface() {
            WindowSurface::Wayland(t) => {
                use xdg_toplevel::State as S;
                let sides = tiled_sides(tiled.filter(|_| self.config.notify_edge), region && self.config.notify_region);
                t.with_pending_state(|s| {
                    let mut set = |state, on: bool| if on { s.states.set(state) } else { s.states.unset(state) };
                    set(S::Maximized, max == Axes::BOTH);
                    let snapped = max == Axes::NONE;
                    for (state, on) in [S::TiledLeft, S::TiledRight, S::TiledTop, S::TiledBottom].into_iter().zip(sides) {
                        set(state, on && snapped);
                    }
                    s.size = Some(inside);
                });
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
            #[cfg(feature = "xwayland")]
            WindowSurface::X11(x) => {
                let _ = x.set_maximized(max == Axes::BOTH);
                let _ = x.configure(Rectangle::new(f.loc + Point::from((e.left, e.top)), inside));
            }
        }
        self.put(w, f.loc);
    }

    /// The person's own place and size for it: not snapped or maximized any more.
    pub fn set_own_frame(&mut self, w: &WindowElement, f: Rectangle<i32, Logical>) {
        {
            let mut d = data(w);
            (d.tiled, d.region, d.max, d.own) = (None, None, Axes::NONE, None);
        }
        self.set_frame(w, f);
    }

    /// Remembers a window's own place, unless it's somewhere it was put (then that's remembered already).
    fn remember_own(&mut self, w: &WindowElement) {
        let placed = {
            let d = data(w);
            d.max.any() || d.tiled.is_some() || d.region.is_some()
        };
        if !placed && !is_fullscreen(w) {
            let now = self.frame_of(w);
            data(w).own = now;
        }
    }

    /// Where a window belongs now, from what it is: maximized, snapped, or its own place. After any change to that, to
    /// the screen, or to the room Mantel's bar leaves.
    pub fn arrange_window(&mut self, w: &WindowElement) {
        if is_fullscreen(w) {
            return;
        }
        let Some(area) = self.area_for(w) else { return };
        let d = data(w).clone();
        let gap = self.config.gap;
        let base = match (&d.region, d.tiled) {
            (Some(name), _) => self.config.region(name).map(|r| layout::region(area, r, gap)),
            (None, Some(e)) => Some(layout::tile(area, e, gap)),
            _ => None,
        };
        let placed = base.is_some() || d.max.any();
        let Some(mut f) = base.or(d.own).or_else(|| self.frame_of(w)) else { return };
        if d.max.horizontal {
            (f.loc.x, f.size.w) = (area.loc.x, area.size.w);
        }
        if d.max.vertical {
            (f.loc.y, f.size.h) = (area.loc.y, area.size.h);
        }
        if !placed {
            data(w).own = None;
        }
        self.set_frame(w, f);
    }

    /// Fills the screen along these axes; none of them: back to where it was (its half, or its own place).
    pub fn maximize(&mut self, w: &WindowElement, axes: Axes) {
        if data(w).max == axes || is_fullscreen(w) {
            return;
        }
        self.remember_own(w);
        data(w).max = axes;
        self.arrange_window(w);
    }

    /// Half or a quarter of the screen. Its own place is remembered, and it goes back there when it's dragged away.
    pub fn snap_window(&mut self, w: &WindowElement, edge: Edge, output: Option<Output>) {
        self.snap(w, Some(edge), None, output)
    }

    /// One of rc.xml's regions. A name that isn't there does nothing (and says so).
    pub fn snap_to_region(&mut self, w: &WindowElement, name: &str, output: Option<Output>) {
        if self.config.region(name).is_none() {
            warn!(region = name, "rc.xml has no region called that");
            return;
        }
        self.snap(w, None, Some(name.to_string()), output)
    }

    fn snap(&mut self, w: &WindowElement, tiled: Option<Edge>, region: Option<String>, output: Option<Output>) {
        if is_fullscreen(w) {
            return;
        }
        self.remember_own(w);
        if let Some(o) = output.filter(|o| Some(o) != self.output_for(w).as_ref()) {
            let at = self.work_area(&o).loc;
            self.put(w, at);
        }
        {
            let mut d = data(w);
            (d.tiled, d.region, d.max) = (tiled, region, Axes::NONE);
        }
        self.arrange_window(w);
    }

    /// Not snapped any more: its own place again.
    pub fn untile(&mut self, w: &WindowElement) {
        let was = {
            let mut d = data(w);
            let was = d.tiled.take().is_some() | d.region.take().is_some();
            was
        };
        if was {
            self.arrange_window(w);
        }
    }

    pub fn grow(&mut self, w: &WindowElement, edge: Edge, grow: bool) {
        let (Some(f), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
        let gap = self.config.gap;
        let (mut l, mut t, mut r, mut b) = (f.loc.x, f.loc.y, f.loc.x + f.size.w, f.loc.y + f.size.h);
        if grow {
            let to = layout::to_edge(area, f, &self.other_frames(w), edge, gap);
            match edge {
                Edge::Left => l = to.x.min(l),
                Edge::Right => r = (to.x + f.size.w).max(r),
                Edge::Up => t = to.y.min(t),
                Edge::Down => b = (to.y + f.size.h).max(b),
                _ => return,
            }
        } else {
            // at most half of it
            match edge {
                Edge::Left => r -= f.size.w / 2,
                Edge::Right => l += f.size.w / 2,
                Edge::Up => b -= f.size.h / 2,
                Edge::Down => t += f.size.h / 2,
                _ => return,
            }
        }
        self.set_own_frame(w, Rectangle::new((l, t).into(), (r - l, b - t).into()));
    }

    pub fn place_by(&mut self, w: &WindowElement, policy: Policy) {
        let pointer = self.pointer.current_location();
        let on = self.space.output_under(pointer).next().cloned().or_else(|| self.output_for(w));
        let (Some(o), Some(size)) = (on, self.frame_of(w).map(|f| f.size)) else { return };
        let area = self.work_area(&o);
        let step = self.config.cascade_offset.unwrap_or_else(|| {
            let s = crate::shell::ssd::TITLE_HEIGHT + crate::shell::ssd::BORDER_WIDTH + 5;
            (s, s)
        });
        let others = self.other_frames(w);
        let at = match policy {
            Policy::Center => layout::centered(area, size),
            Policy::Cascade => layout::cascade(area, size, &others, step),
            Policy::Automatic => layout::least_overlap(area, size, &others, self.config.gap),
            Policy::Cursor => {
                let p = pointer.to_i32_round::<i32>();
                let hold = |v: i32, from: i32, room: i32, long: i32| v.min(from + room - long).max(from);
                Point::from((
                    hold(p.x - size.w / 2, area.loc.x, area.size.w, size.w),
                    hold(p.y - size.h / 2, area.loc.y, area.size.h, size.h),
                ))
            }
        };
        self.put(w, at);
        #[cfg(feature = "xwayland")]
        if w.is_x11() {
            self.set_frame(w, Rectangle::new(at, size));
        }
    }

    /// A new window's first picture: its place, then what rc.xml's window rules say about it. Once.
    pub fn window_opened(&mut self, w: &WindowElement) {
        if data(w).rules_done || SpaceElement::geometry(&w.0).size.w <= 0 {
            return;
        }
        data(w).rules_done = true;
        let facts = self.facts(w);
        let config = self.config.clone();
        let own = crate::firebox_conf::get().own_frames;
        if !own.is_empty() && facts.app_id == own {
            self.set_decorations(w, Decorations::None, true);
        }
        if let Some(on) = crate::config::rule_says(&config.rules, &facts, |r| r.server_decoration) {
            self.set_decorations(w, if on { Decorations::Full } else { Decorations::None }, true);
        }
        let busy = {
            let d = data(w);
            d.max.any() || d.tiled.is_some() || d.region.is_some()
        };
        if !busy && !is_fullscreen(w) {
            self.place_by(w, config.placement);
        }
        for rule in config.rules.iter().filter(|r| crate::config::matches_rule(r, &facts)) {
            for a in &rule.actions {
                self.run_action_on(a, Some(w));
            }
        }
    }

    pub fn set_decorations(&mut self, w: &WindowElement, d: Decorations, force: bool) {
        let own = !w.decoration_state().is_ssd;
        if own && !force && d != Decorations::None {
            return; // the app draws its own, and nobody insisted
        }
        let before = self.frame_of(w);
        data(w).decorations = d;
        if d != Decorations::None {
            w.set_ssd(true);
        }
        // the app keeps its size when it's its own; a snapped one keeps its place
        let placed = {
            let d = data(w);
            d.max.any() || d.tiled.is_some() || d.region.is_some()
        };
        if placed {
            self.arrange_window(w);
        } else if let Some(b) = before {
            self.put(w, b.loc);
        }
    }

    pub fn move_to_output(&mut self, w: &WindowElement, to: &Output) {
        if is_fullscreen(w) {
            return;
        }
        let (Some(from), Some(f)) = (self.area_for(w), self.frame_of(w)) else { return };
        let area = self.work_area(to);
        // the same place on the other screen, as far as it fits
        let at = |v: i32, a: i32, room: i32, b: i32, new: i32, long: i32| {
            let share = (v - a) as f64 / (room - long).max(1) as f64;
            b + (share.clamp(0.0, 1.0) * (new - long).max(0) as f64).round() as i32
        };
        let new = Point::from((
            at(f.loc.x, from.loc.x, from.size.w, area.loc.x, area.size.w, f.size.w),
            at(f.loc.y, from.loc.y, from.size.h, area.loc.y, area.size.h, f.size.h),
        ));
        self.put(w, new);
        let own = data(w).own.map(|o| Rectangle::new(area.loc + (o.loc - from.loc), o.size));
        data(w).own = own;
        self.arrange_window(w);
    }

    pub fn focus_output(&mut self, o: &Output) {
        let top = self
            .space
            .elements()
            .rev()
            .find(|w| is_taskbar_window(w) && self.output_for(w).as_ref() == Some(o))
            .cloned();
        if let Some(w) = top {
            self.activate_window(&w);
        }
    }

    /// Everything on this desktop away, then all of it back.
    pub fn toggle_show_desktop(&mut self) {
        let here = self.workspaces.active + 1;
        let away: Vec<WindowElement> = self
            .minimized
            .iter()
            .map(|m| m.window.clone())
            .filter(|w| desktop_of(w) == Some(here) && data(w).by_show_desktop)
            .collect();
        let shown: Vec<WindowElement> = self.space.elements().filter(|w| is_taskbar_window(w)).cloned().collect();
        if shown.is_empty() {
            for w in &away {
                data(w).by_show_desktop = false;
                self.activate_window(w);
            }
            return;
        }
        for w in away {
            data(&w).by_show_desktop = false; // something opened since: these stay minimized on their own
        }
        for w in &shown {
            self.minimize_window(w);
            data(w).by_show_desktop = true;
        }
    }

    /// The room Mantel's bar leaves, or a screen, changed: snapped and maximized windows follow.
    fn follow_the_room(&mut self) {
        let now: Vec<(String, Rectangle<i32, Logical>)> =
            self.space.outputs().map(|o| (o.name(), self.work_area(o))).collect();
        if now == self.rooms {
            return;
        }
        self.rooms = now;
        for w in self.every_window() {
            let placed = {
                let d = data(&w);
                d.max.any() || d.tiled.is_some() || d.region.is_some()
            };
            if placed {
                self.arrange_window(&w);
            }
        }
    }

    /// Mantel's launcher and menus take the keyboard while they're open; its shortcuts still work.
    pub fn focus_exclusive_layer(&mut self) {
        use smithay::wayland::shell::wlr_layer::{KeyboardInteractivity, Layer};
        let found = self.space.outputs().find_map(|o| {
            let map = layer_map_for_output(o);
            let l = map
                .layers()
                .rev()
                .find(|l| {
                    let s = l.cached_state();
                    s.keyboard_interactivity == KeyboardInteractivity::Exclusive
                        && matches!(s.layer, Layer::Top | Layer::Overlay)
                        && crate::game::layer_mapped(l)
                })
                .cloned();
            l
        });
        if let (Some(l), Some(k)) = (found, self.seat.get_keyboard()) {
            k.set_focus(self, Some(l.into()), SERIAL_COUNTER.next_serial());
        }
    }

    /// Whether the app in front gets every key: it asked to (a virtual machine), or ToggleKeybinds is on for it.
    pub fn shortcuts_inhibited(&self) -> bool {
        use smithay::wayland::keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitorSeat;
        let Some(w) = self.focused_window() else { return false };
        if data(&w).keys_off {
            return true;
        }
        w.wl_surface()
            .and_then(|s| self.seat.keyboard_shortcuts_inhibitor_for_surface(&s))
            .is_some_and(|i| i.is_active())
    }

    pub fn minimize_window(&mut self, w: &WindowElement) {
        let Some(location) = self.space.element_location(w) else { return };
        let output = self.output_for(w);
        let was_focused = self.focused_window().as_ref() == Some(w);
        self.space.unmap_elem(w);
        w.set_activate(false);
        self.minimized.push(Minimized { window: w.clone(), location, output });
        if was_focused {
            self.focus_top_window();
        }
    }

    /// The keyboard to the topmost window left (or nobody).
    pub fn focus_top_window(&mut self) {
        let top = self.space.elements().rev().find(|w| is_taskbar_window(w)).cloned();
        match top {
            Some(t) => self.activate_window(&t),
            None => {
                if let Some(k) = self.seat.get_keyboard() {
                    k.set_focus(self, None, SERIAL_COUNTER.next_serial());
                }
            }
        }
    }

    pub fn close_window(&mut self, w: &WindowElement) {
        match w.0.underlying_surface() {
            WindowSurface::Wayland(t) => t.send_close(),
            #[cfg(feature = "xwayland")]
            WindowSurface::X11(x) => {
                let _ = x.close();
            }
        }
    }

    pub fn set_maximized(&mut self, w: &WindowElement, on: bool) {
        self.maximize(w, if on { Axes::BOTH } else { Axes::NONE });
    }

    pub fn set_fullscreen(&mut self, w: &WindowElement, on: bool, output: Option<WlOutput>) {
        match w.0.underlying_surface() {
            WindowSurface::Wayland(t) => {
                use smithay::wayland::shell::xdg::XdgShellHandler;
                if on {
                    self.fullscreen_request(t.clone(), output)
                } else {
                    self.unfullscreen_request(t.clone())
                }
            }
            #[cfg(feature = "xwayland")]
            WindowSurface::X11(x) => {
                if let Some(id) = self.xwm.as_ref().map(|x| x.id()) {
                    use smithay::xwayland::XwmHandler;
                    if on {
                        self.fullscreen_request(id, x.clone())
                    } else {
                        self.unfullscreen_request(id, x.clone())
                    }
                }
            }
        }
    }

    /// Resized or pulled by hand: not snapped or maximized any more, the size it has now is its own.
    pub fn let_go(&mut self, w: &WindowElement) {
        let mut d = data(w);
        (d.tiled, d.region, d.max, d.own) = (None, None, Axes::NONE, None);
    }

    /// A window follows the pointer. A snapped or maximized one first has to be pulled a little, then it gets its own
    /// size back under the pointer.
    pub fn drag_window(&mut self, w: &WindowElement, from: Point<f64, Logical>, start: &mut Point<i32, Logical>, at: Point<f64, Logical>) {
        let pulled = at - from;
        let (placed, own) = {
            let d = data(w);
            (d.max.any() || d.tiled.is_some() || d.region.is_some(), d.own)
        };
        if placed {
            if pulled.x.hypot(pulled.y) < self.config.unsnap_threshold as f64 {
                return;
            }
            let Some(was) = self.frame_of(w) else { return };
            let size = own.map(|o| o.size).unwrap_or(was.size);
            let to = layout::under_pointer(at, was, size);
            *start = to - pulled.to_i32_round();
            return self.set_own_frame(w, Rectangle::new(to, size));
        }
        self.move_window(w, *start + pulled.to_i32_round());
    }

    /// Let go of a dragged window: at a screen's edge it snaps there; with a modifier held, into the region under it.
    pub fn drop_window(&mut self, w: &WindowElement, at: Point<f64, Logical>) {
        let Some(o) = self.space.output_under(at).next().cloned() else { return };
        let Some(screen) = self.space.output_geometry(&o) else { return };
        let mods = self.seat.get_keyboard().map(|k| k.modifier_state()).unwrap_or_default();
        if mods.logo || mods.ctrl || mods.alt || mods.shift {
            let area = self.work_area(&o);
            let p = at.to_i32_round();
            let smallest = self
                .config
                .regions
                .iter()
                .filter(|r| layout::region(area, r, 0).contains(p))
                .min_by_key(|r| (r.width * r.height * 100.0) as i64)
                .map(|r| r.name.clone());
            if let Some(name) = smallest {
                return self.snap_to_region(w, &name, Some(o));
            }
        }
        let beside = |e| {
            let far = match e {
                Edge::Left => (screen.loc.x as f64 - 1.0, at.y),
                Edge::Right => ((screen.loc.x + screen.size.w) as f64 + 1.0, at.y),
                Edge::Up => (at.x, screen.loc.y as f64 - 1.0),
                _ => (at.x, (screen.loc.y + screen.size.h) as f64 + 1.0),
            };
            self.space.output_under(far).next().is_some()
        };
        match layout::drag_edge(screen, at, &self.config, beside) {
            Some(Edge::Up) if self.config.top_maximize => self.maximize(w, Axes::BOTH),
            Some(e) => self.snap_window(w, e, Some(o)),
            None => {}
        }
    }

    /// Alt+Tab: the next window (or the one before), the last used first. The switcher's own window with pictures
    /// comes later; until then each press goes straight there.
    pub fn cycle_windows(&mut self, forward: bool, over: &CycleOver) {
        let app = self.focused_window().map(|w| title_and_app_id(&w).1);
        let screen = over.output_of_pointer.and_then(|p| {
            if p { self.space.output_under(self.pointer.current_location()).next().cloned() } else { self.active_output() }
        });
        let everywhere = over.all_desktops.unwrap_or(self.config.switcher.all_desktops);
        let here = self.workspaces.active + 1;
        let mut all: Vec<WindowElement> = self.space.elements().rev().filter(|w| is_taskbar_window(w)).cloned().collect();
        // windows on top of the rest because they always are don't count as used last
        if let Some(f) = self.focused_window() {
            all.retain(|w| *w != f);
            all.insert(0, f);
        }
        all.extend(self.minimized.iter().map(|m| m.window.clone()).filter(|w| everywhere || desktop_of(w) == Some(here)));
        if everywhere {
            all.extend(self.elsewhere.iter().rev().map(|m| m.window.clone()));
        }
        all.retain(|w| {
            (!over.same_app || app.as_ref().map_or(true, |a| *a == title_and_app_id(w).1))
                && screen.as_ref().map_or(true, |s| self.output_for(w).as_ref() == Some(s))
                && crate::config::rule_says(&self.config.rules, &self.facts(w), |r| r.skip_switcher) != Some(true)
        });
        let next = if forward { all.get(1).or(all.first()) } else { all.last() };
        if let Some(n) = next.cloned() {
            self.activate_window(&n);
        }
    }

    fn handle_toplevel_requests(&mut self) {
        let requests = std::mem::take(&mut self.foreign_toplevel_state.requests);
        if self.lock.locked {
            // Nothing is raised, closed or focused behind the lock screen.
            return;
        }
        for r in requests {
            let id = match &r {
                ToplevelRequest::Activate(id)
                | ToplevelRequest::Close(id)
                | ToplevelRequest::SetMaximized(id, _)
                | ToplevelRequest::SetMinimized(id, _)
                | ToplevelRequest::SetFullscreen(id, _, _) => *id,
            };
            let Some(w) = self.find_window(id) else { continue };
            match r {
                ToplevelRequest::Activate(_) => self.activate_window(&w),
                ToplevelRequest::Close(_) => self.close_window(&w),
                ToplevelRequest::SetMaximized(_, on) => {
                    if self.minimized.iter().any(|m| m.window == w) {
                        self.activate_window(&w);
                    }
                    self.set_maximized(&w, on)
                }
                ToplevelRequest::SetMinimized(_, true) => self.minimize_window(&w),
                ToplevelRequest::SetMinimized(_, false) => self.activate_window(&w),
                ToplevelRequest::SetFullscreen(_, on, output) => self.set_fullscreen(&w, on, output),
            }
        }
    }

    /// SIGHUP: rc.xml, the environment and the colours again. A file that can't be read leaves what was there.
    pub fn reconfigure(&mut self) {
        crate::session::set_environment();
        crate::firebox_conf::reload();
        if let Some(next) = read_config() {
            if let Some(k) = self.seat.get_keyboard() {
                k.change_repeat_info(next.repeat_rate, next.repeat_delay);
            }
            if next.desktops != self.config.desktops {
                // more desktops, or other names; one with windows on it never goes by itself
                let used = self.every_window().iter().filter_map(desktop_of).max().unwrap_or(1).max(self.workspaces.active + 1);
                let old = std::mem::take(&mut self.workspaces.names);
                self.workspaces.names = next.desktops.clone();
                self.workspaces.names.extend(old.into_iter().skip(next.desktops.len()).take(used.saturating_sub(next.desktops.len())));
            }
            use_corner_radius(next.corner_radius);
            self.config = next.into();
            self.rooms.clear();
        }
        crate::theme::reload();
        info!("settings read again");
    }

    /// Starts the autostart (once): when XWayland is ready, or without it after a few seconds.
    pub fn start_autostart(&mut self, why: &str) {
        let Some(cmd) = self.autostart.take() else { return };
        crate::session::tell_activation(B::KIND == "screens", true);
        let opts = crate::options::get();
        for (line, ends_with_it) in [(&opts.session, true), (&opts.startup, false)] {
            let Some(line) = line else { continue };
            match Command::new("sh").args(["-c", line]).stdin(Stdio::null()).spawn() {
                Ok(mut child) => {
                    let stop = self.stop.clone();
                    std::thread::spawn(move || {
                        let _ = child.wait();
                        if ends_with_it {
                            stop.store(true, Ordering::SeqCst);
                        }
                    });
                }
                Err(e) => warn!(line, err = %e, "couldn't be started"),
            }
        }
        if cmd.is_empty() {
            return;
        }
        let mut c = Command::new(&cmd[0]);
        c.args(&cmd[1..]).stdin(Stdio::null());
        #[cfg(feature = "xwayland")]
        if self.xdisplay.is_none() {
            c.env_remove("DISPLAY");
        }
        match c.spawn() {
            Ok(mut child) => {
                info!(cmd = ?cmd, why, "autostart started");
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => warn!(cmd = ?cmd, err = %e, "autostart couldn't start"),
        }
    }

    /// After every round of client requests (winit.rs and udev.rs call it).
    pub fn hearth_tick(&mut self) {
        if self.stop.load(Ordering::SeqCst) {
            info!("asked to end (signal): ending cleanly");
            self.running.store(false, Ordering::SeqCst);
        }
        if self.reread.swap(false, Ordering::SeqCst) {
            self.reconfigure();
        }
        self.minimized.retain(|m| m.window.alive());
        self.desktop_sweep();
        self.lock_tick();
        self.output_management_tick();
        self.fullscreen_sweep();
        self.follow_the_room();
        self.game_tick();
        self.handle_toplevel_requests();
        for w in self.space.elements() {
            // activated or not: the app hears of it (it draws its own frame by it)
            if let Some(t) = w.0.toplevel().filter(|t| t.is_initial_configure_sent()) {
                t.send_pending_configure();
            }
        }
        let infos = self.toplevel_infos();
        let dh = self.display_handle.clone();
        self.window_list_tick(&infos);
        self.foreign_toplevel_state.refresh::<B>(&dh, infos);
        self.desktops_protocol_tick();
        self.ipc_tick();
        if self.autostart.is_some() && self.started_at.elapsed().as_secs() >= 6 {
            self.start_autostart("XWayland wasn't ready after 6 s");
        }
        if self.last_status.0.elapsed().as_millis() >= 500 {
            self.write_status();
            if crate::theme::reload() | crate::themerc::reload() {
                for w in self.space.elements() {
                    w.decoration_state().header_bar.theme_changed();
                }
            }
        }
    }

    /// The status file at once (the lock's changes shouldn't wait for the next half second).
    pub fn write_status_now(&mut self) {
        self.write_status();
    }

    /// What has the keyboard, for the status file (tests check nothing behind the lock screen has it).
    fn keyboard_focus_name(&self) -> String {
        let Some(f) = self.seat.get_keyboard().and_then(|k| k.current_focus()) else { return "none".into() };
        match f {
            KeyboardFocusTarget::Window(w) => {
                let app = self
                    .space
                    .elements()
                    .find(|e| e.0 == w)
                    .map(|e| title_and_app_id(e).1)
                    .unwrap_or_default();
                format!("window:{app}")
            }
            KeyboardFocusTarget::LayerSurface(l) => format!("layer:{}", l.namespace()),
            KeyboardFocusTarget::Popup(_) => "popup".into(),
            KeyboardFocusTarget::Lock(_) => "lock".into(),
        }
    }

    /// $XDG_RUNTIME_DIR/firebox-rs.json, when it changed: for the tests, and for Hearth to see what's up.
    fn write_status(&mut self) {
        self.last_status.0 = std::time::Instant::now();
        let outputs: Vec<serde_json::Value> = self
            .space
            .outputs()
            .map(|o| {
                let geo = self.space.output_geometry(o).unwrap_or_default();
                let area = self.work_area(o);
                let map = layer_map_for_output(o);
                let layers: Vec<serde_json::Value> = map
                    .layers()
                    .map(|l| {
                        let g = map.layer_geometry(l).unwrap_or_default();
                        serde_json::json!({
                            "namespace": l.namespace(),
                            "layer": format!("{:?}", l.layer()),
                            "x": g.loc.x, "y": g.loc.y, "w": g.size.w, "h": g.size.h,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "name": o.name(),
                    "x": geo.loc.x, "y": geo.loc.y, "w": geo.size.w, "h": geo.size.h,
                    "scale": o.current_scale().fractional_scale(),
                    "make": o.physical_properties().make,
                    "model": o.physical_properties().model,
                    "modes": o.modes().len(),
                    "refresh": o.current_mode().map(|m| m.refresh).unwrap_or(0),
                    "workArea": [area.loc.x, area.loc.y, area.size.w, area.size.h],
                    "layers": layers,
                })
            })
            .collect();
        let windows: Vec<serde_json::Value> = self
            .toplevel_infos()
            .into_iter()
            .map(|i| {
                let g = self
                    .find_window(i.id)
                    .and_then(|w| self.space.element_geometry(&w))
                    .unwrap_or_default();
                let ssd = self.find_window(i.id).map(|w| w.decoration_state().is_ssd).unwrap_or(false);
                serde_json::json!({
                    "id": i.id, "title": i.title, "appId": i.app_id, "activated": i.activated,
                    "minimized": i.minimized, "maximized": i.maximized, "fullscreen": i.fullscreen,
                    "x": g.loc.x, "y": g.loc.y, "w": g.size.w, "h": g.size.h, "frame": ssd,
                    "desktop": self.find_window(i.id).and_then(|w| desktop_of(&w)),
                })
            })
            .collect();
        let v = serde_json::json!({
            "pid": std::process::id(),
            "socket": self.socket_name,
            "xdisplay": self.x_display_name(),
            "outputs": outputs,
            "windows": windows,
            "taskbars": self.foreign_toplevel_state.listeners(),
            "keyboardFocus": self.keyboard_focus_name(),
            "captures": { "wlr": self.captures.taken_wlr, "ext": self.captures.taken_ext },
            "gammaHolders": self.gamma_state.holders(),
            "game": self.game_status()["game"].clone(),
            "desktops": self.desktops_json(),
            "frames": crate::frames::with(|l| if l.firehold { "firehold" } else { "hearth" }),
            "lock": {
                "locked": self.lock.locked,
                "client": self.lock.locked && self.lock.client_alive() && !self.lock.client_gone,
                "prompt": self.lock.prompt_active(),
                "surfaces": self.lock.surfaces.iter().filter(|(_, s)| s.alive()).count(),
                "message": self.lock.prompt.message,
                "typed": self.lock.prompt.typed.chars().count(),
                "busy": self.lock.prompt.busy,
            },
        });
        let text = v.to_string();
        if text == self.last_status.1 {
            return;
        }
        let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
        let path = std::path::Path::new(&dir).join("firebox-rs.json");
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path)).is_ok() {
            self.last_status.1 = text;
        }
    }

    fn x_display_name(&self) -> Option<String> {
        #[cfg(feature = "xwayland")]
        {
            self.xdisplay.map(|d| format!(":{d}"))
        }
        #[cfg(not(feature = "xwayland"))]
        {
            None
        }
    }

    /// Ending: the status file goes (nothing of the person's is touched).
    pub fn cleanup(&mut self) {
        self.game_cleanup();
        self.ipc_cleanup();
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            let _ = std::fs::remove_file(std::path::Path::new(&dir).join("firebox-rs.json"));
        }
    }
}

/// How round the top of a frame is (rc.xml's cornerRadius), for drawing it.
static RADIUS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(8);
pub fn corner_radius() -> i32 {
    RADIUS.load(Ordering::Relaxed)
}
pub fn use_corner_radius(r: i32) {
    RADIUS.store(r.clamp(0, 13), Ordering::Relaxed);
}

/// rc.xml, whole. None when it can't be read or understood: then what there was is kept, and the log says why.
pub fn read_config() -> Option<Config> {
    let path = crate::session::files("rc.xml").last().cloned()?;
    let text = std::fs::read_to_string(&path).map_err(|e| warn!(file = %path.display(), "can't be read: {e}")).ok()?;
    match crate::config::parse(&text) {
        Ok(c) => {
            info!(file = %path.display(), keys = c.keys.len(), regions = c.regions.len(), rules = c.rules.len(), "rc.xml read");
            for w in &c.wrong {
                warn!("rc.xml: not understood: {w}");
            }
            Some(c)
        }
        Err(e) => {
            warn!(file = %path.display(), "not used, it can't be understood: {e}");
            None
        }
    }
}

/// Which sides of a snapped window touch something: left, right, top, bottom.
fn tiled_sides(edge: Option<Edge>, region: bool) -> [bool; 4] {
    use Edge::*;
    match edge {
        _ if region => [true; 4],
        None => [false; 4],
        Some(Left) => [true, false, true, true],
        Some(Right) => [false, true, true, true],
        Some(Up) => [true, true, true, false],
        Some(Down) => [true, true, false, true],
        Some(UpLeft) => [true, false, true, false],
        Some(UpRight) => [false, true, true, false],
        Some(DownLeft) => [true, false, false, true],
        Some(DownRight) => [false, true, false, true],
        Some(Center) => [true; 4],
    }
}

/// A shortcut's command, as labwc runs it: through sh, with the session's environment.
pub fn spawn_shell(cmd: &str) {
    match Command::new("sh").arg("-c").arg(cmd).stdin(Stdio::null()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => warn!(cmd, err = %e, "couldn't start a shortcut's command"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktops_have_names() {
        assert_eq!(Workspaces::new(vec![]).names, vec!["Desktop 1".to_string()]);
        assert_eq!(Workspaces::new(vec!["Desktop 1".into(), "Desktop 2".into()]).next_name(), "Desktop 3");
        assert_eq!(Workspaces::new(vec!["Desktop 3".into(), "x".into()]).next_name(), "Desktop 4");
    }

    #[test]
    fn a_snapped_app_is_told_which_sides_touch() {
        assert_eq!(tiled_sides(Some(Edge::Left), false), [true, false, true, true]);
        assert_eq!(tiled_sides(None, true), [true; 4]);
        assert_eq!(tiled_sides(None, false), [false; 4]);
    }

    #[test]
    fn removing_a_desktop_moves_its_windows_back_one() {
        assert_eq!(Workspaces::after_removal(3, 2), 2);
        assert_eq!(Workspaces::after_removal(2, 2), 1);
        assert_eq!(Workspaces::after_removal(1, 1), 1);
        assert_eq!(Workspaces::after_removal(1, 2), 1);
    }
}
