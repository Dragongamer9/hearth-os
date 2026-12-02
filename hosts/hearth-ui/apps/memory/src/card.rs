//! "RAM may borrow from the card": hearth-memory-card, the graphics card's spare memory as a fast place for the RAM's
//! overflow (the owner, Dec 2, 2026: the processor using the card's memory and the card using the RAM, as one pool).
//!
//! Hearth Memory's own program, copied onto the PC as /usr/libexec/hearth/hearth-memory-card by the small package
//! hearth-memory-card (with the administrator's password once), run by systemd as hearth-memory-card@<GB>.service:
//!   hearth-memory-card serve GB   (root) the card's memory as a block device (Linux's ublk, served from here through
//!                                 Vulkan), then swap on it with priority 50: after the compressed RAM (zram, 100),
//!                                 before the drive's swap file (10). The kernel moves the RAM's least used pages there.
//!   hearth-memory-card resume     (root, at start-up) serve again with the size you had, when you had it on
//!   hearth-memory-card status     (anyone) JSON: on, size, how much is on the card now, why it's off
//!
//! Keeping it safe (the boards' "Keeping it safe", and red flag 2 and the freeze rule):
//! - never more than half the card's spare memory, never past what you picked; the card always keeps 1.5 GB free;
//! - a game (or anything) needs the card's memory: it gets it back first: swap is turned off (the pages come back to the
//!   RAM, or go to the drive's swap file), the card's memory is freed, and it's offered again after 2 quiet minutes;
//! - its own memory locked in RAM and marked as I/O-flushing (PR_SET_IO_FLUSHER), so it can always serve the swap;
//! - checked before it's used: a pattern written to every part of the card's memory and read back;
//! - a graphics driver problem: the swap is turned off at once (the pages go back to RAM or the drive), you're told;
//! - starting the PC never waits for it and never fails because of it (its start-up unit only asks systemd to start it,
//!   and it waits up to a minute for the graphics driver, then gives up quietly).

use ash::vk;
use serde_json::json;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const STATE: &str = "/run/hearth/memory-card.json";
pub const MARK: &str = "/var/lib/hearth/memory-card/on";
pub const PRIORITY: i32 = 50;
const CHUNK: u64 = 256 << 20;
const IO_MAX: u32 = 1 << 20;
const DEPTH: u16 = 64;
const CARD_KEEPS: u64 = 3 << 29; // 1.5 GB
const GB: u64 = 1 << 30;

// ---------------------------------------------------------------- the card's memory (Vulkan)

pub struct Vram {
    _entry: ash::Entry,
    instance: ash::Instance,
    pub phys: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cb: vk::CommandBuffer,
    fence: vk::Fence,
    chunks: Vec<(vk::Buffer, vk::DeviceMemory)>,
    staging: (vk::Buffer, vk::DeviceMemory, *mut u8),
    pub heap: usize,
    pub size: u64,
    pub name: String,
    budget_ext: bool,
}

unsafe impl Send for Vram {}

fn pick_type(p: &vk::PhysicalDeviceMemoryProperties, bits: u32, want: vk::MemoryPropertyFlags, avoid: vk::MemoryPropertyFlags) -> Option<u32> {
    (0..p.memory_type_count).find(|&t| bits & (1 << t) != 0 && p.memory_types[t as usize].property_flags.contains(want) && !p.memory_types[t as usize].property_flags.intersects(avoid))
}

impl Vram {
    /// The graphics card (a discrete one: built-in graphics share the RAM already), its spare memory measured.
    pub fn open() -> Result<Vram, String> {
        // Hearth's own graphics layer stays out of this program
        std::env::set_var("HEARTH_MEMORY_LAYER_OFF", "1");
        unsafe {
            let entry = ash::Entry::load().map_err(|e| format!("no Vulkan on this PC ({e})"))?;
            let app = vk::ApplicationInfo::default().application_name(c"hearth-memory-card").api_version(vk::API_VERSION_1_1);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).map_err(|e| format!("Vulkan didn't start ({e})"))?;
            let pds = instance.enumerate_physical_devices().unwrap_or_default();
            let any = std::env::var("HEARTH_MEMORY_CARD_ANY").is_ok();
            let Some(phys) = pds.iter().copied().find(|&pd| instance.get_physical_device_properties(pd).device_type == vk::PhysicalDeviceType::DISCRETE_GPU || any) else {
                instance.destroy_instance(None);
                return Err("this PC has no graphics card with its own memory".into());
            };
            let props = instance.get_physical_device_properties(phys);
            let name = props.device_name_as_c_str().map(|c| c.to_string_lossy().to_string()).unwrap_or_default();
            let fams = instance.get_physical_device_queue_family_properties(phys);
            // a copy-only queue when there is one (it doesn't take turns with games' drawing)
            let fam = fams.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::TRANSFER) && !f.queue_flags.contains(vk::QueueFlags::GRAPHICS) && !f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .or_else(|| fams.iter().position(|f| f.queue_flags.intersects(vk::QueueFlags::TRANSFER | vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)))
                .ok_or("the card has no queue for copying")? as u32;
            let exts = instance.enumerate_device_extension_properties(phys).unwrap_or_default();
            let budget_ext = exts.iter().any(|e| e.extension_name_as_c_str().map(|c| c.to_bytes() == b"VK_EXT_memory_budget").unwrap_or(false));
            let names: Vec<*const i8> = if budget_ext { vec![c"VK_EXT_memory_budget".as_ptr()] } else { vec![] };
            let prio = [0.3f32];
            let qci = [vk::DeviceQueueCreateInfo::default().queue_family_index(fam).queue_priorities(&prio)];
            let device = instance.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&qci).enabled_extension_names(&names), None).map_err(|e| format!("the card couldn't be opened ({e})"))?;
            let queue = device.get_device_queue(fam, 0);
            let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(fam).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).map_err(|e| e.to_string())?;
            let cb = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1)).map_err(|e| e.to_string())?[0];
            let fence = device.create_fence(&vk::FenceCreateInfo::default(), None).map_err(|e| e.to_string())?;
            let mp = instance.get_physical_device_memory_properties(phys);
            let heap = (0..mp.memory_heap_count as usize).filter(|&h| mp.memory_heaps[h].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).max_by_key(|&h| mp.memory_heaps[h].size).unwrap_or(0);
            // the staging buffer: in RAM, mapped, cached for reading back
            let sb = device.create_buffer(&vk::BufferCreateInfo::default().size(IO_MAX as u64).usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST), None).map_err(|e| e.to_string())?;
            let req = device.get_buffer_memory_requirements(sb);
            let hv = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let st = pick_type(&mp, req.memory_type_bits, hv | vk::MemoryPropertyFlags::HOST_CACHED, vk::MemoryPropertyFlags::DEVICE_LOCAL)
                .or_else(|| pick_type(&mp, req.memory_type_bits, hv, vk::MemoryPropertyFlags::DEVICE_LOCAL))
                .or_else(|| pick_type(&mp, req.memory_type_bits, hv, vk::MemoryPropertyFlags::empty()))
                .ok_or("no memory the processor can reach")?;
            let sm = device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(st), None).map_err(|e| e.to_string())?;
            device.bind_buffer_memory(sb, sm, 0).map_err(|e| e.to_string())?;
            let ptr = device.map_memory(sm, 0, IO_MAX as u64, vk::MemoryMapFlags::empty()).map_err(|e| e.to_string())? as *mut u8;
            Ok(Vram { _entry: entry, instance, phys, device, queue, pool, cb, fence, chunks: vec![], staging: (sb, sm, ptr), heap, size: 0, name, budget_ext })
        }
    }

    /// The card's memory now: (in use by everything, its budget). Without the budget extension: (0, its size).
    pub fn card_now(&self) -> (u64, u64) {
        unsafe {
            let mp = self.instance.get_physical_device_memory_properties(self.phys);
            let size = mp.memory_heaps[self.heap].size;
            if !self.budget_ext {
                return (0, size);
            }
            let mut b = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
            let mut p2 = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut b);
            self.instance.get_physical_device_memory_properties2(self.phys, &mut p2);
            (b.heap_usage[self.heap], b.heap_budget[self.heap].min(size))
        }
    }

    /// Takes `want` bytes of the card's memory, in 256 MB pieces, as much as there is (whole pieces).
    pub fn take(&mut self, want: u64) -> Result<u64, String> {
        unsafe {
            let mp = self.instance.get_physical_device_memory_properties(self.phys);
            while self.size + CHUNK <= want {
                let b = self.device.create_buffer(&vk::BufferCreateInfo::default().size(CHUNK).usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST), None).map_err(|e| e.to_string())?;
                let req = self.device.get_buffer_memory_requirements(b);
                let Some(t) = pick_type(&mp, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL, vk::MemoryPropertyFlags::HOST_VISIBLE)
                    .or_else(|| pick_type(&mp, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL, vk::MemoryPropertyFlags::empty()))
                else {
                    self.device.destroy_buffer(b, None);
                    break;
                };
                match self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(t), None) {
                    Ok(m) => {
                        self.device.bind_buffer_memory(b, m, 0).map_err(|e| e.to_string())?;
                        self.chunks.push((b, m));
                        self.size += CHUNK;
                    }
                    Err(_) => {
                        self.device.destroy_buffer(b, None);
                        break;
                    }
                }
            }
        }
        Ok(self.size)
    }

    /// Copies between the staging buffer and the card's memory at `off`, `len` bytes (one I/O, split across pieces).
    fn copy(&mut self, off: u64, len: u64, to_card: bool) -> Result<(), vk::Result> {
        unsafe {
            let d = &self.device;
            d.reset_command_buffer(self.cb, vk::CommandBufferResetFlags::empty())?;
            d.begin_command_buffer(self.cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            let (mut o, mut done) = (off, 0u64);
            while done < len {
                let (i, within) = ((o / CHUNK) as usize, o % CHUNK);
                let n = (CHUNK - within).min(len - done);
                let chunk = self.chunks[i].0;
                if to_card {
                    d.cmd_copy_buffer(self.cb, self.staging.0, chunk, &[vk::BufferCopy { src_offset: done, dst_offset: within, size: n }]);
                } else {
                    d.cmd_copy_buffer(self.cb, chunk, self.staging.0, &[vk::BufferCopy { src_offset: within, dst_offset: done, size: n }]);
                }
                o += n;
                done += n;
            }
            if !to_card {
                let mb = [vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ)];
                d.cmd_pipeline_barrier(self.cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &mb, &[], &[]);
            }
            d.end_command_buffer(self.cb)?;
            let cbs = [self.cb];
            d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], self.fence)?;
            let r = d.wait_for_fences(&[self.fence], true, 10_000_000_000);
            d.reset_fences(&[self.fence])?;
            r
        }
    }

    pub fn write(&mut self, off: u64, data: &[u8]) -> Result<(), vk::Result> {
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), self.staging.2, data.len()) };
        self.copy(off, data.len() as u64, true)
    }

    pub fn read(&mut self, off: u64, out: &mut [u8]) -> Result<(), vk::Result> {
        self.copy(off, out.len() as u64, false)?;
        unsafe { std::ptr::copy_nonoverlapping(self.staging.2, out.as_mut_ptr(), out.len()) };
        Ok(())
    }

    /// Every piece written with a pattern and read back: memory that doesn't hold what's written is never used.
    pub fn self_test(&mut self) -> Result<(), String> {
        let n = 64 * 1024;
        let mut buf = vec![0u8; n];
        let mut back = vec![0u8; n];
        for i in 0..self.chunks.len() as u64 {
            for (j, b) in buf.iter_mut().enumerate() {
                *b = (j as u64 ^ (i * 2654435761)) as u8;
            }
            for at in [0, CHUNK / 2, CHUNK - n as u64] {
                let off = i * CHUNK + at;
                self.write(off, &buf).map_err(|e| format!("the card's memory couldn't be written ({e})"))?;
                self.read(off, &mut back).map_err(|e| format!("the card's memory couldn't be read ({e})"))?;
                if back != buf {
                    return Err("the card's memory didn't give back what was written: it isn't used".into());
                }
            }
        }
        Ok(())
    }
}

impl Drop for Vram {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            for (b, m) in self.chunks.drain(..) {
                self.device.destroy_buffer(b, None);
                self.device.free_memory(m, None);
            }
            self.device.unmap_memory(self.staging.1);
            self.device.destroy_buffer(self.staging.0, None);
            self.device.free_memory(self.staging.1, None);
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

// ---------------------------------------------------------------- ublk (Linux's block devices served from a program)

const fn iowr(nr: u32, size: u32) -> u32 {
    (3 << 30) | (size << 16) | ((b'u' as u32) << 8) | nr
}
const CTRL_SIZE: u32 = 32;
const IO_SIZE: u32 = 16;
const ADD_DEV: u32 = iowr(0x04, CTRL_SIZE);
const DEL_DEV: u32 = iowr(0x05, CTRL_SIZE);
const START_DEV: u32 = iowr(0x06, CTRL_SIZE);
const STOP_DEV: u32 = iowr(0x07, CTRL_SIZE);
const SET_PARAMS: u32 = iowr(0x08, CTRL_SIZE);
const FETCH_REQ: u32 = iowr(0x20, IO_SIZE);
const COMMIT_AND_FETCH_REQ: u32 = iowr(0x21, IO_SIZE);
const F_CMD_IOCTL_ENCODE: u64 = 1 << 6;
const OP_READ: u32 = 0;
const OP_WRITE: u32 = 1;
const OP_FLUSH: u32 = 2;
const OP_DISCARD: u32 = 3;
const OP_WRITE_ZEROES: u32 = 5;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CtrlCmd {
    dev_id: u32,
    queue_id: u16,
    len: u16,
    addr: u64,
    data: u64,
    dev_path_len: u16,
    pad: u16,
    reserved: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct DevInfo {
    nr_hw_queues: u16,
    queue_depth: u16,
    state: u16,
    pad0: u16,
    max_io_buf_bytes: u32,
    pub dev_id: u32,
    ublksrv_pid: i32,
    pad1: u32,
    flags: u64,
    ublksrv_flags: u64,
    owner_uid: u32,
    owner_gid: u32,
    reserved1: u64,
    reserved2: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ParamBasic {
    attrs: u32,
    logical_bs_shift: u8,
    physical_bs_shift: u8,
    io_opt_shift: u8,
    io_min_shift: u8,
    max_sectors: u32,
    chunk_sectors: u32,
    dev_sectors: u64,
    virt_boundary_mask: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Params {
    len: u32,
    types: u32,
    basic: ParamBasic,
    discard: [u32; 5],
    devt: [u32; 4],
    zoned: [u32; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IoCmd {
    q_id: u16,
    tag: u16,
    result: i32,
    addr: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IoDesc {
    op_flags: u32,
    nr_sectors: u32,
    start_sector: u64,
    addr: u64,
}

pub struct Ctrl {
    file: std::fs::File,
    ring: io_uring::IoUring<io_uring::squeue::Entry128, io_uring::cqueue::Entry>,
}

impl Ctrl {
    pub fn open() -> Result<Ctrl, String> {
        let _ = std::process::Command::new("modprobe").arg("ublk_drv").status();
        let file = std::fs::OpenOptions::new().read(true).write(true).open("/dev/ublk-control").map_err(|e| format!("this Hearth OS's kernel has no ublk ({e})"))?;
        let ring = io_uring::IoUring::<io_uring::squeue::Entry128, io_uring::cqueue::Entry>::builder().build(4).map_err(|e| e.to_string())?;
        Ok(Ctrl { file, ring })
    }

    fn cmd(&mut self, op: u32, c: CtrlCmd) -> i32 {
        let mut buf = [0u8; 80];
        let raw: [u8; 32] = unsafe { std::mem::transmute(c) };
        buf[..32].copy_from_slice(&raw);
        let e = io_uring::opcode::UringCmd80::new(io_uring::types::Fd(self.file.as_raw_fd()), op).cmd(buf).build().user_data(1);
        unsafe {
            if self.ring.submission().push(&e).is_err() {
                return -libc::EBUSY;
            }
        }
        if self.ring.submit_and_wait(1).is_err() {
            return -libc::EIO;
        }
        self.ring.completion().next().map(|c| c.result()).unwrap_or(-libc::EIO)
    }

    pub fn add(&mut self, size: u64) -> Result<DevInfo, String> {
        let mut info = DevInfo { nr_hw_queues: 1, queue_depth: DEPTH, max_io_buf_bytes: IO_MAX, dev_id: u32::MAX, ublksrv_pid: std::process::id() as i32, flags: F_CMD_IOCTL_ENCODE, ..Default::default() };
        let r = self.cmd(ADD_DEV, CtrlCmd { dev_id: u32::MAX, queue_id: u16::MAX, len: std::mem::size_of::<DevInfo>() as u16, addr: &mut info as *mut _ as u64, ..Default::default() });
        if r < 0 {
            return Err(format!("the kernel didn't make the device ({})", std::io::Error::from_raw_os_error(-r)));
        }
        let mut p = Params { len: std::mem::size_of::<Params>() as u32, types: 1, ..Default::default() };
        p.basic = ParamBasic { attrs: 0, logical_bs_shift: 12, physical_bs_shift: 12, io_opt_shift: 12, io_min_shift: 12, max_sectors: IO_MAX >> 9, chunk_sectors: 0, dev_sectors: size >> 9, virt_boundary_mask: 0 };
        let r = self.cmd(SET_PARAMS, CtrlCmd { dev_id: info.dev_id, queue_id: u16::MAX, len: std::mem::size_of::<Params>() as u16, addr: &p as *const _ as u64, ..Default::default() });
        if r < 0 {
            self.del(info.dev_id);
            return Err(format!("the device's size wasn't taken ({})", std::io::Error::from_raw_os_error(-r)));
        }
        Ok(info)
    }

    pub fn start(&mut self, id: u32) -> i32 {
        self.cmd(START_DEV, CtrlCmd { dev_id: id, queue_id: u16::MAX, data: std::process::id() as u64, ..Default::default() })
    }
    pub fn stop(&mut self, id: u32) -> i32 {
        self.cmd(STOP_DEV, CtrlCmd { dev_id: id, queue_id: u16::MAX, ..Default::default() })
    }
    pub fn del(&mut self, id: u32) -> i32 {
        self.cmd(DEL_DEV, CtrlCmd { dev_id: id, queue_id: u16::MAX, ..Default::default() })
    }
}

/// One I/O against the card's memory: Ok(bytes) or a negative errno.
fn handle(v: &mut Vram, d: &IoDesc, buf: &mut [u8]) -> i32 {
    let op = d.op_flags & 0xff;
    let off = d.start_sector << 9;
    let len = (d.nr_sectors as u64) << 9;
    if off + len > v.size || len > buf.len() as u64 {
        return -libc::EINVAL;
    }
    let r = match op {
        OP_READ => v.read(off, &mut buf[..len as usize]),
        OP_WRITE => v.write(off, &buf[..len as usize]),
        OP_FLUSH | OP_DISCARD | OP_WRITE_ZEROES => Ok(()),
        _ => return -libc::EOPNOTSUPP,
    };
    match r {
        Ok(()) => len as i32,
        Err(_) => {
            FAILED.store(true, Ordering::SeqCst);
            -libc::EIO
        }
    }
}

static FAILED: AtomicBool = AtomicBool::new(false);

/// The queue: fetches requests from the kernel, serves them from the card, until the device stops.
fn serve_queue(id: u32, mut v: Vram, ready: std::sync::mpsc::Sender<Result<(), String>>, served: Arc<AtomicU64>) -> Vram {
    // this thread serves the swap: it may write while memory is short, and never waits on writing to itself
    unsafe { libc::prctl(57 /* PR_SET_IO_FLUSHER */, 1 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong) };
    let fail = |why: String| {
        let _ = ready.send(Err(why));
    };
    let Ok(cdev) = std::fs::OpenOptions::new().read(true).write(true).open(format!("/dev/ublkc{id}")) else {
        fail("the device's control file didn't open".into());
        return v;
    };
    let page = 4096usize;
    let desc_len = ((DEPTH as usize * std::mem::size_of::<IoDesc>()) + page - 1) / page * page;
    let descs = unsafe { libc::mmap(std::ptr::null_mut(), desc_len, libc::PROT_READ, libc::MAP_SHARED | libc::MAP_POPULATE, cdev.as_raw_fd(), 0) };
    if descs == libc::MAP_FAILED {
        fail("the device's requests couldn't be read".into());
        return v;
    }
    let descs = descs as *const IoDesc;
    let Ok(mut ring) = io_uring::IoUring::new(DEPTH as u32 * 2) else {
        fail("no io_uring".into());
        return v;
    };
    let mut bufs: Vec<Vec<u8>> = (0..DEPTH).map(|_| vec![0u8; IO_MAX as usize]).collect();
    let push = |ring: &mut io_uring::IoUring, op: u32, tag: u16, result: i32, addr: u64| {
        let c = IoCmd { q_id: 0, tag, result, addr };
        let raw: [u8; 16] = unsafe { std::mem::transmute(c) };
        let e = io_uring::opcode::UringCmd16::new(io_uring::types::Fd(cdev.as_raw_fd()), op).cmd(raw).build().user_data(tag as u64);
        unsafe {
            while ring.submission().push(&e).is_err() {
                let _ = ring.submit();
            }
        }
    };
    for tag in 0..DEPTH {
        push(&mut ring, FETCH_REQ, tag, -1, bufs[tag as usize].as_mut_ptr() as u64);
    }
    if ring.submit().is_err() {
        fail("the requests couldn't be fetched".into());
        return v;
    }
    let _ = ready.send(Ok(()));
    let mut live = DEPTH as usize;
    while live > 0 {
        if ring.submit_and_wait(1).is_err() {
            continue;
        }
        let done: Vec<(u16, i32)> = ring.completion().map(|c| (c.user_data() as u16, c.result())).collect();
        for (tag, res) in done {
            if res < 0 {
                // the device is stopping (UBLK_IO_RES_ABORT) or gone: this tag is done
                live -= 1;
                continue;
            }
            let d = unsafe { *descs.add(tag as usize) };
            let n = handle(&mut v, &d, &mut bufs[tag as usize]);
            if n > 0 {
                served.fetch_add(n as u64, Ordering::Relaxed);
            }
            push(&mut ring, COMMIT_AND_FETCH_REQ, tag, n, bufs[tag as usize].as_mut_ptr() as u64);
        }
    }
    unsafe { libc::munmap(descs as *mut libc::c_void, desc_len) };
    v
}

// ---------------------------------------------------------------- serving

fn write_state(v: serde_json::Value) {
    let _ = std::fs::create_dir_all("/run/hearth");
    let part = format!("{STATE}.part");
    if std::fs::write(&part, v.to_string()).is_ok() {
        let _ = std::fs::rename(&part, STATE);
    }
}

fn run(cmd: &[&str]) -> bool {
    std::process::Command::new(cmd[0]).args(&cmd[1..]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn on_term(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

/// Is the PC shutting down (then the "on" mark stays, so the next start brings it back)?
fn shutting_down() -> bool {
    std::process::Command::new("systemctl").arg("is-system-running").output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "stopping").unwrap_or(false)
}

/// The size to take now: what you picked, never more than half the card's spare memory, the card keeping 1.5 GB.
pub fn size_now(picked: u64, used: u64, budget: u64) -> u64 {
    let spare = budget.saturating_sub(used).saturating_sub(CARD_KEEPS);
    (picked.min(spare / 2) / CHUNK) * CHUNK
}

/// One round: take the card's memory, serve it as swap until the card needs it back (or you stop it). Ok(true): the
/// card asked for it back (offer again later); Ok(false): stopped.
fn round(gb: u64) -> Result<bool, String> {
    let mut v = Vram::open()?;
    let (used, budget) = v.card_now();
    let want = size_now(gb * GB, used, budget);
    if want < CHUNK {
        return Err(format!("the card has too little spare memory now ({} GB in use of {} GB)", used / GB, budget / GB));
    }
    let size = v.take(want)?;
    if size < CHUNK {
        return Err("the card gave no memory".into());
    }
    v.self_test()?;
    let mut ctrl = Ctrl::open()?;
    let info = ctrl.add(size)?;
    let id = info.dev_id;
    let (tx, rx) = std::sync::mpsc::channel();
    let served = Arc::new(AtomicU64::new(0));
    let s2 = served.clone();
    let q = std::thread::spawn(move || serve_queue(id, v, tx, s2));
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            ctrl.del(id);
            let _ = q.join();
            return Err(e);
        }
        Err(_) => {
            ctrl.del(id);
            return Err("the device didn't start".into());
        }
    }
    if ctrl.start(id) < 0 {
        ctrl.stop(id);
        let _ = q.join();
        ctrl.del(id);
        return Err("the kernel didn't start the device".into());
    }
    let dev = format!("/dev/ublkb{id}");
    for _ in 0..50 {
        if Path::new(&dev).exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let ok = run(&["mkswap", "-L", "hearth-card", &dev]) && run(&["swapon", "-p", &PRIORITY.to_string(), &dev]);
    if !ok {
        ctrl.stop(id);
        let _ = q.join();
        ctrl.del(id);
        return Err("the swap on the card couldn't be turned on".into());
    }
    write_state(json!({"on": true, "dev": dev, "size": size, "gb": gb, "since": crate::look::now(), "note": ""}));
    // watch: the card wants its memory back, a driver problem, or you stopped it
    let info_v = Vram::open().ok();
    let mut why = String::new();
    let mut back = false;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        if FAILED.load(Ordering::SeqCst) {
            why = "the graphics driver had a problem: the RAM's overflow went back to the RAM and the drive".into();
            break;
        }
        if let Some(w) = info_v.as_ref() {
            let (u, b) = w.card_now();
            // the card's memory in use counts ours: it wants it back when what's left gets near the card's 1.5 GB
            if b > 0 && b.saturating_sub(u) < CARD_KEEPS / 2 {
                why = "a game needed the card's memory: it got it back first".into();
                back = true;
                break;
            }
        }
    }
    drop(info_v);
    write_state(json!({"on": false, "dev": dev, "size": size, "gb": gb, "note": "Giving the card its memory back…"}));
    // the pages come back to the RAM or go to the drive's swap file; swapoff can take a while
    let off = run(&["swapoff", &dev]);
    ctrl.stop(id);
    let v = q.join().ok();
    ctrl.del(id);
    drop(v);
    if !off {
        why = format!("{why} (some pages couldn't be moved off it in time)");
    }
    write_state(json!({"on": false, "gb": gb, "note": why, "when": crate::look::now()}));
    Ok(back)
}

pub fn serve(gb: u64) -> i32 {
    unsafe {
        // always able to serve the swap: its own memory never swapped out, and it may write while memory is short
        libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE | 4 /* MCL_ONFAULT */);
        libc::prctl(57 /* PR_SET_IO_FLUSHER */, 1 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong);
        let h = on_term as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::signal(libc::SIGTERM, h);
        libc::signal(libc::SIGINT, h);
    }
    let _ = std::fs::create_dir_all(Path::new(MARK).parent().unwrap());
    let _ = std::fs::write(MARK, gb.to_string());
    let mut quiet_since: Option<Instant> = None;
    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        match quiet_since {
            Some(t) if t.elapsed() < Duration::from_secs(120) => {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            _ => {}
        }
        FAILED.store(false, Ordering::SeqCst);
        match round(gb) {
            Ok(true) => quiet_since = Some(Instant::now()),
            Ok(false) => break,
            Err(e) => {
                write_state(json!({"on": false, "gb": gb, "note": e, "when": crate::look::now()}));
                // tried again in a few minutes (a game may be holding the card's memory)
                quiet_since = Some(Instant::now());
                if STOP.load(Ordering::SeqCst) {
                    break;
                }
            }
        }
    }
    if !shutting_down() {
        let _ = std::fs::remove_file(MARK);
    }
    0
}

/// At start-up: serve again with the size you had, when you had it on (never holds the start up).
pub fn resume() -> i32 {
    let Some(gb) = std::fs::read_to_string(MARK).ok().and_then(|t| t.trim().parse::<u64>().ok()) else { return 0 };
    // wait for the graphics driver, up to a minute
    for _ in 0..30 {
        if Path::new("/dev/nvidia0").exists() || Path::new("/dev/dri/renderD128").exists() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    serve(gb)
}

/// JSON for Hearth Memory: on, onCard (bytes of the RAM's overflow on the card now), size, note.
pub fn status() -> serde_json::Value {
    let st: serde_json::Value = std::fs::read_to_string(STATE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"on": false}));
    let dev = st["dev"].as_str().unwrap_or("").to_string();
    let on_card = std::fs::read_to_string("/proc/swaps").unwrap_or_default().lines().find(|l| !dev.is_empty() && l.starts_with(&dev)).and_then(|l| l.split_whitespace().nth(3)).and_then(|k| k.parse::<u64>().ok()).map(|k| k * 1024).unwrap_or(0);
    json!({"on": st["on"].as_bool().unwrap_or(false), "onCard": on_card, "size": st["size"].as_u64().unwrap_or(0), "gb": st["gb"], "note": st["note"].as_str().unwrap_or(""), "turnedOn": Path::new(MARK).exists()})
}

// ---------------------------------------------------------------- putting it on the PC, turning it on and off

pub const BIN: &str = "/usr/libexec/hearth/hearth-memory-card";
pub const PACKAGE: &str = "hearth-memory-card";

fn unit_serve() -> String {
    format!("[Unit]
Description=Hearth Memory: the graphics card's spare memory for the RAM's overflow (%i GB at most)
Documentation=man:hearth-memory-card
# never part of starting the PC: nothing waits for it, nothing fails because of it
DefaultDependencies=no
After=local-fs.target systemd-modules-load.service
Conflicts=shutdown.target
Before=shutdown.target

[Service]
Type=simple
ExecStart={BIN} serve %i
# giving the card its memory back moves the pages to the RAM or the drive first: that can take a while
TimeoutStopSec=300
KillMode=mixed
Restart=no
OOMScoreAdjust=-900
Nice=-5
")
}

fn unit_boot() -> String {
    format!("[Unit]
Description=Hearth Memory: the card's memory for the RAM again, if you had it on
ConditionPathExists={MARK}
After=multi-user.target

[Service]
Type=oneshot
# only asks systemd to start it, and returns at once: starting the PC never waits for the graphics card
ExecStart=/bin/sh -c 'gb=$(cat {MARK} 2>/dev/null); case \"$gb\" in [0-9]|[0-9][0-9]) systemctl start --no-block hearth-memory-card@$gb.service ;; esac; exit 0'

[Install]
WantedBy=multi-user.target
")
}

/// The person at the PC may start and stop it without the password once it's on the PC (only this one unit).
fn polkit_rule() -> String {
    "// Hearth Memory: the person at the PC turns \"RAM may borrow from the card\" on and off (hearth-memory-card@N only)
polkit.addRule(function(action, subject) {
    if (action.id == \"org.freedesktop.systemd1.manage-units\" && subject.local && subject.active) {
        var unit = action.lookup(\"unit\") || \"\";
        var verb = action.lookup(\"verb\") || \"\";
        if (/^hearth-memory-card@[0-9]{1,2}\\.service$/.test(unit) && (verb == \"start\" || verb == \"stop\" || verb == \"restart\"))
            return polkit.Result.YES;
    }
});
".to_string()
}

/// On the PC and the same program as this one.
pub fn installed() -> bool {
    Path::new(BIN).is_file()
}
pub fn outdated() -> bool {
    match std::env::current_exe().ok().and_then(|e| std::fs::read(e).ok()) {
        Some(me) => installed() && std::fs::read(BIN).ok().map(|b| b != me).unwrap_or(true),
        None => false,
    }
}

/// Puts hearth-memory-card on the PC (the administrator's password).
pub fn install() -> Result<(), String> {
    let me = std::fs::read(std::env::current_exe().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let files: Vec<(&str, Vec<u8>, u32)> = vec![
        (BIN, me, 0o755),
        ("/usr/lib/systemd/system/hearth-memory-card@.service", unit_serve().into_bytes(), 0o644),
        ("/usr/lib/systemd/system/hearth-memory-card-boot.service", unit_boot().into_bytes(), 0o644),
        ("/usr/share/polkit-1/rules.d/49-hearth-memory-card.rules", polkit_rule().into_bytes(), 0o644),
    ];
    // the package's own version only orders its copies; it isn't Hearth's
    let ver = format!("1.{}", crate::look::now());
    let deb = crate::debs::build_bytes(PACKAGE, &ver, "Hearth Memory: the graphics card's spare memory for the RAM's overflow", &files, "systemctl daemon-reload || true\nsystemctl enable hearth-memory-card-boot.service || true")?;
    crate::debs::install(&deb)
}

fn systemctl(verb: &str, unit: &str) -> Result<(), String> {
    let o = hearth_ui::run::blocking(&["systemctl".to_string(), verb.into(), unit.into()]);
    if o.ok { Ok(()) } else { Err(o.why()) }
}

/// Turns it on with `gb` at most (after putting it on the PC when it isn't), or off. Off and on again with a new size.
pub fn turn(on: bool, gb: u64) -> Result<String, String> {
    if on && (!installed() || outdated()) {
        install()?;
    }
    let st = status();
    if let Some(old) = st["gb"].as_u64().filter(|_| st["turnedOn"].as_bool() == Some(true)) {
        if !on || old != gb {
            systemctl("stop", &format!("hearth-memory-card@{old}.service"))?;
        }
    }
    if on {
        systemctl("start", &format!("hearth-memory-card@{gb}.service"))?;
        Ok(format!("The RAM may now borrow up to {gb} GB of the card's spare memory (checked first, given back when a game needs it)."))
    } else {
        Ok("The card's memory isn't used for the RAM anymore: everything on it went back to the RAM or the drive.".into())
    }
}

/// hearth-memory-card's own command line; Some(exit code) when it was one of its commands.
pub fn cli() -> Option<i32> {
    let a: Vec<String> = std::env::args().collect();
    let me = a.first().map(|s| s.ends_with("hearth-memory-card")).unwrap_or(false);
    let (cmd, rest) = if me { (a.get(1).cloned(), a.get(2).cloned()) } else if a.get(1).map(|s| s == "--card").unwrap_or(false) { (a.get(2).cloned(), a.get(3).cloned()) } else { return None };
    Some(match cmd.as_deref() {
        Some("status") => {
            println!("{}", status());
            0
        }
        Some("serve") => match rest.and_then(|g| g.parse::<u64>().ok()).filter(|&g| (1..=64).contains(&g)) {
            Some(gb) => serve(gb),
            None => {
                eprintln!("usage: hearth-memory-card serve GB (1 to 64)");
                2
            }
        },
        Some("resume") => resume(),
        _ => {
            eprintln!("usage: hearth-memory-card status | serve GB | resume");
            2
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_layouts() {
        assert_eq!(std::mem::size_of::<CtrlCmd>(), 32);
        assert_eq!(std::mem::size_of::<DevInfo>(), 64);
        assert_eq!(std::mem::size_of::<IoCmd>(), 16);
        assert_eq!(std::mem::size_of::<IoDesc>(), 24);
        assert_eq!(std::mem::size_of::<ParamBasic>(), 32);
        assert_eq!(ADD_DEV, 0xc020_7504);
        assert_eq!(FETCH_REQ, 0xc010_7520);
        // 12 GB card, 2 GB in use: half the spare (minus the 1.5 GB it keeps), whole 256 MB pieces, at most what you picked
        assert_eq!(size_now(8 * GB, 2 * GB, 12 * GB), (((10 * GB - CARD_KEEPS) / 2) / CHUNK) * CHUNK);
        assert_eq!(size_now(2 * GB, 2 * GB, 12 * GB), 2 * GB);
        assert_eq!(size_now(8 * GB, 11 * GB, 12 * GB), 0);
    }
}
