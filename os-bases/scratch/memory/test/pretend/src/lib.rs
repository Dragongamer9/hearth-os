//! The processor's own Vulkan dressed up as a graphics card with PRETEND_CARD_MB of its own memory (VK_LAYER_TEST_pretend), for the tests:
//! kinds 0 (on the card), 1 (the PC's) and 2 (on the card, and the processor can write it). Past its size it says it's full. What's drawn
//! into only fits the card. A file (PRETEND_CARD_FILE) makes it go wrong while it runs: "full" (others use it all), "lost" (the driver
//! starts over), "stuck" (it never answers).
#![allow(clippy::missing_safety_doc)]

#[macro_use]
#[path = "../../../layer/src/chain.rs"]
mod chain;

use ash::vk;
use chain::*;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

struct Inst {
    gipa: vk::PFN_vkGetInstanceProcAddr,
    props: vk::PFN_vkGetPhysicalDeviceMemoryProperties,
    props2: Option<vk::PFN_vkGetPhysicalDeviceMemoryProperties2>,
    create: vk::PFN_vkCreateDevice,
}
#[derive(Clone, Copy)]
struct Dev {
    gdpa: vk::PFN_vkGetDeviceProcAddr,
    alloc: vk::PFN_vkAllocateMemory,
    free: vk::PFN_vkFreeMemory,
    breq: vk::PFN_vkGetBufferMemoryRequirements,
    ireq: vk::PFN_vkGetImageMemoryRequirements,
    breq2: Option<vk::PFN_vkGetBufferMemoryRequirements2>,
    ireq2: Option<vk::PFN_vkGetImageMemoryRequirements2>,
    image: vk::PFN_vkCreateImage,
    submit: vk::PFN_vkQueueSubmit,
    destroy: vk::PFN_vkDestroyDevice,
}
static INSTS: Mutex<Vec<(Key, Inst)>> = Mutex::new(Vec::new());
static DEVS: Mutex<Vec<(Key, Dev)>> = Mutex::new(Vec::new());
static MEM: Mutex<Option<HashMap<u64, (u64, bool)>>> = Mutex::new(None);
static DRAWN: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static CARD: AtomicU64 = AtomicU64::new(0);
static RAM: AtomicU64 = AtomicU64::new(0);

fn size() -> u64 {
    std::env::var("PRETEND_CARD_MB").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(512) << 20
}
fn wrong() -> String {
    std::env::var("PRETEND_CARD_FILE").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().trim().to_string()
}
fn dev(k: Key) -> Dev {
    DEVS.lock().unwrap().iter().find(|d| d.0 == k).expect("a device").1
}

unsafe extern "system" fn create_instance(ci: *const vk::InstanceCreateInfo, a: *const vk::AllocationCallbacks, out: *mut vk::Instance) -> vk::Result {
    let mut p = (*ci).p_next as *mut LayerInstanceCreateInfo;
    while !p.is_null() && !((*p).s_type == vk::StructureType::LOADER_INSTANCE_CREATE_INFO && (*p).function == LAYER_LINK_INFO) {
        p = (*p).p_next as *mut LayerInstanceCreateInfo;
    }
    let gipa = (*(*p).link).next_gipa;
    (*p).link = (*(*p).link).next;
    let create: vk::PFN_vkCreateInstance = gipa!(gipa, vk::Instance::null(), "vkCreateInstance").unwrap();
    let r = create(ci, a, out);
    if r == vk::Result::SUCCESS {
        let i = Inst {
            gipa,
            props: gipa!(gipa, *out, "vkGetPhysicalDeviceMemoryProperties").unwrap(),
            props2: gipa!(gipa, *out, "vkGetPhysicalDeviceMemoryProperties2"),
            create: gipa!(gipa, *out, "vkCreateDevice").unwrap(),
        };
        let k = key(*out);
        let mut l = INSTS.lock().unwrap();
        l.retain(|x| x.0 != k);
        l.push((k, i));
    }
    r
}

fn dress(p: &mut vk::PhysicalDeviceMemoryProperties) {
    use vk::MemoryPropertyFlags as F;
    let ram = p.memory_heaps[0].size;
    *p = Default::default();
    (p.memory_type_count, p.memory_heap_count) = (3, 2);
    p.memory_types[0] = vk::MemoryType { property_flags: F::DEVICE_LOCAL, heap_index: 0 };
    p.memory_types[1] = vk::MemoryType { property_flags: F::HOST_VISIBLE | F::HOST_COHERENT | F::HOST_CACHED, heap_index: 1 };
    p.memory_types[2] = vk::MemoryType { property_flags: F::DEVICE_LOCAL | F::HOST_VISIBLE | F::HOST_COHERENT, heap_index: 0 };
    p.memory_heaps[0] = vk::MemoryHeap { size: size(), flags: vk::MemoryHeapFlags::DEVICE_LOCAL };
    p.memory_heaps[1] = vk::MemoryHeap { size: ram, flags: vk::MemoryHeapFlags::empty() };
}

unsafe extern "system" fn props(pd: vk::PhysicalDevice, out: *mut vk::PhysicalDeviceMemoryProperties) {
    let f = INSTS.lock().unwrap().iter().find(|i| i.0 == key(pd)).unwrap().1.props;
    f(pd, out);
    dress(&mut *out);
}
unsafe extern "system" fn props2(pd: vk::PhysicalDevice, out: *mut vk::PhysicalDeviceMemoryProperties2) {
    let f = INSTS.lock().unwrap().iter().find(|i| i.0 == key(pd)).unwrap().1.props2.unwrap();
    f(pd, out);
    dress(&mut (*out).memory_properties);
    let mut p = (*out).p_next as *mut vk::BaseOutStructure;
    while !p.is_null() {
        if (*p).s_type == vk::StructureType::PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT {
            let b = &mut *(p as *mut vk::PhysicalDeviceMemoryBudgetPropertiesEXT);
            b.heap_usage[0] = CARD.load(Relaxed);
            b.heap_budget[0] = if wrong() == "full" { CARD.load(Relaxed) } else { size() };
            b.heap_usage[1] = RAM.load(Relaxed);
            b.heap_budget[1] = (*out).memory_properties.memory_heaps[1].size;
        }
        p = (*p).p_next;
    }
}

unsafe extern "system" fn create_device(pd: vk::PhysicalDevice, ci: *const vk::DeviceCreateInfo, a: *const vk::AllocationCallbacks, out: *mut vk::Device) -> vk::Result {
    let mut p = (*ci).p_next as *mut LayerDeviceCreateInfo;
    while !p.is_null() && !((*p).s_type == vk::StructureType::LOADER_DEVICE_CREATE_INFO && (*p).function == LAYER_LINK_INFO) {
        p = (*p).p_next as *mut LayerDeviceCreateInfo;
    }
    let g = (*(*p).link).next_gdpa;
    (*p).link = (*(*p).link).next;
    let create = INSTS.lock().unwrap().iter().find(|i| i.0 == key(pd)).unwrap().1.create;
    let r = create(pd, ci, a, out);
    if r == vk::Result::SUCCESS {
        let d = *out;
        let x = Dev {
            gdpa: g,
            alloc: gdpa!(g, d, "vkAllocateMemory").unwrap(),
            free: gdpa!(g, d, "vkFreeMemory").unwrap(),
            breq: gdpa!(g, d, "vkGetBufferMemoryRequirements").unwrap(),
            ireq: gdpa!(g, d, "vkGetImageMemoryRequirements").unwrap(),
            breq2: gdpa!(g, d, "vkGetBufferMemoryRequirements2"),
            ireq2: gdpa!(g, d, "vkGetImageMemoryRequirements2"),
            image: gdpa!(g, d, "vkCreateImage").unwrap(),
            submit: gdpa!(g, d, "vkQueueSubmit").unwrap(),
            destroy: gdpa!(g, d, "vkDestroyDevice").unwrap(),
        };
        let k = key(d);
        let mut l = DEVS.lock().unwrap();
        l.retain(|x| x.0 != k);
        l.push((k, x));
    }
    r
}
unsafe extern "system" fn destroy_device(d: vk::Device, a: *const vk::AllocationCallbacks) {
    eprintln!("pretend card: {} MB on the card, {} MB in the PC's memory at the end", CARD.load(Relaxed) >> 20, RAM.load(Relaxed) >> 20);
    (dev(key(d)).destroy)(d, a)
}

unsafe extern "system" fn allocate(d: vk::Device, ai: *const vk::MemoryAllocateInfo, a: *const vk::AllocationCallbacks, out: *mut vk::DeviceMemory) -> vk::Result {
    let (n, on_card) = ((*ai).allocation_size, (*ai).memory_type_index != 1);
    let t = if on_card { &CARD } else { &RAM };
    if t.fetch_add(n, Relaxed) + n > size() && on_card {
        t.fetch_sub(n, Relaxed);
        return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
    }
    let mut ai = *ai;
    ai.memory_type_index = 0;
    let r = (dev(key(d)).alloc)(d, &ai, a, out);
    if r == vk::Result::SUCCESS {
        MEM.lock().unwrap().get_or_insert_with(HashMap::new).insert(vk::Handle::as_raw(*out), (n, on_card));
    } else {
        t.fetch_sub(n, Relaxed);
    }
    r
}
unsafe extern "system" fn free(d: vk::Device, m: vk::DeviceMemory, a: *const vk::AllocationCallbacks) {
    if let Some((n, on_card)) = MEM.lock().unwrap().as_mut().and_then(|h| h.remove(&vk::Handle::as_raw(m))) {
        if on_card { &CARD } else { &RAM }.fetch_sub(n, Relaxed);
    }
    (dev(key(d)).free)(d, m, a)
}
unsafe extern "system" fn image(d: vk::Device, ci: *const vk::ImageCreateInfo, a: *const vk::AllocationCallbacks, out: *mut vk::Image) -> vk::Result {
    let r = (dev(key(d)).image)(d, ci, a, out);
    if r == vk::Result::SUCCESS && (*ci).usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) && (*ci).usage.contains(vk::ImageUsageFlags::INPUT_ATTACHMENT) {
        DRAWN.lock().unwrap().push(vk::Handle::as_raw(*out));
    }
    r
}
fn image_bits(i: vk::Image) -> u32 {
    if DRAWN.lock().unwrap().contains(&vk::Handle::as_raw(i)) { 0b101 } else { 0b111 }
}
unsafe extern "system" fn breq(d: vk::Device, b: vk::Buffer, out: *mut vk::MemoryRequirements) {
    (dev(key(d)).breq)(d, b, out);
    (*out).memory_type_bits = 0b111;
}
unsafe extern "system" fn ireq(d: vk::Device, i: vk::Image, out: *mut vk::MemoryRequirements) {
    (dev(key(d)).ireq)(d, i, out);
    (*out).memory_type_bits = image_bits(i);
}
unsafe extern "system" fn breq2(d: vk::Device, i: *const vk::BufferMemoryRequirementsInfo2, out: *mut vk::MemoryRequirements2) {
    (dev(key(d)).breq2.unwrap())(d, i, out);
    (*out).memory_requirements.memory_type_bits = 0b111;
}
unsafe extern "system" fn ireq2(d: vk::Device, i: *const vk::ImageMemoryRequirementsInfo2, out: *mut vk::MemoryRequirements2) {
    (dev(key(d)).ireq2.unwrap())(d, i, out);
    (*out).memory_requirements.memory_type_bits = image_bits((*i).image);
}
unsafe extern "system" fn submit(q: vk::Queue, n: u32, s: *const vk::SubmitInfo, f: vk::Fence) -> vk::Result {
    match wrong().as_str() {
        "lost" => return vk::Result::ERROR_DEVICE_LOST,
        "stuck" => std::thread::sleep(std::time::Duration::from_secs(3600)),
        _ => {}
    }
    (dev(key(q)).submit)(q, n, s, f)
}

unsafe fn ours(n: &[u8]) -> vk::PFN_vkVoidFunction {
    macro_rules! f {
        ($f:expr) => {
            Some(std::mem::transmute::<*const (), unsafe extern "system" fn()>($f as *const ()))
        };
    }
    match n {
        b"vkGetInstanceProcAddr" => f!(vkGetInstanceProcAddr),
        b"vkCreateInstance" => f!(create_instance),
        b"vkCreateDevice" => f!(create_device),
        b"vkGetPhysicalDeviceMemoryProperties" => f!(props),
        b"vkGetPhysicalDeviceMemoryProperties2" | b"vkGetPhysicalDeviceMemoryProperties2KHR" => f!(props2),
        b"vkGetDeviceProcAddr" => f!(vkGetDeviceProcAddr),
        b"vkDestroyDevice" => f!(destroy_device),
        b"vkAllocateMemory" => f!(allocate),
        b"vkFreeMemory" => f!(free),
        b"vkCreateImage" => f!(image),
        b"vkGetBufferMemoryRequirements" => f!(breq),
        b"vkGetImageMemoryRequirements" => f!(ireq),
        b"vkGetBufferMemoryRequirements2" | b"vkGetBufferMemoryRequirements2KHR" => f!(breq2),
        b"vkGetImageMemoryRequirements2" | b"vkGetImageMemoryRequirements2KHR" => f!(ireq2),
        b"vkQueueSubmit" => f!(submit),
        _ => None,
    }
}
#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(i: vk::Instance, n: *const c_char) -> vk::PFN_vkVoidFunction {
    if let Some(f) = ours(CStr::from_ptr(n).to_bytes()) {
        return Some(f);
    }
    if i == vk::Instance::null() {
        return None;
    }
    let g = INSTS.lock().unwrap().iter().find(|x| x.0 == key(i)).map(|x| x.1.gipa);
    g.and_then(|g| g(i, n))
}
#[no_mangle]
pub unsafe extern "system" fn vkGetDeviceProcAddr(d: vk::Device, n: *const c_char) -> vk::PFN_vkVoidFunction {
    let real = (dev(key(d)).gdpa)(d, n);
    real.and_then(|_| ours(CStr::from_ptr(n).to_bytes())).or(real)
}
#[no_mangle]
pub unsafe extern "system" fn vkNegotiateLoaderLayerInterfaceVersion(n: *mut NegotiateLayerInterface) -> vk::Result {
    (*n).version = 2;
    (*n).gipa = Some(vkGetInstanceProcAddr);
    (*n).gdpa = Some(vkGetDeviceProcAddr);
    (*n).gpdpa = std::ptr::null();
    vk::Result::SUCCESS
}
#[allow(dead_code)]
type Unused = *const c_void;
