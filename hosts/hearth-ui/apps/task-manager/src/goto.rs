//! "Go to it" (the controller view's board 25): brings an app's window to the front, through the desktop's window
//! list (wlr-foreign-toplevel, which labwc and Mantel have). The window is found by its app id, then its title, matched
//! against the app's .desktop id, its program and its name. Nothing is started, nothing is saved.

use std::collections::HashMap;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1};

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    manager: bool,
    windows: HashMap<u32, (ZwlrForeignToplevelHandleV1, String, String)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            if interface == ZwlrForeignToplevelManagerV1::interface().name && !st.manager {
                reg.bind::<ZwlrForeignToplevelManagerV1, _, _>(name, version.min(3), qh, ());
                st.manager = true;
            } else if interface == wl_seat::WlSeat::interface().name && st.seat.is_none() {
                st.seat = Some(reg.bind::<wl_seat::WlSeat, _, _>(name, version.min(5), qh, ()));
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(st: &mut Self, _: &ZwlrForeignToplevelManagerV1, ev: zwlr_foreign_toplevel_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = ev {
            st.windows.insert(toplevel.id().protocol_id(), (toplevel, String::new(), String::new()));
        }
    }
    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(st: &mut Self, h: &ZwlrForeignToplevelHandleV1, ev: zwlr_foreign_toplevel_handle_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let id = h.id().protocol_id();
        match ev {
            zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(w) = st.windows.get_mut(&id) {
                    w.1 = app_id;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Title { title } => {
                if let Some(w) = st.windows.get_mut(&id) {
                    w.2 = title;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                st.windows.remove(&id);
            }
            _ => {}
        }
    }
}

fn norm(s: &str) -> String {
    s.to_lowercase().trim_end_matches(".desktop").chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Which window is the app's: its app id first (the .desktop id or the program's name, the last part of a reverse
/// domain id too: org.gnome.Nautilus is "nautilus"), then a title that has the app's name in it.
pub fn pick(windows: &[(String, String)], desktop: &str, exe: &str, name: &str) -> Option<usize> {
    let keys: Vec<String> = [desktop, exe].iter().map(|k| norm(k)).filter(|k| !k.is_empty()).collect();
    let last = |s: &str| norm(s.rsplit('.').next().unwrap_or(s));
    windows
        .iter()
        .position(|(id, _)| keys.iter().any(|k| *k == norm(id) || *k == last(id) || last(desktop) == last(id)))
        .or_else(|| {
            let n = name.to_lowercase();
            (n.len() >= 3).then(|| windows.iter().position(|(_, t)| t.to_lowercase().contains(&n))).flatten()
        })
}

/// Brings the app's window to the front. Ok(true): done; Ok(false): it has no window here.
pub fn go(desktop: &str, exe: &str, name: &str) -> Result<bool, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("no desktop to ask ({e})"))?;
    let mut q = conn.new_event_queue::<State>();
    let qh = q.handle();
    conn.display().get_registry(&qh, ());
    let mut st = State::default();
    // the globals, then the windows and their names
    for _ in 0..3 {
        q.roundtrip(&mut st).map_err(|e| e.to_string())?;
    }
    if !st.manager {
        return Err("this desktop doesn't share its window list".into());
    }
    let list: Vec<(u32, String, String)> = st.windows.iter().map(|(k, w)| (*k, w.1.clone(), w.2.clone())).collect();
    let flat: Vec<(String, String)> = list.iter().map(|w| (w.1.clone(), w.2.clone())).collect();
    let Some(i) = pick(&flat, desktop, exe, name) else { return Ok(false) };
    let (Some(seat), Some(w)) = (st.seat.as_ref(), st.windows.get(&list[i].0)) else { return Ok(false) };
    w.0.activate(seat);
    q.roundtrip(&mut st).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_window() {
        let w = vec![("firefox".to_string(), "Hearth OS — Mozilla Firefox".to_string()), ("org.gnome.Nautilus".to_string(), "Home".to_string()), ("steam".to_string(), "Steam".to_string())];
        assert_eq!(pick(&w, "firefox.desktop", "firefox-bin", "Firefox"), Some(0));
        assert_eq!(pick(&w, "org.gnome.Nautilus.desktop", "nautilus", "Files"), Some(1));
        assert_eq!(pick(&w, "", "steam", "Steam"), Some(2));
        assert_eq!(pick(&w, "", "skyrim", "Skyrim"), None);
    }
}
