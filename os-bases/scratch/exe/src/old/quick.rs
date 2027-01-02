//! The short ways from a 32 bit program to ours. Nearly every function takes a few plain things and gives one back: for those a piece of code is written when
//! the program first asks for the function, that does just that and nothing else. And a few that programs ask for all the time don't leave 32 bit at all.
//! Everything else goes the general way (`go` in mod.rs), which these do the same as. What each part costs: `cost.rs` and tests/calls.c measure it.

use std::{arch::global_asm, sync::atomic::{AtomicUsize, Ordering::SeqCst}};

use super::{Kind, Stub, Way};

/// How one thing travels: 4 bytes as they are, 4 whose sign stays, 4 that may be a number with a point, 8, and numbers with a point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Takes { Four, Signed, Either, Eight, F32, F64 }
/// What comes back.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gives { Nothing, One, Two, Four, Eight, F32, F64, Address }

/// What a function of ours takes and gives, if it's all plain.
fn plain(w: &Way) -> Option<(usize, Vec<Takes>, Gives, u32)> {
    match w {
        Way::Same { sig, takes, own_stack } => {
            let t: Option<Vec<Takes>> = takes.iter().zip(sig.takes).map(|(k, (n, _))| Some(match (k, *n) { (_, "f32") => Takes::F32, (_, "f64") => Takes::F64, (Kind::Four | Kind::Long, _) => Takes::Four, (Kind::Signed, _) => Takes::Signed, (Kind::Eight, _) => Takes::Eight, _ => return None })).collect();
            let t = t?;
            let g = match sig.gives.first() { None => Gives::Nothing, Some(("f64", _)) => Gives::F64, Some(("f32", _)) => Gives::F32, Some(("u64" | "i64", _)) => Gives::Eight, Some((_, 0)) => Gives::Nothing, Some((_, 1)) => Gives::One, Some((_, 2)) => Gives::Two, Some((_, 4)) => Gives::Four, Some(_) => Gives::Address };
            let pop = if *own_stack { t.iter().map(|t| if matches!(t, Takes::Eight | Takes::F64) { 8 } else { 4 }).sum() } else { 0 };
            Some((sig.at, t, g, pop))
        }
        Way::With(_, what, pop) => unsafe { crate::vulkan::small::plain(*what) }.map(|(at, t, g)| (at, t, g, *pop)),
        _ => None,
    }
}

/// Where the code around it is: what it ends with, where the 32 bit `ret` is said, where the program's own functions are made callable, and how much that is.
pub struct Around { pub ret_to: usize, pub backs: usize, pub backs_len: u32, pub slow: usize, /// How many threads are to stand, in 4 bytes down there, and where one goes then.
    pub asked: usize, pub door: usize }

/// The code for it, to be put at `at`. It's called in 32 bit, and begins with the jump into 64.
fn written(at: usize, s: usize, to: usize, takes: &[Takes], gives: Gives, pop: u32, a: &Around) -> Vec<u8> {
    let mut c: Vec<u8> = Vec::with_capacity(256);
    macro_rules! code { ($($b:expr),*) => { c.extend_from_slice(&[$($b),*]) }; }
    macro_rules! four { ($v:expr) => { c.extend_from_slice(&($v as u32).to_le_bytes()) }; }
    macro_rules! eight { ($v:expr) => { c.extend_from_slice(&($v as u64).to_le_bytes()) }; }
    // What our function is given on the stack, and behind that what we keep: the program's stack, its ecx and edx, and room for a number with a point.
    let keep = (32 + takes.len().saturating_sub(4) * 8).next_multiple_of(16);
    code!(0xea); four!(at + 8); code!(0x33, 0, 0x90);                               // jmp 0x33:next
    code!(0x89, 0xe4, 0x49, 0x89, 0xe3);                                            // mov esp, esp; mov r11, rsp
    code!(0x48, 0x81, 0xec); four!(keep + 32);                                      // sub rsp, keep + 32
    code!(0x48, 0x83, 0xe4, 0xf0);                                                  // and rsp, -16
    code!(0x4c, 0x89, 0x9c, 0x24); four!(keep);                                     // mov [rsp+keep], r11
    code!(0x89, 0x8c, 0x24); four!(keep + 8);                                       // mov [rsp+keep+8], ecx
    code!(0x89, 0x94, 0x24); four!(keep + 12);                                      // mov [rsp+keep+12], edx
    code!(0xfc);                                                                    // cld
    code!(0x64, 0x8b, 0x04, 0x25); four!(0x34);                                     // mov eax, fs:[0x34]       (the last error)
    code!(0x64, 0x4c, 0x8b, 0x0c, 0x25); four!(super::FS);                          // mov r9, fs:[FS]
    code!(0x64, 0x4c, 0x8b, 0x14, 0x25); four!(super::TEB64);                       // mov r10, fs:[TEB64]
    code!(0xf3, 0x49, 0x0f, 0xae, 0xd1);                                            // wrfsbase r9
    // (gs is where we left it, if the program hasn't put something there itself: looking costs a tenth of writing)
    code!(0xf3, 0x48, 0x0f, 0xae, 0xc9, 0x4c, 0x39, 0xd1, 0x74, 5, 0xf3, 0x49, 0x0f, 0xae, 0xda);     // rdgsbase rcx; cmp rcx, r10; je over; wrgsbase r10
    code!(0x41, 0x89, 0x42, 0x68);                                                  // mov [r10+0x68], eax
    let mut from = 4u32;
    for (i, t) in takes.iter().enumerate() {
        // (the fifth and on by way of rax, to their place on the stack)
        let stack = i > 3;
        match t {
            Takes::Four | Takes::Either => {
                if stack { code!(0x41, 0x8b, 0x83) } else { let m: [[u8; 3]; 4] = [[0x41, 0x8b, 0x8b], [0x41, 0x8b, 0x93], [0x45, 0x8b, 0x83], [0x45, 0x8b, 0x8b]]; c.extend_from_slice(&m[i]); }
                four!(from);
                if *t == Takes::Either && !stack { code!(0xf3, 0x41, 0x0f, 0x10, 0x83 + 8 * i as u8); four!(from); }
            }
            Takes::Signed => { if stack { code!(0x49, 0x63, 0x83) } else { let m: [[u8; 3]; 4] = [[0x49, 0x63, 0x8b], [0x49, 0x63, 0x93], [0x4d, 0x63, 0x83], [0x4d, 0x63, 0x8b]]; c.extend_from_slice(&m[i]); } four!(from); }
            Takes::Eight => {
                // (in two halves, as it was put there: read in one it would wait for both)
                code!(0x41, 0x8b, 0x83); four!(from);                               // mov eax, [r11+from]
                code!(0x45, 0x8b, 0x93); four!(from + 4);                           // mov r10d, [r11+from+4]
                code!(0x49, 0xc1, 0xe2, 32, 0x4c, 0x09, 0xd0);                      // shl r10, 32; or rax, r10
                if !stack { let m: [[u8; 3]; 4] = [[0x48, 0x89, 0xc1], [0x48, 0x89, 0xc2], [0x49, 0x89, 0xc0], [0x49, 0x89, 0xc1]]; c.extend_from_slice(&m[i]); }
            }
            Takes::F32 if stack => { code!(0x41, 0x8b, 0x83); four!(from); }
            Takes::F64 if stack => { code!(0x49, 0x8b, 0x83); four!(from); }
            Takes::F32 => { code!(0xf3, 0x41, 0x0f, 0x10, 0x83 + 8 * i as u8); four!(from); }
            Takes::F64 => { code!(0xf2, 0x41, 0x0f, 0x10, 0x83 + 8 * i as u8); four!(from); }
        }
        if stack { code!(0x48, 0x89, 0x84, 0x24); four!(i * 8); }                   // mov [rsp+i*8], rax
        from += if matches!(t, Takes::Eight | Takes::F64) { 8 } else { 4 };
    }
    code!(0x48, 0xb8); eight!(to); code!(0xff, 0xd0);                               // mov rax, to; call rax
    let mut slow = Vec::new();
    match gives {
        Gives::Nothing => {}
        Gives::One => code!(0x0f, 0xb6, 0xc0),
        Gives::Two => code!(0x0f, 0xb7, 0xc0),
        Gives::Four => code!(0x89, 0xc0),
        Gives::Eight => code!(0x48, 0x89, 0xc2, 0x48, 0xc1, 0xea, 32),              // mov rdx, rax; shr rdx, 32
        Gives::F64 => { code!(0xf2, 0x0f, 0x11, 0x84, 0x24); four!(keep + 16); code!(0xdd, 0x84, 0x24); four!(keep + 16); }
        Gives::F32 => { code!(0xf3, 0x0f, 0x11, 0x84, 0x24); four!(keep + 16); code!(0xd9, 0x84, 0x24); four!(keep + 16); }
        Gives::Address => {
            // One the program can't reach, or that's its own function made callable for us: the general way looks at it.
            code!(0x49, 0x89, 0xc2, 0x49, 0xc1, 0xea, 32, 0x0f, 0x85); slow.push(c.len()); four!(0);      // mov r10, rax; shr r10, 32; jnz slow
            code!(0x44, 0x8d, 0x90); four!((a.backs as u32).wrapping_neg());                              // lea r10d, [rax-backs]
            code!(0x41, 0x81, 0xfa); four!(a.backs_len); code!(0x0f, 0x82); slow.push(c.len()); four!(0); // cmp r10d, backs_len; jb slow
        }
    }
    let done = c.len();
    // (a thread that's told to stop while it was with us stands here, where it holds nothing: halt.rs)
    code!(0x83, 0x3d); four!((a.asked as u32).wrapping_sub((at + c.len() + 5) as u32)); code!(0);    // cmp dword ptr [asked], 0
    code!(0x0f, 0x85); let door = c.len(); four!(0);                                // jne door
    code!(0x4c, 0x8b, 0x9c, 0x24); four!(keep);                                     // mov r11, [rsp+keep]
    code!(0x8b, 0x8c, 0x24); four!(keep + 8);                                       // mov ecx, [rsp+keep+8]
    if gives != Gives::Eight { code!(0x8b, 0x94, 0x24); four!(keep + 12); }         // mov edx, [rsp+keep+12]
    code!(0x65, 0x44, 0x8b, 0x14, 0x25); four!(0x68);                               // mov r10d, gs:[0x68]
    code!(0x65, 0x4c, 0x8b, 0x0c, 0x25); four!(super::TEB32);                       // mov r9, gs:[TEB32]
    code!(0x45, 0x89, 0x51, 0x34);                                                  // mov [r9+0x34], r10d
    code!(0xf3, 0x49, 0x0f, 0xae, 0xd1);                                            // wrfsbase r9
    if pop == 0 { code!(0x4c, 0x89, 0xdc) } else {                                  // mov rsp, r11
        code!(0x45, 0x8b, 0x13, 0x49, 0x8d, 0xa3); four!(pop);                      // mov r10d, [r11]; lea rsp, [r11+pop]
        code!(0x44, 0x89, 0x14, 0x24);                                              // mov [rsp], r10d
    }
    // (to a plain `ret` in 32 bit, which the processor has been expecting since the call)
    code!(0xff, 0x2d); four!((a.ret_to as u32).wrapping_sub((at + c.len() + 4) as u32));      // jmp far [ret_to]
    let by = (c.len() - door - 4) as u32;
    c[door..door + 4].copy_from_slice(&by.to_le_bytes());
    code!(0x48, 0x89, 0x84, 0x24); four!(keep + 16); code!(0x48, 0x89, 0x94, 0x24); four!(keep + 24);      // what it gives is kept
    code!(0x48, 0xb8); eight!(a.door); code!(0xff, 0xd0);                           // mov rax, door; call rax
    code!(0x48, 0x8b, 0x84, 0x24); four!(keep + 16); code!(0x48, 0x8b, 0x94, 0x24); four!(keep + 24);
    code!(0xe9); let back = (door as i64 + 4 - (c.len() as i64 + 4)) as i32; four!(back);
    if !slow.is_empty() {
        for j in slow { let by = (c.len() - j - 4) as u32; c[j..j + 4].copy_from_slice(&by.to_le_bytes()); }
        code!(0x48, 0x89, 0xc1, 0x48, 0xba); eight!(s);                             // mov rcx, rax; mov rdx, s
        code!(0x48, 0xb8); eight!(a.slow); code!(0xff, 0xd0, 0xe9);                 // mov rax, slow; call rax; jmp done
        let back = (done as i64 - (c.len() as i64 + 4)) as i32;
        four!(back);
    }
    c
}

// ---- ones that stay in 32 bit. Each ends in itself, or runs off its end when it's more than it does: behind it comes the way into 64.
macro_rules! here { ($( $name:literal $at:ident $end:ident: [$($line:literal),* $(,)?] )*) => {
    global_asm!(".code32", $( concat!(".globl ", stringify!($at), "\n", stringify!($at), ":"), $($line,)* concat!(".globl ", stringify!($end), "\n", stringify!($end), ":"), )* ".code64");
    extern "C" { $( fn $at(); fn $end(); )* }
    fn here(name: &str) -> Option<&'static [u8]> { match name { $( $name => Some(unsafe { let a = $at as *const () as usize; std::slice::from_raw_parts(a as *const u8, $end as *const () as usize - a) }), )* _ => None } }
} }
here! {
    "GetLastError" bh_h1 bh_e1: ["mov eax, dword ptr fs:[0x34]", "ret"]
    "SetLastError" bh_h2 bh_e2: ["mov eax, dword ptr [esp+4]", "mov dword ptr fs:[0x34], eax", "ret 4"]
    "GetCurrentThreadId" bh_h3 bh_e3: ["mov eax, dword ptr fs:[0x24]", "ret"]
    "GetCurrentProcessId" bh_h4 bh_e4: ["mov eax, dword ptr fs:[0x20]", "ret"]
    // (the first 64 are in the 64 bit block, 8 bytes each: k32.rs)
    "TlsGetValue" bh_h5 bh_e5: [
        "mov eax, dword ptr [esp+4]", "cmp eax, 64", "jae bh_e5", "push edx", "mov edx, dword ptr fs:[0x1c08]", "mov dword ptr fs:[0x34], 0",
        "mov eax, dword ptr [edx+eax*8+0x1480]", "pop edx", "ret 4"]
    "TlsSetValue" bh_h6 bh_e6: [
        "mov eax, dword ptr [esp+4]", "cmp eax, 64", "jae bh_e6", "push edx", "mov edx, dword ptr fs:[0x1c08]", "lea edx, [edx+eax*8+0x1480]",
        "mov eax, dword ptr [esp+12]", "mov dword ptr [edx], eax", "mov dword ptr [edx+4], 0", "mov eax, 1", "pop edx", "ret 8"]
    // A lock nobody else has or waits for: as `enter` and `exit` in k32.rs (lock at 4, how often at 8, whose at 12).
    "EnterCriticalSection" bh_h7 bh_e7: [
        "push ebx", "push ecx", "push edx", "mov ecx, dword ptr [esp+16]", "mov edx, dword ptr fs:[0x24]", "cmp dword ptr [ecx+12], edx", "je bh_7b",
        "xor eax, eax", "mov ebx, 1", "lock cmpxchg dword ptr [ecx+4], ebx", "jne bh_7c", "mov dword ptr [ecx+12], edx", "mov dword ptr [ecx+8], 1",
        "bh_7a:", "pop edx", "pop ecx", "pop ebx", "ret 4",
        "bh_7b:", "inc dword ptr [ecx+8]", "jmp bh_7a",
        "bh_7c:", "pop edx", "pop ecx", "pop ebx"]
    // (when somebody waits it's put back as it was, which nobody sees as long as it's locked, and let go the general way)
    "LeaveCriticalSection" bh_h8 bh_e8: [
        "push ebx", "push ecx", "push edx", "mov ecx, dword ptr [esp+16]", "mov eax, dword ptr [ecx+8]", "cmp eax, 1", "jb bh_8c", "ja bh_8b",
        "mov edx, dword ptr [ecx+12]", "mov dword ptr [ecx+12], 0", "mov dword ptr [ecx+8], 0", "xor ebx, ebx", "lock cmpxchg dword ptr [ecx+4], ebx", "je bh_8a",
        "mov dword ptr [ecx+12], edx", "mov dword ptr [ecx+8], 1", "jmp bh_8c",
        "bh_8b:", "dec dword ptr [ecx+8]",
        "bh_8a:", "pop edx", "pop ecx", "pop ebx", "ret 4",
        "bh_8c:", "pop edx", "pop ecx", "pop ebx"]
    "InterlockedIncrement" bh_h9 bh_e9: ["push ecx", "mov ecx, dword ptr [esp+8]", "mov eax, 1", "lock xadd dword ptr [ecx], eax", "inc eax", "pop ecx", "ret 4"]
    "InterlockedDecrement" bh_h10 bh_e10: ["push ecx", "mov ecx, dword ptr [esp+8]", "mov eax, -1", "lock xadd dword ptr [ecx], eax", "dec eax", "pop ecx", "ret 4"]
    "InterlockedExchange" bh_h11 bh_e11: ["push ecx", "mov ecx, dword ptr [esp+8]", "mov eax, dword ptr [esp+12]", "xchg dword ptr [ecx], eax", "pop ecx", "ret 8"]
    "InterlockedExchangeAdd" bh_h12 bh_e12: ["push ecx", "mov ecx, dword ptr [esp+8]", "mov eax, dword ptr [esp+12]", "lock xadd dword ptr [ecx], eax", "pop ecx", "ret 8"]
    "InterlockedCompareExchange" bh_h13 bh_e13: [
        "push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "mov edx, dword ptr [esp+16]", "mov eax, dword ptr [esp+20]", "lock cmpxchg dword ptr [ecx], edx", "pop edx", "pop ecx", "ret 12"]
    // (every (int) of a number with a point, in what Microsoft's compilers made until about 2005)
    "_ftol" bh_h14 bh_e14: ["sub esp, 8", "fisttp qword ptr [esp]", "pop eax", "pop edx", "ret"]
    // Locks for reading and writing that nobody waits for, and waking when nobody waits: as in sync.rs.
    "AcquireSRWLockExclusive" bh_h15 bh_e15: ["push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "xor eax, eax", "mov edx, 0x80000000", "lock cmpxchg dword ptr [ecx], edx", "pop edx", "pop ecx", "jne bh_e15", "ret 4"]
    "ReleaseSRWLockExclusive" bh_h16 bh_e16: ["push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "mov eax, 0x80000000", "xor edx, edx", "lock cmpxchg dword ptr [ecx], edx", "pop edx", "pop ecx", "jne bh_e16", "ret 4"]
    "TryAcquireSRWLockExclusive" bh_h17 bh_e17: ["push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "xor eax, eax", "mov edx, 0x80000000", "lock cmpxchg dword ptr [ecx], edx", "pop edx", "pop ecx", "jne bh_e17", "mov eax, 1", "ret 4"]
    "AcquireSRWLockShared" bh_h18 bh_e18: ["push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "mov eax, dword ptr [ecx]", "test eax, 0xc0000000", "jnz bh_18a", "lea edx, [eax+1]", "lock cmpxchg dword ptr [ecx], edx", "bh_18a:", "pop edx", "pop ecx", "jne bh_e18", "ret 4"]
    "ReleaseSRWLockShared" bh_h19 bh_e19: ["push ecx", "push edx", "mov ecx, dword ptr [esp+12]", "mov eax, dword ptr [ecx]", "test eax, 0xc0000000", "jnz bh_19a", "lea edx, [eax-1]", "lock cmpxchg dword ptr [ecx], edx", "bh_19a:", "pop edx", "pop ecx", "jne bh_e19", "ret 4"]
    "WakeConditionVariable" bh_h20 bh_e20: ["mov eax, dword ptr [esp+4]", "test byte ptr [eax], 1", "jnz bh_e20", "ret 4"]
    "WakeAllConditionVariable" bh_h21 bh_e21: ["mov eax, dword ptr [esp+4]", "test byte ptr [eax], 1", "jnz bh_e21", "ret 4"]
    // Memory and texts. What's short goes by its two ends, which may overlap; what's long the processor does itself.
    "memcpy" bh_h22 bh_e22: [
        "push esi", "push edi", "mov edi, dword ptr [esp+12]", "mov esi, dword ptr [esp+16]", "mov ecx, dword ptr [esp+20]", "mov eax, edi", "cmp ecx, 16", "jb bh_22s", "cmp ecx, 32", "ja bh_22l",
        "movups xmm0, xmmword ptr [esi]", "movups xmm1, xmmword ptr [esi+ecx-16]", "movups xmmword ptr [edi], xmm0", "movups xmmword ptr [edi+ecx-16], xmm1", "pop edi", "pop esi", "ret",
        "bh_22l:", "mov edx, edi", "sub edx, esi", "cmp edx, ecx", "jb bh_22b", "cmp ecx, 1024", "jae bh_22r",
        "movups xmm2, xmmword ptr [esi+ecx-16]", "lea edx, [edi+ecx-16]",
        "bh_22f:", "movups xmm0, xmmword ptr [esi]", "movups xmmword ptr [edi], xmm0", "add esi, 16", "add edi, 16", "cmp edi, edx", "jb bh_22f", "movups xmmword ptr [edx], xmm2", "pop edi", "pop esi", "ret",
        "bh_22r:", "rep movsb", "pop edi", "pop esi", "ret",
        // (where it goes begins inside what it comes from: from the end)
        "bh_22b:", "movups xmm2, xmmword ptr [esi]",
        "bh_22c:", "movups xmm0, xmmword ptr [esi+ecx-16]", "movups xmmword ptr [edi+ecx-16], xmm0", "sub ecx, 16", "cmp ecx, 16", "ja bh_22c", "movups xmmword ptr [edi], xmm2", "pop edi", "pop esi", "ret",
        "bh_22s:", "cmp ecx, 8", "jb bh_22t", "movq xmm0, qword ptr [esi]", "movq xmm1, qword ptr [esi+ecx-8]", "movq qword ptr [edi], xmm0", "movq qword ptr [edi+ecx-8], xmm1", "pop edi", "pop esi", "ret",
        "bh_22t:", "cmp ecx, 4", "jb bh_22u", "mov edx, dword ptr [esi]", "mov esi, dword ptr [esi+ecx-4]", "mov dword ptr [edi], edx", "mov dword ptr [edi+ecx-4], esi", "pop edi", "pop esi", "ret",
        "bh_22u:", "cmp ecx, 1", "jb bh_22z", "movzx edx, byte ptr [esi]", "je bh_22o", "movzx edx, word ptr [esi]", "movzx esi, byte ptr [esi+ecx-1]", "mov word ptr [edi], dx", "mov edx, esi", "mov byte ptr [edi+ecx-1], dl", "pop edi", "pop esi", "ret",
        "bh_22o:", "mov byte ptr [edi], dl", "bh_22z:", "pop edi", "pop esi", "ret"]
    "memset" bh_h23 bh_e23: [
        "push edi", "mov edi, dword ptr [esp+8]", "movzx eax, byte ptr [esp+12]", "mov ecx, dword ptr [esp+16]", "imul eax, eax, 0x01010101", "cmp ecx, 16", "jb bh_23s", "cmp ecx, 1024", "jae bh_23r",
        "movd xmm0, eax", "pshufd xmm0, xmm0, 0", "lea edx, [edi+ecx-16]",
        "bh_23f:", "movups xmmword ptr [edi], xmm0", "add edi, 16", "cmp edi, edx", "jb bh_23f", "movups xmmword ptr [edx], xmm0", "jmp bh_23z",
        "bh_23r:", "rep stosb", "jmp bh_23z",
        "bh_23s:", "cmp ecx, 4", "jb bh_23t", "mov dword ptr [edi], eax", "mov dword ptr [edi+ecx-4], eax", "cmp ecx, 8", "jbe bh_23z", "mov dword ptr [edi+4], eax", "mov dword ptr [edi+ecx-8], eax", "jmp bh_23z",
        "bh_23t:", "test ecx, ecx", "jz bh_23z", "mov byte ptr [edi+ecx-1], al", "dec ecx", "jz bh_23z", "mov word ptr [edi], ax", "cmp ecx, 1", "jne bh_23z", "mov byte ptr [edi], al",
        "bh_23z:", "mov eax, dword ptr [esp+8]", "pop edi", "ret"]
    // (read in whole sixteens, which never reach into memory that isn't there)
    "strlen" bh_h24 bh_e24: [
        "mov ecx, dword ptr [esp+4]", "mov eax, ecx", "and eax, -16", "pxor xmm0, xmm0", "movdqa xmm1, xmmword ptr [eax]", "pcmpeqb xmm1, xmm0", "pmovmskb edx, xmm1", "and ecx, 15", "shr edx, cl", "test edx, edx", "jnz bh_24a",
        "bh_24b:", "add eax, 16", "movdqa xmm1, xmmword ptr [eax]", "pcmpeqb xmm1, xmm0", "pmovmskb edx, xmm1", "test edx, edx", "jz bh_24b", "bsf edx, edx", "add eax, edx", "sub eax, dword ptr [esp+4]", "ret",
        "bh_24a:", "bsf eax, edx", "ret"]
    "strcmp" bh_h25 bh_e25: [
        "push ebx", "mov ecx, dword ptr [esp+8]", "mov edx, dword ptr [esp+12]",
        "bh_25a:", "movzx eax, byte ptr [ecx]", "movzx ebx, byte ptr [edx]", "cmp eax, ebx", "jne bh_25b", "inc ecx", "inc edx", "test eax, eax", "jnz bh_25a", "pop ebx", "ret",
        "bh_25b:", "sbb eax, eax", "or eax, 1", "pop ebx", "ret"]
    "toupper" bh_h26 bh_e26: ["mov eax, dword ptr [esp+4]", "lea ecx, [eax-97]", "cmp ecx, 26", "jae bh_26a", "sub eax, 32", "bh_26a:", "ret"]
    "tolower" bh_h27 bh_e27: ["mov eax, dword ptr [esp+4]", "lea ecx, [eax-65]", "cmp ecx, 26", "jae bh_27a", "add eax, 32", "bh_27a:", "ret"]
}

/// The room for it all: a place of that many bytes, or none when it's full (then it goes the general way).
fn place(first: usize, size: usize, n: usize) -> Option<usize> {
    static USED: AtomicUsize = AtomicUsize::new(0);
    let at = USED.fetch_add(n.next_multiple_of(16), SeqCst);
    (at + n <= size).then_some(first + at)
}
/// A short way for it, if there is one: where the program calls it. `general`: the way it goes otherwise.
pub unsafe fn way(s: &Stub, general: usize, first: usize, size: usize, a: &Around) -> Option<usize> {
    // (memmove is the same one: ours takes care of what overlaps)
    let name = match super::crt::also(super::undecorated(&s.name)) { "memmove" => "memcpy", n => n };
    if let Some(h) = here(name) {
        let at = place(first, size, h.len() + 5)?;
        std::ptr::copy_nonoverlapping(h.as_ptr(), at as *mut u8, h.len());
        let end = at + h.len();
        *(end as *mut u8) = 0xe9;
        ((end + 1) as *mut u32).write_unaligned((general as u32).wrapping_sub(end as u32 + 5));
        return Some(at);
    }
    let (to, takes, gives, pop) = plain(&s.way)?;
    let s = s as *const Stub as usize;
    let n = written(0, s, to, &takes, gives, pop, a).len();
    let at = place(first, size, n)?;
    let c = written(at, s, to, &takes, gives, pop, a);
    std::ptr::copy_nonoverlapping(c.as_ptr(), at as *mut u8, c.len());
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_way_is_the_same_length_wherever_it_is() {
        let a = Around { ret_to: 0x10000, backs: 0x120000, backs_len: 1 << 20, slow: 0x1234_5678_9abc, asked: 0x10008, door: 0x1234_5678_0000 };
        for g in [Gives::Nothing, Gives::One, Gives::Two, Gives::Four, Gives::Eight, Gives::F32, Gives::F64, Gives::Address] {
            let t = [Takes::Four, Takes::Eight, Takes::Signed, Takes::F32, Takes::F64, Takes::Either, Takes::Eight];
            assert_eq!(written(0, 1, 2, &t, g, 40, &a).len(), written(0x7f00_0010, 1, 2, &t, g, 40, &a).len());
        }
    }

    #[test]
    fn only_plain_ones_take_it() {
        for n in ["GetACP", "MulDiv", "floor", "memchr", "VerSetConditionMask", "SetFilePointerEx", "MonitorFromPoint"] { assert!(super::super::way(n).is_some_and(|w| plain(&w).is_some()), "{n}"); }
        for n in ["CreateThread", "RaiseException", "printf", "strtol", "qsort"] { assert!(super::super::way(n).is_some_and(|w| plain(&w).is_none()), "{n}"); }
        assert!(here("GetLastError").is_some_and(|h| h.len() > 5) && here("Sleep").is_none());
    }
}
