//! Doing what a key, the mouse, a menu or a window rule says (actions.rs), on a window or on the one in front.

use std::sync::atomic::Ordering;

use smithay::{
    desktop::WindowSurface,
    output::Output,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
};
use tracing::{info, warn};

use crate::{
    actions::{Action, Axes, Branches, Decorations, Edge, Policy, ScreenTarget},
    config::{matches_query, Around, WindowFacts},
    layout,
    shell::WindowElement,
    state::{Backend, HearthState},
    wm::{self, data},
};

impl<B: Backend + 'static> HearthState<B> {
    pub fn run_action(&mut self, a: &Action) {
        self.run_action_on(a, None)
    }

    /// `w`: the window it's about (a mouse binding's, a rule's); without one, the window in front.
    pub fn run_action_on(&mut self, a: &Action, w: Option<&WindowElement>) {
        let w = w.cloned().or_else(|| self.focused_window());
        // what needs no window
        match a {
            Action::None | Action::Debug => return,
            Action::Execute(c) => return wm::spawn_shell(c),
            Action::Exit => {
                info!("asked to end");
                self.stop.store(true, Ordering::SeqCst);
                return;
            }
            Action::Reconfigure => return self.reconfigure(),
            Action::VtSwitch(n) => return self.vt_wanted = Some(*n),
            Action::Cycle { forward, over, .. } => return self.cycle_windows(*forward, over),
            Action::GoToDesktop { to, wrap, toggle } => {
                let here = self.around();
                let Some(mut n) = here.desktop(to, *wrap) else { return };
                if *toggle && n == here.current && here.last != 0 {
                    n = here.last;
                }
                self.go_desktop(n);
                return;
            }
            Action::ToggleShowDesktop => return self.toggle_show_desktop(),
            Action::FocusOutput(t) => {
                if let Some(o) = self.screen_for(t, self.active_output()) {
                    self.focus_output(&o);
                }
                return;
            }
            Action::Unfocus => {
                if let Some(k) = self.seat.get_keyboard() {
                    k.set_focus(self, None, SERIAL_COUNTER.next_serial());
                }
                return;
            }
            Action::If(b) => return self.run_branches(b, w.as_ref()),
            Action::ForEach(b) => {
                let here = self.around();
                let mut any = false;
                for w in self.every_window() {
                    let hit = b.queries.is_empty() || b.queries.iter().any(|q| matches_query(q, &self.facts(&w), &here));
                    any |= hit;
                    for a in if hit { &b.then } else { &b.or_else } {
                        self.run_action_on(a, Some(&w));
                    }
                }
                if !any {
                    b.none.iter().for_each(|a| self.run_action_on(a, w.as_ref()));
                }
                return;
            }
            _ => {}
        }
        let Some(w) = w else { return };
        let w = &w;
        match a {
            Action::Close => self.close_window(w),
            Action::Kill => self.kill_window(w),
            Action::Focus => self.focus_window(w),
            Action::Raise => self.raise_window(w),
            Action::Lower => self.lower_window(w),
            Action::Iconify => self.minimize_window(w),
            Action::Maximize(set, axes) => {
                let now = data(w).max;
                let on = |s: crate::actions::Set, want: bool, now: bool| if want { s.of(now) } else { now };
                // Toggle on both: maximized both ways or not at all
                let next = if *axes == Axes::BOTH {
                    if set.of(now == Axes::BOTH) { Axes::BOTH } else { Axes::NONE }
                } else {
                    Axes {
                        horizontal: on(*set, axes.horizontal, now.horizontal),
                        vertical: on(*set, axes.vertical, now.vertical),
                    }
                };
                self.maximize(w, next);
            }
            Action::ToggleFullscreen => {
                let on = !wm::is_fullscreen(w);
                self.set_fullscreen(w, on, None);
            }
            Action::SnapToEdge { edge, combine, toggle } => {
                let now = data(w).tiled;
                if *toggle && now == Some(*edge) {
                    return self.untile(w);
                }
                let edge = now.filter(|_| *combine).and_then(|n| n.with(*edge)).unwrap_or(*edge);
                self.snap_window(w, edge, None);
            }
            Action::SnapToRegion { region, toggle } => {
                if *toggle && data(w).region.as_deref() == Some(region.as_str()) {
                    return self.untile(w);
                }
                self.snap_to_region(w, region, None);
            }
            Action::UnSnap => {
                self.maximize(w, Axes::NONE);
                self.untile(w);
            }
            Action::SendToDesktop { to, follow, wrap } => {
                if let Some(n) = self.around().desktop(to, *wrap) {
                    self.move_to_desktop(w, n, *follow);
                }
            }
            Action::ToggleOmnipresent => {
                let on = !data(w).omnipresent;
                data(w).omnipresent = on;
            }
            Action::ToggleAlwaysOnTop => self.set_level(w, if data(w).level == 1 { 0 } else { 1 }),
            Action::ToggleAlwaysOnBottom => self.set_level(w, if data(w).level == -1 { 0 } else { -1 }),
            Action::ToggleKeybinds => {
                let off = !data(w).keys_off;
                data(w).keys_off = off;
            }
            Action::ToggleTearing => {
                let now = data(w).tearing.unwrap_or(false);
                data(w).tearing = Some(!now);
            }
            Action::SetDecorations(d, force) => self.set_decorations(w, *d, *force),
            Action::ToggleDecorations => {
                let next = match (data(w).decorations, self.config.keep_border) {
                    (Decorations::Full, true) => Decorations::Border,
                    (Decorations::Full, false) | (Decorations::Border, _) => Decorations::None,
                    (Decorations::None, _) => Decorations::Full,
                };
                self.set_decorations(w, next, true);
            }
            Action::MoveToEdge { edge, snap_windows } => {
                let (Some(cur), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
                let others = if *snap_windows { self.other_frames(w) } else { Vec::new() };
                self.move_window(w, layout::to_edge(area, cur, &others, *edge, self.config.gap));
            }
            Action::GrowToEdge(edge) | Action::ShrinkToEdge(edge) => {
                let grow = matches!(a, Action::GrowToEdge(_));
                self.grow(w, *edge, grow);
            }
            Action::MoveTo { x, y } => {
                let (Some(cur), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
                let at = Point::from((
                    x.map_or(cur.loc.x, |p| area.loc.x + p.at(area.size.w, cur.size.w)),
                    y.map_or(cur.loc.y, |p| area.loc.y + p.at(area.size.h, cur.size.h)),
                ));
                self.move_window(w, at);
            }
            Action::MoveRelative { x, y } => {
                let (Some(cur), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
                self.move_window(w, cur.loc + Point::from((x.of(area.size.w), y.of(area.size.h))));
            }
            Action::ResizeTo { width, height } => {
                let (Some(cur), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
                let size = (
                    width.map_or(cur.size.w, |v| v.of(area.size.w)).max(1),
                    height.map_or(cur.size.h, |v| v.of(area.size.h)).max(1),
                );
                self.set_own_frame(w, Rectangle::new(cur.loc, size.into()));
            }
            Action::ResizeRelative { left, right, top, bottom } => {
                let Some(cur) = self.frame_of(w) else { return };
                let (l, r) = (left.of(cur.size.w), right.of(cur.size.w));
                let (t, b) = (top.of(cur.size.h), bottom.of(cur.size.h));
                let size = ((cur.size.w + l + r).max(1), (cur.size.h + t + b).max(1));
                self.set_own_frame(w, Rectangle::new(cur.loc - Point::from((l, t)), size.into()));
            }
            Action::FitToOutput => {
                let (Some(cur), Some(area)) = (self.frame_of(w), self.area_for(w)) else { return };
                let size = (cur.size.w.min(area.size.w), cur.size.h.min(area.size.h));
                if size != (cur.size.w, cur.size.h) {
                    self.set_own_frame(w, Rectangle::new(cur.loc, size.into()));
                }
            }
            Action::AutoPlace(p) => self.place_by(w, *p),
            Action::MoveToCursor => self.place_by(w, Policy::Cursor),
            Action::MoveToOutput(t) => {
                let from = self.output_for(w);
                if let Some(o) = self.screen_for(t, from.clone()).filter(|o| Some(o) != from.as_ref()) {
                    self.move_to_output(w, &o);
                }
            }
            // Not made yet: said in the log, so nobody thinks it happened (docs/FIREBOX-RUST.md has the list).
            other => warn!(action = ?other, "this Firebox can't do that yet"),
        }
    }

    fn run_branches(&mut self, b: &Branches, w: Option<&WindowElement>) {
        if b.prompt.is_some() {
            // Asking comes with menus; until then neither answer is made up.
            warn!("a question in rc.xml (<prompt>) can't be asked yet: nothing is done");
            return;
        }
        let hit = b.queries.is_empty()
            || w.is_some_and(|w| {
                let (f, here) = (self.facts(w), self.around());
                b.queries.iter().any(|q| matches_query(q, &f, &here))
            });
        for a in if hit { &b.then } else { &b.or_else } {
            self.run_action_on(a, w);
        }
    }

    /// Everything a query or a window rule can ask about a window.
    pub fn facts(&self, w: &WindowElement) -> WindowFacts {
        let (title, app_id) = wm::title_and_app_id(w);
        let d = data(w).clone();
        WindowFacts {
            app_id,
            title,
            kind: wm::kind(w).into(),
            shaded: false,
            maximized: d.max,
            iconified: self.minimized.iter().any(|m| &m.window == w),
            focused: self.focused_window().as_ref() == Some(w),
            omnipresent: d.omnipresent,
            desktop: d.desktop.unwrap_or(self.workspaces.active + 1),
            tiled: d.tiled,
            tiled_region: d.region.clone(),
            decoration: if w.decoration_state().is_ssd { d.decorations } else { Decorations::None },
            output: self.output_for(w).map(|o| o.name()).unwrap_or_default(),
            sandbox_engine: None,
            sandbox_app: None,
        }
    }

    pub fn around(&self) -> Around {
        let n = self.workspaces.names.len();
        let mut occupied = vec![false; n];
        for w in self.every_window() {
            if let Some(d) = data(&w).desktop.filter(|d| (1..=n).contains(d)) {
                occupied[d - 1] = true;
            }
        }
        let here = self.active_output();
        let next = |e| self.screen_toward(here.as_ref()?, e, false).map(|o| o.name());
        Around {
            desktops: self.workspaces.names.clone(),
            current: self.workspaces.active + 1,
            last: self.workspaces.last,
            occupied,
            output: here.as_ref().map(|o| o.name()).unwrap_or_default(),
            output_left: next(Edge::Left),
            output_right: next(Edge::Right),
        }
    }

    /// The focused window's screen, else the pointer's.
    pub fn active_output(&self) -> Option<Output> {
        self.focused_window()
            .and_then(|w| self.output_for(&w))
            .or_else(|| self.space.output_under(self.pointer.current_location()).next().cloned())
            .or_else(|| self.space.outputs().next().cloned())
    }

    fn screen_for(&self, t: &ScreenTarget, from: Option<Output>) -> Option<Output> {
        match &t.name {
            Some(n) => self.space.outputs().find(|o| o.name() == *n).cloned(),
            None => self.screen_toward(&from?, t.direction?, t.wrap),
        }
    }

    /// The next screen in a direction; with `wrap`, past the last one comes the first.
    fn screen_toward(&self, from: &Output, e: Edge, wrap: bool) -> Option<Output> {
        let mid = |r: Rectangle<i32, Logical>| (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
        let here = mid(self.space.output_geometry(from)?);
        // how far along the direction, and how far beside it
        let along = |p: (i32, i32)| match e {
            Edge::Left => (here.0 - p.0, (here.1 - p.1).abs()),
            Edge::Right => (p.0 - here.0, (here.1 - p.1).abs()),
            Edge::Up => (here.1 - p.1, (here.0 - p.0).abs()),
            Edge::Down => (p.1 - here.1, (here.0 - p.0).abs()),
            _ => (0, 0),
        };
        let all: Vec<(Output, (i32, i32))> = self
            .space
            .outputs()
            .filter(|o| *o != from)
            .filter_map(|o| Some((o.clone(), along(mid(self.space.output_geometry(o)?)))))
            .collect();
        all.iter()
            .filter(|(_, d)| d.0 > 0)
            .min_by_key(|(_, d)| *d)
            .or_else(|| all.iter().filter(|(_, d)| wrap && d.0 < 0).min_by_key(|(_, d)| *d))
            .map(|(o, _)| o.clone())
    }

    fn kill_window(&mut self, w: &WindowElement) {
        let pid = match w.0.underlying_surface() {
            WindowSurface::Wayland(t) => {
                use smithay::reexports::wayland_server::Resource;
                t.wl_surface().client().and_then(|c| c.get_credentials(&self.display_handle).ok()).map(|c| c.pid)
            }
            #[cfg(feature = "xwayland")]
            WindowSurface::X11(x) => x.get_client_pid().ok().map(|p| p as i32),
        };
        // never the whole session: 0 and 1 aren't an app, and neither is Firebox itself
        match pid.filter(|p| *p > 1 && *p != std::process::id() as i32) {
            Some(p) => {
                info!(pid = p, "ending an app that was asked to be ended (Kill)");
                let _ = std::process::Command::new("kill").args(["-TERM", &p.to_string()]).status();
            }
            None => warn!("Kill: no program found for that window"),
        }
    }
}
