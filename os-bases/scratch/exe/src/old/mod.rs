//! 32 bit programs in our 64 bit process. The design is in README.md ("32 bit programs"); in short: the processor is switched between its two ways of
//! working at every call, everything lives where 4 bytes reach, and our functions are the same ones, called by what their types say.

use std::{arch::{asm, global_asm}, collections::HashMap, os::unix::process::CommandExt, path::Path, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Mutex}};

use crate::{pe::{self, Asked}, run, win::*};

#[cfg(test)]
mod cost;
mod crt;
mod cpp;
mod k32;
pub mod quick;
pub mod seh;
mod shapes;
pub mod user;

static ON: AtomicBool = AtomicBool::new(false);
/// Whether this process runs a 32 bit program.
pub fn on() -> bool { ON.load(Relaxed) }

// Where each thread's 32 bit block keeps Linux' own fs and the 64 bit block (Windows leaves that part alone), and where the 64 bit one keeps the 32 bit one.
const FS: usize = 0x1c00;
const TEB64: usize = 0x1c08;
const TEB32: usize = 0x2800;

/// The registers of a program that calls us, as they're put on its own stack, and what was there already: who it calls and who called. Its arguments follow.
#[repr(C)]
pub struct Regs { pub edi: u32, pub esi: u32, pub ebp: u32, pub ebx: u32, pub edx: u32, pub ecx: u32, pub eax: u32, pub flags: u32, st: [u32; 2], has_st: u32, fill: u32, what: u32, pub ret: u32 }
impl Regs {
    pub fn args(&self) -> *const u32 { unsafe { (self as *const Regs).add(1) as *const u32 } }
    pub unsafe fn arg(&self, n: usize) -> u32 { *self.args().add(n) }
    /// Where its stack is once the call is over, its arguments still on it.
    pub fn sp(&self) -> u32 { self.args() as usize as u32 }
    pub fn give(&mut self, v: u64) { self.eax = v as u32; self.edx = (v >> 32) as u32; }
    /// (numbers with a point are given back in the old math part's first place)
    pub fn give_f(&mut self, v: f64) { let b = v.to_bits(); self.st = [b as u32, (b >> 32) as u32]; self.has_st = 1; }
}

// What's copied to below 4 GB. It starts with the three places that 32 bit code runs: far jumps into 64 bit code (0x33), and the one `ret` that every way
// into 32 bit code (0x23) goes through: the stack then begins with where to go. The places marked "to" are filled in when it's copied.
global_asm!(
    ".p2align 4", ".globl bh_low", "bh_low:",
    ".globl bh_in", "bh_in:", ".byte 0xea", ".globl bh_in_to", "bh_in_to:", ".long 0", ".word 0x33",
    ".globl bh_pad", "bh_pad:", ".byte 0xea", ".globl bh_pad_to", "bh_pad_to:", ".long 0", ".word 0x33",
    ".globl bh_ret", "bh_ret:", ".byte 0xc3",
    ".p2align 3", ".globl bh_go_to", "bh_go_to:", ".quad 0",
    ".globl bh_ret_to", "bh_ret_to:", ".long 0", ".word 0x23", ".word 0",
    ".globl bh_pad_at", "bh_pad_at:", ".long 0",
    ".globl bh_asked", "bh_asked:", ".long 0",
    // The program calls one of ours.
    ".p2align 4", ".globl bh_in64", "bh_in64:",
    "mov esp, esp", "lea rsp, [rsp-48]",
    "mov [rsp], edi", "mov [rsp+4], esi", "mov [rsp+8], ebp", "mov [rsp+12], ebx", "mov [rsp+16], edx", "mov [rsp+20], ecx", "mov [rsp+24], eax",
    "pushfq", "pop rax", "mov [rsp+28], eax", "mov dword ptr [rsp+40], 0",
    "mov r11, qword ptr fs:[0x1c00]", "mov r10, qword ptr fs:[0x1c08]", "wrfsbase r11", "rdgsbase r9", "cmp r9, r10", "je bh_gs1", "wrgsbase r10", "bh_gs1:",
    "cld", "mov rbx, rsp", "mov rdi, rsp", "and rsp, -16",
    "call qword ptr [rip + bh_go_to]",
    "mov rsp, rbx", "mov eax, eax",
    "cmp dword ptr [rsp+40], 0", "je bh_no_st", "fld qword ptr [rsp+32]", "bh_no_st:",
    "mov r11, qword ptr gs:[0x2800]", "wrfsbase r11",
    "lea r8, [rsp+rax+52]", "mov r9d, [rsp+52]",
    "mov edi, [rsp]", "mov esi, [rsp+4]", "mov ebp, [rsp+8]", "mov ebx, [rsp+12]", "mov edx, [rsp+16]", "mov ecx, [rsp+20]", "mov eax, [rsp+24]",
    "mov [r8], r9d", "mov rsp, r8",
    ".byte 0xff, 0x2d", ".long bh_ret_to - bh_far1", "bh_far1:",
    // We call a function of the program's. bh_with: (function, ebp, ecx, two arguments); bh_call: (function, four arguments); bh_back: as Windows' 64 bit
    // functions are called, the function in eax: that's how the rest of our code calls what `back` gave it.
    ".p2align 4", ".globl bh_with", "bh_with:",
    "mov eax, ecx", "mov r11d, edx", "mov r10d, r8d", "mov ecx, r9d", "mov edx, [rsp+40]", "jmp bh_out",
    ".p2align 4", ".globl bh_call", "bh_call:",
    "mov eax, ecx", "mov ecx, edx", "mov edx, r8d", "mov r8d, r9d", "mov r9d, [rsp+40]",
    ".globl bh_back", "bh_back:", "xor r11d, r11d", "mov r10d, ecx",
    "bh_out:",
    "push rbp", "mov rbp, rsp", "push rbx", "push rsi", "push rdi", "push r12", "push r13", "push r14", "push r15", "sub rsp, 168",
    "movaps [rsp], xmm6", "movaps [rsp+16], xmm7", "movaps [rsp+32], xmm8", "movaps [rsp+48], xmm9", "movaps [rsp+64], xmm10", "movaps [rsp+80], xmm11",
    "movaps [rsp+96], xmm12", "movaps [rsp+112], xmm13", "movaps [rsp+128], xmm14", "movaps [rsp+144], xmm15",
    "mov rbx, rsp", "sub rsp, 128", "and rsp, -64",
    // (eight arguments for everybody: who takes fewer doesn't see the rest)
    "mov [rsp], ecx", "mov [rsp+4], edx", "mov [rsp+8], r8d", "mov [rsp+12], r9d",
    "mov esi, [rbp+48]", "mov [rsp+16], esi", "mov esi, [rbp+56]", "mov [rsp+20], esi", "mov esi, [rbp+64]", "mov [rsp+24], esi", "mov esi, [rbp+72]", "mov [rsp+28], esi",
    // (however many it takes off the stack itself, it comes back between here and 32 further on: so the way home is found at the next 64 before that)
    "mov [rsp+56], rbx",
    "mov esi, [rip + bh_pad_at]", "mov [rsp-4], esi", "mov [rsp-8], eax",
    // (the last error is in both blocks: a program looks at its own, also while we call it)
    "mov rsi, qword ptr gs:[0x2800]", "mov edi, dword ptr gs:[0x68]", "mov [rsi+0x34], edi", "wrfsbase rsi",
    "mov ebp, r11d", "mov ecx, r10d", "lea rsp, [rsp-8]",
    ".byte 0xff, 0x2d", ".long bh_ret_to - bh_far2", "bh_far2:",
    ".p2align 4", ".globl bh_pad64", "bh_pad64:",
    "mov esp, esp", "and rsp, -64",
    "mov r11, qword ptr fs:[0x1c00]", "mov r10, qword ptr fs:[0x1c08]", "mov r8d, dword ptr fs:[0x34]", "wrfsbase r11", "rdgsbase r9", "cmp r9, r10", "je bh_gs2", "wrgsbase r10", "bh_gs2:", "cld",
    "mov [r10+0x68], r8d", "mov rsp, [rsp+56]",
    "movaps xmm6, [rsp]", "movaps xmm7, [rsp+16]", "movaps xmm8, [rsp+32]", "movaps xmm9, [rsp+48]", "movaps xmm10, [rsp+64]", "movaps xmm11, [rsp+80]",
    "movaps xmm12, [rsp+96]", "movaps xmm13, [rsp+112]", "movaps xmm14, [rsp+128]", "movaps xmm15, [rsp+144]",
    "add rsp, 168", "pop r15", "pop r14", "pop r13", "pop r12", "pop rdi", "pop rsi", "pop rbx", "pop rbp", "movsxd rax, eax", "ret",
    ".globl bh_low_end", "bh_low_end:",
    // Into the program with every register as it's said (see Full).
    ".globl bh_full", "bh_full:",
    "mov rax, [rdi+40]", "test rax, rax", "je bh_no_fx", "fxrstor [rax]", "bh_no_fx:",
    "mov r11, qword ptr gs:[0x2800]", "wrfsbase r11", "mov r8, rdi",
    "push 0x2b", "mov eax, [r8+36]", "push rax", "mov eax, [r8+32]", "push rax", "push 0x23", "mov eax, [r8+28]", "push rax",
    "mov edi, [r8]", "mov esi, [r8+4]", "mov ebp, [r8+8]", "mov ebx, [r8+12]", "mov edx, [r8+16]", "mov ecx, [r8+20]", "mov eax, [r8+24]", "iretq",
    // One of ours, called as it's written: each of the first four both as a number and as one with a point. (at, sixteen arguments, room for what it gives in xmm0)
    ".globl bh_ours", "bh_ours:",
    "push rbp", "mov rbp, rsp", "push rbx", "push r12", "mov rbx, rdx", "mov rax, rdi", "sub rsp, 128", "xor r10d, r10d",
    "bh_more:", "mov r11, [rsi+r10*8+32]", "mov [rsp+r10*8+32], r11", "inc r10d", "cmp r10d, 12", "jb bh_more",
    "mov rcx, [rsi]", "mov rdx, [rsi+8]", "mov r8, [rsi+16]", "mov r9, [rsi+24]", "movq xmm0, rcx", "movq xmm1, rdx", "movq xmm2, r8", "movq xmm3, r9",
    "call rax", "movq [rbx], xmm0", "lea rsp, [rbp-16]", "pop r12", "pop rbx", "pop rbp", "ret",
    // The processor stopped the program: first Linux' own fs again, without which nothing of ours works. (only Linux' block begins with its own address)
    ".globl bh_crash", "bh_crash:",
    "rdfsbase r10", "rdgsbase r11", "mov rax, r10", "cmp qword ptr fs:[0], rax", "je bh_own", "mov rax, qword ptr fs:[0x1c08]", "wrgsbase rax", "mov rax, qword ptr fs:[0x1c00]", "wrfsbase rax", "bh_own:",
    // (back where it was when it only looked at the time: then both lead again where they did)
    "push rbx", "push r12", "sub rsp, 8", "mov rbx, r10", "mov r12, r11", "call {crashed}", "test al, al", "je 2f", "wrfsbase rbx", "wrgsbase r12",
    "2:", "add rsp, 8", "pop r12", "pop rbx", "ret",
    // A thread is to stop (halt.rs): the same, and afterwards both lead again where they did.
    ".globl bh_halt", "bh_halt:",
    "push rbx", "push r12", "sub rsp, 8", "rdfsbase rbx", "rdgsbase r12", "cmp qword ptr fs:[0], rbx", "je 2f", "mov rax, qword ptr fs:[0x1c08]", "wrgsbase rax", "mov rax, qword ptr fs:[0x1c00]", "wrfsbase rax",
    "2:", "call {halted}", "wrfsbase rbx", "wrgsbase r12", "add rsp, 8", "pop r12", "pop rbx", "ret",
    crashed = sym seh::crashed, halted = sym crate::halt::halted,
);
extern "C" {
    fn bh_low(); fn bh_in(); fn bh_in_to(); fn bh_pad(); fn bh_pad_to(); fn bh_ret(); fn bh_go_to(); fn bh_ret_to(); fn bh_pad_at(); fn bh_asked(); fn bh_in64(); fn bh_with(); fn bh_call(); fn bh_back(); fn bh_pad64(); fn bh_low_end();
    fn bh_full(f: *const Full) -> !;
    fn bh_ours(at: usize, args: *const u64, x: *mut u64) -> u64;
    fn bh_crash();
    fn bh_halt();
}
/// Every register of a program: where it goes on. `fx`: the old and new math registers as the processor keeps them, or nothing.
#[repr(C)]
pub struct Full { pub edi: u32, pub esi: u32, pub ebp: u32, pub ebx: u32, pub edx: u32, pub ecx: u32, pub eax: u32, pub eip: u32, pub flags: u32, pub esp: u32, pub fx: usize }
pub unsafe fn full(f: &Full) -> ! { bh_full(f) }
pub fn crash_entry() -> usize { bh_crash as *const () as usize }
/// Where the program's calls come in.
pub fn way_in() -> u32 { low(bh_in) as u32 }
pub fn halt_entry() -> usize { bh_halt as *const () as usize }
/// One more thread (or one fewer) is to stand.
pub fn asked(by: i32) { if on() { unsafe { (*(low(bh_asked) as *const std::sync::atomic::AtomicI32)).fetch_add(by, SeqCst); } } }
/// On the way from the program to us or back.
pub fn between(ip: usize) -> bool { let c = CODE.load(Relaxed); c != 0 && ip >= c && ip < c + FIRST + 2 * PIECES + QUICK }

// ---- the room below 4 GB for code: the above, then a piece for each function of ours, one for each of the program's, and the short ways
const PIECES: usize = 1 << 20;
const FIRST: usize = 65536;
/// and the short ways (quick.rs), which are longer
const QUICK: usize = 4 << 20;
static CODE: AtomicUsize = AtomicUsize::new(0);
/// Where that is, and how long.
pub fn low_code() -> Option<(usize, usize)> { let p = CODE.load(Relaxed); (p != 0).then_some((p, FIRST + 2 * PIECES + QUICK)) }
fn low(f: unsafe extern "C" fn()) -> usize { CODE.load(Relaxed) + (f as *const () as usize - bh_low as *const () as usize) }

fn code() {
    unsafe {
        let n = FIRST + 2 * PIECES + QUICK;
        let p = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0);
        if p == libc::MAP_FAILED || p as usize + n > 1 << 32 { cant("there's no room for it below 4 GB") }
        let p = p as usize;
        CODE.store(p, SeqCst);
        std::ptr::copy_nonoverlapping(bh_low as *const u8, p as *mut u8, bh_low_end as *const () as usize - bh_low as *const () as usize);
        let set = |at: unsafe extern "C" fn(), v: usize| (low(at) as *mut u32).write_unaligned(v as u32);
        set(bh_in_to, low(bh_in64));
        set(bh_pad_to, low(bh_pad64));
        set(bh_ret_to, low(bh_ret));
        set(bh_pad_at, low(bh_pad));
        (low(bh_go_to) as *mut usize).write_unaligned(go as *const () as usize);
    }
}
fn cant(why: &str) -> ! { eprintln!("This 32 bit program can't run here: {why}"); std::process::exit(126) }

/// The program's function as one that the rest of our code can call like any other. The same one each time.
pub fn back(f: usize) -> usize {
    // (small numbers mean something else, and one that's high is ours)
    if !on() || f < 65536 || f >> 32 != 0 { return f }
    static ALL: Mutex<Option<HashMap<u32, usize>>> = Mutex::new(None);
    let mut all = ALL.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(a) = all.get(&(f as u32)) { return *a }
    let at = CODE.load(Relaxed) + FIRST + PIECES + all.len() * 16;
    if (all.len() + 1) * 16 > PIECES { cant("it has more functions for us to call than we have room for") }
    unsafe { piece(at, 0xb8, f as u32, low(bh_back)); }
    all.insert(f as u32, at);
    at
}
/// And the program's own one again, when it's given back.
pub fn front(v: u64) -> u64 { let a = (CODE.load(Relaxed) + FIRST + PIECES) as u64; if v >= a && v < a + PIECES as u64 { unsafe { ((v + 1) as *const u32).read_unaligned() as u64 } } else { v } }
/// Whether an address is one that `back` gave.
pub fn is_back(p: usize) -> bool { let a = CODE.load(Relaxed) + FIRST + PIECES; on() && p >= a && p < a + PIECES }
/// One instruction with a number (mov eax or push), then on to `to`.
unsafe fn piece(at: usize, op: u8, n: u32, to: usize) {
    let p = at as *mut u8;
    *p = op;
    (p.add(1) as *mut u32).write_unaligned(n);
    *p.add(5) = 0xe9;
    (p.add(6) as *mut u32).write_unaligned((to as u32).wrapping_sub(at as u32 + 10));
}

/// A function of the program's, with up to four arguments. Ones of 1 to 3 may take fewer: the rest isn't looked at.
pub unsafe fn call(f: u32, a: [u32; 4]) -> u32 { let c: extern "win64" fn(u32, u32, u32, u32, u32) -> u32 = std::mem::transmute(low(bh_call)); c(f, a[0], a[1], a[2], a[3]) }
/// One that's a piece of another function (its ebp is that one's), or that belongs to an object (in ecx).
pub unsafe fn call_with(f: u32, ebp: u32, ecx: u32, a: [u32; 2]) -> u32 { let c: extern "win64" fn(u32, u32, u32, u32, u32) -> u32 = std::mem::transmute(low(bh_with)); c(f, ebp, ecx, a[0], a[1]) }

// ---- what one of ours takes and gives, from how it's written down
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// 4 bytes, or fewer
    Four,
    /// an address or a size: 4 bytes here, 8 there
    Long,
    /// the same, where -1 stays -1
    Signed,
    Eight,
    /// a function of the program's
    Back,
    /// where an address or a size goes: ours writes 8 bytes, so it gets a place of its own and 4 are passed on
    Out,
    /// we can't tell: such a function needs its own 32 bit version
    Unknown,
}
fn kind(name: &str, size: usize) -> Kind {
    let n = name.trim();
    let handle = |n: &str| n == "Handle" || n == "isize" || (size == 8 && n.starts_with('H'));
    if n == "Back" || n == "Compare" || n.contains("extern") && n.contains("fn") && !n.starts_with('*') { return Kind::Back }
    if let Some(to) = n.strip_prefix('*') {
        let (to, out) = match to.trim_start().strip_prefix("mut ") { Some(t) => (t.trim(), true), None => (to.trim_start().trim_start_matches("const ").trim(), false) };
        let long = to.starts_with('*') || matches!(to, "usize" | "Back") || handle(to);
        return if !long { Kind::Long } else if out { Kind::Out } else { Kind::Unknown };
    }
    match n {
        "usize" | "Text" | "Args" => Kind::Long,
        "u64" | "i64" | "f64" => Kind::Eight,
        _ if handle(n) => Kind::Signed,
        _ if size <= 4 => Kind::Four,
        _ => Kind::Unknown,
    }
}
/// What's an address of an address all the same, although it isn't written so: which argument.
const OUT: &[(&str, usize)] = &[("strtol", 1), ("strtoul", 1), ("strtoll", 1), ("strtoull", 1), ("_strtoi64", 1), ("_strtoui64", 1), ("strtod", 1), ("strtok_s", 2)];

/// One of ours with up to sixteen arguments, as 64 bit programs call it.
pub unsafe fn ours(f: usize, a: *const u64, x: *mut u64) -> u64 { bh_ours(f, a, x) }

pub type Raw = unsafe fn(&mut Regs);
#[derive(Clone)]
enum Way {
    /// one of ours as it is. `own_stack`: it takes its arguments off the stack (every Windows function does, the C library's don't)
    Same { sig: Sig, takes: Vec<Kind>, own_stack: bool },
    /// one of ours with a struct that's another size here: which argument, and how it's made
    Shaped { sig: Sig, takes: Vec<Kind>, at: usize, shape: &'static user::Shape },
    /// one that needs the registers, and how many bytes it takes off the stack
    Raw(Raw, u32),
    /// one of many that one function does, with what that needs to know which
    With(unsafe fn(&mut Regs, usize), usize, u32),
    /// a window procedure of ours that the program has
    Proc(usize),
    /// no function but something to read
    Data(usize),
    Missing(String),
}
struct Stub { name: String, way: Way }

/// A name without what compilers put around it: _Name@12 is Name.
pub fn undecorated(n: &str) -> &str {
    if n.starts_with('?') { return n }
    let Some((a, b)) = n.rsplit_once('@') else { return n };
    if !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()) { a.strip_prefix(['_', '@']).unwrap_or(a) } else { n }
}

fn same(name: &str, sig: Option<Sig>, own_stack: bool) -> Option<Way> {
    let sig = sig?;
    let takes: Vec<Kind> = sig.takes.iter().enumerate().map(|(i, t)| if OUT.contains(&(name, i)) { Kind::Out } else { kind(t.0, t.1) }).collect();
    let gives = sig.gives.first().map(|g| kind(g.0, g.1));
    if takes.contains(&Kind::Unknown) || takes.len() > 16 || gives == Some(Kind::Unknown) && !sig.gives[0].0.starts_with('*') { return None }
    Some(Way::Same { sig, takes, own_stack })
}

/// What a name is in a 32 bit program: its own version first, then the one everybody has. Nothing here needs such a program to be running.
fn way(name: &str) -> Option<Way> {
    let name = crt::also(undecorated(name));
    if let Some((f, n)) = k32::raw(name).or_else(|| seh::raw(name)).or_else(|| cpp::raw(name)).or_else(|| crt::raw(name)).or_else(|| user::raw(name)) { return Some(Way::Raw(f, n)) }
    if crt::DATA.contains(&name) { return Some(Way::Data(0)) }
    same(name, k32::sig(name), true)
        .or_else(|| same(name, crt::sig(name), false))
        .or_else(|| if k32::NOT_SAME.contains(&name) || k32::NOT_YET.contains(&name) { None } else { same(name, crate::k32::sig(name).or_else(|| crate::file::sig(name)).or_else(|| crate::sync::sig(name)).or_else(|| crate::more::sig(name)).or_else(|| crate::ole::sig(name)).or_else(|| crate::system::sig(name)).or_else(|| crate::later::sig(name)).or_else(|| crate::access::sig(name)).or_else(|| crate::registry::sig(name)).or_else(|| crate::net::sig(name)).or_else(|| crate::last::sig(name)), true) })
        // (the C library's own ones have a name with _ first, and leave their arguments on the stack)
        .or_else(|| same(name, crate::console::sig(name), !name.starts_with('_')))
        // (windows, menus and drawing: user.rs knows whose structs differ)
        .or_else(|| user::way(name))
        // (COM, sound and controllers look at how wide the program is themselves, apart from the ones they name)
        .or_else(|| if crate::com::ONLY_64.contains(&name) { None } else { same(name, crate::com::sig(name).or_else(|| crate::sound::sig(name)).or_else(|| crate::pad::sig(name)), !crate::com::CALLER_CLEANS.contains(&name)) })
        .or_else(|| same(name, crate::secure::sig(name).or_else(|| crate::msi::api::sig(name)), true))
        .or_else(|| if k32::NOT_YET.contains(&name) { None } else { same(name, crate::modern::sig(name), true).or_else(|| same(name, crate::modern::c::sig(name), false)) })
        .or_else(|| if k32::NOT_SAME.contains(&name) { None } else { same(name, crate::halt::sig(name), true) })
        .or_else(|| same(name, crate::crt::sig(name), false))
        .or_else(|| same(name, crate::games::sig(name).or_else(|| crate::devices::sig(name)), !crate::games::CALLER_CLEANS.contains(&name)))
        .or_else(|| if k32::NOT_SAME.contains(&name) || k32::NOT_YET.contains(&name) { None } else { same(name, crate::fds::sig(name).or_else(|| crate::crt_more::sig(name)), false) })
        // (games' pictures: Vulkan's structures are written over by lists of their own)
        .or_else(|| crate::vulkan::narrowed(name).or_else(|| crate::opengl::narrowed(name)).map(|(what, n)| Way::With(crate::vulkan::small::go, what, n)))
        .or_else(|| same(name, crate::opengl::sig(name).or_else(|| crate::screens::sig(name)).or_else(|| crate::d3d10::sig(name)), true))
}

/// Old programs often ask by number.
pub fn by_number(dll: &str, n: u16) -> Option<&'static str> {
    let list: &[(u16, &str)] = match dll {
        "comctl32" => &[(6, "CreateStatusWindowA"), (17, "InitCommonControls"), (380, "LoadIconMetric"), (381, "LoadIconWithScaleDown"), (410, "SetWindowSubclass"), (411, "GetWindowSubclass"), (412, "RemoveWindowSubclass"), (413, "DefSubclassProc"), (345, "TaskDialogIndirect")],
        // (the old one has the same numbers for the same ones)
        "ws2_32" | "wsock32" => &[(1, "accept"), (2, "bind"), (3, "closesocket"), (4, "connect"), (5, "getpeername"), (6, "getsockname"), (7, "getsockopt"), (8, "htonl"), (9, "htons"), (10, "ioctlsocket"), (11, "inet_addr"), (12, "inet_ntoa"), (13, "listen"), (14, "ntohl"), (15, "ntohs"), (16, "recv"), (17, "recvfrom"), (18, "select"), (19, "send"), (20, "sendto"), (21, "setsockopt"), (22, "shutdown"), (23, "socket"), (51, "gethostbyaddr"), (52, "gethostbyname"), (53, "getprotobyname"), (54, "getprotobynumber"), (55, "getservbyname"), (56, "getservbyport"), (57, "gethostname"), (103, "WSAAsyncGetHostByName"), (108, "WSACancelAsyncRequest"), (111, "WSAGetLastError"), (112, "WSASetLastError"), (115, "WSAStartup"), (116, "WSACleanup"), (151, "__WSAFDIsSet")],
        // (the order of the names on Microsoft's own list, which every number of a function that real installers' .dlls must ask for fits; the last three by what those use them for)
        "msi" => &[(7, "MsiCloseAllHandles"), (8, "MsiCloseHandle"), (16, "MsiConfigureProductW"), (17, "MsiCreateRecord"), (26, "MsiDatabaseGetPrimaryKeysW"), (31, "MsiDatabaseOpenViewA"), (32, "MsiDatabaseOpenViewW"), (33, "MsiDoActionA"), (34, "MsiDoActionW"), (44, "MsiEnumProductsA"), (45, "MsiEnumProductsW"), (46, "MsiEvaluateConditionA"), (47, "MsiEvaluateConditionW"), (49, "MsiGetActiveDatabase"), (50, "MsiGetComponentStateA"), (51, "MsiGetComponentStateW"), (57, "MsiGetFeatureStateA"), (58, "MsiGetFeatureStateW"), (63, "MsiGetLanguage"), (64, "MsiGetMode"), (67, "MsiGetProductInfoA"), (70, "MsiGetProductInfoW"), (73, "MsiGetPropertyA"), (74, "MsiGetPropertyW"), (79, "MsiGetTargetPathA"), (80, "MsiGetTargetPathW"), (87, "MsiInstallProductA"), (88, "MsiInstallProductW"), (90, "MsiLocateComponentW"), (91, "MsiOpenDatabaseA"), (92, "MsiOpenDatabaseW"), (103, "MsiProcessMessage"), (111, "MsiQueryFeatureStateW"), (112, "MsiQueryProductStateA"), (113, "MsiQueryProductStateW"), (114, "MsiRecordDataSize"), (115, "MsiRecordGetFieldCount"), (116, "MsiRecordGetInteger"), (117, "MsiRecordGetStringA"), (118, "MsiRecordGetStringW"), (119, "MsiRecordIsNull"), (120, "MsiRecordReadStream"), (121, "MsiRecordSetInteger"), (124, "MsiRecordSetStringA"), (125, "MsiRecordSetStringW"), (134, "MsiSetComponentStateA"), (135, "MsiSetComponentStateW"), (143, "MsiSetMode"), (144, "MsiSetPropertyA"), (145, "MsiSetPropertyW"), (146, "MsiSetTargetPathA"), (147, "MsiSetTargetPathW"), (158, "MsiViewClose"), (159, "MsiViewExecute"), (160, "MsiViewFetch"), (163, "MsiViewModify"), (166, "MsiViewGetColumnInfo"), (171, "MsiFormatRecordW")],
        _ => &[],
    };
    list.iter().find(|x| x.0 == n).map(|x| x.1).or_else(|| crate::com::numbered(dll, n))
}
/// Memory a 32 bit program can reach. (what was taken before it began and given back since may be handed out again, and that's above 4 GB: it's put aside)
pub fn malloc(n: usize) -> usize { loop { let p = unsafe { libc::malloc(n) } as usize; if !on() || p >> 32 == 0 { return p } } }
/// The functions of an object of ours (com.rs) as a 32 bit program calls them: a list of 4 byte addresses. `own_stack`: they take their arguments off it.
pub fn table(sigs: &[Sig], own_stack: bool) -> usize {
    let all: Vec<u32> = sigs.iter().map(|s| new_stub("an object of ours".into(), same("", Some(*s), own_stack).unwrap_or_else(|| Way::Missing(format!("an object's function that takes {:?}", s.takes)))) as u32).collect();
    let p = malloc(all.len() * 4);
    unsafe { std::ptr::copy_nonoverlapping(all.as_ptr(), p as *mut u32, all.len()); }
    p
}
pub fn has(dll: &str, a: &Asked) -> bool { match a { Asked::Name(n) => way(n).is_some(), Asked::Number(n) => by_number(dll, *n).is_some_and(|n| way(n).is_some()) } }

fn new_stub(name: String, way: Way) -> usize {
    static USED: AtomicUsize = AtomicUsize::new(0);
    let at = CODE.load(Relaxed) + FIRST + USED.fetch_add(1, SeqCst) * 16;
    if at + 16 > CODE.load(Relaxed) + FIRST + PIECES { cant("it asks for more than we have room for") }
    let s = malloc(size_of::<Stub>()) as *mut Stub;
    unsafe { s.write(Stub { name, way }); }
    let s = s as usize;
    if s >> 32 != 0 { cant("our own memory isn't where it should be") }
    unsafe { piece(at, 0x68, s as u32, low(bh_in)); }
    let around = quick::Around { ret_to: low(bh_ret_to), backs: CODE.load(Relaxed) + FIRST + PIECES, backs_len: PIECES as u32, slow: looked_at as *const () as usize, asked: low(bh_asked), door: crate::halt::quick_door as *const () as usize };
    unsafe { quick::way(&*(s as *const Stub), at, CODE.load(Relaxed) + FIRST + 2 * PIECES, QUICK, &around) }.unwrap_or(at)
}
/// An address that a short way can't just hand on.
unsafe extern "win64" fn looked_at(v: u64, s: *const Stub) -> u32 { address(&*s, v) }
/// An address for the program. One it couldn't reach would be a wrong one: better to say so.
unsafe fn address(s: &Stub, v: u64) -> u32 { if v >> 32 != 0 && v as i64 != v as i32 as i64 && crt::TEXTS.contains(&s.name.as_str()) { crt::low_text(v as usize) } else { address_of(&s.name, v) } }
/// `who`: the function or the struct it's from.
pub fn address_of(who: &str, v: u64) -> u32 {
    let v = front(v);
    if v >> 32 == 0 || v as i64 == v as i32 as i64 { v as u32 } else {
        eprintln!("our own {who} gave a 32 bit program an address above 4 GB ({v:#x})");
        run::end(121)
    }
}
/// The address a 32 bit program gets for a function of ours.
pub fn stub(name: &str) -> Option<usize> {
    static ALL: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
    if let Some(a) = ALL.lock().unwrap().get_or_insert_with(HashMap::new).get(name) { return Some(*a) }
    let a = match way(name)? { Way::Data(_) => crt::data(undecorated(name))?, w => new_stub(name.into(), w) };
    ALL.lock().unwrap().get_or_insert_with(HashMap::new).insert(name.into(), a);
    Some(a)
}
pub fn not_here(dll: &str, name: &str) -> usize { let what = format!("{name} ({dll})"); new_stub(what.clone(), Way::Missing(what)) }

/// Every call of the program's comes here. Gives how many bytes to take off its stack.
unsafe extern "C" fn go(r: *mut Regs) -> u32 {
    let r = &mut *r;
    let s = &*(r.what as usize as *const Stub);
    // (programs look at the last error in their own block too)
    let t = teb() as *mut u32;
    run::teb_u32(0x68, Some(*t.add(0x34 / 4)));
    if crate::trace::on() { eprintln!("{} ({:x} {:x} {:x} {:x})", s.name, r.arg(0), r.arg(1), r.arg(2), r.arg(3)); }
    let pop = match &s.way {
        Way::Raw(f, n) => { f(r); *n }
        Way::With(f, what, n) => { f(r, *what); *n }
        Way::Same { sig, takes, own_stack } => { let n = pass_on(r, s, sig, takes, None); if *own_stack { n } else { 0 } }
        Way::Shaped { sig, takes, at, shape } => pass_on(r, s, sig, takes, Some((*at, shape))),
        Way::Proc(p) => { user::called(r, *p); 16 }
        Way::Missing(w) => run::asked_for(w),
        Way::Data(_) => 0,
    };
    // (who's always calling us is hardly ever found in its own code: here it holds nothing of ours any more)
    crate::halt::door();
    *t.add(0x34 / 4) = last_error();
    pop
}
unsafe fn pass_on(r: &mut Regs, s: &Stub, sig: &Sig, takes: &[Kind], shaped: Option<(usize, &'static user::Shape)>) -> u32 {
    let (from, mut at) = (r.args(), 0);
    let mut a = [0u64; 16];
    let (mut out, mut outs) = ([(0u64, 0u32); 16], 0);
    for (i, k) in takes.iter().enumerate() {
        let v = *from.add(at);
        at += 1;
        a[i] = match k {
            Kind::Signed => v as i32 as i64 as u64,
            Kind::Eight => { at += 1; v as u64 | (*from.add(at - 1) as u64) << 32 }
            Kind::Back => back(v as usize) as u64,
            Kind::Out if v != 0 => { out[outs] = ((v as usize as *const u32).read_unaligned() as u64, v); outs += 1; &raw mut out[outs - 1].0 as u64 }
            _ => v as u64,
        };
    }
    let mut x = 0;
    let held = shaped.filter(|x| a[x.0] > 65535).map(|(i, shape)| { let h = user::Held::long(a[i] as usize, shape, 1); a[i] = h.at as u64; h });
    let v = bh_ours(sig.at, a.as_ptr(), &mut x);
    drop(held);
    for (v, to) in &out[..outs] { (*to as usize as *mut u32).write_unaligned(front(*v) as u32); }
    if let Some((n, size)) = sig.gives.first() {
        match (*n, *size) {
            ("f64", _) => r.give_f(f64::from_bits(x)),
            ("f32", _) => r.give_f(f32::from_bits(x as u32) as f64),
            ("u64" | "i64", _) => r.give(v),
            (_, 1) => r.eax = v as u8 as u32,
            (_, 2) => r.eax = v as u16 as u32,
            (_, 4) => r.eax = v as u32,
            _ => r.eax = address(s, v),
        }
    }
    at as u32 * 4
}

// ---- the beginning: memory, and each thread
/// A 32 bit program is made room for: from then on every piece of memory anybody asks Linux for is one it can reach, because there's none left above.
pub fn begin(file: &Path) {
    let Some(p) = std::fs::read(file).ok().and_then(|d| pe::Pe::read(d).ok()).filter(|p| p.old) else { return };
    // (a program that doesn't say it can use more gets 2 GB, as on Windows: some take a higher address for a number below 0)
    let top = if p.far { 0xfffe_0000 } else { 0x7fff_0000 };
    drop(p);
    // (telling the processor itself where a thread's block is: since 2012 Intel's can, AMD's since 2014, and Linux lets them since 5.9)
    if unsafe { libc::getauxval(26) } & 2 == 0 { cant("this PC's processor or its Linux is too old for how we do it (FSGSBASE)") }
    fill(top);
    let test = unsafe { libc::mmap(std::ptr::null_mut(), 4096, libc::PROT_READ, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
    if test == libc::MAP_FAILED || test as usize >= top { again() }
    unsafe {
        libc::munmap(test, 4096);
        // What the C library still has from before is above: one pile for all threads (a pile each would take 64 MB each), and what's left of it is used up.
        libc::mallopt(-8, 1);
        for n in [65536, 16384, 4096, 2048].into_iter().chain((24..=1032).rev().step_by(16)) { while libc::malloc(n) as usize >> 32 != 0 {} }
    }
    TOP.store(top, SeqCst);
    code();
    ON.store(true, SeqCst);
}
static TOP: AtomicUsize = AtomicUsize::new(0);
/// Where this program's memory ends.
pub fn top() -> usize { TOP.load(Relaxed) }

/// Takes every free place from `from` up, apart from a bit for the first thread's stack. It costs nothing: no memory is behind it.
fn fill(from: usize) {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let mut at = from;
    for l in maps.lines() {
        let Some((a, b)) = l.split(' ').next().and_then(|r| r.split_once('-')).and_then(|(a, b)| Some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?))) else { continue };
        if b <= at { continue }
        let stack = l.ends_with("[stack]");
        let end = if stack { a.saturating_sub(0x18_0000) } else { a };
        if end > at { unsafe { libc::mmap(at as _, end - at, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_FIXED_NOREPLACE, -1, 0); } }
        if stack { break }
        at = at.max(b);
    }
}
/// With a stack that has no end Linux looks for room from the bottom up, and never below 4 GB: then once more, with one that has.
fn again() -> ! {
    if std::env::var_os("BRACKHORN_AGAIN").is_none() {
        unsafe {
            let mut l: libc::rlimit = std::mem::zeroed();
            libc::getrlimit(libc::RLIMIT_STACK, &mut l);
            l.rlim_cur = 8 << 20;
            libc::setrlimit(libc::RLIMIT_STACK, &l);
        }
        let _ = std::process::Command::new("/proc/self/exe").args(std::env::args_os().skip(1)).env("BRACKHORN_AGAIN", "1").exec();
    }
    cant("Linux gives no memory below 4 GB")
}

/// What such a program finds differently around it.
pub fn surroundings() {
    if !on() { return }
    let _ = std::fs::create_dir_all(crate::path::real("C:\\Windows\\SysWOW64"));
    for (k, v) in [("PROCESSOR_ARCHITECTURE", "x86"), ("PROCESSOR_ARCHITEW6432", "AMD64"), ("ProgramFiles", "C:\\Program Files (x86)"), ("ProgramW6432", "C:\\Program Files"), ("CommonProgramFiles", "C:\\Program Files (x86)\\Common Files"), ("CommonProgramW6432", "C:\\Program Files\\Common Files")] { crate::k32::env_set(k, Some(v.into())); }
}

fn room(n: usize) -> usize {
    let p = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
    if p == libc::MAP_FAILED || p as usize >> 32 != 0 { cant("there's no memory left below 4 GB") }
    p as usize
}
unsafe fn set<T>(at: usize, v: T) { (at as *mut T).write_unaligned(v) }
pub fn peb() -> usize { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| room(4096)) }

/// This thread's 32 bit block.
pub fn teb() -> usize { let v: usize; unsafe { asm!("mov {0}, gs:[0x2800]", out(reg) v, options(nostack, readonly)); } v }

/// A 32 bit program's thread has a block of each kind: fs points at this one while the program's own code runs, and at Linux' while ours does.
pub unsafe fn make_teb(teb64: usize, low: usize, high: usize) {
    let t = room(0x2000);
    let (fs, cw): (usize, u16);
    set(t, u32::MAX);
    set(t + 0x04, high as u32);
    set(t + 0x08, low as u32);
    set(t + 0x18, t as u32);
    set(t + 0x20, std::process::id());
    set(t + 0x24, libc::syscall(libc::SYS_gettid) as u32);
    set(t + 0x2c, room(4096) as u32);
    set(t + 0x30, peb() as u32);
    set(t + TEB64, teb64);
    set(teb64 + TEB32, t);
    // 32 bit code uses ds and es, which 64 bit code leaves empty; fs and gs need something in them too, and lose where they point when they get it.
    asm!("mov ds, {s:e}", "mov es, {s:e}", "rdfsbase {f}", "mov fs, {s:e}", "wrfsbase {f}", "mov gs, {s:e}", "wrgsbase {g}", s = in(reg) 0x2bu32, f = out(reg) fs, g = in(reg) teb64, options(nostack));
    set(t + FS, fs);
    // (numbers with a point the way Windows starts a program: 53 bits)
    cw = 0x27f;
    asm!("fldcw [{}]", in(reg) &cw, options(nostack));
    // A signal that comes while the program's code runs would find the wrong fs: they all go to the first thread, which only waits. What a thread does wrong itself can't wait.
    let mut m: libc::sigset_t = std::mem::zeroed();
    libc::sigfillset(&mut m);
    for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGTRAP, libc::SIGABRT, libc::SIGSYS] { libc::sigdelset(&mut m, s); }
    crate::halt::let_in(&mut m);
    libc::pthread_sigmask(libc::SIG_SETMASK, &m, std::ptr::null_mut());
}
/// A thread that ended gives its blocks back: there are only 2 GB for everything.
pub unsafe fn thread_over() {
    if !on() { return }
    let (t, t64) = (teb(), run::teb());
    let all = *((t64 + 0x58) as *const usize);
    for i in 0..512 { libc::free(*(all as *const usize).add(i) as _); }
    libc::munmap(*((t + 0x2c) as *const u32) as usize as _, 4096);
    libc::munmap(all as _, 4096);
    libc::munmap(t as _, 0x2000);
    libc::munmap(t64 as _, 0x3000);
}
/// What a module keeps per thread is found from the 32 bit block too.
pub unsafe fn thread_room(n: usize, p: usize) { if on() { *(*((teb() + 0x2c) as *const u32) as usize as *mut u32).add(n) = p as u32; } }

/// The process' own block.
pub unsafe fn process(base: usize) {
    if !on() { return }
    let p = peb();
    set(p + 0x08, base as u32);
    set(p + 0x10, run::parameters(true) as u32);
    set(p + 0x18, crate::k32::HEAP as u32);
    set(p + 0x64, std::thread::available_parallelism().map_or(1, |n| n.get()).min(32) as u32);
    set(p + 0xa4, 10u32);
    set(p + 0xa8, 0u32);
    set(p + 0xac, 22631u16);
    set(p + 0xb0, 2u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_function_takes_is_read_from_how_its_written() {
        for (n, size, k) in [("u32", 4, Kind::Four), ("u8", 1, Kind::Four), ("usize", 8, Kind::Long), ("Handle", 8, Kind::Signed), ("*mut u32", 8, Kind::Long), ("*mut usize", 8, Kind::Out), ("*mut Handle", 8, Kind::Out), ("*mut *mut u16", 8, Kind::Out), ("*const Handle", 8, Kind::Unknown), ("*const *const u8", 8, Kind::Unknown), ("i64", 8, Kind::Eight), ("f64", 8, Kind::Eight), ("Back", 8, Kind::Back), ("extern \"win64\" fn(usize) -> i32", 8, Kind::Back), ("Strange", 8, Kind::Unknown)] { assert_eq!(kind(n, size), k, "{n}"); }
        assert_eq!((undecorated("_Sleep@4"), undecorated("Sleep"), undecorated("??2@YAPAXI@Z"), undecorated("@fast@8")), ("Sleep", "Sleep", "??2@YAPAXI@Z", "fast"));
    }

    #[test]
    fn everything_has_a_way_or_is_said_to_have_none() {
        for n in ["CreateFileW", "CreateThread", "WaitForMultipleObjects", "printf", "qsort", "_initterm", "strtol", "_iob", "EnterCriticalSection", "RaiseException", "_CxxThrowException", "sin", "SetFilePointerEx", "_ExitProcess@4"] { assert!(way(n).is_some(), "{n}"); }
        assert!(way("NoSuchThing").is_none() && way("RtlUnwindEx").is_none());
        // every one of the two files below that says it's different has its own version, so nobody gets the 64 bit one by mistake
        for n in k32::NOT_SAME { assert!(way(n).is_some(), "{n}"); }
    }
}
