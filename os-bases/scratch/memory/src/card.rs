//! The graphics card's memory, through Vulkan (any maker's driver), and the thread that looks after it. Nothing else in the program
//! ever calls the driver while memory is being served: a driver that hangs only hangs this thread, and the drive answers instead.

use ash::vk;
use std::ffi::c_char;
use std::sync::mpsc::{Receiver, SyncSender};

/// The biggest piece the kernel hands over at once.
pub const IO: usize = 256 << 10;
/// Pieces on their way to or from the card.
pub const SLOTS: usize = 32;
const PIECE: u64 = 256 << 20;
pub const KEEPS: u64 = 3 << 29; // 1.5 GB is always left to the card itself

pub enum Job {
    /// Slot to card: (slot, where, how much, the mark it was written under).
    Put(usize, u64, u32, u32),
    /// Card to slot.
    Get(usize, u64, u32),
    Stop,
}
pub enum Done {
    Put(usize, u64, u32, u32),
    Get(usize),
    Failed(String),
}

pub struct Card {
    _entry: ash::Entry,
    instance: ash::Instance,
    phys: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cb: vk::CommandBuffer,
    fence: vk::Fence,
    pieces: Vec<(vk::Buffer, vk::DeviceMemory)>,
    piece: u64,
    staging: (vk::Buffer, vk::DeviceMemory, *mut u8),
    pub size: u64,
    pub name: String,
}
unsafe impl Send for Card {}

fn kind(p: &vk::PhysicalDeviceMemoryProperties, bits: u32, want: vk::MemoryPropertyFlags, not: vk::MemoryPropertyFlags) -> Option<u32> {
    (0..p.memory_type_count).find(|&t| bits & (1 << t) != 0 && p.memory_types[t as usize].property_flags.contains(want) && !p.memory_types[t as usize].property_flags.intersects(not))
}

/// Looks at the card without opening it: (what this program may still take, its size). Asked again and again by a thread of its own.
pub struct Eye {
    _entry: ash::Entry,
    instance: ash::Instance,
    phys: vk::PhysicalDevice,
    budget: bool,
}
unsafe impl Send for Eye {}

unsafe fn find(any: bool) -> Result<(ash::Entry, ash::Instance, vk::PhysicalDevice, bool), String> {
    let entry = ash::Entry::load().map_err(|e| format!("there's no Vulkan on this PC ({e})"))?;
    let app = vk::ApplicationInfo::default().application_name(c"brackhorn-memory").api_version(vk::API_VERSION_1_1);
    let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).map_err(|e| format!("the graphics driver didn't start ({e})"))?;
    let all = instance.enumerate_physical_devices().unwrap_or_default();
    let Some(phys) = all.into_iter().find(|&p| any || instance.get_physical_device_properties(p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU) else {
        instance.destroy_instance(None);
        return Err("the graphics driver doesn't show a card with memory of its own".into());
    };
    let budget = instance.enumerate_device_extension_properties(phys).unwrap_or_default().iter().any(|e| e.extension_name_as_c_str() == Ok(c"VK_EXT_memory_budget"));
    Ok((entry, instance, phys, budget))
}

unsafe fn room(instance: &ash::Instance, phys: vk::PhysicalDevice, budget: bool) -> Option<(u64, u64)> {
    let mut b = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut p = vk::PhysicalDeviceMemoryProperties2::default();
    if budget {
        p = p.push_next(&mut b);
    }
    instance.get_physical_device_memory_properties2(phys, &mut p);
    let m = p.memory_properties;
    let heap = (0..m.memory_heap_count as usize).filter(|&h| m.memory_heaps[h].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).max_by_key(|&h| m.memory_heaps[h].size)?;
    budget.then(|| (b.heap_budget[heap].saturating_sub(b.heap_usage[heap]), m.memory_heaps[heap].size))
}

impl Eye {
    pub fn open(any: bool) -> Result<Eye, String> {
        let (_entry, instance, phys, budget) = unsafe { find(any)? };
        if !budget {
            return Err("the card's driver doesn't say how much of its memory is free, so nothing could be given back in time".into());
        }
        Ok(Eye { _entry, instance, phys, budget })
    }
    pub fn free(&self) -> u64 {
        unsafe { room(&self.instance, self.phys, self.budget) }.map_or(0, |r| r.0)
    }
}

impl Card {
    /// Opens the card and takes up to `want` of its memory, never more than half of what's spare. Every piece is written and read back once.
    pub fn take(want: u64, any: bool, keeps: u64) -> Result<Card, String> {
        unsafe {
            let (entry, instance, phys, budget) = find(any)?;
            let name = instance.get_physical_device_properties(phys).device_name_as_c_str().map(|c| c.to_string_lossy().to_string()).unwrap_or_default();
            let fams = instance.get_physical_device_queue_family_properties(phys);
            // One that only copies, when there is one: it doesn't take turns with what games draw.
            let has = |f: &vk::QueueFamilyProperties, q| f.queue_flags.intersects(q);
            let busy = vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE;
            let fam = (fams.iter().position(|f| has(f, vk::QueueFlags::TRANSFER) && !has(f, busy))).or_else(|| fams.iter().position(|f| has(f, busy | vk::QueueFlags::TRANSFER))).ok_or("the card can't copy")? as u32;
            let names: Vec<*const c_char> = if budget { vec![c"VK_EXT_memory_budget".as_ptr()] } else { vec![] };
            let low = [0.0f32];
            let q = [vk::DeviceQueueCreateInfo::default().queue_family_index(fam).queue_priorities(&low)];
            let s = |e: vk::Result| format!("the card said {e}");
            let device = instance.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&q).enabled_extension_names(&names), None).map_err(s)?;
            let queue = device.get_device_queue(fam, 0);
            let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(fam).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).map_err(s)?;
            let cb = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).map_err(s)?[0];
            let fence = device.create_fence(&Default::default(), None).map_err(s)?;
            let mp = instance.get_physical_device_memory_properties(phys);
            let n = (IO * SLOTS) as u64;
            let both = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
            let sb = device.create_buffer(&vk::BufferCreateInfo::default().size(n).usage(both), None).map_err(s)?;
            let req = device.get_buffer_memory_requirements(sb);
            use vk::MemoryPropertyFlags as F;
            let hv = F::HOST_VISIBLE | F::HOST_COHERENT;
            let t = kind(&mp, req.memory_type_bits, hv | F::HOST_CACHED, F::DEVICE_LOCAL).or_else(|| kind(&mp, req.memory_type_bits, hv, F::DEVICE_LOCAL)).or_else(|| kind(&mp, req.memory_type_bits, hv, F::empty())).ok_or("the card shares no memory to copy through")?;
            let sm = device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(t), None).map_err(s)?;
            device.bind_buffer_memory(sb, sm, 0).map_err(s)?;
            let at = device.map_memory(sm, 0, n, vk::MemoryMapFlags::empty()).map_err(s)? as *mut u8;
            std::ptr::write_bytes(at, 0, n as usize);
            let mut c = Card { _entry: entry, instance, phys, device, queue, pool, cb, fence, pieces: vec![], piece: PIECE.min(want).max(1 << 20), staging: (sb, sm, at), size: 0, name };
            let spare = room(&c.instance, c.phys, budget).map_or(0, |r| r.0).saturating_sub(keeps);
            let want = want.min(spare / 2);
            while c.size + c.piece <= want {
                let b = c.device.create_buffer(&vk::BufferCreateInfo::default().size(c.piece).usage(both), None).map_err(s)?;
                let req = c.device.get_buffer_memory_requirements(b);
                let t = kind(&mp, req.memory_type_bits, F::DEVICE_LOCAL, F::HOST_VISIBLE).or_else(|| kind(&mp, req.memory_type_bits, F::DEVICE_LOCAL, F::empty()));
                let m = t.and_then(|t| c.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(t), None).ok());
                let Some(m) = m else {
                    c.device.destroy_buffer(b, None);
                    break;
                };
                c.pieces.push((b, m));
                c.device.bind_buffer_memory(b, m, 0).map_err(s)?;
                c.size += c.piece;
            }
            c.check()?;
            Ok(c)
        }
    }

    fn slot(&mut self, i: usize) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.staging.2.add(i * IO), IO) }
    }

    /// What's written has to come back: memory that doesn't hold it is never used.
    fn check(&mut self) -> Result<(), String> {
        for i in 0..self.size / self.piece {
            for at in [0, self.piece - IO as u64] {
                let off = i * self.piece + at;
                let v = |k: usize| (k as u64 ^ (off >> 12) ^ 0x5a) as u8;
                self.slot(0).iter_mut().enumerate().for_each(|(k, b)| *b = v(k));
                self.copy(&[Job::Put(0, off, IO as u32, 0), Job::Get(1, off, IO as u32)]).map_err(|e| format!("the card's memory couldn't be tried ({e})"))?;
                if self.slot(1).iter().enumerate().any(|(k, b)| *b != v(k)) {
                    return Err("the card's memory didn't give back what was written".into());
                }
            }
        }
        Ok(())
    }

    /// One 4 KB read, in microseconds (the middle one of many).
    pub fn quick(&mut self) -> f64 {
        let mut t: Vec<f64> = (0..200u64)
            .filter_map(|k| {
                let off = (k * 7919 * 4096) % (self.size - 4096) & !4095;
                let b = std::time::Instant::now();
                self.copy(&[Job::Get(0, off, 4096)]).ok()?;
                Some(b.elapsed().as_secs_f64() * 1e6)
            })
            .collect();
        t.sort_by(f64::total_cmp);
        t.get(t.len() / 2).copied().unwrap_or(f64::MAX)
    }

    /// Several copies in one go, each after the one before it.
    fn copy(&mut self, jobs: &[Job]) -> Result<(), vk::Result> {
        unsafe {
            let d = &self.device;
            d.begin_command_buffer(self.cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            for j in jobs {
                let (slot, off, len, put) = match *j {
                    Job::Put(s, o, l, _) => (s, o, l as u64, true),
                    Job::Get(s, o, l) => (s, o, l as u64, false),
                    Job::Stop => continue,
                };
                let (mut done, base) = (0, (slot * IO) as u64);
                while done < len {
                    let (i, at) = (((off + done) / self.piece) as usize, (off + done) % self.piece);
                    let n = (self.piece - at).min(len - done);
                    let c = self.pieces[i].0;
                    if put {
                        d.cmd_copy_buffer(self.cb, self.staging.0, c, &[vk::BufferCopy { src_offset: base + done, dst_offset: at, size: n }]);
                    } else {
                        d.cmd_copy_buffer(self.cb, c, self.staging.0, &[vk::BufferCopy { src_offset: at, dst_offset: base + done, size: n }]);
                    }
                    done += n;
                }
                let b = [vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE | vk::AccessFlags::HOST_READ)];
                d.cmd_pipeline_barrier(self.cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::TRANSFER | vk::PipelineStageFlags::HOST, Default::default(), &b, &[], &[]);
            }
            d.end_command_buffer(self.cb)?;
            let c = [self.cb];
            d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&c)], self.fence)?;
            d.wait_for_fences(&[self.fence], true, 5_000_000_000)?;
            d.reset_fences(&[self.fence])
        }
    }

    pub fn staging(&self) -> *mut u8 {
        self.staging.2
    }

    /// The card's own thread: what's waiting is done in one go, until it's told to stop or something fails; then its memory is given back.
    pub fn run(mut self, jobs: Receiver<Job>, done: SyncSender<Done>, wake: i32) {
        crate::flusher();
        let mut now: Vec<Job> = Vec::with_capacity(SLOTS);
        'all: while let Ok(j) = jobs.recv() {
            now.clear();
            now.push(j);
            while let (true, Ok(j)) = (now.len() < SLOTS, jobs.try_recv()) {
                now.push(j);
            }
            let last = now.iter().any(|j| matches!(j, Job::Stop));
            if let Err(e) = self.copy(&now) {
                let _ = done.send(Done::Failed(format!("the graphics card stopped answering ({e})")));
                crate::ring(wake);
                break 'all;
            }
            for j in now.drain(..) {
                let _ = match j {
                    Job::Put(s, o, l, m) => done.send(Done::Put(s, o, l, m)),
                    Job::Get(s, _, _) => done.send(Done::Get(s)),
                    Job::Stop => Ok(()),
                };
            }
            crate::ring(wake);
            if last {
                break;
            }
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            let d = &self.device;
            let _ = d.device_wait_idle();
            for (b, m) in self.pieces.drain(..) {
                d.destroy_buffer(b, None);
                d.free_memory(m, None);
            }
            d.destroy_buffer(self.staging.0, None);
            d.free_memory(self.staging.1, None);
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.pool, None);
            d.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
