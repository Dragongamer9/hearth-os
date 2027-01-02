//! The pool layer (VK_LAYER_BRACKHORN_memory): a game gets the graphics card's memory and a share of the PC's as one pool.
//!
//! It's a Vulkan layer that is never loaded by itself: Vulkan's loader only takes it where BRACKHORN_GAME_MEMORY=1 is set, and only
//! `brackhorn-memory game` sets that, for a game somebody turned it on for and that has no guard against cheating (../src/games.rs). It:
//! - tells the game the card has its own memory and the share of the PC's, so it doesn't take the card for full;
//! - puts new memory in the PC's once the card is 80 % full, in a kind of memory everything that used the card's allows;
//! - when the driver has none left on the card, tries the PC's before the game is told no;
//! - keeps the picture itself on the card (what's drawn into, depth, what the game calls important), and memory shared with other programs;
//! - leaves the processor its 4 GB, never lends more than the share, and where anything is odd does what the driver would.
//! Graphics that share the PC's memory already (one heap for everything) are left alone.

#![allow(clippy::missing_safety_doc)]

#[macro_use]
pub mod chain;
pub mod policy;

use ash::vk;
use chain::*;
use policy::Config;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// ---- what the layer keeps ----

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
    bind_buf: vk::PFN_vkBindBufferMemory,
    bind_img: vk::PFN_vkBindImageMemory,
    bind_buf2: Option<vk::PFN_vkBindBufferMemory2>,
    bind_img2: Option<vk::PFN_vkBindImageMemory2>,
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
    /// what was put in the PC's memory: memory → (bytes, the kind of memory it really is)
    in_ram: HashMap<u64, (u64, u32)>,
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

/// What this game may have, read once.
fn config() -> &'static Config {
    static C: OnceLock<Config> = OnceLock::new();
    C.get_or_init(|| {
        let exe = std::fs::read_link("/proc/self/exe").ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
        if policy::NEVER.iter().any(|n| exe == *n || exe.starts_with(&format!("{n}-"))) {
            return Config::default();
        }
        std::env::var("BRACKHORN_GAME_MEMORY_SET").map(|t| Config::from_json(&t)).unwrap_or_default()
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

/// What went to the PC's memory, for the Memory app (~/.cache/brackhorn/memory/<game>.json): every 5 seconds at most, and at the end.
fn note(d: &mut Dev, last: bool) {
    if !last && d.last_note.map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false) {
        return;
    }
    d.last_note = Some(Instant::now());
    let Some(dir) = std::env::var_os("XDG_CACHE_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache"))) else { return };
    let dir = dir.join("brackhorn/memory");
    let _ = std::fs::create_dir_all(&dir);
    let exe = std::fs::read_link("/proc/self/exe").ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "game".into());
    let game = std::env::var("SteamAppId").ok().filter(|s| !s.is_empty() && s != "0").map(|id| format!("steam-{id}")).unwrap_or_else(|| exe.clone());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let card = d.card.map(|h| d.real.memory_heaps[h as usize].size).unwrap_or(0);
    let body = serde_json::json!({"program": exe, "game": game, "when": now, "card": card, "inRam": d.in_ram_total, "most": d.peak,
        "early": d.moved_early, "refused": d.moved_refused, "open": !last});
    let f = dir.join(format!("{}.json", game.replace('/', "_")));
    let part = dir.join(format!(".{}.{}", game.replace('/', "_"), std::process::id()));
    if std::fs::write(&part, body.to_string()).is_ok() {
        let _ = std::fs::rename(&part, &f);
    }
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
        bind_buf: gdpa!(next_gdpa, dev, "vkBindBufferMemory").expect("vkBindBufferMemory"),
        bind_img: gdpa!(next_gdpa, dev, "vkBindImageMemory").expect("vkBindImageMemory"),
        bind_buf2: gdpa!(next_gdpa, dev, "vkBindBufferMemory2").or_else(|| gdpa!(next_gdpa, dev, "vkBindBufferMemory2KHR")),
        bind_img2: gdpa!(next_gdpa, dev, "vkBindImageMemory2").or_else(|| gdpa!(next_gdpa, dev, "vkBindImageMemory2KHR")),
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
    let a = &*ai;
    let size = a.allocation_size;
    // Decided under the lock, done outside it. What goes to the PC's memory is counted before it's asked for: two threads at once never
    // lend more than the share.
    let (f, stand, early) = {
        let mut s = lock();
        let Some(d) = s.devs.get_mut(&key(dev)) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
        let orig = a.memory_type_index;
        let on_card = d.card.map(|h| orig < d.real.memory_type_count && d.real.memory_types[orig as usize].heap_index == h).unwrap_or(false);
        let shared = find_pnext::<c_void>(a.p_next, vk::StructureType::EXPORT_MEMORY_ALLOCATE_INFO).is_some()
            || find_pnext::<c_void>(a.p_next, vk::StructureType::IMPORT_MEMORY_FD_INFO_KHR).is_some()
            || find_pnext::<c_void>(a.p_next, vk::StructureType::IMPORT_MEMORY_HOST_POINTER_INFO_EXT).is_some();
        if !on_card {
            (d.alloc, None, false)
        } else if !c.on || shared {
            (d.alloc, None, false)
        } else {
            let mut allowed = d.mask[orig as usize & 31];
            let mut known = policy::known(&d.mask, orig);
            let mut frame = false;
            if let Some(ded) = find_pnext::<vk::MemoryDedicatedAllocateInfo>(a.p_next, vk::StructureType::MEMORY_DEDICATED_ALLOCATE_INFO) {
                let ded = &*ded;
                let mut req = vk::MemoryRequirements::default();
                if ded.image != vk::Image::null() {
                    frame = d.frame_images.contains_key(&vk::Handle::as_raw(ded.image));
                    (d.img_req)(dev, ded.image, &mut req);
                } else if ded.buffer != vk::Buffer::null() {
                    (d.buf_req)(dev, ded.buffer, &mut req);
                }
                if req.memory_type_bits != 0 {
                    // made for one thing: what that allows is all that counts
                    allowed = req.memory_type_bits;
                    known = true;
                }
            }
            if let Some(pr) = find_pnext::<vk::MemoryPriorityAllocateInfoEXT>(a.p_next, vk::StructureType::MEMORY_PRIORITY_ALLOCATE_INFO_EXT) {
                frame |= (*pr).priority > 0.75;
            }
            let stand = known.then(|| policy::stand_in(&d.real, orig, allowed)).flatten();
            let (used, budget) = card_now(d, props2);
            let early = stand.is_some() && policy::place(&c, size, used, budget, d.in_ram_total, ram_free(), frame) == policy::Place::RamEarly;
            if early {
                d.in_ram_total += size;
            }
            (d.alloc, stand, early)
        }
    };
    let in_ram = |t: u32| {
        let mut a2 = *ai;
        a2.memory_type_index = t;
        let r = f(dev, &a2, alloc, out);
        if let Some(d) = lock().devs.get_mut(&key(dev)) {
            if r == vk::Result::SUCCESS {
                d.in_ram.insert(vk::Handle::as_raw(*out), (size, t));
                d.peak = d.peak.max(d.in_ram_total);
                if early { d.moved_early += 1 } else { d.moved_refused += 1 }
                note(d, false);
            } else {
                d.in_ram_total = d.in_ram_total.saturating_sub(size);
            }
        }
        r
    };
    if let (true, Some(t)) = (early, stand) {
        if in_ram(t) == vk::Result::SUCCESS {
            return vk::Result::SUCCESS;
        }
    }
    let r = f(dev, ai, alloc, out);
    if r == vk::Result::SUCCESS {
        if let Some(d) = lock().devs.get_mut(&key(dev)) {
            if d.card.is_some_and(|h| d.real.memory_types[a.memory_type_index as usize & 31].heap_index == h) {
                d.on_card.insert(vk::Handle::as_raw(*out), size);
                d.on_card_total += size;
                // What the driver said is up to 100 ms old: many pieces asked for in that time count too.
                if let Some(b) = &mut d.budget_cache {
                    b.1 += size;
                }
            }
        }
        return r;
    }
    // The card is full: the PC's memory rather than the game failing (its picture too, when nothing else is left).
    if let (vk::Result::ERROR_OUT_OF_DEVICE_MEMORY, Some(t), false) = (r, stand, early) {
        let ok = lock().devs.get_mut(&key(dev)).map(|d| {
            let ok = policy::ram_after_refusal(&c, size, d.in_ram_total, ram_free());
            if ok {
                d.in_ram_total += size;
            }
            ok
        });
        if ok == Some(true) && in_ram(t) == vk::Result::SUCCESS {
            return vk::Result::SUCCESS;
        }
    }
    r
}

/// Whether memory that was put in the PC's can hold this after all. Something that only fits the card can come later than the memory it
/// goes in: then the game is told "no memory" for that one, an answer it knows, instead of the driver getting something it can't do.
fn fits(dev: vk::Device, mem: vk::DeviceMemory, bits: impl FnOnce(&Dev) -> u32) -> bool {
    let s = lock();
    let Some(d) = s.devs.get(&unsafe { key(dev) }) else { return true };
    match d.in_ram.get(&vk::Handle::as_raw(mem)) {
        Some(&(_, t)) => bits(d) & (1 << t) != 0,
        None => true,
    }
}
unsafe fn bits_of_buffer(d: &Dev, dev: vk::Device, b: vk::Buffer) -> u32 {
    let mut r = vk::MemoryRequirements::default();
    (d.buf_req)(dev, b, &mut r);
    r.memory_type_bits
}
unsafe fn bits_of_image(d: &Dev, dev: vk::Device, i: vk::Image) -> u32 {
    let mut r = vk::MemoryRequirements::default();
    (d.img_req)(dev, i, &mut r);
    r.memory_type_bits
}

unsafe extern "system" fn bind_buf(dev: vk::Device, b: vk::Buffer, mem: vk::DeviceMemory, off: vk::DeviceSize) -> vk::Result {
    let Some(f) = lock().devs.get(&key(dev)).map(|d| d.bind_buf) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
    if !fits(dev, mem, |d| bits_of_buffer(d, dev, b)) {
        return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
    }
    f(dev, b, mem, off)
}
unsafe extern "system" fn bind_img(dev: vk::Device, i: vk::Image, mem: vk::DeviceMemory, off: vk::DeviceSize) -> vk::Result {
    let Some(f) = lock().devs.get(&key(dev)).map(|d| d.bind_img) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
    if !fits(dev, mem, |d| bits_of_image(d, dev, i)) {
        return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
    }
    f(dev, i, mem, off)
}
unsafe extern "system" fn bind_buf2(dev: vk::Device, n: u32, p: *const vk::BindBufferMemoryInfo) -> vk::Result {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.bind_buf2) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
    let all = if n == 0 { &[] } else { std::slice::from_raw_parts(p, n as usize) };
    if !all.iter().all(|x| fits(dev, x.memory, |d| bits_of_buffer(d, dev, x.buffer))) {
        return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
    }
    f(dev, n, p)
}
unsafe extern "system" fn bind_img2(dev: vk::Device, n: u32, p: *const vk::BindImageMemoryInfo) -> vk::Result {
    let Some(f) = lock().devs.get(&key(dev)).and_then(|d| d.bind_img2) else { return vk::Result::ERROR_INITIALIZATION_FAILED };
    let all = if n == 0 { &[] } else { std::slice::from_raw_parts(p, n as usize) };
    if !all.iter().all(|x| x.memory == vk::DeviceMemory::null() || fits(dev, x.memory, |d| bits_of_image(d, dev, x.image))) {
        return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
    }
    f(dev, n, p)
}

unsafe extern "system" fn free_memory(dev: vk::Device, mem: vk::DeviceMemory, alloc: *const vk::AllocationCallbacks) {
    let f = {
        let mut s = lock();
        let Some(d) = s.devs.get_mut(&key(dev)) else { return };
        let raw = vk::Handle::as_raw(mem);
        if let Some((n, _)) = d.in_ram.remove(&raw) {
            d.in_ram_total = d.in_ram_total.saturating_sub(n);
        }
        if let Some(n) = d.on_card.remove(&raw) {
            d.on_card_total = d.on_card_total.saturating_sub(n);
            if let Some(b) = &mut d.budget_cache {
                b.1 = b.1.saturating_sub(n);
            }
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
        b"vkBindBufferMemory" => f!(bind_buf),
        b"vkBindImageMemory" => f!(bind_img),
        b"vkBindBufferMemory2" | b"vkBindBufferMemory2KHR" => f!(bind_buf2),
        b"vkBindImageMemory2" | b"vkBindImageMemory2KHR" => f!(bind_img2),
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
