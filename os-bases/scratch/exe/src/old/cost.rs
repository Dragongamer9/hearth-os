//! What each part of going from 32 to 64 bit and back costs on this PC: `cargo test --release what_a_switch_costs -- --ignored --nocapture`.
//! (not a check of anything: numbers to decide by)

use std::time::Instant;

fn b(all: &mut Vec<u8>, more: &[u8]) { all.extend_from_slice(more); }

#[test]
#[ignore]
fn what_a_switch_costs() {
    const N: u32 = 1_000_000;
    unsafe {
        if libc::getauxval(26) & 2 == 0 { println!("COSTS no wrfsbase here"); return }
        let at = libc::mmap(std::ptr::null_mut(), 1 << 16, 7, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_32BIT, -1, 0) as usize;
        assert!(at >> 32 == 0);
        // Each: what's done once in a round. `here`: where that code is.
        let far = |here: usize| { let mut c = vec![0xff, 0x2c, 0x25]; b(&mut c, &(here as u32 + 7).to_le_bytes()); b(&mut c, &(here as u32 + 13).to_le_bytes()); b(&mut c, &[0x23, 0, 0xea]); b(&mut c, &(here as u32 + 20).to_le_bytes()); b(&mut c, &[0x33, 0]); c };
        let ret = |here: usize| { let mut c = vec![0x6a, 0x23, 0x68]; b(&mut c, &(here as u32 + 9).to_le_bytes()); b(&mut c, &[0x48, 0xcb, 0xea]); b(&mut c, &(here as u32 + 16).to_le_bytes()); b(&mut c, &[0x33, 0]); c };
        let same = |c: &'static [u8]| move |_: usize| c.to_vec();
        let fs: &'static [u8] = &[0xf3, 0x49, 0x0f, 0xae, 0xd0];                       // wrfsbase r8
        let gs: &'static [u8] = &[0xf3, 0x49, 0x0f, 0xae, 0xd9];                       // wrgsbase r9
        let kinds: Vec<(&str, Box<dyn Fn(usize) -> Vec<u8>>)> = vec![
            ("nothing", Box::new(same(&[]))),
            ("far jump there and back", Box::new(far)),
            ("far return there, far jump back", Box::new(ret)),
            ("wrfsbase", Box::new(same(fs))),
            ("wrgsbase", Box::new(same(gs))),
            ("rdgsbase and compare", Box::new(same(&[0xf3, 0x48, 0x0f, 0xae, 0xc8, 0x4c, 0x39, 0xc8]))),
            ("pushfq, pop", Box::new(same(&[0x9c, 0x58]))),
            ("cld", Box::new(same(&[0xfc]))),
            ("jumps and wrfsbase both ways", Box::new(move |h| { let mut c = fs.to_vec(); let f = far(h + 5); c.extend(f); c.extend(fs); c })),
            ("jumps, wrfsbase both ways, wrgsbase", Box::new(move |h| { let mut c = fs.to_vec(); let f = far(h + 5); c.extend(f); c.extend(fs); c.extend(gs); c })),
        ];
        let mut out = String::from("COSTS ns each:");
        for (name, make) in kinds {
            // r12: our stack, which only keeps its lower half in between. ecx: how many more.
            let mut c = vec![0x41, 0x54, 0x49, 0x89, 0xe4, 0x89, 0xf9, 0xf3, 0x49, 0x0f, 0xae, 0xc0, 0xf3, 0x49, 0x0f, 0xae, 0xc9];        // push r12; mov r12, rsp; mov ecx, edi; rdfsbase r8; rdgsbase r9
            let (round, more) = (c.len(), make(at + c.len()));
            b(&mut c, &more);
            b(&mut c, &[0x4c, 0x89, 0xe4, 0xff, 0xc9, 0x0f, 0x85]);                     // mov rsp, r12; dec ecx; jnz round
            let back = round as i32 - (c.len() as i32 + 4);
            b(&mut c, &back.to_le_bytes());
            b(&mut c, &[0x41, 0x5c, 0xc3]);                                              // pop r12; ret
            std::ptr::copy_nonoverlapping(c.as_ptr(), at as *mut u8, c.len());
            let f: extern "C" fn(u32) = std::mem::transmute(at);
            let best = (0..7).map(|_| { let t = Instant::now(); f(N); t.elapsed().as_nanos() as f64 / N as f64 }).fold(1e9, f64::min);
            out += &format!(" {name} {best:.1} |");
        }
        let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines().find(|l| l.starts_with("model name")).unwrap_or("").to_string();
        println!("{out} {cpu}");
    }
}
