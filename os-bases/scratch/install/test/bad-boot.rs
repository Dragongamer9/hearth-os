//! Start programs that don't work, for tests.d/73-start-program.sh: one that ends at once, one that hangs, one that restarts the
//! PC. Each has the word hearth-update looks for, so it goes in like a real one.
//!   rustc --target x86_64-unknown-uefi --cfg ends|hangs|restarts bad-boot.rs
#![no_std]
#![no_main]

#[used]
static WORD: [u8; 14] = *b"hearth.loader=";

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[no_mangle]
pub extern "efiapi" fn efi_main(_image: *const u8, _table: *const *const u8) -> usize {
    // (read, so it's really in the program)
    let w = unsafe { core::ptr::read_volatile(&WORD) };
    #[cfg(hangs)]
    loop {
        core::hint::spin_loop();
    }
    #[cfg(restarts)]
    unsafe {
        // the system table's runtime services (at 88), and their ResetSystem (at 104): a cold restart
        let services = *(_table.cast::<u8>().add(88) as *const *const u8);
        let reset: extern "efiapi" fn(u32, usize, usize, *const u8) -> ! = core::mem::transmute(*(services.add(104) as *const usize));
        reset(0, 0, 0, core::ptr::null());
    }
    #[allow(unreachable_code)]
    usize::from(w[0] == 0)
}
