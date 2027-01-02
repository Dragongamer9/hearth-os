//! Direct3D 10's front door (d3d10.dll, d3d10_1.dll): making a device, which is a few lines around the finished d3d10core.dll and dxgi.dll (DXVK's) that do
//! the work. Written from Microsoft's pages on D3D10CreateDevice and the others. Effects (.fx files) and making shaders of their text aren't here yet.

use crate::{com::{self, guid, Guid, Hr}, k32, win::*};

static FACTORY: Guid = guid("7b7166ec-21c7-44ae-b21a-c9ae321ae369");
static DEVICE1: Guid = guid("9b7e4c8f-342c-4106-a19f-4f2704f689f0");

/// A function of a .dll that's put in memory if it isn't yet.
unsafe fn theirs(dll: &str, name: &str) -> Option<usize> { let file = com::Low::bytes(format!("{dll}.dll\0").as_bytes()); if k32::LoadLibraryA(file.at() as *const u8) == 0 { return None } com::function(dll, name) }

/// The device; `swap`: what a window's pictures are like and where they go, when that's asked for too. `newer`: as Direct3D 10.1's.
unsafe fn device(adapter: usize, kind: u32, flags: u32, level: u32, swap: Option<(usize, usize)>, out: usize, newer: bool) -> Hr {
    if out != 0 { com::set_word(out, 0); }
    // (0 a graphics card, 5 Microsoft's own drawing without one: both are what Linux has. Others measure or only check, for who makes drivers)
    if !matches!(kind, 0 | 5) { return com::FAIL }
    let (Some(core), Some(make)) = (theirs("d3d10core", "D3D10CoreCreateDevice"), theirs("dxgi", "CreateDXGIFactory1")) else { return com::FAIL };
    let room = com::Low::room(32);
    let (got, id) = (room.at(), com::Low::bytes(std::slice::from_raw_parts(&raw const FACTORY as *const u8, 16)));
    let own = |p: usize| { let t = com::Theirs::keep(p); if p != 0 { ask!(p, 2, () -> u32,); } t };
    let (factory, adapter) = if adapter != 0 {
        let r = ask!(adapter, 6, (usize, usize) -> Hr, id.at(), got);
        if r < 0 { return r }
        (own(com::word(got)), com::Theirs::keep(adapter))
    } else {
        let make: unsafe extern "win64" fn(usize, usize) -> Hr = std::mem::transmute(make);
        let r = make(id.at(), got);
        if r < 0 { return r }
        let f = own(com::word(got));
        let r = ask!(f.as_ref().map_or(0, |f| f.at()), 7, (u32, usize) -> Hr, 0, got);
        if r < 0 { return r }
        (f, own(com::word(got)))
    };
    let (Some(factory), Some(adapter)) = (factory, adapter) else { return com::FAIL };
    com::set_word(got, 0);
    let core: unsafe extern "win64" fn(usize, usize, u32, u32, usize) -> Hr = std::mem::transmute(core);
    let r = core(factory.at(), adapter.at(), flags, level, got);
    if r < 0 { return r }
    let Some(mut d) = own(com::word(got)) else { return com::FAIL };
    if newer {
        let id = com::Low::bytes(std::slice::from_raw_parts(&raw const DEVICE1 as *const u8, 16));
        let r = ask!(d.at(), 0, (usize, usize) -> Hr, id.at(), got);
        if r < 0 { return r }
        match own(com::word(got)) { Some(n) => d = n, None => return com::FAIL }
    }
    if let Some((how, to)) = swap.filter(|s| s.1 != 0) {
        com::set_word(to, 0);
        if how == 0 { return com::ARGUMENT }
        let r = ask!(factory.at(), 10, (usize, usize, usize) -> Hr, d.at(), how, to);
        if r < 0 { return r }
    }
    // (1, S_FALSE: it could be made, and nobody wanted it)
    if out == 0 { return 1 }
    com::set_word(out, d.at());
    std::mem::forget(d);
    com::OK
}

win! {
    fn D3D10CreateDevice(adapter: usize, kind: u32, with: usize, flags: u32, version: u32, out: usize) -> Hr { device(adapter, kind, flags, 0xa000, None, out, false) }
    fn D3D10CreateDeviceAndSwapChain(adapter: usize, kind: u32, with: usize, flags: u32, version: u32, how: usize, swap: usize, out: usize) -> Hr { device(adapter, kind, flags, 0xa000, Some((how, swap)), out, false) }
    fn D3D10CreateDevice1(adapter: usize, kind: u32, with: usize, flags: u32, level: u32, version: u32, out: usize) -> Hr { device(adapter, kind, flags, level, None, out, true) }
    fn D3D10CreateDeviceAndSwapChain1(adapter: usize, kind: u32, with: usize, flags: u32, level: u32, version: u32, how: usize, swap: usize, out: usize) -> Hr { device(adapter, kind, flags, level, Some((how, swap)), out, true) }
}
