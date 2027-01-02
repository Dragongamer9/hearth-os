//! Starting a program, its threads, and how it ends.

use std::{arch::{asm, global_asm}, path::{Path, PathBuf}, sync::{Mutex, OnceLock}};

use crate::{path, pe, unwind, win::*};

pub struct About { pub file: PathBuf, pub args: Vec<String>, pub line: String }
pub static ABOUT: OnceLock<About> = OnceLock::new();
pub fn about() -> &'static About { ABOUT.get().expect("a program is running") }

// Into the program, and out of it from anywhere deep inside (ExitThread): what Windows' calling convention says must stay is put back.
global_asm!(
    ".globl brackhorn_enter", "brackhorn_enter:",
    "push rbp", "push rbx", "push rsi", "push rdi", "push r12", "push r13", "push r14", "push r15",
    "sub rsp, 200",
    "movaps [rsp+32], xmm6", "movaps [rsp+48], xmm7", "movaps [rsp+64], xmm8", "movaps [rsp+80], xmm9", "movaps [rsp+96], xmm10",
    "movaps [rsp+112], xmm11", "movaps [rsp+128], xmm12", "movaps [rsp+144], xmm13", "movaps [rsp+160], xmm14", "movaps [rsp+176], xmm15",
    "mov [r8], rsp", "mov rax, rcx", "mov rcx, rdx", "call rax",
    "2:",
    "movaps xmm6, [rsp+32]", "movaps xmm7, [rsp+48]", "movaps xmm8, [rsp+64]", "movaps xmm9, [rsp+80]", "movaps xmm10, [rsp+96]",
    "movaps xmm11, [rsp+112]", "movaps xmm12, [rsp+128]", "movaps xmm13, [rsp+144]", "movaps xmm14, [rsp+160]", "movaps xmm15, [rsp+176]",
    "add rsp, 200",
    "pop r15", "pop r14", "pop r13", "pop r12", "pop rdi", "pop rsi", "pop rbx", "pop rbp", "ret",
    ".globl brackhorn_leave", "brackhorn_leave:", "mov rsp, rcx", "mov eax, edx", "jmp 2b",
);
extern "win64" {
    fn brackhorn_enter(what: usize, with: usize, way_out: *mut usize) -> u32;
    fn brackhorn_leave(way_out: usize, code: u32) -> !;
}

thread_local! { static OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// A word of this thread's block.
pub fn teb_u32(at: usize, set: Option<u32>) -> u32 {
    let mut v: u32;
    unsafe {
        if let Some(s) = set { asm!("mov gs:[{0}], {1:e}", in(reg) at, in(reg) s); return s }
        asm!("mov {0:e}, gs:[{1}]", out(reg) v, in(reg) at);
    }
    v
}
pub fn teb() -> usize { let v: usize; unsafe { asm!("mov {0}, gs:[0x30]", out(reg) v); } v }

fn room(n: usize) -> usize { unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) as usize } }
unsafe fn set<T>(at: usize, v: T) { (at as *mut T).write_unaligned(v) }

pub fn peb() -> usize {
    static P: OnceLock<usize> = OnceLock::new();
    *P.get_or_init(|| room(8192))
}

/// The block every thread has, as winternl.h and the debugger's own types show it: programs read some of it themselves.
unsafe fn make_teb() {
    let t = room(0x3000);
    let (mut low, mut high) = (0usize, 0usize);
    let mut a: libc::pthread_attr_t = std::mem::zeroed();
    if libc::pthread_getattr_np(libc::pthread_self(), &mut a) == 0 {
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        libc::pthread_attr_getstack(&a, &mut p, &mut n);
        (low, high) = (p as usize, p as usize + n);
        libc::pthread_attr_destroy(&mut a);
    }
    set(t + 0x08, high);
    set(t + 0x10, low);
    set(t + 0x30, t);
    set(t + 0x40, std::process::id() as u64);
    set(t + 0x48, libc::syscall(libc::SYS_gettid) as u64);
    set(t + 0x58, room(4096));
    set(t + 0x60, peb());
    // (gs is free on Linux: threads here use fs)
    libc::syscall(libc::SYS_arch_prctl, 0x1001usize, t);
    if crate::old::on() { crate::old::make_teb(t, low, high); }
}

/// What each module keeps per thread, for this one: also after a .dll came later.
pub unsafe fn thread_rooms() {
    let all = *((teb() + 0x58) as *const usize) as *mut usize;
    for (n, p) in pe::thread_room() {
        let p0 = all.add(n as usize);
        if n < 512 && *p0 == 0 { *p0 = p; crate::old::thread_room(n as usize, p); } else { libc::free(p as _); }
    }
}

/// A thread that isn't the program's (a graphics driver has its own) is about to call something in it: it gets what every thread there has.
pub unsafe fn at_home() {
    // (asked of Linux once for each thread: a driver can ask for memory a million times a second)
    thread_local! { static HOME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if HOME.with(|h| h.replace(true)) { return }
    let mut block = 0usize;
    libc::syscall(libc::SYS_arch_prctl, 0x1004usize, &mut block);
    if block == 0 { make_teb(); thread_rooms(); pe::tell(None, 2); }
}

/// Runs something of the program's in this thread, and gives what it ended with.
pub unsafe fn inside(what: usize, with: usize) -> u32 {
    let mut out = 0usize;
    let p = &mut out as *mut usize;
    OUT.with(|o| o.set(p as usize));
    brackhorn_enter(what, with, p)
}

pub unsafe fn leave(code: u32) -> ! {
    let out = OUT.with(|o| *(o.get() as *const usize));
    brackhorn_leave(out, code)
}

pub fn end(code: u32) -> ! {
    // (one that ended because a kind of window isn't here, before anybody saw it, didn't end well, whatever it says: who started it has to hear that)
    let code = if code == 0 && crate::user::unseen() { 120 } else { code };
    crate::crt::flush_all();
    crate::console::put_back();
    crate::trace::counted();
    crate::user::peers::gone();
    tell_code(code);
    unsafe { libc::_exit(for_linux(code)) }
}

/// A new thread of the program's.
pub fn thread(what: usize, with: usize, stack: usize, started: impl FnOnce(u32) + Send + 'static, ended: impl FnOnce(u32) + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new().stack_size(stack.max(2 << 20)).spawn(move || unsafe {
        make_teb();
        started(libc::syscall(libc::SYS_gettid) as u32);
        thread_rooms();
        pe::tell(None, 2);
        let code = inside(what, with);
        pe::tell(None, 3);
        ended(code);
        crate::old::thread_over();
    }).map(|_| ())
}

/// Called in place of a function that isn't here.
pub unsafe extern "win64" fn asked_for(what: *const String) -> ! {
    say(&format!("{} asked for something our runner doesn't have yet: {}", name(), *what));
    end(120)
}

/// Where our own code begins: what's behind it is the same in every run, and addr2line can name it.
fn ours(ip: usize) -> usize { let mut i: libc::Dl_info = unsafe { std::mem::zeroed() }; if unsafe { libc::dladdr(ip as _, &mut i) } != 0 { i.dli_fbase as usize } else { 0 } }
fn name() -> String { about().file.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn say(t: &str) { let t = format!("{t}\n"); unsafe { libc::write(2, t.as_ptr() as _, t.len()); } }

/// An error nobody took: said in words, and where in the program.
pub fn stopped(r: &unwind::Record, ip: usize) -> ! {
    let what = match r.code { 0xc000_0005 => format!("it used memory at {:#x} that isn't there", r.info[1]), 0xc000_001d => "it ran something this processor doesn't know".into(), 0xc000_0094 => "it divided by zero".into(), c => unsafe { crate::cpp::said(r) }.unwrap_or_else(|| format!("error {c:#x}")) };
    let at = pe::MODULES.try_lock().ok().and_then(|m| m.iter().find(|m| ip >= m.base && ip < m.base + m.size).map(|m| format!("{}+{:#x}", m.name, ip - m.base))).unwrap_or_else(|| format!("{:#x}, in our runner", ip - ours(ip)));
    crate::crt::flush_all();
    crate::console::put_back();
    say(&format!("{} stopped working: {what} ({at})", name()));
    tell_code(r.code);
    unsafe { libc::_exit(for_linux(r.code)) }
}

pub extern "C" fn crashed(sig: i32, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    unsafe {
        let g = &mut (*(ctx as *mut libc::ucontext_t)).uc_mcontext.gregs;
        if sig == libc::SIGSEGV && crate::shared::touched((*info).si_addr() as usize, g[libc::REG_ERR as usize] & 2 != 0) { return }
        let mut ip = g[libc::REG_RIP as usize] as usize;
        // (it called something that's nowhere: what counts is who did, and that's where it's said and handled)
        if ip < 65536 && !crate::old::on() { let sp = g[libc::REG_RSP as usize]; ip = *(sp as *const usize); g[libc::REG_RIP as usize] = ip as i64; g[libc::REG_RSP as usize] = sp + 8; }
        let addr = (*info).si_addr() as u64;
        let (code, count, one) = match sig { libc::SIGSEGV | libc::SIGBUS => (0xc000_0005, 2, (g[libc::REG_ERR as usize] >> 1 & 1) as u64), libc::SIGILL => (0xc000_001d, 0, 0), _ => (0xc000_0094, 0, 0) };
        let mut r = unwind::Record { code, flags: 0, next: 0, at: ip as u64, count, info: [0; 15] };
        (r.info[0], r.info[1]) = (one, addr);
        // (in our own runner nobody can be asked: something may be half done)
        if std::env::var_os("BRACKHORN_EXE_LOG").is_some() && !crate::old::on() {
            // (for who looks for what went wrong: its registers, and who called whom as far as the stack says)
            let sp = g[libc::REG_RSP as usize] as *const usize;
            let calls: Vec<String> = (0..120).map(|i| *sp.add(i)).filter_map(|a| pe::MODULES.try_lock().ok()?.iter().find(|m| a > m.base + 4096 && a < m.base + m.size).map(|m| format!("{:x}", a - m.base))).collect();
            say(&format!("rax {:x} rbx {:x} rcx {:x} rdx {:x} rsi {:x} rdi {:x} r8 {:x} r12 {:x} r13 {:x}; {}", g[libc::REG_RAX as usize], g[libc::REG_RBX as usize], g[libc::REG_RCX as usize], g[libc::REG_RDX as usize], g[libc::REG_RSI as usize], g[libc::REG_RDI as usize], g[libc::REG_R8 as usize], g[libc::REG_R12 as usize], g[libc::REG_R13 as usize], calls.join(" ")));
        }
        let theirs = pe::MODULES.try_lock().is_ok_and(|m| m.iter().any(|m| ip >= m.base && ip < m.base + m.size));
        if !theirs { stopped(&r, ip) }
        let mut c = unwind::Context::empty();
        for (at, n) in [(0x78, libc::REG_RAX), (0x80, libc::REG_RCX), (0x88, libc::REG_RDX), (0x90, libc::REG_RBX), (0x98, libc::REG_RSP), (0xa0, libc::REG_RBP), (0xa8, libc::REG_RSI), (0xb0, libc::REG_RDI), (0xb8, libc::REG_R8), (0xc0, libc::REG_R9), (0xc8, libc::REG_R10), (0xd0, libc::REG_R11), (0xd8, libc::REG_R12), (0xe0, libc::REG_R13), (0xe8, libc::REG_R14), (0xf0, libc::REG_R15), (0xf8, libc::REG_RIP)] { c.set(at, g[n as usize] as u64); }
        let fp = (*(ctx as *const libc::ucontext_t)).uc_mcontext.fpregs;
        if !fp.is_null() { for (i, x) in (*fp)._xmm.iter().enumerate() { c.set(0x1a0 + i * 16, x.element[0] as u64 | (x.element[1] as u64) << 32); c.set(0x1a8 + i * 16, x.element[2] as u64 | (x.element[3] as u64) << 32); } c.0[6] = 0x10_000b | ((*fp).mxcsr as u64) << 32; }
        // The program goes on in the one that asks who takes it, with both put on its own stack.
        let mut sp = (g[libc::REG_RSP as usize] as usize - 256) & !15;
        sp -= size_of::<unwind::Context>();
        (sp as *mut unwind::Context).write(c);
        let cp = sp;
        sp -= size_of::<unwind::Record>().next_multiple_of(16);
        (sp as *mut unwind::Record).write(r);
        g[libc::REG_RCX as usize] = sp as i64;
        g[libc::REG_RDX as usize] = cp as i64;
        g[libc::REG_RSP as usize] = sp as i64;
        g[libc::REG_RIP as usize] = unwind::brackhorn_fault as *const () as i64;
    }
}

/// RTL_USER_PROCESS_PARAMETERS, which the process' block leads to: that its addresses are real ones (8), its three files, its own path and its line.
pub unsafe fn parameters(old: bool) -> usize {
    let (p, long) = (room(4096), if old { 4 } else { 8 });
    let put = |at: usize, v: usize| if old { set(p + at, v as u32) } else { set(p + at, v) };
    let text = |at: usize, t: &str| { let n = w(t).len() * 2; set(p + at, n as u16); set(p + at + 2, n as u16 + 2); put(at + long, keep_w(t) as usize); };
    set(p, 4096u32);
    set(p + 4, 4096u32);
    set(p + 8, 1u32);
    for (i, h) in crate::file::three().into_iter().enumerate() { put(if old { 0x18 } else { 0x20 } + i * long, h); }
    text(if old { 0x38 } else { 0x60 }, &path::show(&about().file));
    text(if old { 0x40 } else { 0x70 }, &about().line);
    p
}

/// The line Windows would have started it with.
pub fn line(args: &[String]) -> String {
    args.iter().map(|a| {
        if !a.is_empty() && !a.contains([' ', '\t', '"']) { return a.clone() }
        let (mut o, mut slashes) = ("\"".to_string(), 0);
        for c in a.chars() {
            if c == '\\' { slashes += 1; continue }
            o.push_str(&"\\".repeat(if c == '"' { slashes * 2 + 1 } else { slashes }));
            slashes = 0;
            o.push(c);
        }
        o.push_str(&"\\".repeat(slashes * 2));
        o + "\""
    }).collect::<Vec<_>>().join(" ")
}

/// And taken apart again, by the rules in Microsoft's "Parsing C command-line arguments".
pub fn apart(line: &str) -> Vec<String> {
    let c: Vec<char> = line.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        while i < c.len() && (c[i] == ' ' || c[i] == '\t') { i += 1; }
        if i >= c.len() { break }
        let (mut word, mut quoted) = (String::new(), false);
        while i < c.len() && (quoted || !(c[i] == ' ' || c[i] == '\t')) {
            let mut n = 0;
            while i < c.len() && c[i] == '\\' { n += 1; i += 1; }
            if i < c.len() && c[i] == '"' {
                word.push_str(&"\\".repeat(n / 2));
                if n % 2 == 1 { word.push('"'); } else if quoted && c.get(i + 1) == Some(&'"') { word.push('"'); i += 1; } else { quoted = !quoted; }
                i += 1;
            } else {
                word.push_str(&"\\".repeat(n));
                if n == 0 && i < c.len() { word.push(c[i]); i += 1; }
            }
        }
        out.push(word);
    }
    out
}

/// What a program ends with has 32 bits on Windows (installers say 3010 for "start the PC again") and 8 on Linux: so the one that starts another gives it a small
/// piece of memory to write the whole number in.
const CODE: &str = "BRACKHORN_CODE";
static CODE_AT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
pub fn ask_code(c: &mut std::process::Command) -> Option<std::fs::File> {
    use std::os::{fd::{AsRawFd, FromRawFd}, unix::process::CommandExt};
    let fd = unsafe { libc::memfd_create(c"code".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 { c.env_remove(CODE); return None }
    let f = unsafe { std::fs::File::from_raw_fd(fd) };
    c.env(CODE, fd.to_string());
    let fd = f.as_raw_fd();
    unsafe { c.pre_exec(move || { libc::fcntl(fd, libc::F_SETFD, 0); Ok(()) }); }
    Some(f)
}
pub fn with_code() {
    let Some(fd) = std::env::var(CODE).ok().and_then(|f| f.parse::<i32>().ok()).filter(|f| *f > 2) else { return };
    std::env::remove_var(CODE);
    // (only if it's really that: a number left over from elsewhere could be any file)
    if !std::fs::read_link(format!("/proc/self/fd/{fd}")).is_ok_and(|l| l.to_string_lossy().starts_with("/memfd:code")) { return }
    unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC); }
    CODE_AT.store(fd, std::sync::atomic::Ordering::SeqCst);
}
pub fn without_code() { CODE_AT.store(-1, std::sync::atomic::Ordering::SeqCst); }
pub fn tell_code(code: u32) { let fd = CODE_AT.load(std::sync::atomic::Ordering::SeqCst); if fd >= 0 { unsafe { libc::pwrite(fd, &raw const code as _, 4, 0); } } }
/// The whole number, or what Linux says when it didn't come to write one.
pub fn code_of(f: Option<&std::fs::File>, said: Option<i32>) -> u32 {
    let mut b = [0u8; 4];
    match said { None => 0xC000_0005, Some(c) => match f { Some(f) if std::os::unix::fs::FileExt::read_exact_at(f, &mut b, 0).is_ok() => u32::from_le_bytes(b), _ => c as u32 } }
}
/// One that isn't 0 never looks like 0: 256 would.
pub fn for_linux(code: u32) -> i32 { if code != 0 && code & 255 == 0 { 1 } else { (code & 255) as i32 } }

/// Everything in the surroundings of a program that another one here started, just as that one gave it: "name=what" after "name=what".
pub const ENV: &str = "BRACKHORN_ENV";
/// Where the line of a program that's started from here is.
pub const LINE: &str = "BRACKHORN_LINE";
pub fn start(file: &Path, args: &[String]) -> ! { start_with(file, args, None) }
/// `then`: what's done with it instead of starting it, for a .dll that an installer brought (msi/own.rs): it's given where the .dll is, and says how it ended.
pub fn start_with(file: &Path, args: &[String], then: Option<unsafe fn(usize) -> u32>) -> ! {
    crate::old::begin(file);
    let mut args = args.to_vec();
    unsafe { crate::shared::set_up(); }
    path::set_up(file);
    with_code();
    crate::old::surroundings();
    args[0] = path::show(file);
    let own = if then.is_some() { path::real(crate::msi::PLACE) } else { file.to_path_buf() };
    // (one that another program here started has the very line that one wrote: its first word can be anything)
    let line = match std::env::var(LINE) { Ok(l) if !l.is_empty() => { args = apart(&l); l } _ => line(&args) };
    std::env::remove_var(LINE);
    let _ = ABOUT.set(About { file: own, args, line });
    let file = file.to_path_buf();
    let stack = std::fs::read(&file).ok().and_then(|d| pe::Pe::read(d).ok()).map_or(0, |p| p.stack);
    let t = std::thread::Builder::new().stack_size(stack.max(8 << 20)).spawn(move || unsafe {
        make_teb();
        static mut OTHER: [u8; 65536] = [0; 65536];
        let s = libc::stack_t { ss_sp: &raw mut OTHER as _, ss_flags: 0, ss_size: 65536 };
        libc::sigaltstack(&s, std::ptr::null_mut());
        for sig in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE].into_iter().chain(crate::old::on().then_some(libc::SIGTRAP)) {
            let mut a: libc::sigaction = std::mem::zeroed();
            a.sa_sigaction = if crate::old::on() { crate::old::crash_entry() } else { crashed as *const () as usize };
            a.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigaction(sig, &a, std::ptr::null_mut());
        }
        crate::halt::set_up();
        let mut new = Vec::new();
        let base = match pe::load(&file, &mut new) { Ok(b) => b, Err(e) => { say(&format!("{}: {e}", name())); libc::_exit(126) } };
        let p = peb();
        set(p + 0x10, base);
        set(p + 0x30, crate::k32::HEAP);
        set(p + 0x118, 10u32);
        set(p + 0x11c, 0u32);
        set(p + 0x120, 22631u16);
        set(p + 0x124, 2u32);
        set(p + 0x20, parameters(false));
        crate::old::process(base);
        thread_rooms();
        pe::tell(Some(&new), 1);
        if let Some(f) = then { end(f(base)) }
        let entry = pe::MODULES.lock().unwrap().iter().find(|m| m.base == base).map_or(0, |m| m.entry);
        if entry == 0 { say(&format!("{} has nothing to start", name())); libc::_exit(126) }
        end(inside(entry, p))
    });
    if let Ok(t) = t { let _ = t.join(); }
    // (the first thread can end before the others: the program goes on until they do, or one ends it)
    loop { std::thread::park(); }
}

static LATE: Mutex<()> = Mutex::new(());

/// A .dll asked for while it runs.
pub unsafe fn later(file: &Path) -> Result<usize, String> {
    let _one = LATE.lock().unwrap();
    let mut new = Vec::new();
    let b = pe::load(file, &mut new)?;
    thread_rooms();
    pe::tell(Some(&new), 1);
    Ok(b)
}

pub fn not_found(e: &str) { set_error(err::NO_MODULE); if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { say(e); } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_comes_apart_into_what_it_was_made_from() {
        for a in [vec!["C:\\a b\\x.exe", "one", "two words", "", "say \"hi\"", "ends\\", "a b\\", "\\\\\"", "é"], vec!["x"]] {
            let a: Vec<String> = a.into_iter().map(String::from).collect();
            assert_eq!(apart(&line(&a)), a, "{}", line(&a));
        }
        assert_eq!(apart(r#"x "a""b" c\\d"#), ["x", "a\"b", "c\\\\d"]);
    }
}
