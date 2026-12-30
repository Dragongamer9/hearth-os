//! `wp_color_management_v1`: lets clients tag surfaces as HDR (PQ/BT.2020).

use smithay::reexports::wayland_server::DisplayHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    Srgb,
    Pq,
}

pub struct ColorManagementState;

impl ColorManagementState {
    pub fn new(_dh: &DisplayHandle) -> Self {
        ColorManagementState
    }
}

/// The transfer function declared for the surface behind a render element.
pub fn transfer_for_element(_id: &smithay::backend::renderer::element::Id) -> Transfer {
    Transfer::Srgb
}
