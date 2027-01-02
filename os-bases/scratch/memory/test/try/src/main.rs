//! memory-try: the two programs the tests need.
//!   pool MB        asks for MB of the card's memory in pieces of 16 MB, fills each with its own number, reads them all back
//!   late           something that only fits the card, put in memory that went to the PC's: has to be told no, not break
//!   frame          the picture itself stays on the card when it's nearly full
//!   threads        eight threads asking and giving back at once
//!   speed          how long asking, filling and copying take
//!   hog MB SECONDS FILE   fills the PC's memory and keeps reading it all back; says in FILE how it goes ("checked N, slowest M ms")
use ash::vk;
use std::time::{Duration, Instant};

struct Gpu {
    _e: ash::Entry,
    i: ash::Instance,
    d: ash::Device,
    pd: vk::PhysicalDevice,
    q: vk::Queue,
    cb: vk::CommandBuffer,
    fence: vk::Fence,
}

impl Gpu {
    unsafe fn open() -> Gpu {
        let e = ash::Entry::load().expect("Vulkan");
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let i = e.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).expect("an instance");
        let pd = i.enumerate_physical_devices().unwrap()[0];
        let p = [1.0f32];
        let q = [vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&p)];
        let has = i.enumerate_device_extension_properties(pd).unwrap().iter().any(|e| e.extension_name_as_c_str() == Ok(c"VK_EXT_memory_budget"));
        let names: Vec<_> = if has { vec![c"VK_EXT_memory_budget".as_ptr()] } else { vec![] };
        let d = i.create_device(pd, &vk::DeviceCreateInfo::default().queue_create_infos(&q).enabled_extension_names(&names), None).expect("a device");
        let pool = d.create_command_pool(&vk::CommandPoolCreateInfo::default().flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).unwrap();
        let cb = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).unwrap()[0];
        let fence = d.create_fence(&Default::default(), None).unwrap();
        let queue = d.get_device_queue(0, 0);
        println!("budget extension: {has}");
        Gpu { _e: e, i, d, pd, q: queue, cb, fence }
    }
    unsafe fn heap(&self) -> u64 {
        self.i.get_physical_device_memory_properties(self.pd).memory_heaps[0].size
    }
    unsafe fn kinds(&self) -> u32 {
        self.i.get_physical_device_memory_properties(self.pd).memory_type_count
    }
    unsafe fn run(&self, f: impl FnOnce(vk::CommandBuffer)) {
        self.d.begin_command_buffer(self.cb, &Default::default()).unwrap();
        f(self.cb);
        self.d.end_command_buffer(self.cb).unwrap();
        let c = [self.cb];
        self.d.queue_submit(self.q, &[vk::SubmitInfo::default().command_buffers(&c)], self.fence).unwrap();
        self.d.wait_for_fences(&[self.fence], true, u64::MAX).unwrap();
        self.d.reset_fences(&[self.fence]).unwrap();
    }
    unsafe fn buffer(&self, n: u64) -> (vk::Buffer, vk::MemoryRequirements) {
        let u = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        let b = self.d.create_buffer(&vk::BufferCreateInfo::default().size(n).usage(u), None).unwrap();
        (b, self.d.get_buffer_memory_requirements(b))
    }
    unsafe fn memory(&self, n: u64, kind: u32) -> Result<vk::DeviceMemory, vk::Result> {
        self.d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(n).memory_type_index(kind), None)
    }
    unsafe fn close(self) {
        self.d.device_wait_idle().unwrap();
        self.d.destroy_device(None);
        self.i.destroy_instance(None);
    }
}

const M: u64 = 1 << 20;

unsafe fn pool(mb: u64) -> i32 {
    let g = Gpu::open();
    println!("the card says it has {} MB", g.heap() / M);
    let (n, mut have, mut no) = (16 * M, vec![], 0);
    for k in 0..mb / 16 {
        let (b, r) = g.buffer(n);
        match g.memory(r.size, 0) {
            Ok(m) => {
                g.d.bind_buffer_memory(b, m, 0).unwrap();
                g.run(|c| g.d.cmd_fill_buffer(c, b, 0, n, 0x5eed_0000 + k as u32));
                have.push((b, m, k as u32));
            }
            Err(e) => {
                no += 1;
                if no == 1 {
                    println!("told no at {} MB: {e}", k * 16);
                }
            }
        }
    }
    let (back, r) = g.buffer(n);
    let host = if g.kinds() > 1 { 1 } else { 0 };
    let bm = g.memory(r.size, host).unwrap();
    g.d.bind_buffer_memory(back, bm, 0).unwrap();
    let p = g.d.map_memory(bm, 0, n, Default::default()).unwrap() as *const u32;
    let mut bad = 0;
    for (b, _, k) in &have {
        g.run(|c| g.d.cmd_copy_buffer(c, *b, back, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size: n }]));
        bad += std::slice::from_raw_parts(p, n as usize / 4).iter().any(|v| *v != 0x5eed_0000 + k) as u32;
    }
    println!("pool: got {} MB of {mb}, told no {no} times, {bad} pieces came back wrong", have.len() * 16);
    g.close();
    (no > 0 || bad > 0) as i32
}

unsafe fn fill(g: &Gpu, until: u64) -> Vec<(vk::Buffer, vk::DeviceMemory)> {
    (0..until / 16)
        .map(|_| {
            let (b, r) = g.buffer(16 * M);
            let m = g.memory(r.size, 0).expect("memory");
            g.d.bind_buffer_memory(b, m, 0).unwrap();
            (b, m)
        })
        .collect()
}

unsafe fn picture(g: &Gpu, only_card: bool) -> (vk::Image, vk::MemoryRequirements) {
    let mut u = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_DST;
    if only_card {
        u |= vk::ImageUsageFlags::INPUT_ATTACHMENT;
    }
    let ci = vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(vk::Format::R8G8B8A8_UNORM).extent(vk::Extent3D { width: 1920, height: 1080, depth: 1 });
    let i = g.d.create_image(&ci.mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).tiling(vk::ImageTiling::OPTIMAL).usage(u), None).unwrap();
    (i, g.d.get_image_memory_requirements(i))
}

/// (the card has 512 MB: at 80 % new memory goes to the PC's)
unsafe fn late() -> i32 {
    let g = Gpu::open();
    let _keep = fill(&g, 416);
    let (_b, r) = g.buffer(16 * M);
    let m = g.memory(r.size, 0).expect("memory");
    let (i, _) = {
        let u = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::INPUT_ATTACHMENT;
        let ci = vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(vk::Format::R8G8B8A8_UNORM).extent(vk::Extent3D { width: 512, height: 512, depth: 1 });
        (g.d.create_image(&ci.mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).tiling(vk::ImageTiling::OPTIMAL).usage(u), None).unwrap(), ())
    };
    let r = g.d.bind_image_memory(i, m, 0);
    println!("late: {r:?}");
    // from now on it's known, so the next memory it goes in is on the card
    let q = g.d.get_image_memory_requirements(i);
    let m2 = g.memory(q.size, 0).expect("memory");
    let r2 = g.d.bind_image_memory(i, m2, 0);
    println!("late, again: {r2:?}");
    (r != Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY) || r2.is_err()) as i32
}

unsafe fn frame() -> i32 {
    let g = Gpu::open();
    let _keep = fill(&g, 480);
    let (i, r) = picture(&g, false);
    let mut ded = vk::MemoryDedicatedAllocateInfo::default().image(i);
    let m = g.d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(r.size).memory_type_index(0).push_next(&mut ded), None).expect("memory");
    g.d.bind_image_memory(i, m, 0).unwrap();
    g.close();
    0
}

unsafe fn threads() -> i32 {
    let g = Gpu::open();
    std::thread::scope(|s| {
        for t in 0..8u64 {
            let g = &g;
            s.spawn(move || {
                let mut have = vec![];
                for k in 0..400u64 {
                    let (b, r) = g.buffer((1 + (k * 7 + t) % 24) * M);
                    if let Ok(m) = g.memory(r.size, 0) {
                        g.d.bind_buffer_memory(b, m, 0).unwrap();
                        have.push((b, m));
                    } else {
                        g.d.destroy_buffer(b, None);
                    }
                    if have.len() > 5 {
                        let (b, m) = have.remove((k % 5) as usize);
                        g.d.destroy_buffer(b, None);
                        g.d.free_memory(m, None);
                    }
                }
                for (b, m) in have {
                    g.d.destroy_buffer(b, None);
                    g.d.free_memory(m, None);
                }
            });
        }
    });
    g.close();
    println!("threads: done");
    0
}

unsafe fn speed() -> i32 {
    let g = Gpu::open();
    let (b, r) = g.buffer(64 << 10);
    let mut one = [0f64; 7];
    for x in &mut one {
        let t = Instant::now();
        for _ in 0..3000 {
            let m = g.memory(r.size, 0).unwrap();
            g.d.free_memory(m, None);
        }
        *x = t.elapsed().as_secs_f64() * 1e6 / 3000.0;
    }
    one.sort_by(f64::total_cmp);
    let v = fill(&g, 64);
    let mut two = [0f64; 7];
    for x in &mut two {
        let t = Instant::now();
        for _ in 0..8 {
            g.run(|c| g.d.cmd_copy_buffer(c, v[0].0, v[1].0, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size: 16 * M }]));
        }
        *x = 128.0 / 1024.0 / t.elapsed().as_secs_f64();
    }
    two.sort_by(f64::total_cmp);
    println!("speed: asking for memory {:.2} us, copying {:.2} GB/s", one[3], two[3]);
    let _ = b;
    0
}

fn hog(mb: usize, secs: u64, file: &str) -> i32 {
    let words = (mb << 20) / 8;
    let mut v: Vec<u64> = Vec::with_capacity(words);
    let want = |i: usize| (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xb1ac_4012;
    v.extend((0..words).map(want));
    let _ = std::fs::write(file, "filled\n");
    let (begun, mut n, mut slow) = (Instant::now(), 0u64, Duration::ZERO);
    while begun.elapsed().as_secs() < secs && !std::path::Path::new(&format!("{file}.end")).exists() {
        for page in (0..words).step_by(512) {
            let t = Instant::now();
            let all = page..(page + 512).min(words);
            if let Some(i) = all.into_iter().find(|&i| v[i] != want(i)) {
                let _ = std::fs::write(file, format!("WRONG at {i}\n"));
                return 1;
            }
            slow = slow.max(t.elapsed());
        }
        n += 1;
        let _ = std::fs::write(file, format!("checked {n}, slowest {} ms\n", slow.as_millis()));
    }
    let _ = std::fs::write(file, format!("done: checked {n}, slowest {} ms\n", slow.as_millis()));
    0
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    std::process::exit(unsafe {
        match a.get(1).map(String::as_str) {
            Some("pool") => pool(n(2)),
            Some("late") => late(),
            Some("frame") => frame(),
            Some("threads") => threads(),
            Some("speed") => speed(),
            Some("hog") => hog(n(2) as usize, n(3), &a[4]),
            _ => 2,
        }
    });
}
