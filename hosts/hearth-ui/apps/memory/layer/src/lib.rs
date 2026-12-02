//! Hearth Memory's graphics layer (VK_LAYER_HEARTH_memory): the graphics card's memory and the PC's RAM as one pool
//! for games (the owner, Dec 2, 2026: "show Ram and GPU Ram as unified so they just show up as 1", and the card using
//! the PC's RAM "when graphics memory starts getting full, very aggressively").
//!
//! A Vulkan layer for every program on the PC (/usr/share/vulkan/implicit_layer.d, the hearth-memory-layer package
//! Hearth Memory puts on with your admin password; your home folder without it); DXVK and VKD3D-Proton games too.
//! Each person's own Hearth Memory settings turn it on or off for them (~/.config/hearth/memory-layer.json, else
//! /etc/hearth/memory-layer.json). It:
//! - tells games the card has its own memory plus the shared RAM (heap size and budget), like Windows' total graphics
//!   memory, so they stop treating the card as full;
//! - once the card is past "spill at" (80% by default), puts new allocations in RAM the card reads over its slot, in a
//!   memory type every resource that used the card's type allows (mappable stays mappable);
//! - when the driver refuses an allocation (out of card memory), tries RAM instead of letting the game fail;
//! - keeps the game's frame on the card (render targets, depth, high-priority memory) and never memory shared with
//!   other programs (exported or imported);
//! - never lets the PC's RAM go under the processor's 4 GB, never more than the share; anything odd: the driver's way.
//! Built-in graphics and CPU devices (one heap for everything) are left alone. HEARTH_MEMORY_LAYER_OFF=1 turns it off
//! for one game.

#![allow(clippy::missing_safety_doc)]

pub mod policy;

use ash::vk;
use policy::Config;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// ---- the loader's layer structures (vk_layer.h; not in ash) ----

#[repr(C)]
struct LayerInstanceLink {
    next: *mut LayerInstanceLink,
    next_gipa: vk::PFN_vkGetInstanceProcAddr,
    next_gpdpa: *const c_void,
}
#[repr(C)]
struct LayerInstanceCreateInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    function: u32,
    link: *mut LayerInstanceLink,
}
#[repr(C)]
struct LayerDeviceLink {
    next: *mut LayerDeviceLink,
    next_gipa: vk::PFN_vkGetInstanceProcAddr,
    next_gdpa: vk::PFN_vkGetDeviceProcAddr,
}
#[repr(C)]
struct LayerDeviceCreateInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    function: u32,
    link: *mut LayerDeviceLink,
}
#[repr(C)]
pub struct NegotiateLayerInterface {
    s_type: u32,
    p_next: *mut c_void,
    version: u32,
    gipa: Option<vk::PFN_vkGetInstanceProcAddr>,
    gdpa: Option<vk::PFN_vkGetDeviceProcAddr>,
    gpdpa: *const c_void,
}
const LAYER_LINK_INFO: u32 = 0;

// ---- what the layer keeps ----

type Key = usize;
/// The loader's dispatch table pointer: the same for an instance and its physical devices, and for a device and its
/// queues and command buffers.
unsafe fn key<T: vk::Handle>(h: T) -> Key {
    *(h.as_raw() as *const usize)
}

struct Inst {
    gipa: vk::PFN_vkGetInstanceProcAddr,
    destroy: vk::PFN_vkDestroyInstance,
    props: vk::PFN_vkGetPhysicalDeviceMemoryProperties,
    props2: Option<vk::PFN_vkGetPhysicalDeviceMemoryProperties2>,
    create_device: Option<vk::PFN_vkCreateDevice>,
}

struct Dev {
    gdpa: vk::PFN_vkGetDeviceProcAddr,
    destroy: vk::PFN_vkDestroyDevice,
    alloc: vk::PFN_vkAllocateMemory,
    free: vk::PFN_vkFreeMemory,
    create_image: vk::PFN_vkCreateImage,
    destroy_image: vk::PFN_vkDestroyImage,
    buf_req: vk::PFN_vkGetBufferMemoryRequirements,
    img_req: vk::PFN_vkGetImageMemoryRequirements,
    buf_req2: Option<vk::PFN_vkGetBufferMemoryRequirements2>,
    img_req2: Option<vk::PFN_vkGetImageMemoryRequirements2>,
    dev_buf_req: Option<vk::PFN_vkGetDeviceBufferMemoryRequirements>,
    dev_img_req: Option<vk::PFN_vkGetDeviceImageMemoryRequirements>,
    phys: vk::PhysicalDevice,
    real: vk::PhysicalDeviceMemoryProperties,
    card: Option<u32>,
    budget_ext: bool,
    /// per memory type: the types every resource that allowed it also allowed
    mask: [u32; 32],
    /// images that are the game's frame (render targets, depth): kept on the card
    frame_images: HashMap<u64, ()>,
    /// allocations put in RAM: memory → bytes
    in_ram: HashMap<u64, u64>,
    in_ram_total: u64,
    /// the most it had in RAM at once
    peak: u64,
    /// allocations on the card the layer counts itself (when the driver has no budget extension)
    on_card: HashMap<u64, u64>,
    on_card_total: u64,
    budget_cache: Option<(Instant, u64, u64)>,
    moved_early: u64,
    moved_refused: u64,
    last_note: Option<Instant>,
}

struct State {
    insts: HashMap<Key, Inst>,
    devs: HashMap<Key, Dev>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { insts: HashMap::new(), devs: HashMap::new() }))
}

fn lock() -> std::sync::MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| "/tmp".into())
}

/// Hearth Memory's settings for games, read once per game.
fn config() -> &'static Config {
    static C: OnceLock<Config> = OnceLock::new();
    C.get_or_init(|| {
        if std::env::var("HEARTH_MEMORY_LAYER_OFF").map(|v| v == "1").unwrap_or(false) {
            return Config::default();
        }
        // what draws the screen never borrows RAM (a slow compositor would make everything lag)
        let exe = std::fs::read_link("/proc/self/exe").ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
        if policy::NEVER.iter().any(|n| exe == *n || exe.starts_with(&format!("{n}-"))) {
            return Config::default();
        }
        let dir = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home().join(".config"));
        // yours (Hearth Memory's settings), else the PC's (written with the system-wide layer, for its other people)
        std::fs::read_to_string(dir.join("hearth/memory-layer.json"))
            .or_else(|_| std::fs::read_to_string("/etc/hearth/memory-layer.json"))
            .map(|t| Config::from_json(&t))
            .unwrap_or_default()
    })
}

/// The PC's available RAM, read at most 4 times a second.
fn ram_free() -> u64 {
    static C: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    let mut c = C.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, v)) = *c {
        if t.elapsed() < Duration::from_millis(250) {
            return v;
        }
    }
    let v = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| policy::mem_available(&t)).unwrap_or(0);
    *c = Some((Instant::now(), v));
    v
}

/// Hearth Memory's notes for this game (~/.cache/hearth/memory/games/<program>.json): how much went to RAM. Written
/// at most every 5 seconds, and when the game closes.
fn note(d: &mut Dev, force: bool) {
    if !force && d.last_note.map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false) {
        return;
    }
    d.last_note = Some(Instant::now());
    let exe = std::fs::read_link("/proc/self/exe").ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "game".into());
    let game = std::env::var("SteamAppId").ok().filter(|s| !s.is_empty() && s != "0").map(|id| format!("steam-{id}")).unwrap_or_else(|| exe.clone());
    let dir = std::env::var_os("XDG_CACHE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("hearth/memory/games");
    let _ = std::fs::create_dir_all(&dir);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let card = d.card.map(|h| d.real.memory_heaps[h as usize].size).unwrap_or(0);
    let body = serde_json::json!({"program": exe, "game": game, "when": now, "card": card, "inRam": d.in_ram_total, "peakInRam": d.peak,
        "movedEarly": d.moved_early, "movedRefused": d.moved_refused, "open": !force});
    let f = dir.join(format!("{}.json", game.replace('/', "_")));
    let part = f.with_extension("json.part");
    if std::fs::write(&part, body.to_string()).is_ok() {
        let _ = std::fs::rename(&part, &f);
    }
}

unsafe fn find_pnext<T>(mut p: *const c_void, s: vk::StructureType) -> Option<*const T> {
    while !p.is_null() {
        let b = &*(p as *const vk::BaseInStructure);
        if b.s_type == s {
            return Some(p as *const T);
        }
        p = b.p_next as *const c_void;
    }
    None
}

unsafe fn pfn<T>(f: vk::PFN_vkVoidFunction) -> Option<T> {
    f.map(|f| std::mem::transmute_copy::<unsafe extern "system" fn(), T>(&f))
}

macro_rules! gipa {
    ($gipa:expr, $inst:expr, $name:literal) => {
        pfn(($gipa)($inst, concat!($name, "\0").as_ptr() as *const c_char))
    };
}
macro_rules! gdpa {
    ($gdpa:expr, $dev:expr, $name:literal) => {
        pfn(($gdpa)($dev, concat!($name, "\0").as_ptr() as *const c_char))
    };
}

// ---- instance ----

unsafe extern "system" fn create_instance(ci: *const vk::InstanceCreateInfo, alloc: *const vk::AllocationCallbacks, out: *mut vk::Instance) -> vk::Result {
    let mut p = (*ci).p_next;
    let mut link: *mut LayerInstanceCreateInfo = std::ptr::null_mut();
    while !p.is_null() {
        let l = p as *mut LayerInstanceCreateInfo;
        if (*l).s_type == vk::StructureType::LOADER_INSTANCE_CREATE_INFO && (*l).function == LAYER_LINK_INFO {
            link = l;
            break;
        }
        p = (*(p as *const vk::BaseInStructure)).p_next as *const c_void;
    }
    if link.is_null() || (*link).link.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    let next_gipa = (*(*link).link).next_gipa;
    (*link).link = (*(*link).link).next;
    let Some(next_create): Option<vk::PFN_vkCreateInstance> = gipa!(next_gipa, vk::Instance::null(), "vkCreateInstance") else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let r = next_create(ci, alloc, out);
    if r != vk::Result::SUCCESS {
        return r;
    }
    let inst = *out;
    let i = Inst {
        gipa: next_gipa,
        destroy: gipa!(next_gipa, inst, "vkDestroyInstance").expect("vkDestroyInstance"),
        props: gipa!(next_gipa, inst, "vkGetPhysicalDeviceMemoryProperties").expect("vkGetPhysicalDeviceMemoryProperties"),
        props2: gipa!(next_gipa, inst, "vkGetPhysicalDeviceMemoryProperties2").or_else(|| gipa!(next_gipa, inst, "vkGetPhysicalDeviceMemoryProperties2KHR")),
        create_device: gipa!(next_gipa, inst, "vkCreateDevice"),
    };
    lock().insts.insert(key(inst), i);
    r
}

unsafe extern "system" fn destroy_instance(inst: vk::Instance, alloc: *const vk::AllocationCallbacks) {
    let i = lock().insts.remove(&key(inst));
    if let Some(i) = i {
        (i.destroy)(inst, alloc);
    }
}

/// The real memory properties (not what games are told).
unsafe fn real_props(phys: vk::PhysicalDevice) -> Option<vk::PhysicalDeviceMemoryProperties> {
    let f = lock().insts.get(&key(phys)).map(|i| i.props)?;
    let mut p = vk::PhysicalDeviceMemoryProperties::default();
    f(phys, &mut p);
    Some(p)
}

/// RAM the layer has put in RAM for this physical device's devices (for the budget games are told).
fn in_ram_for(phys: vk::PhysicalDevice) -> u64 {
    lock().devs.values().filter(|d| d.phys == phys).map(|d| d.in_ram_total).sum()
}

unsafe extern "system" fn get_props(phys: vk::PhysicalDevice, out: *mut vk::PhysicalDeviceMemoryProperties) {
    let Some(real) = real_props(phys) else { return };
    *out = policy::told_props(&real, config());
}

unsafe extern "system" fn get_props2(phys: vk::PhysicalDevice, out: *mut vk::PhysicalDeviceMemoryProperties2) {
    let f = lock().insts.get(&key(phys)).and_then(|i| i.props2);
    let Some(f) = f else { return };
    f(phys, out);
    let real = (*out).memory_properties;
    let c = config();
    (*out).memory_properties = policy::told_props(&real, c);
    // the budget, when the game asked for it (VK_EXT_memory_budget)
    let mut p = (*out).p_next;
    while !p.is_null() {
        let b = &mut *(p as *mut vk::BaseOutStructure);
        if b.s_type == vk::StructureType::PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT {
            let mb = &mut *(p as *mut vk::PhysicalDeviceMemoryBudgetPropertiesEXT);
            policy::told_budget(&real, c, &mut mb.heap_budget, &mut mb.heap_usage, in_ram_for(phys), ram_free());
        }
        p = b.p_next as *mut c_void;
    }
}

// ---- device ----

unsafe extern "system" fn create_device(phys: vk::PhysicalDevice, ci: *const vk::DeviceCreateInfo, alloc: *const vk::AllocationCallbacks, out: *mut vk::Device) -> vk::Result {
    let mut p = (*ci).p_next;
    let mut link: *mut LayerDeviceCreateInfo = std::ptr::null_mut();
    while !p.is_null() {
        let l = p as *mut LayerDeviceCreateInfo;
        if (*l).s_type == vk::StructureType::LOADER_DEVICE_CREATE_INFO && (*l).function == LAYER_LINK_INFO {
            link = l;
            break;
        }
        p = (*(p as *const vk::BaseInStructure)).p_next as *const c_void;
    }
    if link.is_null() || (*link).link.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    let next_gipa = (*(*link).link).next_gipa;
    let next_gdpa = (*(*link).link).next_gdpa;
    (*link).link = (*(*link).link).next;
    let _ = next_gipa;
    let Some(next_create) = lock().insts.get(&key(phys)).and_then(|i| i.create_device) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let r = next_create(phys, ci, alloc, out);
    if r != vk::Result::SUCCESS {
        return r;
    }
    let dev = *out;
    let real = real_props(phys).unwrap_or_default();
    // the budget extension, when the game turned it on (the layer can't turn extensions on for it)
    let exts: &[*const c_char] = if (*ci).pp_enabled_extension_names.is_null() { &[] } else { std::slice::from_raw_parts((*ci).pp_enabled_extension_names, (*ci).enabled_extension_count as usize) };
    let budget_ext = exts.iter().any(|&e| !e.is_null() && CStr::from_ptr(e).to_bytes() == b"VK_EXT_memory_budget");
    let d = Dev {
        gdpa: next_gdpa,
        destroy: gdpa!(next_gdpa, dev, "vkDestroyDevice").expect("vkDestroyDevice"),
        alloc: gdpa!(next_gdpa, dev, "vkAllocateMemory").expect("vkAllocateMemory"),
        free: gdpa!(next_gdpa, dev, "vkFreeMemory").expect("vkFreeMemory"),
        create_image: gdpa!(next_gdpa, dev, "vkCreateImage").expect("vkCreateImage"),
        destroy_image: gdpa!(next_gdpa, dev, "vkDestroyImage").expect("vkDestroyImage"),
        buf_req: gdpa!(next_gdpa, dev, "vkGetBufferMemoryRequirements").expect("vkGetBufferMemoryRequirements"),
        img_req: gdpa!(next_gdpa, dev, "vkGetImageMemoryRequirements").expect("vkGetImageMemoryRequirements"),
        buf_req2: gdpa!(next_gdpa, dev, "vkGetBufferMemoryRequirements2").or_else(|| gdpa!(next_gdpa, dev, "vkGetBufferMemoryRequirements2KHR")),
        img_req2: gdpa!(next_gdpa, dev, "vkGetImageMemoryRequirements2").or_else(|| gdpa!(next_gdpa, dev, "vkGetImageMemoryRequirements2KHR")),
        dev_buf_req: gdpa!(next_gdpa, dev, "vkGetDeviceBufferMemoryRequirements").or_else(|| gdpa!(next_gdpa, dev, "vkGetDeviceBufferMemoryRequirementsKHR")),
        dev_img_req: gdpa!(next_gdpa, dev, "vkGetDeviceImageMemoryRequirements").or_else(|| gdpa!(next_gdpa, dev, "vkGetDeviceImageMemoryRequirementsKHR")),
        phys,
        card: policy::card_heap(&real),
        real,
        budget_ext,
        mask: [u32::MAX; 32],
        frame_images: HashMap::new(),
        in_ram: HashMap::new(),
        in_ram_total: 0,
        peak: 0,
        on_card: HashMap::new(),
        on_card_total: 0,
        budget_cache: None,
        moved_early: 0,
        moved_refused: 0,
        last_note: None,
    };
    lock().devs.insert(key(dev), d);
    r
}

unsafe extern "system" fn destroy_device(dev: vk::Device, alloc: *const vk::AllocationCallbacks) {
    let d = lock().devs.remove(&key(dev));
    if let Some(mut d) = d {
        if d.moved_early + d.moved_refused > 0 {
            note(&mut d, true);
        }
        (d.destroy)(dev, alloc);
    }
}

/// The card's heap now: (used, budget). The driver's budget when the game turned the extension on (cached 100 ms),
/// else the layer's own count against the heap's size.
unsafe fn card_now(d: &mut Dev, props2: Option<vk::PFN_vkGetPhysicalDeviceMemoryProperties2>) -> (u64, u64) {
    let Some(h) = d.card else { return (0, 0) };
    let h = h as usize;
    if let (true, Some(f)) = (d.budget_ext, props2) {
        if let Some((t, u, b)) = d.budget_cache {
            if t.elapsed() < Duration::from_millis(100) {
                return (u, b);
            }
        }
        let mut mb = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut p2 = vk::PhysicalDeviceMemoryProperties2 { p_next: &mut mb as *mut _ as *mut c_void, ..Default::default() };
        f(d.phys, &mut p2);
        let (u, b) = (mb.heap_usage[h], mb.heap_budget[h].min(d.real.memory_heaps[h].size));
        if b > 0 {
            d.budget_cache = Some((Instant::now(), u, b));
            return (u, b);
        }
    }
    (d.on_card_total, d.real.memory_heaps[h].size)
}

unsafe extern "system" fn allocate_memory(dev: vk::Device, ai: *const vk::MemoryAllocateInfo, alloc: *const vk::AllocationCallbacks, out: *mut vk::DeviceMemory) -> vk::Result {
    let c = *config();
    let props2 = {
        let s = lock();
        s.devs.get(&key(dev)).and_then(|d| s.insts.get(&key(d.phys))).and_then(|i| i.props2)
    };
    // decide (under the lock), allocate (outside it)
    let plan = {
        let mut s = lock();
        let Some(d) = s.devs.get_mut(&key(dev)) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
        let a = &*ai;
        let orig = a.memory_type_index;
        let on_card = d.card.map(|h| orig < d.real.memory_type_count && d.real.memory_types[orig as usize].heap_index == h).unwrap_or(false);
        let shared = find_pnext::<c_void>(a.p_next, vk::StructureType::EXPORT_MEMORY_ALLOCATE_INFO).is_some()
            || find_pnext::<c_void>(a.p_next, vk::StructureType::IMPORT_MEMORY_FD_INFO_KHR).is_some()
            || find_pnext::<c_void>(a.p_next, vk::StructureType::IMPORT_MEMORY_HOST_POINTER_INFO_EXT).is_some();
        if !c.on || !on_card || shared {
            None
        } else {
            let mut allowed = d.mask[orig as usize & 31];
            let mut frame = false;
            if let Some(ded) = find_pnext::<vk::MemoryDedicatedAllocateInfo>(a.p_next, vk::StructureType::MEMORY_DEDICATED_ALLOCATE_INFO) {
                let ded = &*ded;
                let mut req = vk::MemoryRequirements::default();
                if ded.image != vk::Image::null() {
                    frame = d.frame_images.contains_key(&vk::Handle::as_raw(ded.image));
                    (d.img_req)(dev, ded.image, &mut req);
                    allowed &= req.memory_type_bits;
                } else if ded.buffer != vk::Buffer::null() {
                    (d.buf_req)(dev, ded.buffer, &mut req);
                    allowed &= req.memory_type_bits;
                }
            }
            if let Some(pr) = find_pnext::<vk::MemoryPriorityAllocateInfoEXT>(a.p_next, vk::StructureType::MEMORY_PRIORITY_ALLOCATE_INFO_EXT) {
                frame |= (*pr).priority > 0.75;
            }
            let stand = policy::stand_in(&d.real, orig, allowed);
            let (used, budget) = card_now(d, props2);
            let free = ram_free();
            let early = stand.is_some() && policy::place(&c, a.allocation_size, used, budget, d.in_ram_total, free, frame) == policy::Place::RamEarly;
            Some((d.alloc, stand, early))
        }
    };
    let next_alloc = match &plan {
        Some((f, ..)) => *f,
        None => {
            let f = lock().devs.get(&key(dev)).map(|d| d.alloc);
            let Some(f) = f else { return vk::Result::ERROR_INITIALIZATION_FAILED };
            return f(dev, ai, alloc, out);
        }
    };
    let (stand, early) = plan.map(|p| (p.1, p.2)).unwrap_or((None, false));
    let size = (*ai).allocation_size;
    let in_ram = |t: u32| {
        let mut a2 = *ai;
        a2.memory_type_index = t;
        next_alloc(dev, &a2, alloc, out)
    };
    if let (true, Some(t)) = (early, stand) {
        if in_ram(t) == vk::Result::SUCCESS {
            let mut s = lock();
            if let Some(d) = s.devs.get_mut(&key(dev)) {
                d.in_ram.insert(vk::Handle::as_raw(*out), size);
                d.in_ram_total += size;
                d.peak = d.peak.max(d.in_ram_total);
                d.moved_early += 1;
                note(d, false);
            }
            return vk::Result::SUCCESS;
        }
    }
    let r = next_alloc(dev, ai, alloc, out);
    if r == vk::Result::SUCCESS {
        let mut s = lock();
        if let Some(d) = s.devs.get_mut(&key(dev)) {
            d.on_card.insert(vk::Handle::as_raw(*out), size);
            d.on_card_total += size;
        }
        return r;
    }
    // the card is full: RAM rather than the game failing (its frame too, as a last resort)
    if r == vk::Result::ERROR_OUT_OF_DEVICE_MEMORY {
        if let Some(t) = stand {
            let ok = { let s = lock(); s.devs.get(&key(dev)).map(|d| policy::ram_after_refusal(&c, size, d.in_ram_total, ram_free())).unwrap_or(false) };
            if ok && in_ram(t) == vk::Result::SUCCESS {
                let mut s = lock();
                if let Some(d) = s.devs.get_mut(&key(dev)) {
                    d.in_ram.insert(vk::Handle::as_raw(*out), size);
                    d.in_ram_total += size;
                d.peak = d.peak.max(d.in_ram_total);
                    d.moved_refused += 1;
                    note(d, false);
                }
                return vk::Result::SUCCESS;
            }
        }
    }
    r
}

unsafe extern "system" fn free_memory(dev: vk::Device, mem: vk::DeviceMemory, alloc: *const vk::AllocationCallbacks) {
    let f = {
        let mut s = lock();
        let Some(d) = s.devs.get_mut(&key(dev)) else { return };
        let raw = vk::Handle::as_raw(mem);
        if let Some(n) = d.in_ram.remove(&raw) {
            d.in_ram_total = d.in_ram_total.saturating_sub(n);
        }
        if let Some(n) = d.on_card.remove(&raw) {
            d.on_card_total = d.on_card_total.saturating_sub(n);
        }
        d.free
    };
    f(dev, mem, alloc);
}

unsafe extern "system" fn create_image(dev: vk::Device, ci: *const vk::ImageCreateInfo, alloc: *const vk::AllocationCallbacks, out: *mut vk::Image) -> vk::Result {
    let Some(f) = lock().devs.get(&key(dev)).map(|d| d.create_image) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
    let r = f(dev, ci, alloc, out);
    let frame = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::STORAGE;
    if r == vk::Result::SUCCESS && (*ci).usage.intersects(frame) {
        if let Some(d) = lock().devs.get_mut(&key(dev)) {
            d.frame_images.insert(vk::Handle::as_raw(*out), ());
        }
    }
    r
}

unsafe extern "system" fn destroy_image(dev: vk::Device, img: vk::Image, alloc: *const vk::AllocationCallbacks) {
    let f = {
        let mut s = lock();
        let Some(d) = s.devs.get_mut(&key(dev)) else { return };
        d.frame_images.remove(&vk::Handle::as_raw(img));
        d.destroy_image
    };
    f(dev, img, alloc);
}

fn narrow(dev: vk::Device, bits: u32) {
    if let Some(d) = lock().devs.get_mut(&unsafe { key(dev) }) {
        policy::narrow(&mut d.mask, bits);
    }
}

unsafe extern "system" fn buf_req(dev: vk::Device, b: vk::Buffer, out: *mut vk::MemoryRequirements) {
    let Some(f) = lock().devs.get(&key(dev)).map(|d| d.buf_req) else { return };
    f(dev, b, out);
    narrow(dev, (*out).memory_type_bits);
}
unsafe extern "system" fn img_req(dev: vk::Device, i: vk::Image, out: *mut vk::MemoryRequirements) {
    let Some(f) = lock().devs.get(&key(dev)).map(|d| d.img_req) else { return };
    f(dev, i, out);
    narrow(dev, (*out).memory_type_bits);
}
unsafe extern "system" fn buf_req2(dev: vk::Device, i: *const vk::BufferMemoryRequirementsInfo2, out: *mut vk::MemoryRequirements2) {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.buf_req2) else { return };
    f(dev, i, out);
    narrow(dev, (*out).memory_requirements.memory_type_bits);
}
unsafe extern "system" fn img_req2(dev: vk::Device, i: *const vk::ImageMemoryRequirementsInfo2, out: *mut vk::MemoryRequirements2) {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.img_req2) else { return };
    f(dev, i, out);
    narrow(dev, (*out).memory_requirements.memory_type_bits);
}
unsafe extern "system" fn dev_buf_req(dev: vk::Device, i: *const vk::DeviceBufferMemoryRequirements, out: *mut vk::MemoryRequirements2) {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.dev_buf_req) else { return };
    f(dev, i, out);
    narrow(dev, (*out).memory_requirements.memory_type_bits);
}
unsafe extern "system" fn dev_img_req(dev: vk::Device, i: *const vk::DeviceImageMemoryRequirements, out: *mut vk::MemoryRequirements2) {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.dev_img_req) else { return };
    f(dev, i, out);
    narrow(dev, (*out).memory_requirements.memory_type_bits);
}

// ---- lookup ----

unsafe fn ours(name: &[u8]) -> vk::PFN_vkVoidFunction {
    macro_rules! f {
        ($f:expr) => {
            Some(std::mem::transmute::<*const (), unsafe extern "system" fn()>($f as *const ()))
        };
    }
    match name {
        b"vkGetInstanceProcAddr" => f!(vkGetInstanceProcAddr),
        b"vkGetDeviceProcAddr" => f!(vkGetDeviceProcAddr),
        b"vkCreateInstance" => f!(create_instance),
        b"vkDestroyInstance" => f!(destroy_instance),
        b"vkCreateDevice" => f!(create_device),
        b"vkGetPhysicalDeviceMemoryProperties" => f!(get_props),
        b"vkGetPhysicalDeviceMemoryProperties2" | b"vkGetPhysicalDeviceMemoryProperties2KHR" => f!(get_props2),
        _ => dev_ours(name),
    }
}

unsafe fn dev_ours(name: &[u8]) -> vk::PFN_vkVoidFunction {
    macro_rules! f {
        ($f:expr) => {
            Some(std::mem::transmute::<*const (), unsafe extern "system" fn()>($f as *const ()))
        };
    }
    match name {
        b"vkGetDeviceProcAddr" => f!(vkGetDeviceProcAddr),
        b"vkDestroyDevice" => f!(destroy_device),
        b"vkAllocateMemory" => f!(allocate_memory),
        b"vkFreeMemory" => f!(free_memory),
        b"vkCreateImage" => f!(create_image),
        b"vkDestroyImage" => f!(destroy_image),
        b"vkGetBufferMemoryRequirements" => f!(buf_req),
        b"vkGetImageMemoryRequirements" => f!(img_req),
        b"vkGetBufferMemoryRequirements2" | b"vkGetBufferMemoryRequirements2KHR" => f!(buf_req2),
        b"vkGetImageMemoryRequirements2" | b"vkGetImageMemoryRequirements2KHR" => f!(img_req2),
        b"vkGetDeviceBufferMemoryRequirements" | b"vkGetDeviceBufferMemoryRequirementsKHR" => f!(dev_buf_req),
        b"vkGetDeviceImageMemoryRequirements" | b"vkGetDeviceImageMemoryRequirementsKHR" => f!(dev_img_req),
        _ => None,
    }
}

#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(inst: vk::Instance, name: *const c_char) -> vk::PFN_vkVoidFunction {
    if name.is_null() {
        return None;
    }
    let n = CStr::from_ptr(name).to_bytes();
    if let Some(f) = ours(n) {
        // a device function asked for at the instance level: ours only where the driver has it too
        if dev_ours(n).is_none() || inst == vk::Instance::null() || next_has(inst, name) {
            return Some(f);
        }
        return None;
    }
    if inst == vk::Instance::null() {
        return None;
    }
    let g = lock().insts.get(&key(inst)).map(|i| i.gipa);
    g.and_then(|g| g(inst, name))
}

unsafe fn next_has(inst: vk::Instance, name: *const c_char) -> bool {
    let g = lock().insts.get(&key(inst)).map(|i| i.gipa);
    g.map(|g| g(inst, name).is_some()).unwrap_or(true)
}

#[no_mangle]
pub unsafe extern "system" fn vkGetDeviceProcAddr(dev: vk::Device, name: *const c_char) -> vk::PFN_vkVoidFunction {
    if name.is_null() {
        return None;
    }
    let n = CStr::from_ptr(name).to_bytes();
    let g = lock().devs.get(&key(dev)).map(|d| d.gdpa);
    let Some(g) = g else { return None };
    let next = g(dev, name);
    // ours only where the driver has the function too (so a game that checks for it isn't misled)
    if next.is_some() {
        if let Some(f) = dev_ours(n) {
            return Some(f);
        }
    }
    next
}

#[no_mangle]
pub unsafe extern "system" fn vkNegotiateLoaderLayerInterfaceVersion(n: *mut NegotiateLayerInterface) -> vk::Result {
    if n.is_null() || (*n).s_type != 1 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    if (*n).version >= 2 {
        (*n).version = 2;
        (*n).gipa = Some(vkGetInstanceProcAddr);
        (*n).gdpa = Some(vkGetDeviceProcAddr);
        (*n).gpdpa = std::ptr::null();
    }
    vk::Result::SUCCESS
}
