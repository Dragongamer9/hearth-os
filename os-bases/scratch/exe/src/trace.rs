//! For who looks for what goes wrong: with BRACKHORN_EXE_TRACE every function of ours a (64 bit) program calls is written down with what it's given.
//! With BRACKHORN_EXE_TRACE=count they're only counted, and said when it ends: how often each was called, the most first.
//! With BRACKHORN_EXE_TRACE=only:wgl,Swap just those whose names begin so are written down.
//! With BRACKHORN_EXE_TRACE=map nothing is written down: when it ends, /tmp/perf-NUMBER.map says what's where in its .dlls, for Linux' `perf`.

use std::{arch::global_asm, collections::HashMap, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex, OnceLock}};

use crate::win::*;

#[repr(C)]
struct Entry { to: usize, name: String, times: AtomicU64 }
static ENTRIES: Mutex<Vec<&'static Entry>> = Mutex::new(Vec::new());
fn counting() -> bool { static C: OnceLock<bool> = OnceLock::new(); *C.get_or_init(|| std::env::var_os("BRACKHORN_EXE_TRACE").is_some_and(|v| v == "count")) }
/// When the program ends: what was called most.
pub fn counted() {
    if std::env::var_os("BRACKHORN_EXE_TRACE").is_some_and(|v| v == "map") {
        let mut all = crate::pe::where_all();
        if let Some((p, n)) = crate::old::low_code() { all.extend([(p, "[ours] in 32 bit".to_string()), (p + n, "[nothing] ".into())]); all.sort(); }
        let t: String = all.windows(2).map(|w| format!("{:x} {:x} {}\n", w[0].0, w[1].0 - w[0].0, w[0].1)).collect();
        let _ = std::fs::write(format!("/tmp/perf-{}.map", std::process::id()), t);
    }
    if !on() || !counting() { return }
    let Ok(e) = ENTRIES.try_lock() else { return };
    let mut e: Vec<(u64, &str)> = e.iter().map(|e| (e.times.load(Relaxed), e.name.as_str())).filter(|e| e.0 > 0).collect();
    e.sort_by(|a, b| b.cmp(a));
    eprintln!("COUNTED {} calls of {} functions: {}", e.iter().map(|e| e.0).sum::<u64>(), e.len(), e.iter().take(60).map(|e| format!("{} {}", e.1, e.0)).collect::<Vec<_>>().join(", "));
}

global_asm!(
    // (r10 has the entry; what the function is given stays where it is)
    ".globl brackhorn_trace", "brackhorn_trace:", "push r10", "sub rsp, 112", "mov [rsp+32], rcx", "mov [rsp+40], rdx", "mov [rsp+48], r8", "mov [rsp+56], r9",
    "movq [rsp+64], xmm0", "movq [rsp+72], xmm1", "movq [rsp+80], xmm2", "movq [rsp+88], xmm3",
    "mov rcx, r10", "lea rdx, [rsp+32]", "call {say}",
    "movq xmm0, [rsp+64]", "movq xmm1, [rsp+72]", "movq xmm2, [rsp+80]", "movq xmm3, [rsp+88]",
    "mov rcx, [rsp+32]", "mov rdx, [rsp+40]", "mov r8, [rsp+48]", "mov r9, [rsp+56]", "add rsp, 112", "pop r10", "jmp qword ptr [r10]",
    say = sym say,
);
extern "C" { fn brackhorn_trace(); }

/// A text, when it looks like one and is there to read.
fn text(p: usize) -> String {
    if p < 65536 { return String::new() }
    let mut b = [0u8; 48];
    let (to, from) = (libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: 48 }, libc::iovec { iov_base: p as _, iov_len: 48 });
    if unsafe { libc::process_vm_readv(libc::getpid(), &to, 1, &from, 1, 0) } < 48 { return String::new() }
    let wide = b[0] >= 32 && b[1] == 0 && b[2] >= 32;
    let t: Vec<u8> = b.iter().step_by(1 + wide as usize).copied().take_while(|c| *c != 0).collect();
    if t.is_empty() || t.iter().any(|c| *c < 9 || *c > 126) { String::new() } else { format!("{:?}", String::from_utf8_lossy(&t)) }
}
unsafe extern "win64" fn say(e: *const Entry, a: *const [usize; 4]) {
    if counting() { (*e).times.fetch_add(1, Relaxed); return }
    let was = last_error();
    let a = *a;
    if (*e).name.starts_with("gl") { if let Some(w) = crate::opengl::went_wrong() { eprintln!("  ^ that, or one just before it, was wrong: {w:#x}"); } }
    let t = format!("{:x} {}({})\n", crate::sync::me(), (*e).name, a.map(|v| format!("{v:x}{}", text(v))).join(", "));
    libc::write(2, t.as_ptr() as _, t.len());
    set_error(was);
}

pub fn on() -> bool { static ON: OnceLock<bool> = OnceLock::new(); *ON.get_or_init(|| std::env::var_os("BRACKHORN_EXE_TRACE").is_some_and(|v| v != "map")) }
/// The same function, written down each time. What isn't a function (the library's own words) stays as it is.
pub fn with(name: &str, at: usize) -> usize {
    static ONLY: OnceLock<Option<Vec<String>>> = OnceLock::new();
    let only = ONLY.get_or_init(|| std::env::var("BRACKHORN_EXE_TRACE").ok().and_then(|v| Some(v.strip_prefix("only:")?.split(',').map(String::from).collect())));
    if only.as_ref().is_some_and(|o| !o.iter().any(|o| name.starts_with(o.as_str()))) { return at }
    static CODE: OnceLock<Vec<(usize, usize)>> = OnceLock::new();
    let code = CODE.get_or_init(|| std::fs::read_to_string("/proc/self/maps").unwrap_or_default().lines().filter(|l| l.contains("r-xp")).filter_map(|l| { let (a, b) = l.split(' ').next()?.split_once('-')?; Some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?)) }).collect());
    if !code.iter().any(|c| at >= c.0 && at < c.1) { return at }
    static ALL: Mutex<Option<(HashMap<String, usize>, usize, usize)>> = Mutex::new(None);
    let mut all = ALL.lock().unwrap();
    let all = all.get_or_insert_with(|| (HashMap::new(), unsafe { libc::mmap(std::ptr::null_mut(), 1 << 20, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) as usize }, 0));
    if let Some(a) = all.0.get(name) { return *a }
    let p = all.1 + all.2;
    all.2 += 32;
    if all.2 > 1 << 20 { return at }
    // mov r10, entry; mov rax, brackhorn_trace; jmp rax
    let mut c = vec![0x49, 0xba];
    let e: &'static Entry = Box::leak(Box::new(Entry { to: at, name: name.into(), times: AtomicU64::new(0) }));
    ENTRIES.lock().unwrap().push(e);
    c.extend((e as *const Entry as u64).to_le_bytes());
    c.extend([0x48, 0xb8]);
    c.extend((brackhorn_trace as *const () as u64).to_le_bytes());
    c.extend([0xff, 0xe0]);
    unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), p as *mut u8, c.len()); }
    all.0.insert(name.into(), p);
    p
}
