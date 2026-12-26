//! Which screens there are, which are off, and which are covered by a window (a game, a full-screen video, a maximized
//! app), from the compositor: labwc and Firebox tell through wlr-foreign-toplevel, wlr-output-power and ext-workspace.
//!
//! The compositor doesn't say which desktop a window is on. So a window counts once it has been the active one, and
//! switching desktops forgets every window but the active one: a maximized window left on desktop 1 doesn't hold the
//! wallpaper still on desktop 2.
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::Sender;
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols::ext::workspace::v1::client::{ext_workspace_group_handle_v1 as group, ext_workspace_handle_v1 as space, ext_workspace_manager_v1 as spaces};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{zwlr_foreign_toplevel_handle_v1 as top, zwlr_foreign_toplevel_manager_v1 as tops};
use wayland_protocols_wlr::output_power_management::v1::client::{zwlr_output_power_manager_v1 as powers, zwlr_output_power_v1 as power};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window { pub outputs: Vec<String>, pub maximized: bool, pub minimized: bool, pub active: bool, pub fullscreen: bool, pub seen: bool }

/// The windows as the compositor told, and what they cover.
pub struct Windows<K: std::hash::Hash + Eq + Clone> { all: HashMap<K, Window> }
impl<K: std::hash::Hash + Eq + Clone> Default for Windows<K> { fn default() -> Self { Self { all: HashMap::new() } } }
impl<K: std::hash::Hash + Eq + Clone> Windows<K> {
    pub fn update(&mut self, k: K, mut w: Window) {
        w.seen = w.active || self.all.get(&k).is_some_and(|o| o.seen);
        self.all.insert(k, w);
    }
    pub fn closed(&mut self, k: &K) { self.all.remove(k); }
    pub fn desktop_switched(&mut self) { for w in self.all.values_mut() { w.seen = w.active; } }
    /// Why a screen's wallpaper can't be seen, or None.
    pub fn covers(&self, output: &str) -> Option<&'static str> {
        let on = |w: &&Window| w.seen && !w.minimized && w.outputs.iter().any(|o| o == output);
        if self.all.values().filter(on).any(|w| w.fullscreen) { return Some("fullscreen"); }
        self.all.values().filter(on).any(|w| w.maximized).then_some("maximized")
    }
}
/// Every connected screen by name: why it needn't be drawn ("off", "fullscreen", "maximized"), or None.
pub type Screens = BTreeMap<String, Option<&'static str>>;

#[derive(Default)]
struct State {
    outputs: Vec<(u32, wl_output::WlOutput, Option<String>, Option<power::ZwlrOutputPowerV1>, bool)>,   // (.., off)
    windows: Windows<ObjectId>,
    pending: HashMap<ObjectId, (Vec<wl_output::WlOutput>, Vec<u32>)>,
    powers: Option<powers::ZwlrOutputPowerManagerV1>,
    can_see_windows: bool,
    switched: bool,
}
impl State {
    fn name(&self, o: &wl_output::WlOutput) -> Option<String> { self.outputs.iter().find(|x| &x.1 == o)?.2.clone() }
    fn watch_power(&mut self, qh: &QueueHandle<Self>) {
        if let Some(m) = &self.powers { for o in &mut self.outputs { if o.3.is_none() { o.3 = Some(m.get_output_power(&o.1, qh, o.0)); } } }
    }
    fn screens(&self) -> Screens {
        self.outputs.iter().filter_map(|o| { let n = o.2.clone()?; let why = if o.4 { Some("off") } else { self.windows.covers(&n) }; Some((n, why)) }).collect()
    }
}
/// What the watcher sends.
pub enum Seen { Screens { screens: Screens, can_see_windows: bool }, Gone(String) }

/// Watches until the compositor goes, telling only what changed. It sleeps while nothing does.
pub fn watch(send: Sender<Seen>) {
    let gone = |e: String| { let _ = send.send(Seen::Gone(e)); };
    let conn = match Connection::connect_to_env() { Ok(c) => c, Err(e) => return gone(e.to_string()) };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let mut st = State::default();
    conn.display().get_registry(&qh, ());
    // The screens, their names, then the windows on them.
    for _ in 0..3 { if let Err(e) = queue.roundtrip(&mut st) { return gone(e.to_string()); } }
    let mut last = None;
    loop {
        let now = st.screens();
        if last.as_ref() != Some(&now) {
            if send.send(Seen::Screens { screens: now.clone(), can_see_windows: st.can_see_windows }).is_err() { return; }
            last = Some(now);
        }
        if let Err(e) = queue.blocking_dispatch(&mut st) { return gone(e.to_string()); }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match ev {
            wl_registry::Event::Global { name, interface, version } => match interface.as_str() {
                "wl_output" => { let o = reg.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ()); st.outputs.push((name, o, None, None, false)); st.watch_power(qh); }
                "zwlr_foreign_toplevel_manager_v1" => { reg.bind::<tops::ZwlrForeignToplevelManagerV1, _, _>(name, version.min(3), qh, ()); st.can_see_windows = true; }
                "zwlr_output_power_manager_v1" => { st.powers = Some(reg.bind(name, 1, qh, ())); st.watch_power(qh); }
                "ext_workspace_manager_v1" => { reg.bind::<spaces::ExtWorkspaceManagerV1, _, _>(name, 1, qh, ()); }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => st.outputs.retain(|o| { if o.0 == name && let Some(p) = &o.3 { p.destroy(); } o.0 != name }),
            _ => {}
        }
    }
}
impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(st: &mut Self, o: &wl_output::WlOutput, ev: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = ev && let Some(x) = st.outputs.iter_mut().find(|x| &x.1 == o) { x.2 = Some(name); }
    }
}
impl Dispatch<power::ZwlrOutputPowerV1, u32> for State {
    fn event(st: &mut Self, _: &power::ZwlrOutputPowerV1, ev: power::Event, id: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let power::Event::Mode { mode } = ev && let Some(x) = st.outputs.iter_mut().find(|x| x.0 == *id) { x.4 = mode.into_result().is_ok_and(|m| m == power::Mode::Off); }
    }
}
impl Dispatch<powers::ZwlrOutputPowerManagerV1, ()> for State {
    fn event(_: &mut Self, _: &powers::ZwlrOutputPowerManagerV1, _: powers::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<tops::ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(_: &mut Self, _: &tops::ZwlrForeignToplevelManagerV1, _: tops::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(State, tops::ZwlrForeignToplevelManagerV1, [tops::EVT_TOPLEVEL_OPCODE => (top::ZwlrForeignToplevelHandleV1, ())]);
}
impl Dispatch<top::ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(st: &mut Self, h: &top::ZwlrForeignToplevelHandleV1, ev: top::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let id = h.id();
        match ev {
            top::Event::OutputEnter { output } => { let p = st.pending.entry(id).or_default(); if !p.0.contains(&output) { p.0.push(output); } }
            top::Event::OutputLeave { output } => st.pending.entry(id).or_default().0.retain(|o| o != &output),
            top::Event::State { state } => st.pending.entry(id).or_default().1 = state.chunks_exact(4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]])).collect(),
            top::Event::Done => {
                let (outs, s) = st.pending.entry(id.clone()).or_default().clone();
                let w = Window { outputs: outs.iter().filter_map(|o| st.name(o)).collect(), maximized: s.contains(&0), minimized: s.contains(&1), active: s.contains(&2), fullscreen: s.contains(&3), seen: false };
                st.windows.update(id, w);
            }
            top::Event::Closed => { st.windows.closed(&id); st.pending.remove(&id); h.destroy(); }
            _ => {}
        }
    }
}
impl Dispatch<spaces::ExtWorkspaceManagerV1, ()> for State {
    fn event(st: &mut Self, _: &spaces::ExtWorkspaceManagerV1, ev: spaces::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if matches!(ev, spaces::Event::Done) && std::mem::take(&mut st.switched) { st.windows.desktop_switched(); }
    }
    event_created_child!(State, spaces::ExtWorkspaceManagerV1, [
        spaces::EVT_WORKSPACE_GROUP_OPCODE => (group::ExtWorkspaceGroupHandleV1, ()),
        spaces::EVT_WORKSPACE_OPCODE => (space::ExtWorkspaceHandleV1, ()),
    ]);
}
impl Dispatch<group::ExtWorkspaceGroupHandleV1, ()> for State {
    fn event(_: &mut Self, h: &group::ExtWorkspaceGroupHandleV1, ev: group::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { if matches!(ev, group::Event::Removed) { h.destroy(); } }
}
impl Dispatch<space::ExtWorkspaceHandleV1, ()> for State {
    fn event(st: &mut Self, h: &space::ExtWorkspaceHandleV1, ev: space::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev { space::Event::State { .. } => st.switched = true, space::Event::Removed => h.destroy(), _ => {} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(out: &str, max: bool, active: bool) -> Window { Window { outputs: vec![out.into()], maximized: max, active, ..Default::default() } }
    #[test]
    fn a_covering_window_counts_on_its_own_screen_only() {
        let mut a = Windows::default();
        a.update(1, w("DP-1", true, true));
        assert_eq!((a.covers("DP-1"), a.covers("DP-2")), (Some("maximized"), None));
        // the person clicks a window on the other screen: the maximized one still covers its own
        a.update(1, w("DP-1", true, false)); a.update(2, w("DP-2", false, true));
        assert_eq!((a.covers("DP-1"), a.covers("DP-2")), (Some("maximized"), None));
        a.update(2, Window { fullscreen: true, ..w("DP-2", false, true) });
        assert_eq!(a.covers("DP-2"), Some("fullscreen"));
        a.update(1, Window { minimized: true, ..w("DP-1", true, false) });
        assert_eq!(a.covers("DP-1"), None);
        a.closed(&2);
        assert_eq!(a.covers("DP-2"), None);
    }
    #[test]
    fn another_desktops_window_doesnt_hold_it_still() {
        let mut a = Windows::default();
        a.update(1, w("DP-1", true, true));
        a.update(1, w("DP-1", true, false));
        a.desktop_switched();
        assert_eq!(a.covers("DP-1"), None);
        a.update(1, w("DP-1", true, true));   // back again
        assert_eq!(a.covers("DP-1"), Some("maximized"));
    }
}
