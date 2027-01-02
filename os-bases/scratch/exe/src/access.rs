//! advapi32's part about who you are and what you may do. A program runs as you, without an administrator's rights, and is told just that. One that says in its
//! manifest that it's for an administrator (installers, mostly) is told it's run by one, and so is what it starts: all of its C: and its registry are its own,
//! so there it may do everything an administrator may. Over the PC itself it gets no more than any other.

use std::sync::OnceLock;

use crate::{facts, k32::{self, other, Other, Thing}, more, path, win::*};

// ---- a SID: 1, how many numbers, whose they are (6 bytes), the numbers
pub fn sid(who: u8, parts: &[u32]) -> Vec<u8> { let mut v = vec![1, parts.len() as u8, 0, 0, 0, 0, 0, who]; for p in parts { v.extend(p.to_le_bytes()); } v }
/// Yours: the same one every time on this PC, and made so that nothing about the PC can be read from it.
fn me() -> &'static Vec<u8> {
    static P: OnceLock<Vec<u8>> = OnceLock::new();
    P.get_or_init(|| {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut three = [0u32; 3];
        for t in &mut three { for b in std::fs::read("/etc/machine-id").unwrap_or_default().iter().chain(b"brackhorn-exe") { h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3); } *t = (h >> 32) as u32; }
        sid(5, &[21, three[0], three[1], three[2], 1000 + unsafe { libc::getuid() } % 1_000_000])
    })
}
/// The groups everybody who uses a PC at its own screen is in.
fn groups() -> Vec<Vec<u8>> { let mut v = vec![sid(1, &[0]), sid(5, &[32, 545]), sid(5, &[4]), sid(5, &[11]), sid(2, &[0])]; if chief() { v.push(sid(5, &[32, 544])); } v }
/// Said to what it starts, as on Windows.
pub const CHIEF: &str = "BRACKHORN_ADMIN";
/// Whether this one is run as an administrator: it asks for it, or who started it was.
pub fn chief() -> bool {
    static C: OnceLock<bool> = OnceLock::new();
    *C.get_or_init(|| std::env::var_os(CHIEF).is_some() || wants(&crate::user::res::manifest()))
}
thread_local! { static RAISED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Starts something as an administrator: what a program means with "runas" (Inno Setup's installers start themselves again that way).
pub fn raised<T>(on: bool, f: impl FnOnce() -> T) -> T { let was = RAISED.replace(on); let r = f(); RAISED.set(was); r }
pub fn next_chief() -> bool { RAISED.get() || chief() }
fn wants(manifest: &str) -> bool { manifest.split("requestedExecutionLevel").nth(1).and_then(|r| r.split("level=").nth(1)).map(|r| r.trim_start_matches(['"', '\''])).is_some_and(|r| r.starts_with("requireAdministrator") || r.starts_with("highestAvailable")) }
unsafe fn sid_at(p: *const u8) -> Option<&'static [u8]> { if p.is_null() || *p != 1 || *p.add(1) > 15 { None } else { Some(std::slice::from_raw_parts(p, 8 + *p.add(1) as usize * 4)) } }
pub fn said(s: &[u8]) -> String { let who = s[2..8].iter().fold(0u64, |a, b| a << 8 | *b as u64); format!("S-1-{who}{}", s[8..].chunks_exact(4).map(|c| format!("-{}", u32::from_le_bytes(c.try_into().unwrap()))).collect::<String>()) }
fn read_sid(t: &str) -> Option<Vec<u8>> { match t { "WD" => return Some(sid(1, &[0])), "BA" => return Some(sid(5, &[32, 544])), "BU" => return Some(sid(5, &[32, 545])), "SY" => return Some(sid(5, &[18])), _ => {} } let p: Vec<u32> = t.strip_prefix("S-1-")?.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?; Some(sid(*p.first()? as u8, &p[1..])) }
pub fn my_sid() -> String { said(me()) }
fn name_of(s: &[u8]) -> Option<(String, String, u32)> {
    let t = |a: &str, b: &str, k| Some((a.to_string(), b.to_string(), k));
    if s == &me()[..] { return Some((path::places().user.clone(), k32::env_get("COMPUTERNAME").unwrap_or_default(), 1)) }
    match said(s).as_str() { "S-1-1-0" => t("Everyone", "", 5), "S-1-5-32-545" => t("Users", "BUILTIN", 4), "S-1-5-32-544" => t("Administrators", "BUILTIN", 4), "S-1-5-18" => t("SYSTEM", "NT AUTHORITY", 5), "S-1-5-11" => t("Authenticated Users", "NT AUTHORITY", 5), "S-1-5-4" => t("INTERACTIVE", "NT AUTHORITY", 5), _ => None }
}

/// Who a program is: TOKEN_USER and the like are asked of it.
struct Token;
impl Other for Token {}
fn token() -> Handle { k32::add(Thing::Other(Box::new(Token))) }

/// How long an address is for the program.
fn long() -> usize { if crate::old::on() { 4 } else { 8 } }
unsafe fn address(at: usize) -> usize { if crate::old::on() { *(at as *const u32) as usize } else { *(at as *const usize) } }
unsafe fn set_address(at: usize, v: usize) { if crate::old::on() { *(at as *mut u32) = v as u32; } else { (at as *mut usize).write_unaligned(v); } }

/// Something with SIDs in it: the numbers at the beginning, then the SIDs, and where each is written in.
unsafe fn fill(to: *mut u8, room: usize, need: *mut u32, head: Vec<u8>, sids: Vec<(usize, Vec<u8>)>) -> i32 {
    let all = head.len() + sids.iter().map(|s| s.1.len()).sum::<usize>();
    if !need.is_null() { *need = all as u32; }
    if to.is_null() || room < all { set_error(err::ROOM); return 0 }
    std::ptr::copy_nonoverlapping(head.as_ptr(), to, head.len());
    let mut at = head.len();
    for (place, s) in sids { std::ptr::copy_nonoverlapping(s.as_ptr(), to.add(at), s.len()); set_address(to as usize + place, to as usize + at); at += s.len(); }
    1
}

// ---- who may do what with a file, said the Windows way (a SECURITY_DESCRIPTOR in one piece), from what Linux says
const READ: u32 = 0x12_0089;
const WRITE: u32 = 0x12_0116;
const RUN: u32 = 0x12_00a0;
fn description(p: &std::path::Path) -> Option<Vec<u8>> {
    let (mode, mine, folder) = crate::system::mode(p)?;
    // (what you may do: as the owner, or as anybody else)
    let may = |bits: u32| if bits & 4 != 0 { READ } else { 0 } | if bits & 2 != 0 { WRITE | 0x1_0000 } else { 0 } | if bits & 1 != 0 { RUN } else { 0 };
    let run = |b: u32| if folder { b } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("com") || e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd")) { b | 1 } else { b };
    let owner = if mine { me().clone() } else { sid(5, &[18]) };
    let group = sid(5, &[32, 545]);
    let aces: Vec<(u32, Vec<u8>)> = vec![(may(run(mode >> 6 & 7)) | 0xe_0000, owner.clone()), (may(run(mode & 7)), sid(1, &[0]))];
    let mut acl = vec![2, 0, 0, 0, aces.len() as u8, 0, 0, 0];
    for (m, s) in &aces { acl.extend([0, 0]); acl.extend(((8 + s.len()) as u16).to_le_bytes()); acl.extend(m.to_le_bytes()); acl.extend(s); }
    let n = acl.len() as u16;
    acl[2..4].copy_from_slice(&n.to_le_bytes());
    let mut v = vec![1, 0, 4, 0x80];
    let (o, g, d) = (20, 20 + owner.len(), 20 + owner.len() + group.len());
    for x in [o, g, 0, d] { v.extend((x as u32).to_le_bytes()); }
    v.extend(owner);
    v.extend(group);
    v.extend(acl);
    Some(v)
}
/// Where one in pieces has its owner, group, what's watched and rights: 4 bytes in, each as long as an address.
fn piece(i: usize) -> usize { long() * (i + 1) }
/// Where the parts of one are: owner, group, rights. One in pieces has pointers, one in one piece says how far in.
unsafe fn parts(sd: usize) -> [usize; 4] {
    if *((sd + 2) as *const u16) & 0x8000 != 0 { [4, 8, 12, 16].map(|o| match *((sd + o) as *const u32) { 0 => 0, n => sd + n as usize }) } else { [0, 1, 2, 3].map(|i| address(sd + piece(i))) }
}
/// What of `want` the rights leave to you: each rule in turn, and what one has refused stays so.
unsafe fn allowed(sd: usize, want: u32) -> u32 {
    let p = parts(sd);
    if *((sd + 2) as *const u16) & 4 == 0 || p[3] == 0 { return 0x1f_01ff }
    let mine: Vec<Vec<u8>> = std::iter::once(me().clone()).chain(groups()).collect();
    let (mut yes, mut no, mut at) = (0u32, 0u32, p[3] + 8);
    if sid_at(p[0] as _).is_some_and(|s| s == &me()[..]) { yes |= 0x6_0000; }
    for _ in 0..*((p[3] + 4) as *const u16) {
        let (kind, size, mask) = (*(at as *const u8), *((at + 2) as *const u16), *((at + 4) as *const u32));
        if kind < 2 && sid_at((at + 8) as _).is_some_and(|s| mine.iter().any(|m| m == s)) { if kind == 0 { yes |= mask & !no } else { no |= mask & !yes } }
        at += size as usize;
    }
    yes & if want == 0 { u32::MAX } else { want }
}
unsafe fn hand_out(d: Option<Vec<u8>>, out: [*mut usize; 4], sd: *mut usize) -> u32 {
    let Some(d) = d else { return err::NOT_FOUND };
    let p = k32::LocalAlloc(0, d.len());
    std::ptr::copy_nonoverlapping(d.as_ptr(), p as *mut u8, d.len());
    for (o, v) in out.into_iter().zip(parts(p)) { if !o.is_null() { *o = v; } }
    if sd.is_null() { k32::LocalFree(p); } else { *sd = p; }
    0
}
/// Each special right has a number.
const ALL: &[(&str, u64)] = &[("SeCreateTokenPrivilege", 2), ("SeAssignPrimaryTokenPrivilege", 3), ("SeLockMemoryPrivilege", 4), ("SeIncreaseQuotaPrivilege", 5), ("SeTcbPrivilege", 7), ("SeSecurityPrivilege", 8), ("SeTakeOwnershipPrivilege", 9), ("SeLoadDriverPrivilege", 10), ("SeSystemtimePrivilege", 12), ("SeIncreaseBasePriorityPrivilege", 14), ("SeCreatePagefilePrivilege", 15), ("SeBackupPrivilege", 17), ("SeRestorePrivilege", 18), ("SeShutdownPrivilege", 19), ("SeDebugPrivilege", 20), ("SeChangeNotifyPrivilege", 23), ("SeUndockPrivilege", 25), ("SeManageVolumePrivilege", 28), ("SeImpersonatePrivilege", 29), ("SeIncreaseWorkingSetPrivilege", 33), ("SeTimeZonePrivilege", 34), ("SeCreateSymbolicLinkPrivilege", 35)];
/// The ones an ordinary user has.
const RIGHTS: [u64; 5] = [23, 19, 25, 33, 34];
fn right(n: &str, id: *mut u64) -> i32 { match ALL.iter().find(|x| x.0.eq_ignore_ascii_case(n)) { Some(x) => { unsafe { id.write_unaligned(x.1); } 1 } None => { set_error(facts::ERROR_NO_SUCH_PRIVILEGE); 0 } } }

win! {
    fn OpenProcessToken(h: Handle, access: u32, to: *mut Handle) -> i32 { *to = token(); 1 }
    fn OpenThreadToken(h: Handle, access: u32, own: i32, to: *mut Handle) -> i32 { *to = 0; if AS.with(|a| a.get()) { *to = token(); return 1 } set_error(facts::ERROR_NO_TOKEN); 0 }
    fn ImpersonateSelf(level: u32) -> i32 { AS.with(|a| a.set(true)); 1 }
    fn RevertToSelf() -> i32 { AS.with(|a| a.set(false)); 1 }
    fn DuplicateToken(h: Handle, level: u32, to: *mut Handle) -> i32 { if other(h, |_: &Token| ()).is_none() { return 0 } *to = token(); 1 }
    fn DuplicateTokenEx(h: Handle, access: u32, sec: usize, level: u32, kind: u32, to: *mut Handle) -> i32 { DuplicateToken(h, level, to) }
    fn GetTokenInformation(h: Handle, what: u32, to: *mut u8, room: u32, need: *mut u32) -> i32 {
        if other(h, |_: &Token| ()).is_none() { return 0 }
        let room = room as usize;
        let small = |v: u32| fill(to, room, need, v.to_le_bytes().to_vec(), Vec::new());
        match what {
            facts::TokenUser => fill(to, room, need, vec![0; 2 * long()], vec![(0, me().clone())]),
            facts::TokenGroups => { let g = groups(); let one = long() * 2; let mut head = vec![0u8; long() + g.len() * one]; head[..4].copy_from_slice(&(g.len() as u32).to_le_bytes()); for i in 0..g.len() { head[long() * 2 + i * one] = 7; } fill(to, room, need, head, g.into_iter().enumerate().map(|(i, s)| (long() + i * one, s)).collect()) }
            facts::TokenPrivileges => { let mut v = 5u32.to_le_bytes().to_vec(); for r in RIGHTS { v.extend(r.to_le_bytes()); v.extend(if r == 23 { 3u32 } else { 0 }.to_le_bytes()); } fill(to, room, need, v, Vec::new()) }
            facts::TokenOwner => fill(to, room, need, vec![0; long()], vec![(0, me().clone())]),
            facts::TokenPrimaryGroup => fill(to, room, need, vec![0; long()], vec![(0, sid(5, &[32, 545]))]),
            facts::TokenType | facts::TokenSessionId => small(1),
            facts::TokenElevationType => small(if chief() { 2 } else { 1 }),
            facts::TokenElevation => small(chief() as u32),
            facts::TokenHasRestrictions | facts::TokenVirtualizationAllowed | facts::TokenVirtualizationEnabled | facts::TokenUIAccess | facts::TokenIsAppContainer => small(0),
            facts::TokenIntegrityLevel => { let mut head = vec![0; 2 * long()]; head[long()] = 0x60; fill(to, room, need, head, vec![(0, sid(16, &[if chief() { 12288 } else { 8192 }]))]) }
            _ => { set_error(err::PARAMETER); 0 }
        }
    }
    fn CheckTokenMembership(h: Handle, s: *const u8, yes: *mut i32) -> i32 { let Some(s) = sid_at(s) else { set_error(facts::ERROR_INVALID_SID); return 0 }; *yes = (s == &me()[..] || groups().iter().any(|g| g == s)) as i32; if crate::trace::on() { eprintln!("is it one of {}: {} ({})", said(s), *yes, std::env::var(CHIEF).unwrap_or_default()); } 1 }
    fn IsUserAnAdmin() -> i32 { chief() as i32 }
    fn LookupPrivilegeValueW(pc: usize, n: *const u16, to: *mut u64) -> i32 { right(&wide(n), to) }
    fn LookupPrivilegeValueA(pc: usize, n: *const u8, to: *mut u64) -> i32 { right(&narrow(n), to) }
    // (it works, and the error says that not all of them were to be had: that's how Windows answers somebody who isn't an administrator)
    fn AdjustTokenPrivileges(h: Handle, off: i32, new: *const u8, n: u32, old: *mut u32, need: *mut u32) -> i32 { if !old.is_null() && n >= 4 { *old = 0; } if !need.is_null() { *need = 4; } let all = new.is_null() || (0..*(new as *const u32) as usize).all(|i| { let l = (new.add(4 + i * 12) as *const u64).read_unaligned(); RIGHTS.contains(&l) }); set_error(if all { 0 } else { 1300 }); 1 }

    fn IsValidSid(s: *const u8) -> i32 { sid_at(s).is_some() as i32 }
    fn EqualSid(a: *const u8, b: *const u8) -> i32 { set_error(0); (sid_at(a).is_some() && sid_at(a) == sid_at(b)) as i32 }
    fn GetLengthSid(s: *const u8) -> u32 { 8 + *s.add(1) as u32 * 4 }
    fn GetSidLengthRequired(n: u8) -> u32 { 8 + n as u32 * 4 }
    fn CopySid(room: u32, to: *mut u8, s: *const u8) -> i32 { let n = GetLengthSid(s); if n > room { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(s, to, n as usize); 1 }
    fn GetSidIdentifierAuthority(s: usize) -> usize { s + 2 }
    fn GetSidSubAuthorityCount(s: usize) -> usize { s + 1 }
    fn GetSidSubAuthority(s: usize, n: u32) -> usize { s + 8 + n as usize * 4 }
    fn InitializeSid(s: *mut u8, who: *const u8, n: u8) -> i32 { *s = 1; *s.add(1) = n; std::ptr::copy_nonoverlapping(who, s.add(2), 6); 1 }
    fn AllocateAndInitializeSid(who: *const u8, n: u8, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32, g: u32, h: u32, to: *mut usize) -> i32 { let s = libc::calloc(1, 8 + 32) as *mut u8; InitializeSid(s, who, n); for (i, v) in [a, b, c, d, e, f, g, h].into_iter().take(n as usize).enumerate() { *(s.add(8 + i * 4) as *mut u32) = v; } *to = s as usize; 1 }
    fn FreeSid(s: usize) -> usize { libc::free(s as _); 0 }
    fn CreateWellKnownSid(k: u32, d: usize, to: *mut u8, room: *mut u32) -> i32 { let s = match k { facts::WinWorldSid => sid(1, &[0]), facts::WinLocalSid => sid(2, &[0]), facts::WinInteractiveSid => sid(5, &[4]), facts::WinAuthenticatedUserSid => sid(5, &[11]), facts::WinLocalSystemSid => sid(5, &[18]), facts::WinBuiltinAdministratorsSid => sid(5, &[32, 544]), facts::WinBuiltinUsersSid => sid(5, &[32, 545]), _ => { set_error(err::PARAMETER); return 0 } }; let had = *room as usize; *room = s.len() as u32; if to.is_null() || had < s.len() { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len()); 1 }
    fn IsWellKnownSid(s: *const u8, k: u32) -> i32 { let mut b = [0u8; 68]; let mut n = 68; (CreateWellKnownSid(k, 0, b.as_mut_ptr(), &mut n) != 0 && sid_at(s).is_some_and(|s| s == &b[..n as usize])) as i32 }
    fn ConvertSidToStringSidW(s: *const u8, to: *mut usize) -> i32 { let Some(s) = sid_at(s) else { set_error(facts::ERROR_INVALID_SID); return 0 }; let v = w(&said(s)); let p = k32::LocalAlloc(0, v.len() * 2 + 2); put(&v, p as *mut u16, v.len() + 1); *to = p; 1 }
    fn ConvertSidToStringSidA(s: *const u8, to: *mut usize) -> i32 { let Some(s) = sid_at(s) else { set_error(facts::ERROR_INVALID_SID); return 0 }; let v = said(s); let p = k32::LocalAlloc(0, v.len() + 1); put(v.as_bytes(), p as *mut u8, v.len() + 1); *to = p; 1 }
    fn ConvertStringSidToSidW(t: *const u16, to: *mut usize) -> i32 { let Some(s) = read_sid(&wide(t)) else { set_error(facts::ERROR_INVALID_SID); return 0 }; let p = k32::LocalAlloc(0, s.len()); std::ptr::copy_nonoverlapping(s.as_ptr(), p as *mut u8, s.len()); *to = p; 1 }
    fn LookupAccountSidW(pc: usize, s: *const u8, n: *mut u16, nn: *mut u32, d: *mut u16, dn: *mut u32, k: *mut u32) -> i32 { let Some((a, b, kind)) = sid_at(s).and_then(name_of) else { set_error(facts::ERROR_NONE_MAPPED); return 0 }; let (a, b) = (w(&a), w(&b)); let ok = (*nn as usize) > a.len() && (*dn as usize) > b.len(); if !ok { *nn = a.len() as u32 + 1; *dn = b.len() as u32 + 1; set_error(err::ROOM); return 0 } *nn = put(&a, n, *nn as usize); *dn = put(&b, d, *dn as usize); *k = kind; 1 }
    fn LookupAccountSidA(pc: usize, s: *const u8, n: *mut u8, nn: *mut u32, d: *mut u8, dn: *mut u32, k: *mut u32) -> i32 { let Some((a, b, kind)) = sid_at(s).and_then(name_of) else { set_error(facts::ERROR_NONE_MAPPED); return 0 }; let ok = (*nn as usize) > a.len() && (*dn as usize) > b.len(); if !ok { *nn = a.len() as u32 + 1; *dn = b.len() as u32 + 1; set_error(err::ROOM); return 0 } *nn = put(a.as_bytes(), n, *nn as usize); *dn = put(b.as_bytes(), d, *dn as usize); *k = kind; 1 }

    fn MapGenericMask(m: *mut u32, to: *const [u32; 4]) { for i in 0..4 { let b = 0x8000_0000u32 >> i; if *m & b != 0 { *m = *m & !b | (*to)[i]; } } }
    fn AccessCheck(sd: usize, h: Handle, want: u32, map: *const [u32; 4], set: *mut u32, n: *mut u32, got: *mut u32, yes: *mut i32) -> i32 {
        let all = want & 0x200_0000 != 0;
        let a = allowed(sd, if all { 0 } else { want });
        *yes = (if all { a != 0 } else { a == want }) as i32;
        *got = if *yes != 0 { a } else { 0 };
        if !set.is_null() && !n.is_null() && *n >= 8 { *set = 0; *set.add(1) = 0; }
        if *yes == 0 { set_error(err::DENIED); }
        1
    }
    fn GetNamedSecurityInfoW(n: *const u16, kind: u32, what: u32, o: *mut usize, g: *mut usize, d: *mut usize, s: *mut usize, sd: *mut usize) -> u32 { if kind != 1 { return 50 } hand_out(description(&path::real(&wide(n))), [o, g, s, d], sd) }
    fn GetNamedSecurityInfoA(n: *const u8, kind: u32, what: u32, o: *mut usize, g: *mut usize, d: *mut usize, s: *mut usize, sd: *mut usize) -> u32 { if kind != 1 { return 50 } hand_out(description(&path::real(&narrow(n))), [o, g, s, d], sd) }
    fn GetSecurityInfo(h: Handle, kind: u32, what: u32, o: *mut usize, g: *mut usize, d: *mut usize, s: *mut usize, sd: *mut usize) -> u32 { if kind != 1 { return 50 } let p = match k32::get(h).as_deref() { Some(Thing::File(f)) => f.path.clone(), _ => return err::HANDLE }; hand_out(description(&p), [o, g, s, d], sd) }
    fn GetFileSecurityW(n: *const u16, what: u32, to: *mut u8, room: u32, need: *mut u32) -> i32 { let Some(d) = description(&path::real(&wide(n))) else { set_error(err::NOT_FOUND); return 0 }; *need = d.len() as u32; if (room as usize) < d.len() { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(d.as_ptr(), to, d.len()); 1 }
    // (a file's rights are Linux's: a program can't give it other ones, and is told so)
    fn SetFileSecurityW(n: *const u16, what: u32, sd: usize) -> i32 { set_error(err::DENIED); 0 }
    fn InitializeSecurityDescriptor(sd: *mut u8, v: u32) -> i32 { std::ptr::write_bytes(sd, 0, piece(4)); *sd = 1; 1 }
    fn SetSecurityDescriptorDacl(sd: usize, yes: i32, acl: usize, d: i32) -> i32 { let c = (sd + 2) as *mut u16; *c = if yes != 0 { *c | 4 } else { *c & !4 }; set_address(sd + piece(3), acl); 1 }
    fn SetSecurityDescriptorOwner(sd: usize, s: usize, d: i32) -> i32 { set_address(sd + piece(0), s); 1 }
    fn SetSecurityDescriptorGroup(sd: usize, s: usize, d: i32) -> i32 { set_address(sd + piece(1), s); 1 }
    fn IsValidSecurityDescriptor(sd: *const u8) -> i32 { (!sd.is_null() && *sd == 1) as i32 }
    fn GetSecurityDescriptorOwner(sd: usize, s: *mut usize, d: *mut i32) -> i32 { *s = parts(sd)[0]; *d = 0; 1 }
    fn GetSecurityDescriptorDacl(sd: usize, yes: *mut i32, acl: *mut usize, d: *mut i32) -> i32 { *yes = (*((sd + 2) as *const u16) & 4 != 0) as i32; *acl = parts(sd)[3]; *d = 0; 1 }
    fn GetSecurityDescriptorLength(sd: usize) -> u32 { if *((sd + 2) as *const u16) & 0x8000 == 0 { return piece(4) as u32 } let p = parts(sd); if p[3] == 0 { 20 } else { (p[3] - sd) as u32 + *((p[3] + 2) as *const u16) as u32 } }
    fn InitializeAcl(a: *mut u16, n: u32, v: u32) -> i32 { *a = v as u16; *a.add(1) = n as u16; *a.add(2) = 0; *a.add(3) = 0; 1 }

    fn CryptAcquireContextA(to: *mut usize, a: usize, b: usize, k: u32, f: u32) -> i32 { *to = 1; 1 }
    fn CryptAcquireContextW(to: *mut usize, a: usize, b: usize, k: u32, f: u32) -> i32 { *to = 1; 1 }
    fn CryptGenRandom(h: usize, n: u32, to: usize) -> i32 { (more::BCryptGenRandom(0, to, n, 0) == 0) as i32 }
    fn CryptReleaseContext(h: usize, f: u32) -> i32 { 1 }
}
thread_local! { static AS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_asks_for_an_administrator() { assert!(wants("<requestedExecutionLevel level=\"requireAdministrator\" uiAccess=\"false\"/>") && wants("<requestedExecutionLevel uiAccess='false' level='highestAvailable'/>") && !wants("<requestedExecutionLevel level=\"asInvoker\"/>") && !wants("")); }

    #[test]
    fn a_sid_is_said_and_read() { let s = sid(5, &[21, 1, 2, 3, 1000]); assert_eq!(said(&s), "S-1-5-21-1-2-3-1000"); assert_eq!(read_sid(&said(&s)), Some(s)); assert_eq!(read_sid("S-1-x"), None); }
}
