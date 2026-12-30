//! Bounded asynchronous game identification and icon loading; never wait on X11
//! or walk Steam's artwork directories from the compositor render thread.
use std::{collections::HashMap, hash::{Hash, Hasher}, path::Path, sync::mpsc};
use smithay::{desktop::Window, reexports::{calloop::channel, x11rb::{self,
    protocol::xproto::{AtomEnum, ConnectionExt}}}, xwayland::xwm::WmWindowProperty};
use resvg::tiny_skia::Pixmap;
use crate::state::{Lumen, wstate};

pub struct Worker { sender: mpsc::SyncSender<Request>, atoms: Vec<u32> }
struct Request { id: usize, xid: u32, class: String, sizes: Vec<u32> }
enum Message {
    Ready(Vec<u32>),
    Icon { id: usize, game: Option<u32>, icon: Option<String>, images: Vec<(u32, Pixmap)> },
}
impl Worker {
    pub fn watches(&self, property: &WmWindowProperty) -> bool {
        matches!(property, WmWindowProperty::Class)
            || matches!(property, WmWindowProperty::Other(atom) if self.atoms.contains(atom))
    }
}
impl Lumen {
    pub fn start_x11_metadata(&mut self, display: String) {
        let (sender, receiver) = mpsc::sync_channel::<Request>(64);
        let (result, source) = channel::channel();
        if self.loop_handle.insert_source(source, |event, _, state| {
            let channel::Event::Msg(message) = event else { return };
            match message {
                Message::Ready(atoms) => {
                    if let Some(worker) = &mut state.x11_metadata { worker.atoms = atoms; }
                }
                Message::Icon { id, game, icon, images } => {
                    let window = state.workspaces.iter().flat_map(|s| s.elements())
                        .chain(state.minimized.iter().map(|(_, w)| w)).find(|w| w.id() == id).cloned();
                    if let Some(window) = window {
                        wstate(&window).steam_app_id.set(game);
                        let app_id = crate::handlers::xdg::window_app_id(&window);
                        // An installed app keeps its own icon rather than the one on its window.
                        if let Some(icon) = icon.filter(|_| game.is_some() || state.ui.app_for_app_id(&app_id).is_none()) {
                            state.ui.register_window_icon(app_id, icon, images);
                        }
                        state.ui.mark_dirty();
                        state.queue_redraw_all();
                    }
                }
            }
        }).is_err() { return; }
        self.x11_metadata = Some(Worker { sender, atoms: Vec::new() });
        let _ = std::thread::Builder::new().name("x11-game-icons".into()).spawn(move || {
            let Ok((conn, _)) = x11rb::connect(Some(&display)) else { return };
            let mut atoms = Vec::new();
            for name in ["STEAM_GAME", "_STEAM_APP_ID", "STEAM_APP_ID", "_NET_WM_ICON"] {
                let Ok(cookie) = conn.intern_atom(false, name.as_bytes()) else { return };
                let Ok(reply) = cookie.reply() else { return };
                atoms.push(reply.atom);
            }
            if result.send(Message::Ready(atoms.clone())).is_err() { return; }
            while let Ok(first) = receiver.recv() {
                let mut pending = HashMap::from([(first.id, first)]);
                for request in receiver.try_iter().take(64) { pending.insert(request.id, request); }
                for (_, request) in pending {
                    let game = atoms[..3].iter().find_map(|atom| {
                        let reply = conn.get_property(false, request.xid, *atom, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
                        reply.value32()?.next().filter(|id| *id != 0 && *id != crate::ui::game_icons::STEAM_CLIENT)
                    }).or_else(|| crate::ui::game_icons::game_id(&request.class.to_lowercase()).and_then(|s| s.parse().ok()));
                    let cached = game.and_then(|id| crate::ui::game_icons::icon(&id.to_string()));
                    let icon = cached.or_else(|| {
                        let reply = conn.get_property(false, request.xid, atoms[3], AtomEnum::CARDINAL, 0, 1024 * 1024).ok()?.reply().ok()?;
                        let words: Vec<_> = reply.value32()?.collect();
                        let (w, h, pixels) = best_icon(&words)?;
                        let mut rgba = Vec::with_capacity(pixels.len() * 4);
                        for argb in pixels { rgba.extend_from_slice(&[(argb >> 16) as u8, (argb >> 8) as u8, *argb as u8, (argb >> 24) as u8]); }
                        let mut hash = std::collections::hash_map::DefaultHasher::new();
                        words.hash(&mut hash);
                        let dir = crate::config::state_dir().join("window-icons");
                        std::fs::create_dir_all(&dir).ok()?;
                        let path = dir.join(format!("{:016x}.png", hash.finish()));
                        if !path.is_file() { image::RgbaImage::from_raw(w, h, rgba)?.save(&path).ok()?; }
                        Some(path.to_string_lossy().into_owned())
                    });
                    let images = icon.as_ref().map(|path| request.sizes.into_iter()
                        .filter_map(|px| crate::ui::icons::rasterize(Path::new(path), px).map(|image| (px, image))).collect()).unwrap_or_default();
                    if result.send(Message::Icon { id: request.id, game, icon, images }).is_err() { return; }
                }
            }
        });
    }
    pub fn refresh_x11_metadata(&self, window: &Window) {
        let (Some(worker), Some(surface)) = (&self.x11_metadata, window.x11_surface()) else { return };
        let mut sizes = Vec::new();
        for scale in self.outputs.iter().map(|o| o.current_scale().fractional_scale()).chain([1.0, 2.0]) {
            for logical in [18.0, 24.0, 40.0, 56.0] { sizes.push((logical * scale).round().clamp(1.0, 512.0) as u32); }
        }
        sizes.sort_unstable(); sizes.dedup();
        let _ = worker.sender.try_send(Request { id: window.id(), xid: surface.window_id(), class: surface.class(), sizes });
    }
}

fn best_icon(mut words: &[u32]) -> Option<(u32, u32, &[u32])> {
    let mut best = None;
    let mut score = 0;
    while words.len() >= 2 {
        let (w, h) = (words[0], words[1]);
        let count = (w as usize).checked_mul(h as usize)?;
        words = &words[2..];
        if count > words.len() { break; }
        let rank = w.min(h).min(256);
        if w > 0 && h > 0 && w <= 1024 && h <= 1024 && rank > score {
            best = Some((w, h, &words[..count])); score = rank;
        }
        words = &words[count..];
    }
    best
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_real_window_icon_and_rejects_broken_dimensions() {
        let mut words = vec![1, 1, 0xff123456, 2, 2]; words.extend([0xffabcdef; 4]);
        assert_eq!(best_icon(&words), Some((2, 2, &words[5..])));
        assert!(best_icon(&[u32::MAX, u32::MAX, 0]).is_none());
        assert!(best_icon(&[128, 128, 0]).is_none());
        assert!(best_icon(&[0, 0]).is_none());
    }
}
