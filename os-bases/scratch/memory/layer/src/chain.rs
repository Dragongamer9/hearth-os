//! How Vulkan's loader hands a layer the next one down (its vk_layer.h; ash doesn't have these), and looking functions up there.

use ash::vk;
use std::ffi::c_void;

// ---- the loader's layer structures (vk_layer.h; not in ash) ----

#[repr(C)]
pub struct LayerInstanceLink {
    pub next: *mut LayerInstanceLink,
    pub next_gipa: vk::PFN_vkGetInstanceProcAddr,
    pub next_gpdpa: *const c_void,
}
#[repr(C)]
pub struct LayerInstanceCreateInfo {
    pub s_type: vk::StructureType,
    pub p_next: *const c_void,
    pub function: u32,
    pub link: *mut LayerInstanceLink,
}
#[repr(C)]
pub struct LayerDeviceLink {
    pub next: *mut LayerDeviceLink,
    pub next_gipa: vk::PFN_vkGetInstanceProcAddr,
    pub next_gdpa: vk::PFN_vkGetDeviceProcAddr,
}
#[repr(C)]
pub struct LayerDeviceCreateInfo {
    pub s_type: vk::StructureType,
    pub p_next: *const c_void,
    pub function: u32,
    pub link: *mut LayerDeviceLink,
}
#[repr(C)]
pub struct NegotiateLayerInterface {
    pub s_type: u32,
    pub p_next: *mut c_void,
    pub version: u32,
    pub gipa: Option<vk::PFN_vkGetInstanceProcAddr>,
    pub gdpa: Option<vk::PFN_vkGetDeviceProcAddr>,
    pub gpdpa: *const c_void,
}
pub const LAYER_LINK_INFO: u32 = 0;

/// The loader's own table: the same for an instance and its graphics cards, and for a device and its queues.
pub type Key = usize;
pub unsafe fn key<T: vk::Handle>(h: T) -> Key {
    *(h.as_raw() as *const usize)
}

pub unsafe fn find_pnext<T>(mut p: *const c_void, s: vk::StructureType) -> Option<*const T> {
    while !p.is_null() {
        let b = &*(p as *const vk::BaseInStructure);
        if b.s_type == s {
            return Some(p as *const T);
        }
        p = b.p_next as *const c_void;
    }
    None
}

pub unsafe fn pfn<T>(f: vk::PFN_vkVoidFunction) -> Option<T> {
    f.map(|f| std::mem::transmute_copy::<unsafe extern "system" fn(), T>(&f))
}

#[macro_export]
macro_rules! gipa {
    ($gipa:expr, $inst:expr, $name:literal) => {
        $crate::chain::pfn(($gipa)($inst, concat!($name, "\0").as_ptr() as *const std::ffi::c_char))
    };
}
#[macro_export]
macro_rules! gdpa {
    ($gdpa:expr, $dev:expr, $name:literal) => {
        $crate::chain::pfn(($gdpa)($dev, concat!($name, "\0").as_ptr() as *const std::ffi::c_char))
    };
}
