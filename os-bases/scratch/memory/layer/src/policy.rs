//! What the layer decides, with no Vulkan calls in it (so it's tested on its own): which heap is the card's own
//! memory, which memory type in the PC's RAM can stand in for a type on the card, what games are told the card has,
//! and when a new allocation goes to RAM instead of the card.

use ash::vk;

/// What `brackhorn-memory game` hands a game it starts (BRACKHORN_GAME_MEMORY_SET), from the person's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub on: bool,
    /// how much of the PC's RAM the card may use, in bytes (Windows' "shared GPU memory")
    pub shared: u64,
    /// new memory goes to RAM once the card is this full (0.5 to 0.98)
    pub spill_at: f64,
    /// the processor always keeps this much RAM free: past it, nothing more goes to RAM
    pub keep: u64,
    /// tell games the card has its own memory plus the shared RAM (one pool)
    pub one_pool: bool,
}

pub const GB: u64 = 1024 * 1024 * 1024;

/// Programs that draw the screen, when one is started together with a game: theirs is never moved, so the picture stays smooth.
pub const NEVER: &[&str] = &["gamescope", "gamescope-wl", "firebox", "labwc", "Xwayland", "quickshell"];

impl Default for Config {
    fn default() -> Self {
        Config { on: false, shared: 8 * GB, spill_at: 0.80, keep: 4 * GB, one_pool: true }
    }
}

impl Config {
    /// Anything missing or odd keeps its default; what can't be read at all means off.
    pub fn from_json(text: &str) -> Config {
        let d = Config::default();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return d };
        let gb = |k: &str, def: u64| v.get(k).and_then(|x| x.as_f64()).map(|g| (g.clamp(0.0, 512.0) * GB as f64) as u64).unwrap_or(def);
        Config {
            on: v.get("on").and_then(|x| x.as_bool()).unwrap_or(false),
            shared: gb("sharedGb", d.shared),
            spill_at: v.get("spillAt").and_then(|x| x.as_f64()).map(|f| f.clamp(0.5, 0.98)).unwrap_or(d.spill_at),
            keep: gb("keepGb", d.keep).max(2 * GB),
            one_pool: v.get("onePool").and_then(|x| x.as_bool()).unwrap_or(true),
        }
    }
}

/// The card's own memory: the biggest device-local heap, when the device also has memory that isn't on the card
/// (a graphics card with its own memory). Built-in graphics and CPU devices have one heap for everything: None.
pub fn card_heap(p: &vk::PhysicalDeviceMemoryProperties) -> Option<u32> {
    let n = p.memory_heap_count.min(vk::MAX_MEMORY_HEAPS as u32);
    let local: Vec<u32> = (0..n).filter(|&h| p.memory_heaps[h as usize].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).collect();
    let other = (0..n).any(|h| !p.memory_heaps[h as usize].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL));
    if local.is_empty() || !other {
        return None;
    }
    local.into_iter().max_by_key(|&h| p.memory_heaps[h as usize].size)
}

/// The memory type in RAM that can stand in for `orig` (a type on the card): it has every property `orig` has except
/// being on the card (so mapped memory stays mappable, coherent stays coherent), it lives in a heap that isn't the
/// card's, and it's allowed for everything `allowed` says (the resources that used `orig` so far). Of those, the one
/// with the fewest extra properties (plain over cached), the lowest index on a tie.
pub fn stand_in(p: &vk::PhysicalDeviceMemoryProperties, orig: u32, allowed: u32) -> Option<u32> {
    let n = p.memory_type_count.min(vk::MAX_MEMORY_TYPES as u32);
    if orig >= n {
        return None;
    }
    let card = card_heap(p)?;
    let o = p.memory_types[orig as usize];
    if o.heap_index != card {
        return None;
    }
    let need = o.property_flags & !(vk::MemoryPropertyFlags::DEVICE_LOCAL | vk::MemoryPropertyFlags::LAZILY_ALLOCATED);
    // never these in RAM: protected memory, AMD's device-coherent/uncached types (different rules)
    let never = vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD | vk::MemoryPropertyFlags::DEVICE_UNCACHED_AMD | vk::MemoryPropertyFlags::LAZILY_ALLOCATED;
    (0..n)
        .filter(|&t| allowed & (1 << t) != 0)
        .filter(|&t| {
            let m = p.memory_types[t as usize];
            let heap_local = p.memory_heaps[m.heap_index as usize].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL);
            !heap_local && !m.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL) && m.property_flags.contains(need) && !m.property_flags.intersects(never)
        })
        .min_by_key(|&t| ((p.memory_types[t as usize].property_flags & !need).as_raw().count_ones(), t))
}

/// What games are told: the card's own heap grows by the shared RAM (one pool, like Windows' total graphics memory).
pub fn told_props(real: &vk::PhysicalDeviceMemoryProperties, c: &Config) -> vk::PhysicalDeviceMemoryProperties {
    let mut p = *real;
    if c.on && c.one_pool {
        if let Some(h) = card_heap(real) {
            p.memory_heaps[h as usize].size = real.memory_heaps[h as usize].size.saturating_add(c.shared);
        }
    }
    p
}

/// What games are told about the budget: the card's heap budget grows by what's still free of the shared RAM, and its
/// use counts what the layer put in RAM for them (they think it's on the card). The RAM heap shows what it really is.
pub fn told_budget(real: &vk::PhysicalDeviceMemoryProperties, c: &Config, budget: &mut [u64; 16], usage: &mut [u64; 16], in_ram: u64, ram_free: u64) {
    if !(c.on && c.one_pool) {
        return;
    }
    let Some(h) = card_heap(real) else { return };
    let h = h as usize;
    let share_left = c.shared.saturating_sub(in_ram).min(ram_free.saturating_sub(c.keep));
    budget[h] = budget[h].saturating_add(in_ram).saturating_add(share_left);
    usage[h] = usage[h].saturating_add(in_ram);
}

/// Why an allocation went where it did (the notes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Card,
    /// the card is past spill_at: it goes to RAM straight away (aggressive, before anything stutters)
    RamEarly,
}

/// Where a new allocation of `size` on the card goes.
/// `card_used`/`card_budget`: the card's heap now (the driver's budget, or its size). `in_ram`: what the layer has put
/// in RAM already. `ram_free`: the PC's available RAM. `keep_on_card`: the game's frame (render targets, depth) and
/// high-priority memory always stay on the card.
pub fn place(c: &Config, size: u64, card_used: u64, card_budget: u64, in_ram: u64, ram_free: u64, keep_on_card: bool) -> Place {
    if !c.on || keep_on_card || card_budget == 0 {
        return Place::Card;
    }
    let room_in_ram = in_ram.saturating_add(size) <= c.shared && ram_free.saturating_sub(size) > c.keep;
    if !room_in_ram {
        return Place::Card;
    }
    let after = card_used.saturating_add(size) as f64;
    if after > card_budget as f64 * c.spill_at {
        Place::RamEarly
    } else {
        Place::Card
    }
}

/// After the driver said no (out of card memory): RAM if there's room, whatever was asked.
pub fn ram_after_refusal(c: &Config, size: u64, in_ram: u64, ram_free: u64) -> bool {
    c.on && in_ram.saturating_add(size) <= c.shared && ram_free.saturating_sub(size) > c.keep
}

/// Nothing has said yet what this type is used for: then nothing is moved, since what comes later may only fit the card.
pub fn known(mask: &[u32; 32], orig: u32) -> bool {
    mask[orig as usize & 31] != u32::MAX
}

/// The memory types a resource may use narrow what a type's stand-in may be: `mask[t]` is every type allowed by all
/// resources that allowed `t` so far.
pub fn narrow(mask: &mut [u32; 32], bits: u32) {
    for t in 0..32 {
        if bits & (1 << t) != 0 {
            mask[t] &= bits;
        }
    }
}

/// MemAvailable from /proc/meminfo's text, in bytes.
pub fn mem_available(meminfo: &str) -> Option<u64> {
    meminfo.lines().find(|l| l.starts_with("MemAvailable:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|k| k.parse::<u64>().ok()).map(|k| k * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An RTX card with 12 GB and Resizable BAR, as the Nvidia driver lists it: heap 0 the card, heap 1 the PC's RAM.
    fn nvidia() -> vk::PhysicalDeviceMemoryProperties {
        let mut p = vk::PhysicalDeviceMemoryProperties::default();
        let f = vk::MemoryPropertyFlags::empty();
        let dl = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let hv = vk::MemoryPropertyFlags::HOST_VISIBLE;
        let hc = vk::MemoryPropertyFlags::HOST_COHERENT;
        let ca = vk::MemoryPropertyFlags::HOST_CACHED;
        let types = [(f, 1), (dl, 0), (hv | hc, 1), (hv | hc | ca, 1), (dl | hv | hc, 0)];
        p.memory_type_count = types.len() as u32;
        for (i, (fl, h)) in types.iter().enumerate() {
            p.memory_types[i] = vk::MemoryType { property_flags: *fl, heap_index: *h };
        }
        p.memory_heap_count = 2;
        p.memory_heaps[0] = vk::MemoryHeap { size: 12 * GB, flags: vk::MemoryHeapFlags::DEVICE_LOCAL };
        p.memory_heaps[1] = vk::MemoryHeap { size: 16 * GB, flags: vk::MemoryHeapFlags::empty() };
        p
    }

    fn on() -> Config {
        Config { on: true, ..Config::default() }
    }

    #[test]
    fn finds_the_card_and_stand_ins() {
        let p = nvidia();
        assert_eq!(card_heap(&p), Some(0));
        // plain card memory → plain RAM memory the card can use
        assert_eq!(stand_in(&p, 1, u32::MAX), Some(0));
        // mappable card memory (Resizable BAR) → mappable RAM, never unmappable
        assert_eq!(stand_in(&p, 4, u32::MAX), Some(2));
        // a resource that only allowed card types: no stand-in
        assert_eq!(stand_in(&p, 1, 0b10010), None);
        // RAM types aren't moved anywhere
        assert_eq!(stand_in(&p, 0, u32::MAX), None);
        assert_eq!(stand_in(&p, 99, u32::MAX), None);
    }

    #[test]
    fn one_heap_devices_are_left_alone() {
        let mut p = nvidia();
        p.memory_heap_count = 1;
        for t in 0..5 {
            p.memory_types[t].heap_index = 0;
        }
        assert_eq!(card_heap(&p), None);
        assert_eq!(stand_in(&p, 1, u32::MAX), None);
        assert_eq!(told_props(&p, &on()).memory_heaps[0].size, 12 * GB);
    }

    #[test]
    fn games_see_one_pool() {
        let p = nvidia();
        let c = Config { shared: 16 * GB, ..on() };
        assert_eq!(told_props(&p, &c).memory_heaps[0].size, 28 * GB);
        assert_eq!(told_props(&p, &c).memory_heaps[1].size, 16 * GB);
        assert_eq!(told_props(&p, &Config::default()).memory_heaps[0].size, 12 * GB);
        let (mut b, mut u) = ([0u64; 16], [0u64; 16]);
        b[0] = 11 * GB;
        u[0] = 10 * GB;
        told_budget(&p, &c, &mut b, &mut u, 2 * GB, 20 * GB);
        assert_eq!(u[0], 12 * GB);
        assert_eq!(b[0], 11 * GB + 2 * GB + 14 * GB);
        // RAM nearly gone: the budget only grows by what can still be lent
        let (mut b, mut u) = ([0u64; 16], [0u64; 16]);
        b[0] = 11 * GB;
        told_budget(&p, &c, &mut b, &mut u, 0, 5 * GB);
        assert_eq!(b[0], 12 * GB);
    }

    #[test]
    fn spills_early_and_keeps_the_frame_on_the_card() {
        let c = on();
        let mb = 1024 * 1024;
        assert_eq!(place(&c, 64 * mb, 5 * GB, 12 * GB, 0, 20 * GB, false), Place::Card);
        assert_eq!(place(&c, 64 * mb, 10 * GB, 12 * GB, 0, 20 * GB, false), Place::RamEarly);
        assert_eq!(place(&c, 64 * mb, 11 * GB, 12 * GB, 0, 20 * GB, true), Place::Card);
        // the processor keeps its 4 GB
        assert_eq!(place(&c, 64 * mb, 11 * GB, 12 * GB, 0, 4 * GB, false), Place::Card);
        // the share is used up
        assert_eq!(place(&c, 64 * mb, 11 * GB, 12 * GB, 8 * GB, 20 * GB, false), Place::Card);
        assert_eq!(place(&Config::default(), 64 * mb, 11 * GB, 12 * GB, 0, 20 * GB, false), Place::Card);
        assert!(ram_after_refusal(&c, GB, 0, 20 * GB));
        assert!(!ram_after_refusal(&c, GB, 0, 5 * GB));
    }

    #[test]
    fn narrowing_and_settings() {
        let mut m = [u32::MAX; 32];
        assert!(!known(&m, 1));
        narrow(&mut m, 0b00011);
        assert!(known(&m, 1) && !known(&m, 2));
        assert_eq!(m[1], 0b00011);
        narrow(&mut m, 0b10010);
        assert_eq!(m[1], 0b00010);
        assert_eq!(m[0], 0b00011);
        let c = Config::from_json(r#"{"on":true,"sharedGb":16,"spillAt":0.7,"keepGb":1}"#);
        assert!(c.on && c.shared == 16 * GB && (c.spill_at - 0.7).abs() < 1e-9 && c.keep == 2 * GB && c.one_pool);
        assert!(!Config::from_json("not json").on);
        assert_eq!(mem_available("MemTotal: 100 kB\nMemAvailable:   2048 kB\n"), Some(2048 * 1024));
    }
}
