//! The smaller protocols today's Firebox offers and Smithay has the workings of: cursor shapes, see-through surfaces,
//! app icons, dialogs, KDE's older way to ask for a frame, and the list of windows newer programs read.

use smithay::{
    reexports::{
        wayland_protocols_misc::server_decoration::server::{
            org_kde_kwin_server_decoration::{Mode, OrgKdeKwinServerDecoration},
            org_kde_kwin_server_decoration_manager::Mode as DefaultMode,
        },
        wayland_server::{protocol::wl_surface::WlSurface, DisplayHandle, Resource, WEnum},
    },
    wayland::{
        alpha_modifier::AlphaModifierState,
        cursor_shape::CursorShapeManagerState,
        foreign_toplevel_list::{ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState},
        shell::{
            kde::decoration::{KdeDecorationHandler, KdeDecorationState},
            xdg::dialog::{XdgDialogHandler, XdgDialogState},
        },
        xdg_toplevel_icon::{XdgToplevelIconHandler, XdgToplevelIconManager},
    },
};

use crate::{
    foreign_toplevel::ToplevelInfo,
    state::{Backend, HearthState},
};

#[derive(Debug)]
pub struct MoreProtocols {
    pub kde: KdeDecorationState,
    pub list: ForeignToplevelListState,
    /// Windows as the list has them now: Firebox's number and what was told.
    listed: Vec<(u64, ForeignToplevelHandle)>,
    /// Surfaces that asked for Firebox's frame KDE's way.
    pub kde_framed: Vec<WlSurface>,
}

impl MoreProtocols {
    pub fn new<B: Backend + 'static>(dh: &DisplayHandle) -> Self {
        CursorShapeManagerState::new::<HearthState<B>>(dh);
        AlphaModifierState::new::<HearthState<B>>(dh);
        XdgToplevelIconManager::new::<HearthState<B>>(dh);
        XdgDialogState::new::<HearthState<B>>(dh);
        MoreProtocols {
            kde: KdeDecorationState::new::<HearthState<B>>(dh, DefaultMode::Server),
            list: ForeignToplevelListState::new::<HearthState<B>>(dh),
            listed: Vec::new(),
            kde_framed: Vec::new(),
        }
    }
}

smithay::delegate_cursor_shape!(@<B: Backend + 'static> HearthState<B>);
smithay::delegate_alpha_modifier!(@<B: Backend + 'static> HearthState<B>);
smithay::delegate_xdg_toplevel_icon!(@<B: Backend + 'static> HearthState<B>);
smithay::delegate_xdg_dialog!(@<B: Backend + 'static> HearthState<B>);
smithay::delegate_kde_decoration!(@<B: Backend + 'static> HearthState<B>);
smithay::delegate_foreign_toplevel_list!(@<B: Backend + 'static> HearthState<B>);

impl<B: Backend + 'static> XdgToplevelIconHandler for HearthState<B> {}
impl<B: Backend + 'static> XdgDialogHandler for HearthState<B> {}

impl<B: Backend + 'static> ForeignToplevelListHandler for HearthState<B> {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.more_protocols.list
    }
}

impl<B: Backend + 'static> KdeDecorationHandler for HearthState<B> {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.more_protocols.kde
    }

    fn new_decoration(&mut self, surface: &WlSurface, _decoration: &OrgKdeKwinServerDecoration) {
        self.kde_frame(surface, true);
    }

    fn request_mode(&mut self, surface: &WlSurface, decoration: &OrgKdeKwinServerDecoration, mode: WEnum<Mode>) {
        if let WEnum::Value(mode) = mode {
            decoration.mode(mode);
            self.kde_frame(surface, mode == Mode::Server);
        }
    }

    fn release(&mut self, _decoration: &OrgKdeKwinServerDecoration, surface: &WlSurface) {
        self.kde_frame(surface, false);
    }
}

impl<B: Backend + 'static> HearthState<B> {
    fn kde_frame(&mut self, surface: &WlSurface, on: bool) {
        let framed = &mut self.more_protocols.kde_framed;
        framed.retain(|s| s.is_alive() && s != surface);
        if on {
            framed.push(surface.clone());
        }
    }

    /// The newer list of windows (ext-foreign-toplevel-list): what the taskbar is told, but no states.
    pub fn window_list_tick(&mut self, now: &[ToplevelInfo]) {
        let more = &mut self.more_protocols;
        let gone: Vec<ForeignToplevelHandle> =
            more.listed.iter().filter(|(id, _)| !now.iter().any(|i| i.id == *id)).map(|(_, h)| h.clone()).collect();
        for h in gone {
            more.list.remove_toplevel(&h);
        }
        more.listed.retain(|(id, _)| now.iter().any(|i| i.id == *id));
        for i in now {
            match more.listed.iter().find(|(id, _)| *id == i.id) {
                Some((_, h)) => {
                    if h.title() != i.title || h.app_id() != i.app_id {
                        h.send_title(&i.title);
                        h.send_app_id(&i.app_id);
                        h.send_done();
                    }
                }
                None => {
                    let h = more.list.new_toplevel::<Self>(i.title.clone(), i.app_id.clone());
                    more.listed.push((i.id, h));
                }
            }
        }
    }
}
