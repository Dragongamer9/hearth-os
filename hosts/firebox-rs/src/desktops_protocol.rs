//! ext-workspace-v1: the virtual desktops for Mantel's desktop buttons and its pager, as today's Firebox tells them: one
//! group for all the screens, each desktop with its name, and which one you're on. Going to one is all that can be
//! asked for; it happens on "commit".

use smithay::{
    output::Output,
    reexports::{
        wayland_protocols::ext::workspace::v1::server::{
            ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1},
            ext_workspace_handle_v1::{self as handle, ExtWorkspaceHandleV1},
            ext_workspace_manager_v1::{self as manager, ExtWorkspaceManagerV1},
        },
        wayland_server::{backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource},
    },
};

use crate::state::{Backend, ClientState, HearthState};

/// One program that watches the desktops.
#[derive(Debug)]
struct Watcher {
    manager: ExtWorkspaceManagerV1,
    group: ExtWorkspaceGroupHandleV1,
    desktops: Vec<ExtWorkspaceHandleV1>,
    outputs: Vec<Output>,
    /// Asked for, until its commit.
    wanted: Option<usize>,
}

#[derive(Debug, Default)]
pub struct DesktopsProtocol {
    watchers: Vec<Watcher>,
    /// What was told last: the names, and the one you're on (0-based).
    told: (Vec<String>, usize),
}

/// A desktop's place in the list when it was told (0-based).
#[derive(Debug, Clone, Copy)]
pub struct Place(usize);

pub fn init<B: Backend + 'static>(dh: &DisplayHandle) {
    dh.create_global::<HearthState<B>, ExtWorkspaceManagerV1, _>(1, ());
}

fn state_of(i: usize, active: usize) -> handle::State {
    if i == active { handle::State::Active } else { handle::State::empty() }
}

impl Watcher {
    fn add<B: Backend + 'static>(&mut self, dh: &DisplayHandle, i: usize, name: &str, active: usize) {
        let Some(client) = self.manager.client() else { return };
        let Ok(d) = client.create_resource::<ExtWorkspaceHandleV1, Place, HearthState<B>>(dh, self.manager.version(), Place(i)) else {
            return;
        };
        self.manager.workspace(&d);
        d.name(name.to_string());
        d.capabilities(handle::WorkspaceCapabilities::Activate);
        d.state(state_of(i, active));
        self.group.workspace_enter(&d);
        self.desktops.push(d);
    }

    fn screens(&mut self, now: &[Output]) -> bool {
        if self.outputs == now {
            return false;
        }
        let Some(client) = self.manager.client() else { return false };
        for o in self.outputs.iter().filter(|o| !now.contains(o)) {
            o.client_outputs(&client).for_each(|w| self.group.output_leave(&w));
        }
        for o in now.iter().filter(|o| !self.outputs.contains(o)) {
            o.client_outputs(&client).for_each(|w| self.group.output_enter(&w));
        }
        self.outputs = now.to_vec();
        true
    }
}

impl<B: Backend + 'static> HearthState<B> {
    /// Tells every watcher what changed; nothing is sent when nothing did.
    pub fn desktops_protocol_tick(&mut self) {
        let now = (self.workspaces.names.clone(), self.workspaces.active);
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        let dh = self.display_handle.clone();
        let told = std::mem::replace(&mut self.desktops_protocol.told, now.clone());
        self.desktops_protocol.watchers.retain(|w| w.manager.is_alive());
        for w in &mut self.desktops_protocol.watchers {
            let mut changed = w.screens(&outputs);
            if told != now {
                changed = true;
                while w.desktops.len() > now.0.len() {
                    if let Some(d) = w.desktops.pop() {
                        w.group.workspace_leave(&d);
                        d.removed();
                    }
                }
                for (i, d) in w.desktops.iter().enumerate() {
                    if told.0.get(i) != now.0.get(i) {
                        d.name(now.0[i].clone());
                    }
                    if (i == told.1) != (i == now.1) {
                        d.state(state_of(i, now.1));
                    }
                }
                for i in w.desktops.len()..now.0.len() {
                    w.add::<B>(&dh, i, &now.0[i], now.1);
                }
            }
            if changed {
                w.manager.done();
            }
        }
    }
}

impl<B: Backend + 'static> GlobalDispatch<ExtWorkspaceManagerV1, ()> for HearthState<B> {
    fn bind(
        state: &mut Self,
        dh: &DisplayHandle,
        client: &Client,
        resource: New<ExtWorkspaceManagerV1>,
        _data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let manager = data_init.init(resource, ());
        let Ok(group) = client.create_resource::<ExtWorkspaceGroupHandleV1, (), Self>(dh, manager.version(), ()) else {
            return;
        };
        manager.workspace_group(&group);
        group.capabilities(group::GroupCapabilities::empty());
        let mut w = Watcher { manager, group, desktops: Vec::new(), outputs: Vec::new(), wanted: None };
        let outputs: Vec<Output> = state.space.outputs().cloned().collect();
        w.screens(&outputs);
        let now = (state.workspaces.names.clone(), state.workspaces.active);
        for (i, name) in now.0.iter().enumerate() {
            w.add::<B>(dh, i, name, now.1);
        }
        w.manager.done();
        // The others were told this too, or will be at the next tick: `told` stays theirs unless this is the only one.
        if state.desktops_protocol.watchers.is_empty() {
            state.desktops_protocol.told = now;
        }
        state.desktops_protocol.watchers.push(w);
    }

    fn can_view(client: Client, _data: &()) -> bool {
        client.get_data::<ClientState>().map_or(true, |s| s.security_context.is_none())
    }
}

impl<B: Backend + 'static> Dispatch<ExtWorkspaceManagerV1, ()> for HearthState<B> {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &ExtWorkspaceManagerV1,
        request: manager::Request,
        _data: &(),
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            manager::Request::Commit => {
                let wanted =
                    state.desktops_protocol.watchers.iter_mut().find(|w| &w.manager == resource).and_then(|w| w.wanted.take());
                if let Some(i) = wanted {
                    state.go_desktop(i + 1);
                }
            }
            manager::Request::Stop => {
                resource.finished();
                state.desktops_protocol.watchers.retain(|w| &w.manager != resource);
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _client: ClientId, resource: &ExtWorkspaceManagerV1, _data: &()) {
        state.desktops_protocol.watchers.retain(|w| &w.manager != resource);
    }
}

impl<B: Backend + 'static> Dispatch<ExtWorkspaceGroupHandleV1, ()> for HearthState<B> {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &ExtWorkspaceGroupHandleV1,
        _request: group::Request,
        _data: &(),
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // Making desktops isn't offered (the group has no capabilities).
    }
}

impl<B: Backend + 'static> Dispatch<ExtWorkspaceHandleV1, Place> for HearthState<B> {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &ExtWorkspaceHandleV1,
        request: handle::Request,
        place: &Place,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if let handle::Request::Activate = request {
            if let Some(w) = state.desktops_protocol.watchers.iter_mut().find(|w| w.desktops.contains(resource)) {
                w.wanted = Some(place.0);
            }
        }
    }
}
