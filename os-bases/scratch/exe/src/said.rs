//! Dates, times and numbers as people read them, small texts, and the settings files of old (.ini): what's left of kernel32 that programs with windows
//! ask for.

use std::{path::PathBuf, sync::Mutex};

use crate::{k32::{self, Parts}, path, user::convert::put_most, win::*};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
/// A date or a time after a pattern: letters that repeat say how long each part is, and what's in '' stays as it is.
fn after(p: &Parts, f: &str) -> String {
    let (c, mut out, mut i): (Vec<char>, String, usize) = (f.chars().collect(), String::new(), 0);
    while i < c.len() {
        if c[i] == '\'' { i += 1; while i < c.len() { if c[i] == '\'' { if c.get(i + 1) == Some(&'\'') { i += 1; } else { break } } out.push(c[i]); i += 1; } i += 1; continue }
        let n = c[i..].iter().take_while(|x| **x == c[i]).count();
        let two = |v: u16| if n > 1 { format!("{v:02}") } else { v.to_string() };
        let twelve = |h: u16| if h % 12 == 0 { 12 } else { h % 12 };
        let t = match c[i] {
            'd' => match n { 1 | 2 => two(p[3]), 3 => DAYS[p[2] as usize % 7][..3].into(), _ => DAYS[p[2] as usize % 7].into() },
            'M' => match n { 1 | 2 => two(p[1]), 3 => MONTHS[(p[1].max(1) as usize - 1) % 12][..3].into(), _ => MONTHS[(p[1].max(1) as usize - 1) % 12].into() },
            'y' => if n <= 2 { two(p[0] % 100) } else { p[0].to_string() },
            'g' => "A.D.".into(),
            'h' => two(twelve(p[4])), 'H' => two(p[4]), 'm' => two(p[5]), 's' => two(p[6]),
            't' => { let t = if p[4] < 12 { "AM" } else { "PM" }; t[..n.min(2)].into() }
            x => x.to_string().repeat(n),
        };
        out.push_str(&t);
        i += n;
    }
    out
}
unsafe fn when(p: *const Parts) -> Parts { if p.is_null() { let mut n: Parts = [0; 8]; k32::GetLocalTime(&mut n); n } else { *p } }
fn date(p: &Parts, flags: u32, f: &str) -> String { after(p, if !f.is_empty() { f } else if flags & 2 != 0 { "dddd, MMMM d, yyyy" } else { "M/d/yyyy" }) }
fn time(p: &Parts, flags: u32, f: &str) -> String { after(p, if !f.is_empty() { f } else { match (flags & 3, flags & 4 != 0, flags & 8 != 0) { (0, false, false) => "h:mm:ss tt", (0, true, false) => "h:mm:ss", (0, _, true) => "H:mm:ss", (2, false, false) => "h:mm tt", (2, true, false) => "h:mm", (2, _, true) => "H:mm", (_, false, false) => "h tt", (_, _, true) => "H", _ => "h" } }) }
unsafe fn give_w(t: &str, to: *mut u16, n: i32) -> i32 { let v = w(t); if n == 0 { return v.len() as i32 + 1 } if v.len() + 1 > n as usize { set_error(err::ROOM); return 0 } put_most(&v, to, n as usize, true) as i32 + 1 }
unsafe fn give_a(t: &str, to: *mut u8, n: i32) -> i32 { if n == 0 { return t.len() as i32 + 1 } if t.len() + 1 > n as usize { set_error(err::ROOM); return 0 } put_most(t.as_bytes(), to, n as usize, true) as i32 + 1 }
/// 1234567.5 as "1,234,567.50".
fn number(t: &str, places: usize) -> String {
    let v: f64 = t.trim().parse().unwrap_or(0.0);
    let s = format!("{:.places$}", v.abs());
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let whole: String = a.chars().enumerate().flat_map(|(i, c)| { let comma = i > 0 && (a.len() - i) % 3 == 0; [comma.then_some(','), Some(c)] }).flatten().collect();
    format!("{}{whole}{}{b}", if v < 0.0 { "-" } else { "" }, if b.is_empty() { "" } else { "." })
}

// ---- .ini files: [section], then name=value
static ONE: Mutex<()> = Mutex::new(());
struct Ini { file: PathBuf, lines: Vec<String>, two: bool }
impl Ini {
    fn read(name: &str) -> Ini {
        // (a name without a folder is in Windows' own)
        let file = path::real(&if name.contains(['\\', '/', ':']) { name.to_string() } else { format!("C:\\Windows\\{}", if name.is_empty() { "win.ini" } else { name }) });
        let b = std::fs::read(&file).unwrap_or_default();
        let two = b.starts_with(&[0xff, 0xfe]);
        let t = if two { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b)).into_owned() };
        Ini { file, lines: t.lines().map(|l| l.trim_end_matches('\r').to_string()).collect(), two }
    }
    fn write(&self) -> i32 {
        let t: String = self.lines.iter().map(|l| format!("{l}\r\n")).collect();
        let b = if self.two { [0xfeffu16].into_iter().chain(t.encode_utf16()).flat_map(u16::to_le_bytes).collect() } else { t.into_bytes() };
        // (whole or not at all)
        let tmp = self.file.with_extension("ini~");
        ok(std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &self.file)))
    }
    fn name(l: &str) -> Option<&str> { l.trim().strip_prefix('[')?.split(']').next().map(str::trim) }
    fn names(&self) -> Vec<String> { self.lines.iter().filter_map(|l| Self::name(l)).map(String::from).collect() }
    /// Where a section's lines are.
    fn section(&self, s: &str) -> Option<(usize, usize)> { let a = self.lines.iter().position(|l| Self::name(l).is_some_and(|n| n.eq_ignore_ascii_case(s.trim())))? + 1; Some((a, self.lines[a..].iter().position(|l| Self::name(l).is_some()).map_or(self.lines.len(), |i| a + i))) }
    fn pair(l: &str) -> Option<(&str, &str)> { let l = l.trim(); if l.starts_with(';') { return None } l.split_once('=').map(|(a, b)| (a.trim(), b.trim())) }
    fn get(&self, s: &str, k: &str) -> Option<String> { let (a, b) = self.section(s)?; self.lines[a..b].iter().filter_map(|l| Self::pair(l)).find(|p| p.0.eq_ignore_ascii_case(k.trim())).map(|p| { let v = p.1; let q = v.len() > 1 && (v.starts_with('"') && v.ends_with('"') || v.starts_with('\'') && v.ends_with('\'')); if q { v[1..v.len() - 1].into() } else { v.into() } }) }
    fn all(&self, s: &str) -> Vec<String> { self.section(s).map_or_else(Vec::new, |(a, b)| self.lines[a..b].iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect()) }
    fn set(&mut self, s: &str, k: Option<&str>, v: Option<&str>) {
        match (self.section(s), k) {
            (Some((a, b)), None) => { self.lines.drain(a - 1..b); }
            (Some((a, b)), Some(k)) => {
                let at = self.lines[a..b].iter().position(|l| Self::pair(l).is_some_and(|p| p.0.eq_ignore_ascii_case(k.trim()))).map(|i| a + i);
                match (at, v) { (Some(i), Some(v)) => self.lines[i] = format!("{}={v}", k.trim()), (Some(i), None) => { self.lines.remove(i); } (None, Some(v)) => { let end = (a..b).rev().find(|i| !self.lines[*i].trim().is_empty()).map_or(a, |i| i + 1); self.lines.insert(end, format!("{}={v}", k.trim())); } _ => {} }
            }
            (None, Some(k)) => if let Some(v) = v { self.lines.push(format!("[{}]", s.trim())); self.lines.push(format!("{}={v}", k.trim())); },
            _ => {}
        }
    }
}
/// What's asked of such a file: all names, all of a section's, or one value.
fn profile(s: Option<String>, k: Option<String>, none: &str, f: &str) -> (String, bool) {
    let _one = ONE.lock().unwrap();
    let i = Ini::read(f);
    let list = |v: Vec<String>| (v.iter().map(|x| format!("{x}\0")).collect(), true);
    match (s, k) { (None, _) => list(i.names()), (Some(s), None) => list(i.all(&s).iter().filter_map(|l| Ini::pair(l)).map(|p| p.0.to_string()).collect()), (Some(s), Some(k)) => (i.get(&s, &k).unwrap_or_else(|| none.trim_end().into()), false) }
}
/// Into the program's room: a list ends with two zeros, and says its length without the last.
unsafe fn listed<T: Copy + Default>(v: &[T], list: bool, to: *mut T, n: u32) -> u32 {
    let n = n as usize;
    if n == 0 || to.is_null() { return 0 }
    if !list { return put_most(v, to, n, true) as u32 }
    if v.len() < n { std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len()); *to.add(v.len()) = T::default(); if v.is_empty() && n > 1 { *to.add(1) = T::default(); } return v.len() as u32 }
    std::ptr::copy_nonoverlapping(v.as_ptr(), to, n);
    for i in 1..=n.min(2) { *to.add(n - i) = T::default(); }
    n as u32 - 2
}
fn write(s: &str, k: Option<String>, v: Option<String>, f: &str) -> i32 { let _one = ONE.lock().unwrap(); let mut i = Ini::read(f); i.set(s, k.as_deref(), v.as_deref()); i.write() }
unsafe fn opt(p: *const u16) -> Option<String> { (!p.is_null()).then(|| wide(p)) }
unsafe fn opt_a(p: *const u8) -> Option<String> { (!p.is_null()).then(|| narrow(p)) }
fn whole_number(t: &str) -> u32 { let t = t.trim(); let (m, t) = match t.strip_prefix('-') { Some(t) => (true, t), None => (false, t) }; let d: String = t.chars().take_while(char::is_ascii_digit).collect(); let v = d.parse::<i64>().unwrap_or(0) as u32; if m { v.wrapping_neg() } else { v } }

static ATOMS: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());
fn atom(n: &str, add: bool) -> u16 { if let Some(i) = n.strip_prefix('#').and_then(|i| i.parse().ok()) { return i } let mut a = ATOMS.lock().unwrap(); match a.iter().position(|x| x.0.eq_ignore_ascii_case(n)) { Some(i) if a[i].1 > 0 || add => { if add { a[i].1 += 1; } 0xc000 + i as u16 } None if add => { a.push((n.into(), 1)); 0xbfff + a.len() as u16 } _ => { set_error(err::NOT_FOUND); 0 } } }

win! {
    fn GetDateFormatW(l: u32, f: u32, p: *const Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { give_w(&date(&when(p), f, &wide(how)), to, n) }
    fn GetDateFormatA(l: u32, f: u32, p: *const Parts, how: *const u8, to: *mut u8, n: i32) -> i32 { give_a(&date(&when(p), f, &narrow(how)), to, n) }
    fn GetDateFormatEx(l: *const u16, f: u32, p: *const Parts, how: *const u16, to: *mut u16, n: i32, c: usize) -> i32 { give_w(&date(&when(p), f, &wide(how)), to, n) }
    fn GetTimeFormatW(l: u32, f: u32, p: *const Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { give_w(&time(&when(p), f, &wide(how)), to, n) }
    fn GetTimeFormatA(l: u32, f: u32, p: *const Parts, how: *const u8, to: *mut u8, n: i32) -> i32 { give_a(&time(&when(p), f, &narrow(how)), to, n) }
    fn GetTimeFormatEx(l: *const u16, f: u32, p: *const Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { give_w(&time(&when(p), f, &wide(how)), to, n) }
    fn GetNumberFormatW(l: u32, f: u32, v: *const u16, how: *const u32, to: *mut u16, n: i32) -> i32 { give_w(&number(&wide(v), if how.is_null() { 2 } else { *how as usize }), to, n) }
    fn GetLocaleInfoA(l: u32, k: u32, to: *mut u8, n: i32) -> i32 { let mut b = [0u16; 128]; if k & 0x2000_0000 != 0 { return k32::GetLocaleInfoW(l, k, to as *mut u16, n / 2) * 2 } if k32::GetLocaleInfoW(l, k, b.as_mut_ptr(), 128) == 0 { return 0 } give_a(&wide(b.as_ptr()), to, n) }
    fn GetThreadTimes(h: Handle, made: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32 { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t); made.write_unaligned(k32::filetime(std::time::SystemTime::now())); ended.write_unaligned(0); kernel.write_unaligned(0); user.write_unaligned(t.tv_sec as u64 * 10_000_000 + t.tv_nsec as u64 / 100); 1 }
    fn GlobalMemoryStatus(p: *mut u8) { let mut m = [0u64; 8]; m[0] = 64; k32::GlobalMemoryStatusEx(m.as_mut_ptr()); *(p as *mut u32) = 56; *(p as *mut u32).add(1) = (m[0] >> 32) as u32; for i in 0..6 { *(p.add(8) as *mut u64).add(i) = m[1 + i]; } }
    fn LocalSize(p: usize) -> usize { k32::GlobalSize(p) }
    fn GlobalFlags(p: usize) -> u32 { 0 }
    fn GlobalHandle(p: usize) -> usize { p }
    fn LocalLock(p: usize) -> usize { p }
    fn LocalUnlock(p: usize) -> i32 { set_error(0); 0 }
    fn lstrcatA(to: *mut u8, t: *const u8) -> *mut u8 { libc::strcat(to as _, t as _); to }
    fn lstrcpyA(to: *mut u8, t: *const u8) -> *mut u8 { libc::strcpy(to as _, t as _); to }
    fn lstrcmpA(a: *const u8, b: *const u8) -> i32 { k32::lstrcmpW(crate::user::convert::w0(&narrow(a)).as_ptr(), crate::user::convert::w0(&narrow(b)).as_ptr()) }
    fn lstrcpynW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { put_most(&w(&wide(t)), to, n.max(0) as usize, true); to }
    fn lstrcpynA(to: *mut u8, t: *const u8, n: i32) -> *mut u8 { put_most(narrow(t).as_bytes(), to, n.max(0) as usize, true); to }

    fn GetPrivateProfileStringW(s: *const u16, k: *const u16, none: *const u16, to: *mut u16, n: u32, f: *const u16) -> u32 { let (t, l) = profile(opt(s), opt(k), &wide(none), &wide(f)); listed(&w(&t), l, to, n) }
    fn GetPrivateProfileStringA(s: *const u8, k: *const u8, none: *const u8, to: *mut u8, n: u32, f: *const u8) -> u32 { let (t, l) = profile(opt_a(s), opt_a(k), &narrow(none), &narrow(f)); listed(t.as_bytes(), l, to, n) }
    fn GetPrivateProfileIntW(s: *const u16, k: *const u16, none: i32, f: *const u16) -> u32 { let (t, _) = profile(opt(s), opt(k), "", &wide(f)); if t.is_empty() { none as u32 } else { whole_number(&t) } }
    fn GetPrivateProfileIntA(s: *const u8, k: *const u8, none: i32, f: *const u8) -> u32 { let (t, _) = profile(opt_a(s), opt_a(k), "", &narrow(f)); if t.is_empty() { none as u32 } else { whole_number(&t) } }
    fn GetPrivateProfileSectionW(s: *const u16, to: *mut u16, n: u32, f: *const u16) -> u32 { let t: String = Ini::read(&wide(f)).all(&wide(s)).iter().map(|l| format!("{l}\0")).collect(); listed(&w(&t), true, to, n) }
    fn GetPrivateProfileSectionNamesW(to: *mut u16, n: u32, f: *const u16) -> u32 { let (t, _) = profile(None, None, "", &wide(f)); listed(&w(&t), true, to, n) }
    fn WritePrivateProfileStringW(s: *const u16, k: *const u16, v: *const u16, f: *const u16) -> i32 { if s.is_null() { return 0 } write(&wide(s), opt(k), opt(v), &wide(f)) }
    fn WritePrivateProfileStringA(s: *const u8, k: *const u8, v: *const u8, f: *const u8) -> i32 { if s.is_null() { return 0 } write(&narrow(s), opt_a(k), opt_a(v), &narrow(f)) }
    fn WritePrivateProfileSectionW(s: *const u16, all: *const u16, f: *const u16) -> i32 {
        let _one = ONE.lock().unwrap();
        let (mut i, s) = (Ini::read(&wide(f)), wide(s));
        i.set(&s, None, None);
        if !all.is_null() { i.lines.push(format!("[{s}]")); let mut p = all; while *p != 0 { let l = wide(p); p = p.add(l.encode_utf16().count() + 1); i.lines.push(l); } }
        i.write()
    }
    fn GetProfileIntW(s: *const u16, k: *const u16, none: i32) -> u32 { GetPrivateProfileIntW(s, k, none, std::ptr::null()) }
    fn GetProfileStringW(s: *const u16, k: *const u16, none: *const u16, to: *mut u16, n: u32) -> u32 { GetPrivateProfileStringW(s, k, none, to, n, std::ptr::null()) }
    fn GetProfileIntA(s: *const u8, k: *const u8, none: i32) -> u32 { GetPrivateProfileIntA(s, k, none, std::ptr::null()) }
    fn GetProfileStringA(s: *const u8, k: *const u8, none: *const u8, to: *mut u8, n: u32) -> u32 { GetPrivateProfileStringA(s, k, none, to, n, std::ptr::null()) }

    fn GlobalAddAtomW(n: *const u16) -> u16 { if (n as usize) < 65536 { n as usize as u16 } else { atom(&wide(n), true) } }
    fn GlobalAddAtomA(n: *const u8) -> u16 { if (n as usize) < 65536 { n as usize as u16 } else { atom(&narrow(n), true) } }
    fn GlobalFindAtomW(n: *const u16) -> u16 { if (n as usize) < 65536 { n as usize as u16 } else { atom(&wide(n), false) } }
    fn GlobalFindAtomA(n: *const u8) -> u16 { if (n as usize) < 65536 { n as usize as u16 } else { atom(&narrow(n), false) } }
    fn GlobalDeleteAtom(a: u16) -> u16 { if let Some(x) = ATOMS.lock().unwrap().get_mut((a as usize).wrapping_sub(0xc000)) { x.1 = x.1.saturating_sub(1); } 0 }
    fn GlobalGetAtomNameW(a: u16, to: *mut u16, n: i32) -> u32 { let t = if a < 0xc000 { Some(format!("#{a}")) } else { ATOMS.lock().unwrap().get(a as usize - 0xc000).filter(|x| x.1 > 0).map(|x| x.0.clone()) }; match t { Some(t) => put_most(&w(&t), to, n.max(0) as usize, true) as u32, None => { set_error(err::HANDLE); 0 } } }
    fn GlobalGetAtomNameA(a: u16, to: *mut u8, n: i32) -> u32 { let t = if a < 0xc000 { Some(format!("#{a}")) } else { ATOMS.lock().unwrap().get(a as usize - 0xc000).filter(|x| x.1 > 0).map(|x| x.0.clone()) }; match t { Some(t) => put_most(t.as_bytes(), to, n.max(0) as usize, true) as u32, None => { set_error(err::HANDLE); 0 } } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_times_and_numbers_read_as_people_write_them() {
        let p: Parts = [2027, 1, 5, 1, 15, 4, 9, 0];
        assert_eq!((date(&p, 1, ""), date(&p, 2, ""), date(&p, 0, "yyyy-MM-dd 'at' HH")), ("1/1/2027".into(), "Friday, January 1, 2027".into(), "2027-01-01 at 15".into()));
        assert_eq!((time(&p, 0, ""), time(&p, 2, ""), time(&p, 8, ""), time(&p, 0, "hh':'mm t")), ("3:04:09 PM".into(), "3:04 PM".into(), "15:04:09".into(), "03:04 P".into()));
        assert_eq!((number("1234567.5", 2), number("-999", 0), number("1000", 0)), ("1,234,567.50".into(), "-999".into(), "1,000".into()));
    }

    #[test]
    fn a_settings_file_keeps_what_isnt_changed() {
        let mut i = Ini { file: PathBuf::new(), two: false, lines: ["; mine", "[One]", "a = 1", "b=\" two \"", "", "[Two]", "c=3"].map(String::from).into() };
        assert_eq!((i.get("one", "A"), i.get("One", "b"), i.get("Two", "a")), (Some("1".into()), Some(" two ".into()), None));
        i.set("One", Some("a"), Some("9"));
        i.set("One", Some("d"), Some("4"));
        i.set("Three", Some("x"), Some("y"));
        i.set("Two", None, None);
        assert_eq!(i.lines, ["; mine", "[One]", "a=9", "b=\" two \"", "d=4", "", "[Three]", "x=y"]);
        assert_eq!(whole_number(" -12x"), (-12i32) as u32);
    }
}
